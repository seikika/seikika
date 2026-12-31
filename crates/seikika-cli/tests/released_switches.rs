//! What the switches of a server do, as in 0.21.0. A deployment that turns something off relies on
//! it staying off.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Says that it was started, which is all that the test asks of a connector or a surface.
const PROGRAM: &str = "#!/bin/sh\necho started > \"$0.started\"\nexec sleep 60\n";

const MANIFEST: &str = "apiVersion: seikika.com/v1alpha1
portal: {name: switches, owner: 'group:a', seikika: '0.21'}
connectors:
  - {name: things, package: ./connector, runtime: in-image, records: [thing]}
kinds:
  - name: Thing
    identityFrom: ['connector:things']
    fields: {title: {type: string}}
    sources: {default: ['connector:things']}
    map: [{from: things/thing, id: \"'thing:' + record.name\", set: \"{'title': record.name}\"}]
surfaces:
  - {name: old, package: ./surface}
";

/// Which of the two a server starts with this variable set.
fn started(variable: Option<(&str, &str)>) -> (bool, bool) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("seikika.yaml"), MANIFEST).unwrap();
    for name in ["connector", "surface"] {
        let program = dir.path().join(name);
        std::fs::write(&program, PROGRAM).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut server = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["serve", ".", "--listen", "127.0.0.1:0"])
        .current_dir(dir.path())
        .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
        .env("SEIKIKA_STATE_DIR", dir.path().join("state"))
        .env_remove("DATABASE_URL")
        .env_remove("SEIKIKA_CONNECTORS")
        .env_remove("SEIKIKA_SURFACES")
        .envs(variable)
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(dir.path().join("log")).unwrap())
        .spawn()
        .unwrap();
    let ran = |name: &str| Path::new(&dir.path().join(format!("{name}.started"))).exists();
    let both = || (ran("connector"), ran("surface"));
    let deadline = Instant::now() + Duration::from_secs(30);
    while both() == (false, false) && Instant::now() < deadline {
        let log = || std::fs::read_to_string(dir.path().join("log")).unwrap();
        let ended = server.try_wait().unwrap();
        assert!(ended.is_none(), "the server ended: {}", log());
        std::thread::sleep(Duration::from_millis(20));
    }
    // The other one starts at the same time, so it has long started by now if it does at all.
    std::thread::sleep(Duration::from_secs(1));
    let ran = both();
    let _ = server.kill();
    let _ = server.wait();
    // What a server keeps on this host. An upgrade that looks elsewhere loses it.
    assert!(dir.path().join("state/served/switches").is_dir());
    ran
}

#[test]
fn connectors_and_surfaces_stay_off_and_the_state_stays_in_its_directory() {
    assert_eq!(started(None), (true, true));
    assert_eq!(started(Some(("SEIKIKA_CONNECTORS", "off"))), (false, true));
    assert_eq!(started(Some(("SEIKIKA_SURFACES", "off"))), (true, false));
    // `off` is the only word that they know.
    assert_eq!(started(Some(("SEIKIKA_CONNECTORS", "false"))), (true, true));
}
