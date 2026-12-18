//! Production reader versus hand-authored, independent record producers.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

const PORTAL: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: org, owner: group:owners, seikika: "0.1"}
connectors:
  - {name: inventory, package: inventory, runtime: remote, records: [project]}
kinds:
  - name: Project
    identityFrom: [connector:inventory]
    fields: {tier: {type: integer}}
    sources: {default: [connector:inventory]}
    map:
      - from: inventory/project
        id: "'project:' + record.name"
        set: "{'tier': record.tier}"
scorecards:
  - name: quality
    kind: Project
    owner: group:owners
    levels: [gold]
    rules:
      - {name: critical, level: gold, check: "entity.tier == 1", fix: "Check tier."}
"#;
const ROW: &str = r#"{"type":"record","kind":"project","externalId":"project:api","data":{"name":"api","tier":1,"float":0.75}}"#;

fn setup(dir: &Path, data: &str) -> Value {
    fs::write(dir.join("seikika.yaml"), PORTAL).unwrap();
    let sha = Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    fs::create_dir(dir.join("parts")).unwrap();
    fs::write(dir.join(format!("parts/{sha}.ndjson")), data).unwrap();
    json!({"format":"seikika.dataset/1","issuer":"ci","scope":"team","id":"sample","portal":"org",
        "state":{"scheme":"sql","value":"inventory-1"},"createdAt":seikika_connect::hub::now(),
        "extensions":{},"requires":[],"parts":[{"source":"inventory","type":"seikika.records/1","sha256":sha}]})
}

fn replay(dir: &Path, doc: &Value, ok: bool) {
    let raw = serde_json::to_vec_pretty(doc).unwrap();
    let sha = Sha256::digest(&raw)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    fs::write(dir.join("parts/dataset.json"), raw).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .current_dir(dir)
        .args([
            "report",
            ".",
            "-o",
            "json",
            "--skip",
            "seikika,seikika-assessments",
            "--dataset",
            "parts",
            "--inputs-sha256",
            &sha,
            "--input-state",
            "sql:inventory-1",
            "--max-input-age",
            "3600",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(if ok { 0 } else { 2 }),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    if ok {
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(report["scores"]["quality"]["project:api"]["level"], "gold");
        assert!(report["sourceRevision"].is_null());
    } else {
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn understands_original_and_future_optional_metadata_but_not_new_meanings() {
    let dir = tempfile::tempdir().unwrap();
    let mut m = setup(dir.path(), ROW);
    replay(dir.path(), &m, true);
    m["extensions"]["future"] =
        json!({"detail":42, "opaque":{"$serde_json::private::RawValue":"false"}});
    replay(dir.path(), &m, true);
    m["requires"] = json!(["future"]);
    replay(dir.path(), &m, false);
    m["requires"] = json!([]);
    m["format"] = json!("seikika.dataset/2");
    replay(dir.path(), &m, false);
}

#[test]
fn strict_plan_and_unique_rows() {
    let dir = tempfile::tempdir().unwrap();
    let m = setup(dir.path(), ROW);
    for (field, bad) in [
        ("portal", json!("other")),
        ("createdAt", json!(1)),
        ("parts", json!([])),
        ("parts", json!([m["parts"][0], m["parts"][0]])),
        ("snapshot", json!(null)),
        (
            "parts",
            json!([{"type":"seikika.native/1","source":".","sha256":m["parts"][0]["sha256"]}]),
        ),
    ] {
        let mut trial = m.clone();
        trial[field] = bad;
        replay(dir.path(), &trial, false);
    }
    for data in [
        format!("{ROW}\n{ROW}"),
        ROW.replace("\"tier\":1", "\"tier\":2,\"tier\":1"),
        ROW.replace("project\"", "other\""),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        replay(tmp.path(), &setup(tmp.path(), &data), false);
    }
}

#[test]
fn record_only_files_cannot_speak_for_builtin_sources() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = setup(dir.path(), ROW);
    for name in ["builtin:runner", "builtin:workspace", "builtin:federation"] {
        let portal = PORTAL.replace(
            "package: inventory, runtime: remote",
            &format!("package: {name}, runtime: in-image"),
        );
        fs::write(dir.path().join("seikika.yaml"), portal).unwrap();
        replay(dir.path(), &manifest, false);
    }
}
