//! `seikika serve` as a process: in-image connectors run as the server's user, so the server's
//! environment (`DATABASE_URL`, `SEIKIKA_SECRET_*`) must not be readable through `/proc`.

#![cfg(target_os = "linux")]

use serde_json::Value;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn ready(addr: &str) -> bool {
    use std::io::{Read, Write};
    let Ok(mut s) = std::net::TcpStream::connect(addr) else {
        return false;
    };
    let _ = write!(s, "GET /readyz HTTP/1.0\r\nHost: {addr}\r\n\r\n");
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    out.starts_with("HTTP/1.1 200") || out.starts_with("HTTP/1.0 200")
}

/// Wait for a server, and fail with what it logged to `log` if it ends first or takes too long.
fn wait_until_ready(server: &mut Child, addr: &str, log: &Path) {
    let said = || std::fs::read_to_string(log).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !ready(addr) {
        if let Some(status) = server.try_wait().unwrap() {
            panic!(
                "the server ended before it was ready, with {status}: {}",
                said()
            );
        }
        if Instant::now() > deadline {
            let _ = server.kill();
            panic!(
                "the server was not ready on {addr} after 30 seconds: {}",
                said()
            );
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The body of a request as the user `alice`.
fn body(addr: &str, path: &str) -> String {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.0\r\nHost: {addr}\r\nx-seikika-user: alice\r\n\r\n"
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out.split_once("\r\n\r\n").unwrap().1.to_owned()
}

fn is_root() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .any(|l| l.starts_with("Uid:") && l.split_whitespace().nth(1) == Some("0"))
}

#[test]
fn a_same_user_process_cannot_read_the_server_environment() {
    if is_root() {
        eprintln!("skipping: root reads every process's environment");
        return;
    }
    let portal = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/repo-portal-starter");
    let state = tempfile::tempdir().unwrap();
    let log = tempfile::NamedTempFile::new().unwrap();
    let addr = format!("127.0.0.1:{}", free_port());
    let mut server = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["serve", portal.to_str().unwrap(), "--listen", &addr])
        .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
        .env("SEIKIKA_CONNECTORS", "off")
        .env("SEIKIKA_SECRET_PROBE", "not-for-connectors")
        .env("SEIKIKA_STATE_DIR", state.path())
        .stdout(Stdio::null())
        .stderr(log.reopen().unwrap())
        .spawn()
        .unwrap();
    wait_until_ready(&mut server, &addr, log.path());
    let pid = server.id();
    let environ = std::fs::read(format!("/proc/{pid}/environ"));
    let status = std::fs::read_to_string(format!("/proc/{pid}/status"));
    let _ = server.kill();
    let _ = server.wait();
    assert_eq!(
        environ
            .map(|e| String::from_utf8_lossy(&e).contains("not-for-connectors"))
            .map_err(|e| e.kind()),
        Err(std::io::ErrorKind::PermissionDenied)
    );
    assert!(
        status.unwrap().contains("VmRSS"),
        "resident memory stays observable"
    );
}

#[test]
fn a_mounted_secrets_directory_stops_the_server_before_any_connector_starts() {
    let secrets = tempfile::tempdir().unwrap();
    std::fs::write(secrets.path().join("github-app-private-key"), "sibling-key").unwrap();
    let portal = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/repo-portal-starter");
    let addr = format!("127.0.0.1:{}", free_port());
    let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["serve", portal.to_str().unwrap(), "--listen", &addr])
        .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
        .env("SEIKIKA_SECRETS_DIR", secrets.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{stderr}");
    assert!(
        stderr.contains("SEIKIKA_SECRETS_DIR is no longer read"),
        "{stderr}"
    );
    assert!(!stderr.contains("sibling-key"), "{stderr}");
    assert!(!ready(&addr), "the server never listened");
}

/// OpenFGA reads its configuration from a private directory while it starts. Where the server cannot
/// keep it in memory, that holds a key and the database's address.
#[test]
fn a_signal_while_openfga_starts_leaves_neither_it_nor_its_directory() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (bin, pid, tmp) = ["openfga", "pid", "tmp"].map(|n| dir.path().join(n)).into();
    std::fs::create_dir(&tmp).unwrap();
    let never_healthy = format!(
        "#!/bin/sh\n[ \"$1\" = run ] || exit 0\necho $$ >'{0}.new'\nmv '{0}.new' '{0}'\nexec sleep 60\n",
        pid.display()
    );
    std::fs::write(&bin, never_healthy).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let left = || std::fs::read_dir(&tmp).unwrap().count();
    let within = |limit: u64, done: &mut dyn FnMut() -> bool| {
        let deadline = Instant::now() + Duration::from_secs(limit);
        while !done() {
            assert!(Instant::now() < deadline, "not within {limit} seconds");
            std::thread::sleep(Duration::from_millis(1));
        }
    };

    let portal = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal");
    // The signal comes as soon as the directory exists, and once when OpenFGA runs.
    for round in 0..12 {
        let _ = std::fs::remove_file(&pid);
        let addr = format!("127.0.0.1:{}", free_port());
        let mut server = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .args(["serve", portal.to_str().unwrap(), "--listen", &addr])
            .env("SEIKIKA_OPENFGA_BIN", &bin)
            .env("SEIKIKA_CONNECTORS", "off")
            .env("SEIKIKA_STATE_DIR", dir.path().join("state"))
            .env("TMPDIR", &tmp)
            .env_remove("DATABASE_URL")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        within(30, &mut || left() == 1 && (round > 0 || pid.exists()));
        let term = Command::new("kill")
            .args(["-TERM", &server.id().to_string()])
            .status();
        assert!(term.unwrap().success());
        within(10, &mut || server.try_wait().unwrap().is_some());
        assert!(server.wait().unwrap().success(), "round {round}");
        assert_eq!(left(), 0, "the directory outlived the server");
        // Killed before it wrote its id, or after.
        let Ok(pid) = std::fs::read_to_string(&pid) else {
            continue;
        };
        let running = format!("/proc/{}/cmdline", pid.trim());
        // A process that ended but was not reaped yet has no command line.
        within(5, &mut || {
            std::fs::read_to_string(&running)
                .unwrap_or_default()
                .is_empty()
        });
    }
}

#[test]
fn a_detached_server_answers_once_started_and_is_gone_once_stopped() {
    let portal = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/repo-portal-starter");
    let state = std::env::temp_dir().join(format!("seikika-detach-{}", std::process::id()));
    let addr = format!("127.0.0.1:{}", free_port());
    let seikika = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_seikika"))
            .arg("serve")
            .arg(&portal)
            .args(args)
            .env("SEIKIKA_STATE_DIR", &state)
            .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
            .env("SEIKIKA_CONNECTORS", "off")
            .output()
            .unwrap()
    };
    struct Stop<F: Fn(&[&str]) -> std::process::Output>(F);
    impl<F: Fn(&[&str]) -> std::process::Output> Drop for Stop<F> {
        fn drop(&mut self) {
            (self.0)(&["--stop"]);
        }
    }
    let seikika = Stop(seikika);
    let seikika = |args: &[&str]| (seikika.0)(args);
    let started = seikika(&["--listen", &addr, "--detach"]);
    let out = String::from_utf8_lossy(&started.stdout);
    assert!(
        started.status.success(),
        "{out}{}",
        String::from_utf8_lossy(&started.stderr)
    );
    assert!(out.contains(&format!("http://{addr}")), "{out}");
    assert!(out.contains("run records: "), "{out}");
    assert!(ready(&addr), "it returns only once the server answers");
    let log = out
        .split("log ")
        .nth(1)
        .and_then(|rest| rest.split(')').next());
    let log_file = log.unwrap().to_owned();
    let log = std::fs::read_to_string(&log_file).unwrap();
    assert!(
        !log.is_empty() && !log.contains('\u{1b}'),
        "no colour codes: {log}"
    );
    let again = seikika(&["--listen", &addr, "--detach"]);
    assert_eq!(
        again.status.code(),
        Some(2),
        "one server per portal and host"
    );
    for file in ["serve.pid", "keep.pid"] {
        let pid = std::fs::read_to_string(Path::new(&log_file).with_file_name(file)).unwrap();
        let environ = std::fs::read(format!("/proc/{}/environ", pid.trim()));
        assert!(
            is_root() || environ.is_err(),
            "{file}: connectors run as this user and must not read the store's address"
        );
    }
    let pid = out.split("(pid ").nth(1).and_then(|r| r.split(',').next());
    let killed = Command::new("kill").args(["-9", pid.unwrap()]).status();
    // It failed here once on GitHub, because the server had already ended. The log says why.
    assert!(
        killed.unwrap().success(),
        "{out}{}",
        std::fs::read_to_string(&log_file).unwrap()
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    while ready(&addr)
        || !std::fs::read_to_string(&log_file)
            .unwrap()
            .contains("ended (")
    {
        assert!(Instant::now() < deadline, "the crash was not noticed");
        std::thread::sleep(Duration::from_millis(20));
    }
    while !ready(&addr) {
        assert!(
            Instant::now() < deadline,
            "a server that crashed is started again"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let stopped = seikika(&["--stop"]);
    assert!(
        stopped.status.success(),
        "{}",
        String::from_utf8_lossy(&stopped.stderr)
    );
    assert!(!ready(&addr), "--stop waits for the server to exit");
    assert!(
        seikika(&["--stop"]).status.success(),
        "stopping twice is not an error"
    );
    let _ = std::fs::remove_dir_all(&state);
}

/// Ends a server also when its test fails.
struct Ended(Child);

impl Drop for Ended {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Ended {
    /// Ask it to stop, and wait for its exit until `within` has passed.
    fn stop(&mut self, within: Duration) -> Option<std::process::ExitStatus> {
        let pid = self.0.id().to_string();
        assert!(Command::new("kill").arg(pid).status().unwrap().success());
        let deadline = Instant::now() + within;
        loop {
            let status = self.0.try_wait().unwrap();
            if status.is_some() || Instant::now() > deadline {
                return status;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// A portal named `name` with `rest` in its manifest.
fn portal(name: &str, rest: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let version = concat!(
        env!("CARGO_PKG_VERSION_MAJOR"),
        ".",
        env!("CARGO_PKG_VERSION_MINOR")
    );
    let manifest = format!(
        "apiVersion: seikika.com/v1alpha1\nportal: {{name: {name}, owner: 'group:owners', seikika: '{version}'}}\n{rest}"
    );
    std::fs::write(dir.path().join("seikika.yaml"), manifest).unwrap();
    dir
}

/// Serve `dir` with its state inside it and one second to stop. One async worker, as on a small
/// machine: a call that blocks it would keep the server from noticing the signal.
fn serve(dir: &Path, addr: &str, log: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_seikika"));
    command
        .args(["serve", dir.to_str().unwrap(), "--listen", addr])
        .env("TOKIO_WORKER_THREADS", "1")
        .env("SEIKIKA_SHUTDOWN_GRACE_SECONDS", "1")
        .env("SEIKIKA_STATE_DIR", dir.join("state"))
        .env("NO_PROXY", "127.0.0.1")
        .env("no_proxy", "127.0.0.1")
        .env_remove("DATABASE_URL")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(log).unwrap());
    command
}

/// A stalled disk holds a thread up as well, for instance while a connector is about to start.
#[test]
fn a_server_stops_while_a_secret_store_does_not_answer() {
    let vault = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    vault.set_nonblocking(true).unwrap();
    let dir = portal(
        "waits",
        "connectors:\n  - {name: slow, package: 'builtin:slow', runtime: in-image, records: [thing], \
         config: {token: '${secret:token}'}}\n",
    );
    let log = dir.path().join("log");
    let addr = format!("127.0.0.1:{}", free_port());
    let vault_addr = format!("http://{}", vault.local_addr().unwrap());
    let mut server = Ended(
        serve(dir.path(), &addr, &log)
            .env("SEIKIKA_VAULT_ADDR", vault_addr)
            .env("SEIKIKA_VAULT_TOKEN", "token")
            .env_remove("SEIKIKA_CONNECTORS")
            .spawn()
            .unwrap(),
    );
    let said = || std::fs::read_to_string(&log).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    // It is held open and never answered, which the server waits 15 seconds for.
    let _asked = loop {
        match vault.accept() {
            Ok(asked) => break asked,
            Err(_) => assert!(Instant::now() < deadline, "no secret asked for: {}", said()),
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let status = server.stop(Duration::from_secs(12));
    assert!(
        status.is_some_and(|s| s.success()),
        "{status:?}: {}",
        said()
    );
    assert!(said().contains("work still in progress"), "{}", said());
}

/// Its run is recorded as ended, so the command may not go on.
#[test]
fn a_server_that_stops_ends_the_command_of_a_running_action() {
    let dir = portal(
        "acts",
        "connectors:\n  - {name: things, package: 'builtin:git-files', runtime: remote, records: [thing]}\n\
         kinds:\n  - {name: Thing, identityFrom: ['connector:things'], fields: {}, sources: {default: ['connector:things']}, \
         map: [{from: things/thing, id: \"'thing:' + record.name\", set: '{}'}]}\n\
         actions:\n  - name: long\n    kind: Thing\n    description: Takes longer than the server waits.\n    \
         inputs: {type: object, properties: {}}\n    unverified: true\n    \
         executor: {type: command, run: 'echo $$ > PID.new; mv PID.new PID; exec sleep 60'}\n",
    );
    let (file, pid) = (dir.path().join("seikika.yaml"), dir.path().join("pid"));
    let manifest = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, manifest.replace("PID", pid.to_str().unwrap())).unwrap();
    std::fs::create_dir(dir.path().join("fixtures")).unwrap();
    std::fs::write(
        dir.path().join("fixtures/things.ndjson"),
        "{\"type\":\"record\",\"kind\":\"thing\",\"externalId\":\"thing:a\",\"data\":{\"name\":\"a\"}}\n",
    )
    .unwrap();
    let log = dir.path().join("log");
    let addr = format!("127.0.0.1:{}", free_port());
    let mut server = Ended(
        serve(dir.path(), &addr, &log)
            .arg("--fixtures")
            .env("SEIKIKA_CONNECTORS", "off")
            .spawn()
            .unwrap(),
    );
    wait_until_ready(&mut server.0, &addr, &log);
    let request = |path: &str, body: Value| -> Value {
        use std::io::{Read, Write};
        let mut s = std::net::TcpStream::connect(&addr).unwrap();
        let body = body.to_string();
        write!(
            s,
            "POST /v1/actions/long/{path} HTTP/1.0\r\nHost: {addr}\r\nx-seikika-user: alice\r\n\
             content-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut answer = String::new();
        s.read_to_string(&mut answer).unwrap();
        let body = answer.split_once("\r\n\r\n").unwrap().1;
        serde_json::from_str(body).expect(&answer)
    };
    let asked = serde_json::json!({"entity": "thing:a", "inputs": {}});
    let preview = request("previews", asked.clone());
    let mut run = asked;
    run["confirm_token"] = preview["confirm_token"].clone();
    let run = request("runs", run);
    let deadline = Instant::now() + Duration::from_secs(30);
    let pid = loop {
        if let Ok(pid) = std::fs::read_to_string(&pid) {
            break pid.trim().to_owned();
        }
        assert!(Instant::now() < deadline, "{preview} {run}");
        std::thread::sleep(Duration::from_millis(20));
    };
    // A process that ended but was not reaped yet has no command line.
    let cmdline = format!("/proc/{pid}/cmdline");
    let runs = || std::fs::read(&cmdline).is_ok_and(|line| line.starts_with(b"sleep"));
    let status = server.stop(Duration::from_secs(20));
    assert!(status.is_some_and(|s| s.success()), "{status:?}");
    let deadline = Instant::now() + Duration::from_secs(5);
    while runs() {
        assert!(Instant::now() < deadline, "the command goes on");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// OpenFGA would keep its database connections if it outlived the server.
#[test]
fn a_detached_server_that_is_killed_takes_openfga_with_it() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (bin, ids) = (dir.path().join("openfga"), dir.path().join("ids"));
    let never_healthy = format!(
        "#!/bin/sh\n[ \"$1\" = run ] || exit 0\necho $PPID $$ >'{0}.new'\nmv '{0}.new' '{0}'\nexec sleep 60\n",
        ids.display()
    );
    std::fs::write(&bin, never_healthy).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let portal = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal");
    let addr = format!("127.0.0.1:{}", free_port());
    let mut start = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["serve", portal.to_str().unwrap(), "--detach"])
        .args(["--listen", &addr])
        .env("SEIKIKA_OPENFGA_BIN", &bin)
        .env("SEIKIKA_CONNECTORS", "off")
        .env("SEIKIKA_STATE_DIR", dir.path().join("state"))
        .env_remove("DATABASE_URL")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !ids.exists() {
        assert!(Instant::now() < deadline, "OpenFGA was not started");
        std::thread::sleep(Duration::from_millis(10));
    }
    let ids = std::fs::read_to_string(&ids).unwrap();
    let (server, openfga) = ids.trim().split_once(' ').unwrap();
    let killed = Command::new("kill").args(["-9", server]).status();
    assert!(killed.unwrap().success());
    assert!(!start.wait().unwrap().success(), "it never answered");
    let running = format!("/proc/{openfga}/cmdline");
    // A process that ended but was not reaped yet has no command line.
    let runs = || std::fs::read_to_string(&running).is_ok_and(|line| !line.is_empty());
    while runs() {
        assert!(Instant::now() < deadline, "OpenFGA outlived the server");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A connector that takes a second for its first read, and fails it for the kind `broken`.
const SLOW: &str = r#"#!/bin/sh
printf '%s\n' '{"type":"register","connector":"slow","version":"1","instance":"t","capabilities":{"resync":["thing","broken"]}}'
while read -r message; do
  id=$(printf '%s' "$message" | sed -n 's/.*"command_id":"\([^"]*\)".*/\1/p')
  [ -n "$id" ] || continue
  sleep 1
  case "$message" in
    *'"broken"'*)
      printf '{"type":"complete","command_id":"%s","status":"failed","error":"no such source"}\n' "$id" ;;
    *)
      printf '{"type":"record","kind":"thing","externalId":"slow:a","command_id":"%s","data":{}}\n' "$id"
      printf '{"type":"snapshot_complete","kind":"thing","command_id":"%s"}\n' "$id"
      printf '{"type":"complete","command_id":"%s","status":"succeeded"}\n' "$id" ;;
  esac
done
"#;

#[test]
fn a_detached_server_has_read_its_connectors_once() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let program = root.path().join("seikika-connector-slow");
    std::fs::write(&program, SLOW).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let version = concat!(
        env!("CARGO_PKG_VERSION_MAJOR"),
        ".",
        env!("CARGO_PKG_VERSION_MINOR")
    );
    // A read that fails must not hold the command up until its limit.
    for (kind, entities) in [("thing", 1), ("broken", 0)] {
        let portal = root.path().join(kind);
        std::fs::create_dir(&portal).unwrap();
        let manifest = format!(
            "apiVersion: seikika.com/v1alpha1\nportal: {{name: slow-{kind}, owner: 'group:owners', seikika: '{version}'}}\n\
             connectors:\n  - {{name: slow, package: 'builtin:slow', runtime: in-image, records: [{kind}]}}\n\
             kinds:\n  - name: Thing\n    identityFrom: [connector:slow]\n    \
             sources: {{default: [connector:slow]}}\n    fields: {{}}\n    \
             map:\n      - {{from: slow/{kind}, id: \"'thing:a'\", set: '{{}}'}}\n"
        );
        std::fs::write(portal.join("seikika.yaml"), manifest).unwrap();
        let addr = format!("127.0.0.1:{}", free_port());
        let seikika = |args: &[&str]| {
            Command::new(env!("CARGO_BIN_EXE_seikika"))
                .arg("serve")
                .arg(&portal)
                .args(args)
                .env("SEIKIKA_STATE_DIR", root.path().join("state"))
                .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
                .env("SEIKIKA_CONNECTORS_DIR", root.path())
                .env_remove("SEIKIKA_CONNECTORS")
                .env_remove("DATABASE_URL")
                .output()
                .unwrap()
        };
        let began = Instant::now();
        let started = seikika(&["--listen", &addr, "--detach"]);
        let took = began.elapsed();
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&started.stdout),
            String::from_utf8_lossy(&started.stderr)
        );
        assert!(started.status.success(), "{said}");
        let body = body(&addr, "/v1/entities?kind=Thing");
        assert!(seikika(&["--stop"]).status.success());
        let list: serde_json::Value = serde_json::from_str(&body).expect(&body);
        assert_eq!(
            list["items"].as_array().map(Vec::len),
            Some(entities),
            "{body}"
        );
        assert!(!said.contains("have not finished"), "{said}");
        assert!(took < Duration::from_secs(12), "{kind}: {took:?}");
    }
}

/// Whoever turns the metrics off finds none, instead of an empty page that looks like a scrape.
#[test]
fn metrics_that_are_turned_off_are_not_served() {
    let portal = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/repo-portal-starter");
    for (switch, served) in [("true", true), ("false", false)] {
        let state = tempfile::tempdir().unwrap();
        let log = tempfile::NamedTempFile::new().unwrap();
        let addr = format!("127.0.0.1:{}", free_port());
        let mut server = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .args(["serve", portal.to_str().unwrap(), "--listen", &addr])
            .env("SEIKIKA_METRICS_PROMETHEUS", switch)
            .env("SEIKIKA_CONNECTORS", "off")
            .env("SEIKIKA_STATE_DIR", state.path())
            .env_remove("DATABASE_URL")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log.reopen().unwrap())
            .spawn()
            .unwrap();
        wait_until_ready(&mut server, &addr, log.path());
        let metrics = body(&addr, "/metrics");
        server.kill().unwrap();
        server.wait().unwrap();
        assert_eq!(
            metrics.contains("seikika_recomputes_total "),
            served,
            "{metrics}"
        );
        assert_eq!(metrics.contains("not-found"), !served, "{metrics}");
    }
}

/// A shared portal stops at the start where it could not hold to its own access rules.
#[test]
fn a_shared_portal_without_what_protects_it_does_not_start() {
    let portal = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal");
    let state = tempfile::tempdir().unwrap();
    let seed = ("SEIKIKA_SEED_ADMIN", "ann", "in cloudflare-access mode");
    let public = "SEIKIKA_PUBLIC_REPOSITORIES";
    for (name, value, why) in [
        ("SEIKIKA_AUTH_MODE", "token", "needs the `openfga` binary"),
        (
            public,
            "acme/checkout-web",
            "requires cloudflare-access mode",
        ),
        seed,
    ] {
        let addr = format!("127.0.0.1:{}", free_port());
        let mut serve = Command::new(env!("CARGO_BIN_EXE_seikika"));
        serve
            .args(["serve", portal.to_str().unwrap(), "--listen", &addr])
            .env("SEIKIKA_AUTH_MODE", "token")
            .env(name, value)
            .env("SEIKIKA_STATE_DIR", state.path())
            .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
            .env("SEIKIKA_CONNECTORS", "off")
            .env_remove("DATABASE_URL")
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        // One that starts after all would run until it is stopped.
        let log = std::fs::File::create(state.path().join("log")).unwrap();
        let mut server = serve.stderr(log).spawn().unwrap();
        let end = Instant::now() + Duration::from_secs(20);
        let status = loop {
            let status = server.try_wait().unwrap();
            if status.is_some() || Instant::now() > end {
                break status;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let _ = server.kill();
        let _ = server.wait();
        let said = std::fs::read_to_string(state.path().join("log")).unwrap();
        assert_eq!(status.and_then(|s| s.code()), Some(2), "{name}: {said}");
        assert!(said.contains(why), "{name}: {said}");
    }
}

/// Servers that share a manifest share its approval key, so it comes from the variable the manifest
/// names, not from a file one of them keeps.
#[test]
fn a_shared_server_signs_only_with_the_key_it_is_given() {
    let root = tempfile::tempdir().unwrap();
    let kept = root.path().join("state/served/org/signing-key");
    let seed = "07".repeat(32);
    let public = seikika_exec::grant::public_key(&seed).unwrap();
    // The manifest's `signingKey`, the key children should pin, and what the log says.
    let start = |signing: &str| {
        let version = concat!(
            env!("CARGO_PKG_VERSION_MAJOR"),
            ".",
            env!("CARGO_PKG_VERSION_MINOR")
        );
        std::fs::write(
            root.path().join("seikika.yaml"),
            format!(
                "apiVersion: seikika.com/v1alpha1\nportal: {{name: org, owner: 'group:owners', seikika: '{version}'}}\n\
                 federation: {{portals: Portal{signing}}}\n"
            ),
        )
        .unwrap();
        let addr = format!("127.0.0.1:{}", free_port());
        let seikika = |args: &[&str]| {
            Command::new(env!("CARGO_BIN_EXE_seikika"))
                .arg("serve")
                .arg(root.path())
                .args(args)
                .env("SEIKIKA_AUTH_MODE", "token")
                .env("SEIKIKA_ALLOW_UNRESTRICTED", "1")
                .env("APPROVAL_KEY", &seed)
                .env("SEIKIKA_STATE_DIR", root.path().join("state"))
                .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
                .env_remove("SEIKIKA_CONNECTORS")
                .env_remove("DATABASE_URL")
                .output()
                .unwrap()
        };
        let started = seikika(&["--listen", &addr, "--detach"]);
        let said = String::from_utf8_lossy(&started.stdout).into_owned();
        let error = String::from_utf8_lossy(&started.stderr).into_owned();
        assert!(started.status.success(), "{said}{error}");
        let stopped = seikika(&["--stop"]);
        let log = said.split("log ").nth(1).and_then(|s| s.split(')').next());
        let log = std::fs::read_to_string(log.unwrap()).unwrap();
        let error = String::from_utf8_lossy(&stopped.stderr);
        assert!(stopped.status.success(), "{error}{log}");
        // One file for every start.
        let last = log.rsplit("telemetry initialized").next().unwrap();
        (said, last.to_owned())
    };

    let (said, log) = start("");
    assert!(!said.contains("approval key"), "{said}");
    assert!(log.contains("set federation.signingKey"), "{log}");
    assert!(!kept.exists());

    // As an earlier release left it.
    std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
    std::fs::write(&kept, &seed).unwrap();
    let (said, log) = start("");
    assert!(!said.contains("approval key"), "{said}");
    assert!(log.contains("It no longer uses the key in"), "{log}");
    assert!(!log.contains(&seed) && !log.contains(&public), "{log}");

    std::fs::remove_file(&kept).unwrap();
    let (said, log) = start(", signingKey: APPROVAL_KEY");
    assert!(said.contains(&public), "{said}");
    assert!(!log.contains("set federation.signingKey"), "{log}");
    assert!(!kept.exists());
}

/// Exercise `seikika collection` and its pagination against a served fixture.
#[test]
fn a_collection_can_be_paged_from_the_cli() {
    use serde_json::{Value, json};
    use std::process::Child;

    struct Server(Child);
    impl Drop for Server {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    let portal =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/mixed-software-inventory");
    let state = tempfile::tempdir().unwrap();
    let log = tempfile::NamedTempFile::new().unwrap();
    let addr = format!("127.0.0.1:{}", free_port());
    let url = format!("http://{addr}");
    let cli = env!("CARGO_BIN_EXE_seikika");
    let mut server = Server(
        Command::new(cli)
            .arg("serve")
            .arg(portal)
            .args(["--fixtures", "--listen", &addr])
            .env("SEIKIKA_STATE_DIR", state.path())
            .env("SEIKIKA_CONNECTORS", "off")
            .stdout(Stdio::null())
            .stderr(log.reopen().unwrap())
            .spawn()
            .unwrap(),
    );
    wait_until_ready(&mut server.0, &addr, log.path());

    let read = |args: &[&str]| -> Value {
        let out = Command::new(cli)
            .args([
                "collection",
                "--url",
                &url,
                "--as",
                "user:reader",
                "-o",
                "json",
            ])
            .args(args)
            .env_remove("SEIKIKA_TOKEN")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{} {}",
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let list = read(&[]);
    assert!(
        list["collections"]
            .as_array()
            .unwrap()
            .iter()
            .any(|view| { view["name"] == "software" && view["count"] == 3 })
    );

    let first = read(&["software", "--limit", "2"]);
    assert_eq!(
        first["collection"]["members"],
        json!(["library:payments-client", "service:payments-api"])
    );
    let second = read(&[
        "software",
        "--after",
        first["next"].as_str().unwrap(),
        "--snapshot",
        first["snapshot"].as_str().unwrap(),
    ]);
    assert_eq!(second["collection"]["members"], json!(["workflow:release"]));
    assert!(second["next"].is_null());
}

/// The plan that a portal computes from its records is the one that the fixtures give, when it holds
/// just those.
#[test]
fn a_remote_plan_is_the_local_one_over_the_portals_records() {
    let reference = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal");
    let dir = tempfile::tempdir().unwrap();
    let changed = dir.path().join("changed");
    let copied = Command::new("cp")
        .arg("-r")
        .args([&reference, &changed])
        .status();
    assert!(copied.unwrap().success());
    let file = changed.join("seikika.yaml");
    let manifest = std::fs::read_to_string(&file).unwrap();
    let edited = manifest.replace("'user:' + record.login", "'user:next-' + record.login");
    assert_ne!(edited, manifest);
    // It has expired, and only the checkout knows: the rule still fails in both plans.
    let decision = "D01M7TCJ3280000000000000000";
    let waiver = serde_json::json!([{"entity": "githubapp:snyk-security",
        "scorecard": "app-approval", "rule": "permissions-match-snapshot",
        "decision": decision, "reason": "trial", "expires": "2020-01-01"}]);
    std::fs::write(&file, format!("{edited}\nwaivers: {waiver}\n")).unwrap();
    let decisions = dir.path().join("docs/decisions");
    std::fs::create_dir_all(&decisions).unwrap();
    std::fs::write(decisions.join(format!("{decision}.md")), "# Trial\n").unwrap();

    let addr = format!("127.0.0.1:{}", free_port());
    let log = dir.path().join("log");
    let mut server = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["serve", reference.to_str().unwrap(), "--fixtures"])
        .args(["--listen", &addr])
        .env("SEIKIKA_STATE_DIR", dir.path().join("state"))
        .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
        .env("SEIKIKA_CONNECTORS", "off")
        .env_remove("DATABASE_URL")
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    wait_until_ready(&mut server, &addr, &log);
    let plan = |args: &[&str]| {
        let mut plan = Command::new(env!("CARGO_BIN_EXE_seikika"));
        plan.arg("plan").arg(&changed).args(args);
        plan.env_remove("SEIKIKA_TOKEN").env_remove("SEIKIKA_AS");
        plan.output().unwrap()
    };
    let url = format!("http://{addr}");
    let base = reference.join("seikika.yaml");
    let local = plan(&["--base", base.to_str().unwrap(), "--format", "json"]);
    let remote = plan(&["--remote", &url, "--as", "dave", "--format", "json"]);
    let summary = plan(&["--remote", &url, "--as", "dave"]);
    let refused = plan(&["--remote", &url]);
    let _ = server.kill();
    let _ = server.wait();

    let text = |out: &[u8]| String::from_utf8_lossy(out).into_owned();
    let said = text(&local.stdout);
    assert!(said.contains("user:next-alice"), "{said}");
    assert_eq!(text(&remote.stdout), said, "{}", text(&remote.stderr));
    assert!(text(&summary.stdout).contains("- user:next-alice"));
    assert!(text(&summary.stdout).contains(&format!("the records of {url}")));
    assert_eq!(refused.status.code(), Some(2));
    assert!(text(&refused.stderr).contains("401"));
}

/// Two portals with one name share the place where the running server is noted.
#[test]
fn a_portal_does_not_stop_another_one_with_its_name() {
    let root = tempfile::tempdir().unwrap();
    let portal = |dir: &str| {
        let dir = root.path().join(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let text = "apiVersion: seikika.com/v1alpha1\nportal: {name: acme, title: Acme, owner: group:a, seikika: \"0.17\"}\n";
        std::fs::write(dir.join("seikika.yaml"), text).unwrap();
        dir
    };
    let (first, second) = (portal("first"), portal("second"));
    let addr = format!("127.0.0.1:{}", free_port());
    let seikika = |dir: &Path, args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .arg("serve")
            .arg(dir)
            .args(["--listen", &addr])
            .args(args)
            .env("SEIKIKA_STATE_DIR", root.path().join("state"))
            .env("SEIKIKA_AUTH_MODE", "dev")
            .env("SEIKIKA_CONNECTORS", "off")
            .env_remove("DATABASE_URL")
            .output()
            .unwrap();
        let said = [output.stdout, output.stderr].concat();
        let said = String::from_utf8(said).unwrap();
        (output.status.code(), said)
    };
    // As a deployment that points a link at its newest version does it.
    let link = root.path().join("current");
    std::os::unix::fs::symlink(&first, &link).unwrap();
    let (code, said) = seikika(&link, &["--detach"]);
    assert_eq!(code, Some(0), "{said}");

    let refused = [["--stop"], ["--detach"]].map(|args| seikika(&second, &args));
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(&second, &link).unwrap();
    let (code, stopped) = seikika(&link, &["--stop"]);
    for (code, said) in refused {
        assert_eq!(code, Some(2), "{said}");
        assert!(said.contains("another portal named acme, in"), "{said}");
    }
    assert_eq!(code, Some(0), "{stopped}");
    assert!(stopped.contains("stopped acme"), "{stopped}");
}

/// `seikika verify` against a server that runs `served`, with the server's environment.
fn verify(served: &Path, env: &[(&str, &str)], runs: &[&[&str]]) -> Vec<std::process::Output> {
    let dir = tempfile::tempdir().unwrap();
    let addr = format!("127.0.0.1:{}", free_port());
    let log = dir.path().join("log");
    let mut server = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["serve", served.to_str().unwrap(), "--fixtures"])
        .args(["--listen", &addr])
        .env("SEIKIKA_STATE_DIR", dir.path().join("state"))
        .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
        .env("SEIKIKA_CONNECTORS", "off")
        .env_remove("DATABASE_URL")
        .envs(env.iter().copied())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    wait_until_ready(&mut server, &addr, &log);
    let url = format!("http://{addr}");
    let run = |args: &&[&str]| {
        let mut verify = Command::new(env!("CARGO_BIN_EXE_seikika"));
        verify.args(["verify", "--timeout", "0", "--url", &url]);
        verify.env_remove("SEIKIKA_TOKEN").env_remove("SEIKIKA_AS");
        verify.args(*args).output().unwrap()
    };
    let answers = runs.iter().map(run).collect();
    let _ = server.kill();
    let _ = server.wait();
    answers
}

fn example(name: &str) -> std::path::PathBuf {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    examples.join(name)
}

#[test]
fn a_deployed_portal_is_verified_against_its_checkout() {
    let catalog = example("service-catalog");
    let here = catalog.to_str().unwrap();
    let other = example("kubernetes");
    let token = "tbx_verify-test-0123456789abcdef";
    let env = [
        ("SEIKIKA_AUTH_MODE", "token"),
        ("SEIKIKA_ALLOW_UNRESTRICTED", "1"),
        ("SEIKIKA_PATS", &format!("deployer={token}")),
    ];
    let answers = verify(
        &catalog,
        &env,
        &[
            &[here, "--token", token, "--format", "json"],
            &[other.to_str().unwrap(), "--token", token],
            &[here, "--token", "tbx_wrong"],
        ],
    );
    let text = |at: usize| String::from_utf8_lossy(&answers[at].stdout).into_owned();
    let report: Value = serde_json::from_str(&text(0)).unwrap();
    assert_eq!(report["ok"], true, "{report}");
    let names = report["checks"].as_array().unwrap().iter();
    let names: Vec<_> = names.map(|c| c["name"].as_str().unwrap()).collect();
    let all = [
        "ready",
        "strangers",
        "policy",
        "catalog",
        "connectors",
        "agents",
    ];
    assert_eq!(names, all);
    assert_eq!(answers[0].status.code(), Some(0));

    let failed = |at: usize| {
        assert_eq!(answers[at].status.code(), Some(1), "{}", text(at));
        let text = text(at);
        let failed = text.lines().filter(|l| l.starts_with("FAIL"));
        failed.map(str::to_owned).collect::<Vec<_>>()
    };
    let wrong_checkout = failed(1);
    assert_eq!(wrong_checkout.len(), 1, "{wrong_checkout:?}");
    assert!(wrong_checkout[0].contains("runs another manifest or access model"));
    // Being ready and refusing strangers need no credential.
    assert_eq!(failed(2).len(), 4, "{:?}", failed(2));
}

#[test]
fn a_portal_that_believes_its_callers_or_lost_its_access_model_fails_verification() {
    let reference = example("reference-portal");
    let here = reference.to_str().unwrap();
    let answers = verify(&reference, &[], &[&[here], &[here, "--as", "dave"]]);
    let text = |at: usize| String::from_utf8_lossy(&answers[at].stdout).into_owned();
    assert!(text(0).contains("FAIL  strangers"), "{}", text(0));
    let without = "FAIL  policy      runs this manifest without its access model";
    assert!(text(1).contains(without), "{}", text(1));
    assert_eq!(answers[1].status.code(), Some(1));
}

#[test]
fn verifying_nothing_that_answers_says_so_once() {
    let url = format!("http://127.0.0.1:{}", free_port());
    let mut verify = Command::new(env!("CARGO_BIN_EXE_seikika"));
    verify.arg("verify").arg(example("service-catalog"));
    let answer = verify.args(["--timeout", "2", "--url", &url]).output();
    let answer = answer.unwrap();
    assert_eq!(answer.status.code(), Some(1));
    let said = String::from_utf8_lossy(&answer.stdout).into_owned();
    assert_eq!(said.lines().count(), 1, "{said}");
    assert!(said.starts_with("FAIL  ready"), "{said}");
    let tried = String::from_utf8_lossy(&answer.stderr).into_owned();
    assert_eq!(tried.matches("trying again").count(), 1, "{tried}");
}
