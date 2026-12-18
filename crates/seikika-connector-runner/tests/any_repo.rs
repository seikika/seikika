//! The runner works in any repository, not only a Cargo workspace: only per-crate jobs ask Cargo
//! for crates (docs/design/repo-value.md R2 found the `github-actions` package's lint connector
//! failing on every non-Rust checkout).

use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

/// Resync the runner in `dir` with `jobs`; return the messages it printed.
fn resync(dir: &std::path::Path, jobs: Value) -> Vec<Value> {
    run(dir, "t", jobs, None)
}

fn run(dir: &std::path::Path, name: &str, jobs: Value, capture: Option<&str>) -> Vec<Value> {
    let command = serde_json::json!({"type":"command","command_id":"c1","command":"resync"});
    run_command(dir, name, jobs, capture, &command)
}

fn run_command(
    dir: &std::path::Path,
    name: &str,
    jobs: Value,
    capture: Option<&str>,
    command: &Value,
) -> Vec<Value> {
    let cfg = serde_json::json!({"name": name, "root": dir, "jobs": jobs});
    let mut runner = Command::new(env!("CARGO_BIN_EXE_seikika-connector-runner"));
    runner.env_remove("SEIKIKA_INTERNAL_SELF_CAPTURE");
    if let Some(marker) = capture {
        runner.env("SEIKIKA_INTERNAL_SELF_CAPTURE", marker);
    }
    let mut child = runner
        .current_dir(dir)
        .env("SEIKIKA_CONNECTOR_CONFIG", cfg.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("runner starts");
    writeln!(child.stdin.take().unwrap(), "{command}").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

// The expected kinds come from the job, independently of what the runner registers.
// A successful exchange for the first kind cannot stand in for the second.
#[tokio::test]
async fn resync_closes_each_configured_kind() {
    let kinds = ["item".to_owned(), "team".to_owned()];
    let config = serde_json::json!({
        "name": "inventory", "root": std::env::temp_dir(),
        "jobs": [{"name":"inventory", "kinds":kinds, "command":["sh","-c",
            r#"echo '{"type":"record","kind":"item","externalId":"item:1","data":{}}'
               echo '{"type":"record","kind":"team","externalId":"team:1","data":{}}'"#]}]
    });
    let checks = seikika_connect::conformance::run(
        env!("CARGO_BIN_EXE_seikika-connector-runner"),
        &[],
        &[("SEIKIKA_CONNECTOR_CONFIG".into(), config.to_string())],
        &kinds,
    )
    .await;
    for kind in kinds {
        let expected = format!("resync {kind}");
        let check = checks
            .iter()
            .find(|c| c.name == expected)
            .unwrap_or_else(|| panic!("missing {expected}: {checks:?}"));
        assert!(check.passed, "{expected}: {}", check.detail);
    }
    assert!(checks.iter().all(|c| c.passed), "{checks:?}");
}

#[test]
fn scoped_refresh_discards_valid_ndjson_when_the_tool_fails() {
    use serde_json::json;
    let command = json!({"type":"command","command_id":"c1","command":"refresh",
                         "kind":"note","external_ids":["ref:1"]});
    let script = r#"
        echo '{"type":"record","kind":"note","externalId":"ref:1","data":{"value":7},"observed_at":"1970-01-01T00:00:01Z"}'
        echo '{"type":"record","kind":"note","externalId":"ref:2","data":{}}'
        echo '{"type":"record","kind":"other","externalId":"ref:1","data":{}}'
        echo tool-finished >&2
        exit "$0"
    "#;
    for (exit, status, count) in [("0", "succeeded", 1), ("3", "failed", 0)] {
        let jobs = json!([{"name":"notes","kinds":["note","other"],
                           "command":["sh","-c",script,exit]}]);
        let msgs = run_command(&std::env::temp_dir(), "t", jobs, None, &command);
        let done = msgs.iter().find(|m| m["type"] == "complete").unwrap();
        assert_eq!(done["status"], status, "{msgs:?}");
        assert_eq!(done["counts"], json!({"records":count,"not_found":0}));
        assert!(!msgs.iter().any(|m| matches!(
            m["type"].as_str(),
            Some("snapshot_complete" | "not_found" | "delete")
        )));
        let records: Vec<_> = msgs.iter().filter(|m| m["type"] == "record").collect();
        assert_eq!(records.len(), count, "{msgs:?}");
        if count == 1 {
            assert_eq!(records[0]["kind"], "note");
            assert_eq!(records[0]["externalId"], "ref:1");
            assert_eq!(records[0]["data"]["value"], 7);
            assert_eq!(records[0]["observed_at"], "1970-01-01T00:00:01Z");
        } else {
            assert_eq!(done["errors"][0]["message"], "job notes: tool-finished");
        }
    }
}

#[test]
fn only_the_debug_self_capture_requires_a_complete_ruff_scan() {
    use serde_json::json;
    let dir = std::env::temp_dir().join(format!("seikika-runner-ruff-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.py"), "import os\n").unwrap();
    let pilot = "maintainer-python";
    let lint = |name: &str, marker, runs: Value, status: i32, flag: &str| {
        let report = json!({"version":"2.1.0","runs":runs});
        let script = format!("echo '{report}'; exit {status}");
        let jobs = json!([{"name":name,"parse":"sarif","files":["*.py"],
                           "command":["sh","-c",script,flag,"--","{files}"]}]);
        run(&dir, name, jobs, marker)
    };
    let clean = json!([{"results":[]}]);
    let loc = json!({"physicalLocation":{"artifactLocation":{"uri":"a.py"}}});
    let one = json!([{"results":[{"locations":[loc],"ruleId":"F401"}]}]);
    for (runs, status, flag) in [
        (clean.clone(), 2, "--exit-zero"),
        (clean.clone(), 0, "--"),
        (json!([]), 0, "--exit-zero"),
        (json!([{}]), 0, "--exit-zero"),
        (
            json!([{"results":[],"invocations":[{"executionSuccessful":false}]}]),
            0,
            "--exit-zero",
        ),
        (json!([{"results":[{}]}]), 0, "--exit-zero"),
        (
            json!([{"results":[{"locations":[loc,loc]}]}]),
            0,
            "--exit-zero",
        ),
        (
            json!([{"results":[{"locations":[loc],"suppressions":[{}]}]}]),
            0,
            "--exit-zero",
        ),
        (
            json!([{"results":[{"locations":[loc],"suppressions":[{"kind":"inSource","status":"unknown"}]}]}]),
            0,
            "--exit-zero",
        ),
    ] {
        let msgs = lint(pilot, Some(pilot), runs, status, flag);
        if cfg!(debug_assertions) {
            assert!(msgs.iter().any(|m| m["status"] == "failed"), "{msgs:?}");
            assert!(
                !msgs
                    .iter()
                    .any(|m| m["type"] == "record" || m["type"] == "snapshot_complete")
            );
        } else {
            assert!(msgs.iter().any(|m| m["status"] == "succeeded"), "{msgs:?}");
        }
    }
    for (name, marker) in [
        (pilot, None),
        (pilot, Some("other")),
        ("other", Some(pilot)),
    ] {
        let msgs = lint(name, marker, json!([]), 2, "--exit-zero");
        assert!(msgs.iter().any(|m| m["status"] == "succeeded"), "{msgs:?}");
    }
    for (runs, active) in [(clean, 0), (one, 1)] {
        let msgs = lint(pilot, Some(pilot), runs, 0, "--exit-zero");
        assert!(
            msgs.iter().any(|m| m["data"]["active"] == active),
            "{msgs:?}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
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
