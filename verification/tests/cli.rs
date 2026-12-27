use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
use tempfile::{TempDir, tempdir};

fn invoke(dir: &Path, args: &[&str], code: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_seikika-verify"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{args:?} {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().into()
}
fn workspace() -> TempDir {
    let root = tempdir().unwrap();
    fs::write(
        root.path().join("c.yaml"),
        include_str!("../standards/tests.yaml"),
    )
    .unwrap();
    fs::create_dir(root.path().join("src")).unwrap();
    fs::write(root.path().join("src/input"), "one").unwrap();
    root
}
const GOOD: &str = r#"{"predicateType":"https://example.org/evidence/test-counts/v1","predicate":{"passed":1,"failed":0,"skipped":0}}"#;

#[test]
fn content_is_bound_to_name_path_and_bytes() {
    let tmp = workspace();
    let d = tmp.path();
    invoke(
        d,
        &[
            "run", "c.yaml", "src", "--save", "r", "--", "printf", "%s", GOOD,
        ],
        0,
    );
    let verify = ["verify", "c.yaml", "src", "r"];
    invoke(d, &verify, 0);
    invoke(
        d,
        &["verify", "c.yaml", "src", "r", "--name", "different"],
        2,
    );
    invoke(
        d,
        &["verify", "c.yaml", "src", "r", "--key", &"00".repeat(32)],
        2,
    );
    fs::write(d.join("src/input"), "two").unwrap();
    invoke(d, &verify, 2);
    fs::write(d.join("src/input"), "one").unwrap();
    fs::rename(d.join("src/input"), d.join("src/new")).unwrap();
    invoke(d, &verify, 2);
}

#[test]
fn refuses_mutation_command_failure_and_nested_output() {
    let tmp = workspace();
    let d = tmp.path();
    for script in [
        format!("echo x > src/input; echo '{GOOD}'"),
        format!("echo '{GOOD}'; exit 1"),
        "echo 'not JSON'".into(),
        format!("echo '{}'", GOOD.replace("v1", "v2")),
    ] {
        invoke(
            d,
            &[
                "run", "c.yaml", "src", "--save", "r", "--", "sh", "-c", &script,
            ],
            2,
        );
        assert!(!d.join("r").exists());
    }
    invoke(
        d,
        &[
            "run", "c.yaml", "src", "--save", "src/r", "--", "printf", "%s", GOOD,
        ],
        2,
    );
    assert!(!d.join("src/r").exists());
}

#[test]
fn signatures_authenticate_the_payload_and_reject_downgrades() {
    let tmp = workspace();
    let d = tmp.path();
    let public = invoke(d, &["keygen", "key"], 0);
    let other = invoke(d, &["keygen", "other"], 0);
    invoke(d, &["keygen", "key"], 3);
    let run = [
        "run", "c.yaml", "src", "--save", "r", "--sign", "key", "--", "printf", "%s", GOOD,
    ];
    invoke(d, &run, 0);
    invoke(d, &run, 2);
    let verify = ["verify", "c.yaml", "src", "r", "--key", &public];
    invoke(d, &verify, 0);
    invoke(d, &["verify", "c.yaml", "src", "r", "--key", &other], 2);
    invoke(d, &["verify", "c.yaml", "src", "r"], 2);
    let mut envelope: Value = serde_json::from_slice(&fs::read(d.join("r")).unwrap()).unwrap();
    let mut changed = envelope["payload"].as_str().unwrap().to_string();
    changed.replace_range(0..1, "A");
    envelope["payload"] = json!(changed);
    fs::write(d.join("r"), envelope.to_string()).unwrap();
    assert!(invoke(d, &verify, 2).contains("signature verification failed"));
}

#[test]
fn deterministic_bundle_pins_content_and_rejects_collisions_and_traversal() {
    let tmp = workspace();
    let d = tmp.path();
    fs::copy(d.join("c.yaml"), d.join("copy.yaml")).unwrap();
    invoke(d, &["pack", "c.yaml", "copy.yaml", "--out", "bad"], 3);
    let second = include_str!("../standards/tests.yaml").replace("b001", "b002");
    fs::write(d.join("b.yaml"), second).unwrap();
    let pin = invoke(d, &["pack", "c.yaml", "b.yaml", "--out", "bundle"], 0);
    assert_eq!(
        pin,
        invoke(d, &["pack", "b.yaml", "c.yaml", "--out", "bundle2"], 0)
    );
    let install = ["install", "bundle", "--sha256", &pin, "--into", "pkg"];
    invoke(d, &install, 0);
    invoke(d, &install, 3);
    for file in ["b.yaml", "c.yaml"] {
        assert_eq!(
            fs::read(d.join(file)).unwrap(),
            fs::read(d.join("pkg").join(file)).unwrap()
        );
    }
    let bad=json!({"format":"seikika/clauses/v1","clauses":{"../escape.yaml":include_str!("../standards/tests.yaml")}}).to_string();
    fs::write(d.join("bundle"), &bad).unwrap();
    for hash in [pin, seikika_core::sha256(bad.as_bytes())] {
        invoke(
            d,
            &["install", "bundle", "--sha256", &hash, "--into", "other"],
            3,
        );
        assert!(!d.join("other").exists());
        assert!(!d.join("escape.yaml").exists());
    }
}

#[test]
fn roster_is_independent_and_does_not_accept_implicit_exemptions() {
    let tmp = workspace();
    let d = tmp.path();
    let assess = ["assess", "c.yaml", "team", "--json"];
    for invalid in [
        "{}",
        "a: {exempt: ''}",
        "a: {exempt: x, path: src}",
        "a: {path: src, receipt: r}",
        "a: {exempt: x}\na: {exempt: y}",
    ] {
        fs::write(d.join("team"), invalid).unwrap();
        invoke(d, &assess, 3);
    }
    let pin = seikika_core::sha256(include_bytes!("../standards/tests.yaml"));
    fs::write(
        d.join("team"),
        format!("a: {{exempt: {{edition: '{pin}', owner: team, scope: unit, reason: docs}}}}"),
    )
    .unwrap();
    let report: Value = serde_json::from_str(&invoke(d, &assess, 2)).unwrap();
    assert_eq!(report["rows"][0]["status"], "not_applicable");
    assert_eq!(report["rows"][0]["owner"], "team");
    assert_eq!(report["rows"][0]["scope"], "unit");
    for invalid in [
        "reason: docs",
        "owner: team, reason: docs",
        "owner: '', scope: unit, reason: docs",
    ] {
        fs::write(
            d.join("team"),
            format!("a: {{exempt: {{edition: '{pin}', {invalid}}}}}"),
        )
        .unwrap();
        invoke(d, &assess, 3);
    }
    let key = invoke(d, &["keygen", "key"], 0);
    fs::write(
        d.join("team"),
        format!(
            "a: {{path: src, key: '{key}', receipt: r}}\nb: {{path: src, key: '{key}', receipt: r}}"
        ),
    )
    .unwrap();
    invoke(
        d,
        &[
            "run", "c.yaml", "src", "--name", "a", "--save", "r", "--sign", "key", "--", "printf",
            "%s", GOOD,
        ],
        0,
    );
    let report: Value = serde_json::from_str(&invoke(d, &assess, 2)).unwrap();
    assert_eq!(report["rows"][0]["status"], "pass");
    assert_eq!(report["rows"][1]["status"], "unknown");
}

#[test]
fn capture_without_clause_and_verify_later() {
    let root = tempdir().unwrap();
    let d = root.path();
    fs::write(d.join("input"), "bill").unwrap();
    let facts = GOOD.replace("\"passed\":1", "\"passed\":0");
    invoke(
        d,
        &[
            "measure",
            "input",
            "--scope",
            "scheduled",
            "--challenge",
            "build-x",
            "--save",
            "evidence",
            "--",
            "printf",
            "%s",
            &facts,
        ],
        0,
    );
    let receipt = fs::read_to_string(d.join("evidence")).unwrap();
    assert!(!receipt.contains("status") && !receipt.contains("require"));
    fs::write(d.join("policy"), include_str!("../standards/tests.yaml")).unwrap();
    let check = |challenge: &str, code| {
        invoke(
            d,
            &[
                "verify",
                "policy",
                "input",
                "evidence",
                "--scope",
                "scheduled",
                "--challenge",
                challenge,
                "--json",
            ],
            code,
        )
    };
    assert!(check("build-x", 1).contains("expected >= 1"));
    assert!(check("build-y", 2).contains("challenge_mismatch"));
}

#[test]
fn signed_python_evidence_survives_a_change_of_consumer() {
    let root = tempdir().unwrap();
    let d = root.path();
    fs::write(d.join("policy"), include_bytes!("../trial/selection.yaml")).unwrap();
    let inventory: Value =
        serde_json::from_str(include_str!("../trial/evidence/inventory.json")).unwrap();
    let mut click = inventory["click"].clone();
    fs::write(
        d.join("click-events.json"),
        include_bytes!("../trial/evidence/click-events.json"),
    )
    .unwrap();
    fs::write(
        d.join("click-xml.json"),
        include_bytes!("../trial/evidence/click-xml.json"),
    )
    .unwrap();
    for (source, code, basis) in [
        ("click-events.json", 1, "evaluated"),
        ("click-xml.json", 2, "missing_facts"),
    ] {
        click["receipt"] = json!(source);
        fs::write(d.join("roster"), json!({"click":click}).to_string()).unwrap();
        let report: Value =
            serde_json::from_str(&invoke(d, &["assess", "policy", "roster", "--json"], code))
                .unwrap();
        assert_eq!(report["rows"][0]["basis"], basis);
    }
}

#[test]
fn changing_tool_profile_requires_fresh_evidence() {
    let t = workspace();
    let d = t.path();
    let key = invoke(d, &["keygen", "key"], 0);
    fs::write(d.join("profile"), "runner 1.0, all targets").unwrap();
    invoke(
        d,
        &[
            "measure",
            "src",
            "--profile",
            "profile",
            "--challenge",
            "unique",
            "--sign",
            "key",
            "--save",
            "r",
            "--",
            "printf",
            "%s",
            GOOD,
        ],
        0,
    );
    let check = [
        "verify",
        "c.yaml",
        "src",
        "r",
        "--key",
        &key,
        "--challenge",
        "unique",
        "--profile",
        "profile",
        "--json",
    ];
    invoke(d, &check, 0);
    fs::write(d.join("profile"), "runner 1.0, filtered").unwrap();
    let output = invoke(d, &check, 2);
    assert!(output.contains("profile_mismatch"));
    assert!(!output.contains("\"facts\""));
    invoke(d, &check[..8], 2);
}

#[test]
fn assessment_pins_bind_exact_bytes_even_when_the_decision_would_be_unchanged() {
    let tmp = workspace();
    let d = tmp.path();
    let clause = include_str!("../standards/tests.yaml");
    let edition = seikika_core::sha256(clause.as_bytes());
    let roster = format!(
        "guide: {{exempt: {{edition: '{edition}', owner: docs, scope: unit, reason: guide}}}}"
    );
    let approved = seikika_core::sha256(roster.as_bytes());
    let assess = [
        "assess",
        "c.yaml",
        "team",
        "--json",
        "--edition",
        &edition,
        "--roster-sha256",
        &approved,
    ];
    fs::write(d.join("team"), &roster).unwrap();
    let report: Value = serde_json::from_str(&invoke(d, &assess, 2)).unwrap();
    assert_eq!(report["status"], "unknown");
    assert_eq!(report["rows"][0]["status"], "not_applicable");
    fs::write(d.join("team"), format!("{roster}\n")).unwrap();
    assert!(invoke(d, &assess, 3).is_empty());
    fs::write(d.join("team"), roster).unwrap();
    fs::write(d.join("c.yaml"), format!("{clause}\n")).unwrap();
    assert!(invoke(d, &assess, 3).is_empty());
}

#[test]
fn lean_rosters_agree_with_the_offline_engine() {
    use seikika_core::{Status::*, rollup};
    let cases: Vec<(Vec<usize>, String)> =
        serde_json::from_str(include_str!("rollup.json")).unwrap();
    let states = [NotApplicable, Pass, Unknown, Fail];
    assert_eq!(cases.len(), 1 + 4 + 16 + 64);
    for (indices, expected) in cases {
        let actual = rollup(indices.iter().map(|&i| states[i]));
        assert_eq!(json!(actual), expected, "roster {indices:?}");
    }
}
