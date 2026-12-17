//! Prove that a trusted plan can remove executions without changing report policy.
//! The disposable runner appends a line even when it fails, so hidden fallbacks count.
#![cfg(unix)]

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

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
    let plan = json!({
        "format":"seikika.plan/1", "portal":"example", "scope":"team",
        "state":{"scheme":"tree","value":"rev"},
        "sources":[{
            "connector":"tests","issuer":"ci","task":"a".repeat(64),
            "procedure":"coverage.v1","maxAgeSeconds":3600,
            "expected":{"crate":["crate:core"]},"fields":{"hits":"integer"}
        }]
    });
    fs::write(root.join("request.json"), plan.to_string()).unwrap();
    dir
}

fn report(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_seikika"));
    command
        .current_dir(root)
        .args([
            "report",
            ".",
            "-o",
            "json",
            "--skip",
            "seikika,seikika-assessments",
        ])
        .env("SEIKIKA_CONNECTORS_DIR", root)
        .env("HITS", "2")
        .env_remove("SEIKIKA_INTERNAL_SELF_PLAN")
        .env_remove("SEIKIKA_INTERNAL_SELF_SHA256")
        .env_remove("SEIKIKA_INTERNAL_SELF_CAPTURE")
        .env_remove("SEIKIKA_CONNECTOR_CONFIG_OVERRIDES");
    command
}

fn planned(root: &Path, path: &str, state: &str) -> Command {
    let mut command = report(root);
    command.args(["--observations", path, "--observation-state", state]);
    command
}

fn capture(root: &Path) -> Command {
    let mut command = planned(root, "request.json", "tree:rev");
    command.args(["--collection", "live", "--capture-observations", "captured"]);
    command
}

fn consumer(root: &Path) -> Command {
    planned(root, "captured/plan.json", "tree:rev")
}

fn check(output: Output, expected: &str) {
    assert!(output.status.success(), "{output:?}");
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        result["scores"]["quality"]["crate:core"]["rules"]["covered"],
        expected
    );
}

fn refused(command: &mut Command) {
    let out = command.output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
}

fn executions(root: &Path) -> usize {
    fs::read_to_string(root.join("executions"))
        .unwrap()
        .lines()
        .count()
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn json_file(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn require_existing_reads_a_v1_capture_with_the_original_connector_definition() {
    let dir = setup();
    let root = dir.path();
    // Captured with the launch candidate's report command. Refresh only the clocks
    // and packet pin so a change in how the CLI hashes connectors breaks this test.
    let observed = seikika_connect::hub::now();
    let packet = json!({
        "format":"seikika.observations/1","requires":[],"extensions":{},
        "scope":"team","portal":"example","connector":"tests","issuer":"ci",
        "id":"9c733f6414f74bf10f3d6542217023325659974d3a509a4bfccaac83956177b0",
        "attempt":"d7618d9549c8ab755584a68790b27bad1ae75229351565cfc6f7031f66afd707",
        "state":{"scheme":"tree","value":"rev"},"task":"a".repeat(64),
        "artifact":"36361ed4a213aebe204adde6a3ea4740781458e9b732821a89cf7f1e9c1bbe27",
        "procedure":"coverage.v1","observed":observed,
        "records":[{"kind":"crate","externalId":"crate:core","observed":observed,
                    "data":{"hits":2,"name":"core"}}]
    });
    let bytes = serde_json::to_vec(&packet).unwrap();
    let pin = digest(&bytes);
    let mut plan = json!({
        "format":"seikika.plan/1","scope":"team","portal":"example",
        "state":{"scheme":"tree","value":"rev"},
        "sources":[{
            "connector":"tests","issuer":"ci","task":"a".repeat(64),
            "procedure":"coverage.v1","timestamped":false,"maxAgeSeconds":3600,
            "expected":{"crate":["crate:core"]},"fields":{"hits":"integer"},"sha256":pin,
            "definition":"4c682a84efbe134ccdeae7f94357eef9aefb0a818253f2bbb61e0767118e09f2"
        }]
    });
    fs::write(root.join(format!("{pin}.json")), bytes).unwrap();
    let manifest = MANIFEST.replace("record.hits", "observedAt == null ? record.hits : 0");
    fs::write(root.join("seikika.yaml"), manifest).unwrap();
    let read = |plan: &Value| {
        fs::write(root.join("plan.json"), plan.to_string()).unwrap();
        planned(root, "plan.json", "tree:rev")
            .args(["--collection", "require-existing"])
            .output()
            .unwrap()
    };
    check(read(&plan), "pass");
    // A v1 source that omits timestamped has the same capture-clock semantics.
    plan["sources"][0]
        .as_object_mut()
        .unwrap()
        .remove("timestamped");
    check(read(&plan), "pass");
    plan["sources"][0]["definition"] = json!("0".repeat(64));
    assert_eq!(read(&plan).status.code(), Some(2));
    assert!(!root.join("executions").exists());
}

#[test]
fn no_plan_stays_live_and_a_policy_edit_reuses_facts_without_running_any_connector() {
    let dir = setup();
    let root = dir.path();
    check(report(root).output().unwrap(), "pass");
    check(capture(root).output().unwrap(), "pass");
    for _ in 0..10 {
        check(consumer(root).output().unwrap(), "pass");
    }
    fs::write(root.join("seikika.yaml"), MANIFEST.replace(">= 2", ">= 3")).unwrap();
    check(
        consumer(root)
            .args(["--collection", "require-existing"])
            .output()
            .unwrap(),
        "fail",
    );
    assert_eq!(executions(root), 2);
    check(report(root).env("HITS", "3").output().unwrap(), "pass");
    assert_eq!(executions(root), 3);
}

#[test]
fn ten_simultaneous_captures_share_only_the_same_request() {
    let dir = setup();
    let root = dir.path();
    let consumers = (0..10)
        .map(|_| {
            capture(root)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect::<Vec<_>>();
    for child in consumers {
        check(child.wait_with_output().unwrap(), "pass");
    }
    assert_eq!(executions(root), 1);
    let path = root.join("request.json");
    let mut other = json_file(&path);
    other["sources"][0]["task"] = json!("f".repeat(64));
    fs::write(&path, other.to_string()).unwrap();
    refused(&mut capture(root));
    check(consumer(root).output().unwrap(), "pass");
    assert_eq!(executions(root), 1);
}

#[test]
fn fallback_needs_permission_and_a_corrupt_pin_never_triggers_live_work() {
    let dir = setup();
    let root = dir.path();
    let request = || planned(root, "request.json", "tree:rev");
    refused(&mut request());
    assert!(!root.join("executions").exists());
    check(
        request()
            .args(["--collection", "prefer-existing"])
            .output()
            .unwrap(),
        "pass",
    );
    check(capture(root).output().unwrap(), "pass");
    let plan = json_file(&root.join("captured/plan.json"));
    let filename = plan["sources"][0]["sha256"].as_str().unwrap();
    let file = root.join(format!("captured/{filename}.json"));
    let mut bytes = fs::read(&file).unwrap();
    bytes.push(b' ');
    fs::write(file, bytes).unwrap();
    refused(&mut consumer(root));
    refused(consumer(root).args(["--collection", "prefer-existing"]));
    assert_eq!(executions(root), 2);
}

#[test]
fn shadow_runs_live_and_detects_a_changed_measurement_even_when_the_score_matches() {
    let dir = setup();
    let root = dir.path();
    check(capture(root).output().unwrap(), "pass");
    let shadow = || {
        let mut command = consumer(root);
        command.args(["--collection", "observe-only"]);
        command
    };
    check(shadow().output().unwrap(), "pass");
    refused(shadow().env("HITS", "3"));
    check(consumer(root).output().unwrap(), "pass");
    assert_eq!(executions(root), 3);
}

#[test]
fn fresh_bytes_still_need_the_expected_context_roster_fields_and_age() {
    let dir = setup();
    let root = dir.path();
    check(capture(root).output().unwrap(), "pass");
    refused(&mut planned(root, "captured/plan.json", "tree:other"));
    let path = root.join("captured/plan.json");
    let mut plan = json_file(&path);
    let filename = plan["sources"][0]["sha256"].as_str().unwrap();
    let packet = json_file(&root.join(format!("captured/{filename}.json")));
    for (pointer, bad) in [
        ("/scope", json!("other")),
        ("/issuer", json!("rogue")),
        ("/connector", json!("other")),
        ("/portal", json!("different")),
        ("/task", json!("f".repeat(64))),
        ("/procedure", json!("coverage.v2")),
        ("/state/scheme", json!("sql")),
        ("/state/value", json!("old")),
        ("/records/0/externalId", json!("crate:unknown")),
        ("/records/0/data/hits", json!(true)),
        ("/records/0/observed", json!(1)),
        ("/observed", json!(seikika_connect::hub::now() + 86400)),
    ] {
        let mut changed = packet.clone();
        *changed.pointer_mut(pointer).unwrap() = bad;
        let bytes = serde_json::to_vec(&changed).unwrap();
        let pin = digest(&bytes);
        fs::write(root.join(format!("captured/{pin}.json")), bytes).unwrap();
        plan["sources"][0]["sha256"] = json!(pin);
        fs::write(&path, plan.to_string()).unwrap();
        refused(&mut consumer(root));
    }
    assert_eq!(executions(root), 1);
}

#[test]
fn changed_connector_configuration_blocks_a_previously_valid_capture() {
    let dir = setup();
    let root = dir.path();
    check(capture(root).output().unwrap(), "pass");
    let changed = MANIFEST.replace(
        "records: [crate]",
        "records: [crate], config: {target: other}",
    );
    fs::write(root.join("seikika.yaml"), changed).unwrap();
    refused(&mut consumer(root));
    refused(&mut capture(root));
    assert_eq!(executions(root), 1);
    // The fixture's manifest remains usable outside the pinned request.
    check(report(root).output().unwrap(), "pass");
    assert_eq!(executions(root), 2);
}

#[test]
fn a_symlink_cannot_redirect_even_a_matching_digest() {
    let dir = setup();
    let root = dir.path();
    check(capture(root).output().unwrap(), "pass");
    let plan = json_file(&root.join("captured/plan.json"));
    let filename = plan["sources"][0]["sha256"].as_str().unwrap();
    let file = root.join(format!("captured/{filename}.json"));
    let relocated = root.join("outside.json");
    fs::rename(&file, &relocated).unwrap();
    std::os::unix::fs::symlink(relocated, file).unwrap();
    refused(&mut consumer(root));
    assert_eq!(executions(root), 1);
}

#[test]
fn a_transferred_plan_must_match_the_independent_pin_and_cannot_enable_mutation() {
    let dir = setup();
    let root = dir.path();
    check(capture(root).output().unwrap(), "pass");
    let path = root.join("captured/plan.json");
    let mut bytes = fs::read(&path).unwrap();
    let pin = digest(&bytes);
    check(
        consumer(root)
            .args(["--observations-sha256", &pin])
            .output()
            .unwrap(),
        "pass",
    );
    for arg in ["--fixtures", "--tree", "--cache", "--update"] {
        refused(consumer(root).arg(arg));
    }
    bytes.push(b' ');
    fs::write(path, bytes).unwrap();
    refused(consumer(root).args(["--observations-sha256", &pin]));
    assert_eq!(executions(root), 1);
}

#[test]
fn capture_refuses_shared_directories_and_redirected_or_non_file_locks_before_work() {
    for condition in ["shared", "directory lock", "symlink lock"] {
        let dir = setup();
        let root = dir.path();
        let captured = root.join("captured");
        fs::create_dir(&captured).unwrap();
        fs::set_permissions(&captured, fs::Permissions::from_mode(0o700)).unwrap();
        let lock = captured.join(".capture.lock");
        match condition {
            "shared" => fs::set_permissions(&captured, fs::Permissions::from_mode(0o777)).unwrap(),
            "directory lock" => fs::create_dir(lock).unwrap(),
            _ => std::os::unix::fs::symlink(root.join("request.json"), lock).unwrap(),
        }
        refused(&mut capture(root));
        assert!(!root.join("executions").exists(), "{condition}");
        assert!(!captured.join("plan.json").exists(), "{condition}");
    }
}

#[test]
fn neither_a_changed_plan_nor_a_null_pin_can_enable_live_fallback() {
    let dir = setup();
    let root = dir.path();
    let path = root.join("request.json");
    let pin = digest(&fs::read(&path).unwrap());
    let mut plan = json_file(&path);
    plan["sources"][0]["issuer"] = json!("other");
    fs::write(&path, plan.to_string()).unwrap();
    let prefer = || {
        let mut command = planned(root, "request.json", "tree:rev");
        command.args(["--collection", "prefer-existing"]);
        command
    };
    refused(prefer().args(["--observations-sha256", &pin]));
    refused(prefer().env("SEIKIKA_INTERNAL_SELF_CAPTURE", "tests"));
    plan["sources"][0]["sha256"] = Value::Null;
    fs::write(&path, plan.to_string()).unwrap();
    refused(&mut prefer());
    refused(&mut capture(root));
    assert!(!root.join("executions").exists());
}

#[test]
fn a_bad_second_roster_must_not_launch_the_first_connector() {
    let dir = setup();
    let root = dir.path();
    fs::write(root.join("seikika.yaml"),MANIFEST.replace("\nkinds:", "\n  - {name: lint, package: builtin:runner, runtime: in-image, records: [crate]}\nkinds:")).unwrap();
    let path = root.join("request.json");
    let mut plan = json_file(&path);
    let mut second = plan["sources"][0].clone();
    second["connector"] = json!("lint");
    second["expected"]["crate"] = json!(["core"]);
    plan["sources"].as_array_mut().unwrap().push(second);
    fs::write(path, plan.to_string()).unwrap();
    refused(planned(root, "request.json", "tree:rev").args(["--collection", "prefer-existing"]));
    assert!(!root.join("executions").exists());
}

#[test]
fn a_capture_clock_must_not_turn_into_a_connector_timestamp() {
    let dir = setup();
    let root = dir.path();
    let manifest = MANIFEST.replace("record.hits", "observedAt == null ? 0 : 2");
    fs::write(root.join("seikika.yaml"), manifest).unwrap();
    check(report(root).output().unwrap(), "fail");
    check(capture(root).output().unwrap(), "fail");
    check(consumer(root).output().unwrap(), "fail");
    check(
        consumer(root)
            .args(["--collection", "observe-only"])
            .output()
            .unwrap(),
        "fail",
    );
}

#[test]
fn require_existing_cannot_run_publication_commands_or_git() {
    let dir = setup();
    let root = dir.path();
    check(capture(root).output().unwrap(), "pass");
    fs::write(root.join("seikika.yaml"),format!("{MANIFEST}\nfederation:\n  reportSources:\n    example-child:\n      audience: public\n      title: Child\n      command: [touch, invoked]\n")).unwrap();
    fs::write(root.join("git"), "#!/bin/sh\ntouch invoked\n").unwrap();
    fs::set_permissions(root.join("git"), fs::Permissions::from_mode(0o700)).unwrap();
    check(
        consumer(root)
            .env("PATH", format!("{}:/usr/bin:/bin", root.display()))
            .output()
            .unwrap(),
        "pass",
    );
    refused(consumer(root).args(["--html", "snapshot.html"]));
    assert!(!root.join("invoked").exists());
}

#[test]
fn assessment_and_scorecard_share_one_verified_measurement() {
    let dir = setup();
    let root = dir.path();
    let manifest = MANIFEST
        .replace(
            "hits: {type: integer}",
            "hits: {type: integer}, hash: {type: string}",
        )
        .replace("record.hits}", "record.hits, 'hash': '0123456789ab'}")
        + r#"
tools: {probe: {version: "1.0.0"}}
rubrics:
  - name: coverage-review
    kind: Crate
    lifecycle: {pre-edit: advisory, draft: advisory, pre-commit: required, pre-pr: required, ci: required, audit: advisory}
    criteria:
      - {name: meaningful, revision: 1, evidenceFields: [hits], question: Are the covered cases representative?}
"#;
    fs::write(root.join("seikika.yaml"), manifest).unwrap();
    check(capture(root).output().unwrap(), "pass");
    let file = root.join("captured/plan.json");
    let pin = digest(&fs::read(&file).unwrap());
    for name in ["git", "sha256sum", "probe"] {
        fs::write(root.join(name), "#!/bin/sh\ntouch invoked\n").unwrap();
        fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).unwrap();
    }
    let assess = |args: &[&str]| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_seikika"));
        cmd.current_dir(root)
            .env("PATH", format!("{}:/usr/bin:/bin", root.display()))
            .arg("assess")
            .args(args)
            .args([
                "--observations",
                "captured/plan.json",
                "--observation-state",
                "tree:rev",
                "--skip",
                "seikika,seikika-assessments",
                "-o",
                "json",
            ])
            .env("SEIKIKA_CONNECTORS_DIR", root);
        cmd
    };
    let brief = ["brief", "crate:core", "--portal", "."];
    let queue = [
        "check",
        ".",
        "--queue",
        "--with-briefs",
        "--run-manifest",
        "run.json",
    ];
    refused(&mut assess(&brief));
    let read = |args: &[&str]| -> Value {
        let out = assess(args)
            .args(["--observations-sha256", &pin])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let b = read(&brief);
    let t = &b["observationTrace"];
    assert_eq!(t["records"][0]["packet"]["issuer"], "ci");
    assert_eq!(
        t["records"][0]["packet"]["sha256"],
        json_file(&file)["sources"][0]["sha256"]
    );
    assert_eq!(t["criteria"]["meaningful"]["fields"], json!(["hits"]));
    assert!(t["criteria"]["meaningful"]["inputHash"].is_string());
    assert_eq!(b["facts"]["hits"], 2);
    let result = read(&queue);
    assert!(!root.join("invoked").exists());
    let run = json_file(&root.join("run.json"));
    assert_eq!(run["mode"], "observations");
    assert_eq!(run["connectors"]["tests"]["status"], "replayed");
    assert_eq!(result["queue"][0]["brief"]["observationTrace"], *t);
    assert_eq!(
        json_file(&root.join("run.json"))["observationPlanSha256"],
        pin
    );
    fs::write(file, "{}").unwrap();
    refused(assess(&brief).args(["--observations-sha256", &pin]));
    refused(assess(&queue).args(["--observations-sha256", &pin]));
    assert_eq!(executions(root), 1);
}
