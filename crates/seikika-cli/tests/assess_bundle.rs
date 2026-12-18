//! Pinned assessment replay must not mix captured subjects with newer reviews or citations.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const MANIFEST: &str = r#"
apiVersion: seikika.com/v1alpha1
portal:
  name: demo
  owner: group:maintainers
  seikika: "0.1"
  assessmentDirectories: {thing-review: ../shared}
connectors:
  - {name: things, package: builtin:git-files, runtime: remote, records: [thing], freshness: {thing: 1h}}
kinds:
  - name: Thing
    identityFrom: [connector:things]
    fields: {hash: {type: string}}
    sources: {default: [connector:things]}
    map:
      - {from: things/thing, id: "'thing:' + record.name", set: "{'hash': record.hash}"}
rubrics:
  - name: thing-review
    kind: Thing
    criteria:
      - {name: useful, question: Is it useful?}
"#;
const ASSESSMENT: &str = r#"apiVersion: seikika.com/assessment/v1
entity: thing:a
rubric: thing-review
subjectHash: "0123456789ab"
assessor: {kind: agent, name: test}
at: "2026-11-20"
verdicts:
  - criterion: useful
    verdict: fail
    reason: The index is empty.
    quotes: [{path: notes.md, line: 1, text: "The index is empty."}]
"#;

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(args)
        .current_dir(root)
        .env("PATH", root.join("missing"))
        .env("SEIKIKA_CONNECTORS_DIR", root.join("missing"))
        .output()
        .unwrap()
}

fn output(result: Output) -> Value {
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stderr),
        String::from_utf8_lossy(&result.stdout)
    );
    serde_json::from_slice(&result.stdout).unwrap()
}

fn capture(root: &Path, citation: &str) -> String {
    fs::create_dir_all(root.join("portal/fixtures")).unwrap();
    fs::create_dir(root.join(".git")).unwrap();
    fs::create_dir(root.join("shared")).unwrap();
    fs::write(root.join("portal/seikika.yaml"), MANIFEST).unwrap();
    fs::write(
        root.join("portal/fixtures/things.ndjson"),
        r#"{"type":"record","kind":"thing","externalId":"thing:a","data":{"name":"a","hash":"0123456789ab"}}"#,
    ).unwrap();
    fs::write(root.join("shared/review.yaml"), ASSESSMENT).unwrap();
    fs::write(root.join("notes.md"), citation).unwrap();
    output(run(
        root,
        &[
            "report",
            "portal",
            "--fixtures",
            "--capture-inputs",
            "inputs.json",
            "--input-state",
            "tree:abc",
            "-o",
            "json",
        ],
    ));
    Sha256::digest(fs::read(root.join("inputs.json")).unwrap())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn replay(root: &Path, digest: &str, args: &[&str]) -> Output {
    let mut all = vec!["assess"];
    all.extend_from_slice(args);
    all.extend([
        "--fixtures",
        "--replay-inputs",
        "inputs.json",
        "--inputs-sha256",
        digest,
        "--input-state",
        "tree:abc",
        "--max-input-age",
        "3600",
        "-o",
        "json",
    ]);
    run(root, &all)
}

#[test]
fn replay_preserves_shared_reviews_and_citation_checks_across_consumers() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let pin = capture(root, "The index is empty.");
    fs::write(root.join("shared/review.yaml"), "invalid: [").unwrap();
    fs::remove_file(root.join("notes.md")).unwrap();
    fs::remove_file(root.join("portal/fixtures/things.ndjson")).unwrap();
    let check = output(replay(
        root,
        &pin,
        &[
            "check",
            "portal",
            "--queue",
            "--with-briefs",
            "--run-manifest",
            "run.json",
        ],
    ));
    let row = &check["queue"][0];
    assert_eq!(row["entity"], "thing:a");
    assert_eq!(row["state"], "fresh");
    assert_eq!(row["verdict"], "fail");
    let brief = output(replay(
        root,
        &pin,
        &["brief", "thing:a", "--portal", "portal"],
    ));
    assert_eq!(brief["openFindings"]["useful"], "2026-11-20");
    let trace = &brief["observationTrace"];
    assert_eq!(trace["inputBundleSha256"], pin);
    assert!(trace.get("planSha256").is_none());
    assert_eq!(&row["brief"]["observationTrace"], trace);
    let record: Value = serde_json::from_slice(&fs::read(root.join("run.json")).unwrap()).unwrap();
    assert_eq!(record["mode"], "inputs");
    assert_eq!(record["inputBundleSha256"], pin);
    assert_eq!(record["connectors"]["things"]["status"], "fixture");
    assert!(record.get("repository").is_none());
    assert!(record.get("observationPlanSha256").is_none());
}

#[test]
fn fixing_a_quote_later_does_not_repair_a_bad_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let pin = capture(root, "Different contents.");
    fs::write(root.join("notes.md"), "The index is empty.").unwrap();
    let result = replay(root, &pin, &["check", "portal"]);
    assert_eq!(result.status.code(), Some(1));
    let checked: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert!(
        checked["invalid"]["../shared/review.yaml"]
            .to_string()
            .contains("does not contain")
    );
    let bad = replay(root, &"0".repeat(64), &["check", "portal"]);
    assert_eq!(bad.status.code(), Some(2));
    assert!(bad.stdout.is_empty());
}

#[test]
fn fixture_replay_requires_the_fixture_opt_in() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let pin = capture(root, "The index is empty.");
    let result = run(
        root,
        &[
            "assess",
            "check",
            "portal",
            "--replay-inputs",
            "inputs.json",
            "--inputs-sha256",
            &pin,
            "--input-state",
            "tree:abc",
            "--max-input-age",
            "3600",
        ],
    );
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
}

#[test]
fn an_input_state_alone_never_requests_live_collection() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    capture(root, "The index is empty.");
    let result = run(
        root,
        &[
            "assess",
            "check",
            "portal",
            "--fixtures",
            "--input-state",
            "tree:abc",
        ],
    );
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
}

#[test]
fn run_manifest_cannot_replace_the_bundle_even_on_validation_error() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let pin = capture(root, "The index is empty.");
    let original = fs::read(root.join("inputs.json")).unwrap();
    for digest in ["0".repeat(64), pin] {
        let result = replay(
            root,
            &digest,
            &["check", "portal", "--run-manifest", "./inputs.json"],
        );
        assert_eq!(result.status.code(), Some(2));
        assert_eq!(fs::read(root.join("inputs.json")).unwrap(), original);
    }
}
