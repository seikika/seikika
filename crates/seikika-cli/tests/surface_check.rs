//! `seikika connector test --all` starts each surface with its config, so a setting that its
//! program refuses is found before the portal runs.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

/// Listens nowhere, but follows the protocol: it knows one key, `origin`, and says who started it.
const PROGRAM: &str = r#"#!/bin/sh
echo "started" >&2
case "$SEIKIKA_SURFACE_CONFIG" in
  '{"origin":"acme"}') ;;
  *) echo "config has no such key: $SEIKIKA_SURFACE_CONFIG" >&2; exit 1 ;;
esac
[ -n "$SEIKIKA_SURFACE_KEY" ] || exit 1
[ -z "$PORTAL_PASSWORD" ] || { echo "the portal's own variable" >&2; exit 1; }
echo $$ > "$(dirname "$0")/pid"
echo '{"type":"ready","protocol":"v1","listen":"127.0.0.1:41234"}'
exec sleep 60
"#;

fn check(portal: &Path, surfaces: &str) -> (Option<i32>, String) {
    let manifest = format!(
        "apiVersion: seikika.com/v1alpha1\nportal: {{name: demo, owner: 'team:a', seikika: '>=0.1'}}\ninclude: [own/part.yaml]\nsurfaces:\n{surfaces}"
    );
    std::fs::write(portal.join("seikika.yaml"), manifest).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["connector", "test", "--all", "--portal"])
        .arg(portal)
        .env("PORTAL_PASSWORD", "hidden")
        .env("ORIGIN", "acme")
        .output()
        .unwrap();
    let text = [output.stdout, output.stderr].concat();
    (
        output.status.code(),
        String::from_utf8_lossy(&text).into_owned(),
    )
}

#[test]
fn a_surface_is_started_with_its_config_and_stopped() {
    let temp = tempfile::tempdir().unwrap();
    let portal = temp.path();
    let own = portal.join("own");
    std::fs::create_dir(&own).unwrap();
    std::fs::write(own.join("serve-test"), PROGRAM).unwrap();
    std::fs::set_permissions(
        own.join("serve-test"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    // A relative program starts at the file that declares it.
    std::fs::write(
        own.join("part.yaml"),
        "surfaces:\n  - {name: good, package: ./serve-test, config: {origin: '${env:ORIGIN}'}}\n",
    )
    .unwrap();

    let (code, text) = check(portal, "  []\n");
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("PASS  surface good (./serve-test)"), "{text}");
    assert!(text.contains("1 of 1 surfaces started"), "{text}");
    let pid = std::fs::read_to_string(own.join("pid")).unwrap();
    let alive = Command::new("kill").args(["-0", pid.trim()]).output();
    assert!(!alive.unwrap().status.success(), "still running: {pid}");

    let (code, text) = check(
        portal,
        "  - {name: typo, package: ./own/serve-test, config: {orgin: acme}}\n  - {name: gone, package: ./own/none}\n",
    );
    assert_eq!(code, Some(1), "{text}");
    let refused = r#"FAIL  surface typo (./own/serve-test): it exited before saying where it listens: config has no such key: {"orgin":"acme"}"#;
    assert!(text.contains(refused), "{text}");
    assert!(
        text.contains("FAIL  surface gone (./own/none): cannot start: "),
        "{text}"
    );
    assert!(text.contains("PASS  surface good"), "{text}");
    assert!(text.contains("1 of 3 surfaces started"), "{text}");

    let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg("doctor")
        .arg(portal)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.contains("ok      surface good (./serve-test)"),
        "{text}"
    );
    let hint = "not found; check the path relative to the file that declares the surface";
    assert!(
        text.lines()
            .any(|l| l.starts_with("MISSING surface gone") && l.ends_with(hint)),
        "{text}"
    );
}
