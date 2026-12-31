//! `seikika serve --detach` and `--stop`: a server in the background, kept track of by a pid file
//! next to the portal's other server state, so a script or agent starts, restarts and stops it
//! with one command each and needs no terminal multiplexer or process manager.
//!
//! Between the command and the server sits a keeper ([`keep`]), which starts the server again when
//! it ends without being asked to. It has a pid file of its own, because `--stop` must end it first.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const READY_WITHIN: Duration = Duration::from_secs(60);
/// How long to wait for the connectors' first read once the server is ready. A large source can
/// take longer, so running out is not an error.
const READ_WITHIN: Duration = Duration::from_secs(15);
/// The pauses before a server that ended is started again: the first, and the longest that doubling
/// reaches. One that ran for the longest pause starts over at the first.
const RESTART: (Duration, Duration) = (Duration::from_secs(1), Duration::from_secs(60));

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
    Ok(crate::manifest::manifest_from(&src).expect("validated above"))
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

/// The directory of the portal at `path`, as whoever starts it names it: through a link such as
/// `current`, it stays the same when the link moves on.
fn directory(path: &Path) -> PathBuf {
    let dir = seikika_model::load::resolve(path).map_or_else(|_| path.to_owned(), |(dir, _)| dir);
    std::path::absolute(&dir).unwrap_or(dir)
}

/// Where the state of a server in the background is kept.
struct Files {
    server: PathBuf,
    keeper: PathBuf,
    log: PathBuf,
    /// Names the directory of the portal that is served: another one can have the same name.
    path: PathBuf,
    dir: PathBuf,
}

impl Files {
    fn of(portal: &str) -> Self {
        let dir = seikika_api::actions::served_dir(portal);
        Files {
            server: dir.join("serve.pid"),
            keeper: dir.join("keep.pid"),
            log: dir.join("serve.log"),
            path: dir.join("serve.path"),
            dir,
        }
    }

    /// The process to stop: the keeper, which stops its server, else a server without one.
    fn running(&self) -> Option<i32> {
        running(&self.keeper).or_else(|| running(&self.server))
    }

    /// The directory that is served, when that is not the one of `portal`. A directory that is gone
    /// was moved or replaced, and says nothing.
    fn other(&self, portal: &Path) -> Option<PathBuf> {
        let served = PathBuf::from(std::fs::read_to_string(&self.path).ok()?);
        let real = served.canonicalize().ok()?;
        let here = directory(portal);
        (served != here && here.canonicalize().ok()? != real).then_some(served)
    }

    /// Why the portal `name` at `path` cannot start while `pid` serves one.
    fn taken(&self, name: &str, path: &Path, pid: i32) -> String {
        let log = self.log.display();
        match self.other(path) {
            None => format!(
                "{name} is already served by pid {pid} (log {log}); `seikika serve {} --stop` stops it",
                path.display()
            ),
            Some(other) => format!(
                "another portal named {name}, in {}, is served by pid {pid} (log {log}); give this one its own portal.name",
                other.display()
            ),
        }
    }

    fn forget(&self) {
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_file(&self.keeper);
        let _ = std::fs::remove_file(&self.server);
    }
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

/// Start the keeper of a server on `path` in its own process group, writing to `log_file`; returns
/// the child and the log's length before it started.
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
    let exe = seikika_model::artifacts::own_program().unwrap_or_else(|_| "seikika".into());
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("serve").arg(path).arg("--listen").arg(listen);
    cmd.arg("--keep");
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

/// `seikika serve --keep`, which `--detach` runs: start the server, and start it again whenever it
/// ends without being asked to. Returns when the server cannot start the first time, when somebody
/// stops it, or on SIGTERM, which it passes on. Its pid file appears once the server has answered,
/// and from then on a crash is followed by a new start. The environment holds the store, as
/// [`spawn`] left it.
pub fn keep(path: &Path, listen: &str, fixtures: bool) -> ExitCode {
    // Its environment holds the server's secrets, and connectors run as the same user.
    crate::server::harden_process();
    let m = match manifest(path) {
        Ok(m) => m,
        Err(code) => return code,
    };
    let files = Files::of(&m.portal.name);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let code = runtime.block_on(kept(path, listen, fixtures, &files));
    files.forget();
    code
}

/// SIGTERM the process group of a server. OpenFGA and whatever else a server started outlive it
/// when it is killed, and would keep their database connections.
fn end_group(pid: Option<u32>) {
    if let Some(group) = pid.and_then(|p| rustix::process::Pid::from_raw(p as i32)) {
        let _ = rustix::process::kill_process_group(group, rustix::process::Signal::TERM);
    }
}

async fn kept(path: &Path, listen: &str, fixtures: bool, files: &Files) -> ExitCode {
    use tokio::signal::unix::{SignalKind, signal};
    let record = |file: &Path, pid: u32| {
        if let Err(e) = std::fs::write(file, format!("{pid}\n")) {
            eprintln!("error: {}: {e}", file.display());
        }
    };
    let mut stop = signal(SignalKind::terminate()).expect("a SIGTERM handler");
    let exe = std::env::current_exe().unwrap_or_else(|_| "seikika".into());
    // A server that starts again takes connector control over from the one that ended.
    let keeper = seikika_store::process_epoch();
    let (mut answered, mut pause) = (false, RESTART.0);
    loop {
        let mut cmd = tokio::process::Command::new(&exe);
        cmd.arg("serve").arg(path).arg("--listen").arg(listen);
        if fixtures {
            cmd.arg("--fixtures");
        }
        cmd.stdin(std::process::Stdio::null()).process_group(0);
        cmd.env(seikika_api::control::KEEPER, keeper);
        let mut server = match cmd.spawn() {
            Ok(server) => server,
            Err(e) => {
                eprintln!("error: cannot start the server: {e}");
                return ExitCode::from(1);
            }
        };
        let (pid, since) = (server.id(), Instant::now());
        record(&files.server, pid.unwrap_or_default());
        let status = loop {
            let addr = reach(listen);
            tokio::select! {
                status = server.wait() => break status,
                _ = stop.recv() => {
                    // Only the server: it lets its actions finish before it ends the rest.
                    if let Some(p) = pid.and_then(|p| rustix::process::Pid::from_raw(p as i32)) {
                        let _ = rustix::process::kill_process(p, rustix::process::Signal::TERM);
                    }
                    let _ = server.wait().await;
                    end_group(pid);
                    return ExitCode::SUCCESS;
                }
                ready = async {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    tokio::task::spawn_blocking(move || answers(&addr, "/readyz")).await
                }, if !answered => {
                    answered = ready.unwrap_or(false);
                    if answered {
                        record(&files.keeper, std::process::id());
                    }
                }
            }
        };
        end_group(pid);
        let code = status
            .as_ref()
            .ok()
            .and_then(std::process::ExitStatus::code);
        if code == Some(0) {
            return ExitCode::SUCCESS;
        }
        if !answered {
            return ExitCode::from(code.and_then(|c| u8::try_from(c).ok()).unwrap_or(1));
        }
        if since.elapsed() > RESTART.1 {
            pause = RESTART.0;
        }
        let how = status.map_or_else(|e| e.to_string(), |s| s.to_string());
        eprintln!(
            "seikika: the server (pid {}) ended ({how}); starting it again in {}s",
            pid.unwrap_or_default(),
            pause.as_secs()
        );
        tokio::select! {
            () = tokio::time::sleep(pause) => {}
            _ = stop.recv() => return ExitCode::SUCCESS,
        }
        pause = (pause * 2).min(RESTART.1);
    }
}

/// Wait until the server answers `/readyz` (its first snapshot is in, so its actions can be
/// listed straight away) and its keeper knows, or say why it never will.
fn ready(
    child: &mut std::process::Child,
    addr: &str,
    files: &Files,
    since: u64,
) -> Result<(), String> {
    let log_file = &files.log;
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
            Some((200, _)) if running(&files.keeper).is_some() => return Ok(()),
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

/// The name and host of the database at `url`, without the user and the password.
fn database(url: &str) -> Option<String> {
    let url = url.split(['?', '#']).next()?;
    let (_, rest) = url.split_once("://")?;
    let (server, name) = rest.split_once('/')?;
    let host = server.rsplit_once('@').map_or(server, |(_, host)| host);
    (!name.is_empty() && !host.is_empty()).then(|| format!("{name} on {host}"))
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
    let files = Files::of(&m.portal.name);
    let (log_file, dir) = (&files.log, &files.dir);
    if let Some(pid) = files.running() {
        eprintln!("error: {}", files.taken(&m.portal.name, path, pid));
        return ExitCode::from(2);
    }
    let addr = reach(listen);
    if answers(&addr, "/healthz") {
        eprintln!("error: another server already answers on {addr}; pick another --listen");
        return ExitCode::from(2);
    }
    if let Err(e) = std::fs::create_dir_all(dir) {
        eprintln!("error: {}: {e}", dir.display());
        return ExitCode::from(2);
    }
    // Without it, `--stop` goes by the name alone.
    let _ = std::fs::write(&files.path, directory(path).as_os_str().as_encoded_bytes());
    let in_memory = database_url.is_none() && store_command.is_none();
    let database = database_url.as_deref().and_then(database);
    let (mut child, since) = match spawn(
        path,
        listen,
        database_url,
        store_command,
        fixtures,
        log_file,
    ) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    // A server that still runs keeps its pid files, so that `--stop` finds it.
    if let Err(e) = ready(&mut child, &addr, &files, since) {
        eprintln!("error: {e}");
        return ExitCode::from(1);
    }
    // Fixtures already filled the catalog.
    let reading = if fixtures { 0 } else { first_read(&addr) };
    println!(
        "seikika: serving {} on http://{addr} (pid {}, log {})",
        m.portal.name,
        running(&files.server).unwrap_or_default(),
        log_file.display()
    );
    notes(&m, listen, reading);
    if let Some(database) = database {
        println!("it keeps its data in the PostgreSQL database {database}");
    }
    if in_memory {
        println!("it keeps its data in memory, so a restart loses what no source holds");
        println!("run records: {}/<run id>.json", dir.join("runs").display());
    }
    println!(
        "it starts again by itself after a crash, but not after a reboot; stop it with: seikika \
         serve --stop{}",
        crate::manifest::shell_path(path)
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
    let files = Files::of(&portal);
    let Some(pid) = files.running() else {
        files.forget();
        println!("seikika: {portal} is not being served from this host");
        return ExitCode::SUCCESS;
    };
    if let Some(other) = files.other(path) {
        eprintln!(
            "error: pid {pid} serves another portal named {portal}, in {}; to stop it: seikika serve --stop{}",
            other.display(),
            crate::manifest::shell_path(&other)
        );
        return ExitCode::from(2);
    }
    let p = rustix::process::Pid::from_raw(pid).expect("running() checked it");
    if let Err(e) = rustix::process::kill_process(p, rustix::process::Signal::TERM) {
        eprintln!("error: cannot stop pid {pid}: {e}");
        return ExitCode::from(1);
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    while files.running().is_some() {
        if Instant::now() > deadline {
            eprintln!("error: pid {pid} is still running 20s after SIGTERM");
            return ExitCode::from(1);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    files.forget();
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
    fn the_database_is_named_without_its_credentials() {
        let said = super::database("postgres://me:p%40ss@db.example:5432/seikika?sslmode=require");
        assert_eq!(said.as_deref(), Some("seikika on db.example:5432"));
        let bare = super::database("postgresql://db/portal");
        assert_eq!(bare.as_deref(), Some("portal on db"));
        // The server falls back to the user's name or a socket, which this does not guess.
        assert_eq!(super::database("postgres://me:secret@db"), None);
        assert_eq!(super::database("postgres:///portal?host=/run"), None);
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
