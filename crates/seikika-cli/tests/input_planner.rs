#![cfg(unix)]

use serde_json::{Value, json};

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

const MANIFEST: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: example, owner: group:owners, seikika: "0.1"}
connectors:
  - {name: tests, package: builtin:runner, runtime: in-image, records: [crate]}
kinds:
  - name: Crate
    identityFrom: [connector:tests]
    fields: {hits: {type: integer}}
    sources: {default: [connector:tests]}
    map:
      - {from: tests/crate, id: "'crate:' + record.name", set: "{'hits': record.hits}"}
scorecards:
  - name: quality
    kind: Crate
    owner: group:owners
    levels: [gold]
    rules:
      - {name: covered, level: gold, check: "entity.hits >= 2", fix: "Cover code."}
"#;

const RUNNER: &str = r#"#!/bin/sh
set -eu
echo run >> executions
printf '%s\n' '{"type":"register","connector":"runner","version":"1","instance":"test","capabilities":{}}'
read -r command
printf '{"type":"record","kind":"crate","externalId":"crate:core","data":{"name":"core","hits":%s}}\n' "$HITS"
printf '%s\n' '{"type":"snapshot_complete","kind":"crate","command_id":"cmd_report"}'
printf '%s\n' '{"type":"complete","status":"succeeded","command_id":"cmd_report"}'
"#;

fn setup() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("seikika.yaml"), MANIFEST).unwrap();
    let runner = root.join("seikika-connector-runner");
    fs::write(&runner, RUNNER).unwrap();
    fs::set_permissions(&runner, fs::Permissions::from_mode(0o700)).unwrap();

    fs::create_dir(root.join("cache")).unwrap();
    policy(root, "prefer-existing");
    dir
}
fn policy(root: &Path, mode: &str) {
    let doc = json!({"format":"seikika.inputs/1","policy":mode,"sources":[{
       "component":".","connector":"tests","procedure":"coverage.v1","maxAgeSeconds":300,
       "expected":{"crate":["crate:core"]}}]});
    fs::write(root.join("plan.json"), doc.to_string()).unwrap();
}
fn run(root: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_seikika"));
    c.current_dir(root)
        .args([
            "report",
            ".",
            "--skip",
            "seikika,seikika-assessments",
            "--input-plan",
            "plan.json",
            "--input-cache",
            "cache",
            "--input-state",
            "tree:abc",
            "-o",
            "json",
        ])
        .env("SEIKIKA_CONNECTORS_DIR", root)
        .env("HITS", "2");
    c
}
fn ok(out: Output) -> Value {
    assert!(out.status.success(), "{out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}
fn count(root: &Path) -> usize {
    fs::read_to_string(root.join("executions"))
        .unwrap_or_default()
        .lines()
        .count()
}
#[test]
fn dry_run_is_read_only_and_consumers_share_an_execution() {
    let tmp = setup();
    let root = tmp.path();
    let preview = || ok(run(root).arg("--plan-inputs").output().unwrap());
    assert_eq!(preview()["sources"][0]["action"], "run");
    assert_eq!(fs::read_dir(root.join("cache")).unwrap().count(), 0);
    assert_eq!(count(root), 0);
    let results = std::thread::scope(|scope| {
        let a = scope.spawn(|| ok(run(root).output().unwrap()));
        let b = ok(run(root).output().unwrap());
        (a.join().unwrap(), b)
    });
    assert_eq!(results.0["scores"], results.1["scores"]);
    assert_eq!(preview()["sources"][0]["action"], "reuse");
    assert_eq!(count(root), 1);
}
#[test]
fn policy_controls_absence_refresh_and_comparison() {
    let tmp = setup();
    let root = tmp.path();
    policy(root, "require-existing");
    assert_eq!(run(root).output().unwrap().status.code(), Some(2));
    assert_eq!(count(root), 0);
    policy(root, "refresh");
    ok(run(root).output().unwrap());
    policy(root, "observe-only");
    ok(run(root).output().unwrap());
    assert_eq!(
        run(root).env("HITS", "0").output().unwrap().status.code(),
        Some(2)
    );
    policy(root, "require-existing");
    ok(run(root).output().unwrap());
    policy(root, "live");
    ok(run(root).output().unwrap());
    assert_eq!(count(root), 4);
}
#[test]
fn corrupt_slot_never_triggers_recollection_or_overwrite() {
    let tmp = setup();
    let root = tmp.path();
    ok(run(root).output().unwrap());
    let path = fs::read_dir(root.join("cache"))
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "json"))
        .unwrap();
    fs::write(&path, b"{}").unwrap();
    for args in [
        vec![],
        vec!["--plan-inputs"],
        vec!["--verdict", path.to_str().unwrap()],
    ] {
        assert_eq!(
            run(root).args(args).output().unwrap().status.code(),
            Some(2)
        );
    }
    assert_eq!(fs::read(&path).unwrap(), b"{}");
    assert_eq!(count(root), 1);
}

#[test]
fn republication_preserves_age_and_pinned_misses_never_run() {
    let tmp = setup();
    let root = tmp.path();
    ok(run(root).output().unwrap());
    let path = fs::read_dir(root.join("cache"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "json"))
        .unwrap();
    use sha2::{Digest, Sha256};
    let mut slot: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let at = slot["collected"].as_u64().unwrap() - 60;
    let key = slot["task"].as_str().unwrap();
    let records = slot["records"].as_str().unwrap();
    let digest = Sha256::digest(format!("{key}:{at}:{records}"))
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let data = format!(
        r#"{{"task":"{key}","collected":{at},"records":{},"checksum":"{digest}"}}"#,
        slot["records"]
    );
    fs::write(&path, data).unwrap();
    ok(run(root)
        .args(["--capture-inputs", "bundle"])
        .output()
        .unwrap());
    slot = serde_json::from_slice(&fs::read(root.join("bundle")).unwrap()).unwrap();
    assert_eq!(slot["started"], at);
    let plan = root.join("plan.json");
    let mut spec: Value = serde_json::from_slice(&fs::read(&plan).unwrap()).unwrap();
    spec["sources"][0]["maxAgeSeconds"] = json!(10);
    fs::write(&plan, spec.to_string()).unwrap();
    assert_eq!(run(root).output().unwrap().status.code(), Some(2));
    fs::remove_file(path).unwrap();
    spec["sources"][0]["sha256"] = json!("1".repeat(64));
    fs::write(&plan, spec.to_string()).unwrap();
    assert_eq!(run(root).output().unwrap().status.code(), Some(2));
    assert_eq!(count(root), 1);
}

#[test]
fn invalid_routes_stop_before_any_live_work() {
    let tmp = setup();
    let root = tmp.path();
    let path = root.join("plan.json");
    let doc: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let s = &doc["sources"][0];
    for sources in [
        json!([]),
        json!([s, s]),
        json!([s,{"component":".","connector":"extra"}]),
    ] {
        let mut bad = doc.clone();
        bad["sources"] = sources;
        fs::write(&path, bad.to_string()).unwrap();
        assert_eq!(run(root).output().unwrap().status.code(), Some(2));
    }
    assert_eq!(count(root), 0);
}
