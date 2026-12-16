//! The runner works in any repository, not only a Cargo workspace: only per-crate jobs ask Cargo
//! for crates (docs/design/repo-value.md R2 found the `github-actions` package's lint connector
//! failing on every non-Rust checkout).

use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

/// Resync the runner in `dir` with `jobs`; return the messages it printed.
fn resync(dir: &std::path::Path, jobs: Value) -> Vec<Value> {
    let cfg = serde_json::json!({"name": "t", "root": dir, "jobs": jobs});
    configured(dir, cfg)
}

fn configured(dir: &std::path::Path, cfg: Value) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_seikika-connector-runner"))
        .current_dir(dir)
        .env("SEIKIKA_CONNECTOR_CONFIG", cfg.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("runner starts");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"{\"type\":\"command\",\"command_id\":\"c1\",\"command\":\"resync\"}\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

#[test]
fn ndjson_and_lint_jobs_run_outside_a_cargo_workspace() {
    let dir = std::env::temp_dir().join(format!("seikika-runner-any-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let jobs = serde_json::json!([
        {"name": "notes", "kinds": ["note"], "command": ["sh", "-c",
            "echo '{\"type\":\"record\",\"kind\":\"note\",\"externalId\":\"note:1\",\"data\":{}}'"]},
        // A lint tool that isn't installed is optional: its rules become unknown, the resync succeeds.
        {"name": "actionlint", "parse": "actionlint", "optional": true,
         "command": ["seikika-no-such-linter"], "files": [".github/workflows/*.yml"]}
    ]);
    let msgs = resync(&dir, jobs);
    let done = msgs
        .iter()
        .find(|m| m["type"] == "complete")
        .expect("a completion");
    assert_eq!(done["status"], "succeeded", "{msgs:#?}");
    assert!(
        msgs.iter()
            .any(|m| m["type"] == "record" && m["externalId"] == "note:1"),
        "{msgs:#?}"
    );
    // `{files}` with nothing matching: the linter isn't run (it would reject an empty input).
    let msgs = resync(
        &dir,
        serde_json::json!([{"name": "zizmor", "parse": "zizmor",
            "command": ["sh", "-c", "exit 3", "{files}"], "files": [".github/workflows/*.y*ml"]}]),
    );
    let done = msgs.iter().find(|m| m["type"] == "complete").unwrap();
    assert_eq!(done["status"], "succeeded", "{msgs:#?}");
    // With a matching file, `{files}` becomes its path: the tool sees it as its last argument.
    std::fs::create_dir_all(dir.join(".github/workflows")).unwrap();
    std::fs::write(dir.join(".github/workflows/ci.yml"), "on: push\n").unwrap();
    let msgs = resync(
        &dir,
        serde_json::json!([{"name": "zizmor", "parse": "zizmor",
            "command": ["sh", "-c", "test \"$0\" = .github/workflows/ci.yml && echo []", "{files}"],
            "files": [".github/workflows/*.y*ml"]}]),
    );
    let done = msgs.iter().find(|m| m["type"] == "complete").unwrap();
    assert_eq!(done["status"], "succeeded", "{msgs:#?}");
    assert!(
        msgs.iter()
            .any(|m| m["externalId"] == "zizmor:.github/workflows/ci.yml"),
        "{msgs:#?}"
    );
    // A per-crate job still needs a Cargo workspace, and says so.
    let msgs = resync(
        &dir,
        serde_json::json!([{"name": "tests", "per": "crate", "parse": "cargo-test", "command": ["true"]}]),
    );
    let done = msgs.iter().find(|m| m["type"] == "complete").unwrap();
    assert_eq!(done["status"], "failed");
    assert!(done.to_string().contains("cargo metadata"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn staged_evidence_closes_only_a_complete_verified_snapshot() {
    use serde_json::json;
    let dir = std::env::temp_dir().join(format!("seikika-runner-staged-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = seikika_connect::hub::rfc3339(seikika_connect::hub::now() - 10);
    let bytes = json!({"format":"seikika-evidence/v1","status":"completed","producer":"vendor","attempt":"fetch-7",
        "subject":"tenant-a/window-2","task":"inventory","observedAt":at,
        "records":[{"type":"record","kind":"note","externalId":"note:1","data":{"x":7}}]}).to_string();
    std::fs::write(dir.join("export.json"), &bytes).unwrap();
    let cfg = json!({"name":"t","root":dir,"evidence":{
        "component":".","connector":"t","subject":"tenant-a/window-2","task":"inventory",
        "expected":{"note":["note:1"]},"maxAgeSeconds":60,
        "parts":[{"path":"export.json","producer":"vendor","attempt":"fetch-7",
            "sha256":seikika_connect::evidence::digest(bytes.as_bytes())}]}});
    let msgs = configured(&dir, cfg.clone());
    assert!(
        msgs.iter()
            .any(|m| m["type"] == "record" && m["observed_at"] == at && m["data"]["x"] == 7),
        "{msgs:?}"
    );
    assert!(
        msgs.iter()
            .any(|m| m["type"] == "snapshot_complete" && m["kind"] == "note"),
        "{msgs:?}"
    );
    std::fs::write(dir.join("export.json"), "{}").unwrap();
    let msgs = configured(&dir, cfg);
    assert!(
        !msgs
            .iter()
            .any(|m| m["type"] == "record" || m["type"] == "snapshot_complete")
    );
    assert!(
        msgs.iter()
            .any(|m| m["type"] == "complete" && m["status"] == "failed"),
        "{msgs:?}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}
