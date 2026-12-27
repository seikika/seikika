//! `seikika serve --detach` and `--stop`: a server in the background, kept track of by a pid file
//! next to the portal's other server state, so a script or agent starts, restarts and stops it
//! with one command each and needs no terminal multiplexer or process manager.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const READY_WITHIN: Duration = Duration::from_secs(60);
/// How long to wait for the connectors' first read once the server is ready. A large source can
/// take longer, so running out is not an error.
const READ_WITHIN: Duration = Duration::from_secs(15);

fn manifest(path: &Path) -> Result<seikika_model::Manifest, ExitCode> {
    let report = seikika_model::validate_portal(path).map_err(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })?;
    if !report.ok() {
        for d in &report.errors {
            eprintln!("ERROR {d}");
        }
        return Err(ExitCode::from(1));
    }
    let src = seikika_model::load::load(path).expect("validated above");
    Ok(crate::portal::manifest_from(&src).expect("validated above"))
}

/// The portal's name, from its manifest alone: what `--stop` needs. The rest may not be valid, as
/// while someone edits it, and an included package may be gone.
fn name(path: &Path) -> Result<String, String> {
    let (dir, file) = seikika_model::load::resolve(path).map_err(|e| e.to_string())?;
    let file = dir.join(file);
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let doc: serde_json::Value =
        serde_norway::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    doc["portal"]["name"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("{}: portal.name is missing", file.display()))
}

fn files(portal: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = seikika_api::actions::served_dir(portal);
    (dir.join("serve.pid"), dir.join("serve.log"), dir)
}

/// The pid in `file`, while that process is alive and is a seikika server.
fn running(file: &Path) -> Option<i32> {
    let pid: i32 = std::fs::read_to_string(file).ok()?.trim().parse().ok()?;
    let p = rustix::process::Pid::from_raw(pid)?;
    rustix::process::test_kill_process(p).ok()?;
    // A pid outlives its process and can be reused; on Linux, check it is still `seikika serve`.
    if let Ok(cmd) = std::fs::read(format!("/proc/{pid}/cmdline")) {
        let args: Vec<&[u8]> = cmd.split(|b| *b == 0).collect();
        if !args.contains(&b"serve".as_slice()) {
            return None;
        }
    }
    Some(pid)
}

/// The address a client on this host reaches `listen` at.
fn reach(listen: &str) -> String {
    match listen.rsplit_once(':') {
        Some(("0.0.0.0" | "[::]" | "", port)) => format!("127.0.0.1:{port}"),
        _ => listen.to_owned(),
    }
}

/// The status and body that `GET <path>` on `addr` answers.
fn ask(addr: &str, path: &str) -> Option<(u16, String)> {
    let mut s = std::net::TcpStream::connect(addr).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    s.write_all(format!("GET {path} HTTP/1.0\r\nHost: {addr}\r\n\r\n").as_bytes())
        .ok()?;
    let mut answer = Vec::new();
    // What arrived before a timeout still says whether the server answered.
    let _ = s.read_to_end(&mut answer);
    let answer = String::from_utf8_lossy(&answer);
    let (head, body) = answer.split_once("\r\n\r\n")?;
    Some((head.split(' ').nth(1)?.parse().ok()?, body.to_owned()))
}

/// The body of `GET <path>` on `addr`, when it answers 200.
fn get(addr: &str, path: &str) -> Option<String> {
    ask(addr, path).and_then(|(status, body)| (status == 200).then_some(body))
}

/// Whether `GET <path>` on `addr` answers 200.
fn answers(addr: &str, path: &str) -> bool {
    get(addr, path).is_some()
}

/// Wait for the first read of the connectors that define entities, so that the people and entities
/// they find are there for the next command. Returns how many still read when the time is up.
fn first_read(addr: &str) -> u64 {
    let deadline = Instant::now() + READ_WITHIN;
    loop {
        let body = get(addr, "/readyz").unwrap_or_default();
        let ready: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        let reading = ready["connectors"]["reading"].as_u64().unwrap_or(0);
        if reading == 0 || Instant::now() > deadline {
            return reading;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// `line` without the terminal colors that the log keeps.
fn unstyled(line: &str) -> String {
    let mut parts = line.split("\x1b[");
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |plain, part| {
        plain + part.split_once('m').map_or(part, |(_, rest)| rest)
    })
}

/// The end of the log a server wrote from `since` on: its warnings and errors when it has any,
/// because the requests this command makes while it waits would push them out of sight.
fn tail(log: &Path, since: u64) -> String {
    let text = std::fs::read_to_string(log).unwrap_or_default();
    let new = text.get(since as usize..).unwrap_or(&text);
    let mut lines: Vec<&str> = new
        .lines()
        .filter(|l| {
            // The level is the second word: a request that failed says ERROR later in its line.
            let plain = unstyled(l);
            let level = plain.split_whitespace().nth(1);
            matches!(level, Some("WARN" | "ERROR"))
        })
        .collect();
    if lines.is_empty() {
        lines = new.lines().collect();
    }
    lines[lines.len().saturating_sub(20)..].join("\n")
}

/// Start `seikika serve` on `path` in its own process group, writing to `log_file`; returns the
/// child and the log's length before it started.
fn spawn(
    path: &Path,
    listen: &str,
    database_url: Option<String>,
    store_command: Option<String>,
    fixtures: bool,
    log_file: &Path,
) -> Result<(std::process::Child, u64), String> {
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file)
        .map_err(|e| format!("{}: {e}", log_file.display()))?;
    let since = log.metadata().map(|m| m.len()).unwrap_or(0);
    let err = log
        .try_clone()
        .map_err(|e| format!("{}: {e}", log_file.display()))?;
    let exe = std::env::current_exe().unwrap_or_else(|_| "seikika".into());
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("serve").arg(path).arg("--listen").arg(listen);
    if fixtures {
        cmd.arg("--fixtures");
    }
    // The environment, not argv: every local user can read a process's argv.
    if let Some(url) = database_url {
        cmd.env("DATABASE_URL", url);
    }
    if let Some(command) = store_command {
        cmd.env("SEIKIKA_STORE_COMMAND", command);
    }
    cmd.stdin(std::process::Stdio::null())
        .stdout(log)
        .stderr(err);
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let child = cmd
        .spawn()
        .map_err(|e| format!("cannot start the server: {e}"))?;
    Ok((child, since))
}

/// What the server says when it waits for an approval, which no wait ends: only a restart with a
/// setting does (`policy-not-approved`, `seikika_api::routes::not_ready`).
fn needs_approval(body: &str) -> Option<String> {
    let problem: serde_json::Value = serde_json::from_str(body).ok()?;
    (problem["code"] == "policy-not-approved")
        .then(|| problem["detail"].as_str().unwrap_or_default().to_owned())
}

/// Wait until the server answers `/readyz` (its first snapshot is in, so its actions can be
/// listed straight away), or say why it never will.
fn ready(
    child: &mut std::process::Child,
    addr: &str,
    log_file: &Path,
    since: u64,
) -> Result<(), String> {
    let deadline = Instant::now() + READY_WITHIN;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            let text = std::fs::read_to_string(log_file).unwrap_or_default();
            let new = text.get(since as usize..).unwrap_or(&text);
            return Err(format!(
                "the server exited ({status}) before it was ready:\n{}",
                new.trim_end()
            ));
        }
        match ask(addr, "/readyz") {
            Some((200, _)) => return Ok(()),
            Some((_, body)) => {
                if let Some(detail) = needs_approval(&body) {
                    return Err(format!(
                        "the server (pid {}) runs but serves nothing yet: {detail}. \
                         `seikika serve --stop` stops it; its log {} says:\n{}",
                        child.id(),
                        log_file.display(),
                        unstyled(&tail(log_file, since))
                    ));
                }
            }
            None => {}
        }
        if Instant::now() > deadline {
            return Err(format!(
                "the server (pid {}) was not ready on {addr} within {}s and still runs, so \
                 `seikika serve --stop` stops it; its log {} says:\n{}",
                child.id(),
                READY_WITHIN.as_secs(),
                log_file.display(),
                unstyled(&tail(log_file, since))
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Print what else to know about the server that just started: the key that children pin, and any
/// connector that has not read its entities yet.
fn notes(m: &seikika_model::Manifest, listen: &str, reading: u64) {
    let addr = reach(listen);
    // The server has started, so it accepted its mode.
    let mode = std::env::var("SEIKIKA_AUTH_MODE").ok();
    let mode = crate::server::auth_mode(listen, mode.as_deref(), true).unwrap_or_default();
    if let Some(k) = seikika_api::actions::served_approval_key(m, &mode) {
        println!(
            "approval key: {k} (children pin `{{portal: {}, key: {k}}}` in federation.acceptApprovalsFrom)",
            m.portal.name
        );
    }
    if reading > 0 {
        println!(
            "{reading} connector(s) have not finished their first read, so entities, and the people \
             who may sign in, can still be missing. `connectors.reading` in http://{addr}/readyz \
             says 0 once they have"
        );
    }
}

/// `seikika serve --detach`: start the server in the background, return once it is ready, and
/// print its URL, pid, log and approval key. Exits 2 when one already serves this portal here.
pub fn start(
    path: &Path,
    listen: &str,
    database_url: Option<String>,
    store_command: Option<String>,
    fixtures: bool,
) -> ExitCode {
    let m = match manifest(path) {
        Ok(m) => m,
        Err(code) => return code,
    };
    let (pid_file, log_file, dir) = files(&m.portal.name);
    if let Some(pid) = running(&pid_file) {
        eprintln!(
            "error: {} is already served by pid {pid} (log {}); `seikika serve {} --stop` stops it",
            m.portal.name,
            log_file.display(),
            path.display()
        );
        return ExitCode::from(2);
    }
    let addr = reach(listen);
    if answers(&addr, "/healthz") {
        eprintln!("error: another server already answers on {addr}; pick another --listen");
        return ExitCode::from(2);
    }
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("error: {}: {e}", dir.display());
        return ExitCode::from(2);
    }
    let in_memory = database_url.is_none() && store_command.is_none();
    let (mut child, since) = match spawn(
        path,
        listen,
        database_url,
        store_command,
        fixtures,
        &log_file,
    ) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    if let Err(e) = std::fs::write(&pid_file, format!("{}\n", child.id())) {
        eprintln!("error: {}: {e}", pid_file.display());
    }
    if let Err(e) = ready(&mut child, &addr, &log_file, since) {
        // One that still runs keeps its pid file, so that `--stop` finds it.
        if running(&pid_file).is_none() {
            let _ = std::fs::remove_file(&pid_file);
        }
        eprintln!("error: {e}");
        return ExitCode::from(1);
    }
    // Fixtures already filled the catalog.
    let reading = if fixtures { 0 } else { first_read(&addr) };
    println!(
        "seikika: serving {} on http://{addr} (pid {}, log {})",
        m.portal.name,
        child.id(),
        log_file.display()
    );
    notes(&m, listen, reading);
    if in_memory {
        println!("run records: {}/<run id>.json", dir.join("runs").display());
    }
    println!(
        "stop it with: seikika serve --stop{}",
        crate::init::shell_path(path)
    );
    ExitCode::SUCCESS
}

/// `seikika serve --stop`: SIGTERM the server `--detach` started for this portal and wait for it
/// to exit. Nothing to stop is not an error.
pub fn stop(path: &Path) -> ExitCode {
    let portal = match name(path) {
        Ok(portal) => portal,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let (pid_file, _, _) = files(&portal);
    let Some(pid) = running(&pid_file) else {
        let _ = std::fs::remove_file(&pid_file);
        println!("seikika: {portal} is not being served from this host");
        return ExitCode::SUCCESS;
    };
    let p = rustix::process::Pid::from_raw(pid).expect("running() checked it");
    if let Err(e) = rustix::process::kill_process(p, rustix::process::Signal::TERM) {
        eprintln!("error: cannot stop pid {pid}: {e}");
        return ExitCode::from(1);
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    while rustix::process::test_kill_process(p).is_ok() && running(&pid_file).is_some() {
        if Instant::now() > deadline {
            eprintln!("error: pid {pid} is still running 20s after SIGTERM");
            return ExitCode::from(1);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = std::fs::remove_file(&pid_file);
    println!("seikika: stopped {portal} (pid {pid})");
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_server_that_waits_for_an_approval_is_told_from_one_that_starts() {
        let body = r#"{"code":"policy-not-approved","detail":"set it","status":503}"#;
        assert_eq!(super::needs_approval(body).as_deref(), Some("set it"));
        assert_eq!(
            super::needs_approval(r#"{"code":"snapshot-not-ready"}"#),
            None
        );
        assert_eq!(super::needs_approval("bad gateway"), None);
    }

    #[test]
    fn the_portal_to_stop_is_known_while_its_manifest_is_not_valid() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("seikika.yaml");
        let write = |text: &str| std::fs::write(&file, text).unwrap();
        write("portal: {name: acme}\ninclude: [gone.yaml]\nkinds: [{nme: Broken}]\n");
        assert_eq!(super::name(dir.path()).unwrap(), "acme");
        write("portal: {title: Acme}\n");
        assert!(super::name(dir.path()).unwrap_err().contains("portal.name"));
    }

    #[test]
    fn a_wildcard_listen_address_is_reached_on_loopback() {
        assert_eq!(super::reach("0.0.0.0:8443"), "127.0.0.1:8443");
        assert_eq!(super::reach("127.0.0.1:8443"), "127.0.0.1:8443");
    }

    #[test]
    fn a_server_that_is_not_ready_is_explained_by_its_warnings() {
        let log = tempfile::NamedTempFile::new().unwrap();
        let before = "T WARN of an earlier server\n";
        let requests =
            "\x1b[2mT\x1b[0m \x1b[32m INFO\x1b[0m GET /readyz status=\"ERROR\"\n".repeat(30);
        let write = |text: &str| std::fs::write(log.path(), text).unwrap();
        write(&format!("{before}T INFO listening\n{requests}"));
        let said = super::tail(log.path(), before.len() as u64);
        assert_eq!(said.lines().count(), 20);
        assert!(!said.contains("earlier"));
        write(&format!(
            "{before}\x1b[2mT\x1b[0m \x1b[33m WARN\x1b[0m waiting\n{requests}"
        ));
        let said = super::tail(log.path(), before.len() as u64);
        assert_eq!(super::unstyled(&said), "T  WARN waiting");
    }
}
