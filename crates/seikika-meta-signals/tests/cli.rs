//! The binary on a small portal: the same records whether Seikika's runner or a person runs it.

use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn run(args: &[&str]) -> (bool, Vec<Value>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_seikika-meta-signals"))
        .args(args)
        .output()
        .expect("the binary runs");
    let records = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).expect("each line is JSON"))
        .collect();
    (
        out.status.success(),
        records,
        String::from_utf8_lossy(&out.stderr).into(),
    )
}

fn data<'a>(records: &'a [Value], id: &str) -> &'a Value {
    let r = records.iter().find(|r| r["externalId"] == id).expect(id);
    assert_eq!(r["type"], "record");
    &r["data"]
}

fn portal() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/portal")
        .display()
        .to_string()
}

#[test]
fn a_portal_gets_its_rubric_and_root_signals() {
    let (ok, records, err) = run(&[&portal()]);
    assert!(ok, "{err}");
    assert_eq!(records.len(), 4, "two scorecards, one rubric, the portal");
    let rubric = data(&records, "rubric:demo/example-quality");
    assert_eq!(rubric["notOneQuestion"], serde_json::json!(["clear"]));
    assert_eq!(
        rubric["deterministicCandidates"],
        serde_json::json!(["owned: presence ('Does it name')"])
    );
    assert_eq!(rubric["alwaysPass"], serde_json::json!([]));
    let root = data(&records, "portal:demo");
    assert_eq!(
        root["deterministicCandidates"],
        serde_json::json!(["example-quality/owned: presence ('Does it name')"])
    );
    assert_eq!(
        root["deferredToJudgement"],
        serde_json::json!(["ready: Whether an example reads well takes judgement"])
    );
    // The portal keeps results.json, so the meta card's committed levels are read; another
    // portal's node is not counted.
    assert_eq!(
        root["metaLevels"],
        serde_json::json!(["rubrics-ok: 1 none"])
    );
    assert_eq!(
        root["atNone"],
        serde_json::json!(["rubrics-ok · rubric:demo/example-quality"])
    );
    assert_eq!(root["gatedBy"].as_array().map(Vec::len), Some(8));
    assert!(data(&records, "scorecard:demo/ready")["reviewRubricHash"].is_null());
}

#[test]
fn without_results_the_levels_are_empty() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::copy(
        Path::new(&portal()).join("seikika.yaml"),
        dir.path().join("seikika.yaml"),
    )
    .expect("copy");
    let (ok, records, err) = run(&[&dir.path().display().to_string()]);
    assert!(ok, "{err}");
    let root = data(&records, "portal:demo");
    assert_eq!(root["metaLevels"], serde_json::json!([]));
    assert_eq!(root["atNone"], serde_json::json!([]));
}

#[test]
fn a_missing_results_file_or_portal_fails() {
    let (ok, _, err) = run(&[&portal(), "--results", "no-such-results.json"]);
    assert!(!ok && err.contains("no-such-results.json"), "{err}");
    let (ok, _, err) = run(&[]);
    assert!(!ok && err.contains("usage"), "{err}");
}
