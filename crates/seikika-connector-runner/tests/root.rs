//! Exercise workspace-root diagnostics through the connector's stdio entry point.

use serde_json::{Value, json};
use std::path::Path;
use std::process::{Command, Output};

fn start(cwd: &Path, root: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_seikika-connector-runner"))
        .current_dir(cwd)
        .env(
            "SEIKIKA_CONNECTOR_CONFIG",
            json!({"inspect":true,"root": root, "repo": true, "crates": false, "lastChange": false}).to_string(),
        )
        .envs([seikika_connect::STDIO_PROTOCOL])
        .output()
        .unwrap()
}

#[test]
fn a_workspace_root_outside_the_calling_checkout_is_reported() {
    let temp = tempfile::tempdir().unwrap();
    let checkout = temp.path().join("checkout");
    let team = checkout.join("team");
    std::fs::create_dir_all(&team).unwrap();
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .arg(&checkout)
            .status()
            .unwrap()
            .success()
    );

    let outside = start(&checkout, "..");
    let diagnostic = String::from_utf8_lossy(&outside.stderr);
    assert!(outside.status.success(), "{diagnostic}");
    let resolved = temp.path().canonicalize().unwrap();
    assert!(
        diagnostic.contains(&format!(
            "root .. resolves to {}, outside Git checkout",
            resolved.display()
        )),
        "{diagnostic}"
    );
    let registration: Value = serde_json::from_slice(&outside.stdout).unwrap();
    assert_eq!(registration["capabilities"]["resync"], json!(["repo"]));

    let inside = start(&team, "..");
    assert!(inside.status.success(), "{inside:?}");
    assert!(inside.stderr.is_empty(), "{inside:?}");
}
