//! Keep the original v1 plan outside the dataset. A retained CLI can consume
//! the exact relayed bytes directly using its existing observation interface.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const CLI: &str = env!("CARGO_BIN_EXE_seikika");
const PORTAL: &str = r#"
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
      - from: tests/crate
        id: "'crate:' + record.name"
        set: "{'hits': observedAt == null ? record.hits : 0}"
scorecards:
  - name: quality
    kind: Crate
    owner: group:owners
    levels: [gold]
    rules:
      - {name: covered, level: gold, check: "entity.hits >= 2", fix: "Cover code."}
"#;

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn setup() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("seikika.yaml"), PORTAL).unwrap();
    let now = seikika_connect::hub::now();
    let packet = json!({
        "format":"seikika.observations/1","scope":"team","portal":"example",
        "state":{"scheme":"tree","value":"rev"},"connector":"tests","issuer":"ci",
        "id":"capture-1","attempt":"run-15","observed":now,"task":"a".repeat(64),
        "artifact":"b".repeat(64),"procedure":"coverage.v1",
        "requires":[],"extensions":{"future":{"hints":[false,null,42]}},
        "records":[{"kind":"crate","externalId":"crate:core","observed":now,
                    "data":{"hits":2,"name":"core"}}]
    });
    // Preserve whitespace and future optional metadata across the entire relay.
    let bytes = format!(" {packet:#}\n").into_bytes();
    let pin = digest(&bytes);
    let plan = json!({
        "format":"seikika.plan/1","scope":"team","portal":"example",
        "state":{"scheme":"tree","value":"rev"},
        "sources":[{
            "connector":"tests","issuer":"ci","task":"a".repeat(64),
            "procedure":"coverage.v1","maxAgeSeconds":3600,
            "expected":{"crate":["crate:core"]},"fields":{"hits":"integer"},"sha256":pin,
            "definition":"4c682a84efbe134ccdeae7f94357eef9aefb0a818253f2bbb61e0767118e09f2"
        }]
    });
    fs::write(root.join(format!("{pin}.json")), bytes).unwrap();
    fs::write(root.join("plan.json"), plan.to_string()).unwrap();
    dir
}

fn report(root: &Path, cli: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(cli);
    cmd.current_dir(root)
        .args([
            "report",
            ".",
            "-o",
            "json",
            "--skip",
            "seikika,seikika-assessments",
        ])
        .env("SEIKIKA_CONNECTORS_DIR", root.join("unavailable"))
        .env_remove("SEIKIKA_INTERNAL_SELF_PLAN")
        .env_remove("SEIKIKA_INTERNAL_SELF_SHA256")
        .env_remove("SEIKIKA_INTERNAL_SELF_CAPTURE")
        .env_remove("SEIKIKA_CONNECTOR_CONFIG_OVERRIDES");
    cmd
}

fn legacy(root: &Path, plan_path: &str) -> Output {
    let cli = std::env::var_os("SEIKIKA_COMPAT_CLI").unwrap_or_else(|| CLI.into());
    report(root, cli)
        .args([
            "--observations",
            plan_path,
            "--observation-state",
            "tree:rev",
        ])
        .output()
        .unwrap()
}

fn export(root: &Path) -> Output {
    report(root, CLI)
        .args([
            "--export-dataset",
            "export",
            "--input-state",
            "tree:rev",
            "--dataset-plan",
            "plan.json",
            "--dataset-id",
            "run-15",
            "--dataset-scope",
            "team",
            "--dataset-issuer",
            "ci",
        ])
        .output()
        .unwrap()
}

fn replay(root: &Path) -> Command {
    let mut cmd = report(root, CLI);
    let pin = digest(&fs::read(root.join("export/dataset.json")).unwrap());
    cmd.args([
        "--dataset",
        "export",
        "--inputs-sha256",
        &pin,
        "--input-state",
        "tree:rev",
        "--max-input-age",
        "3600",
    ]);
    cmd
}

fn scores(out: Output) -> Value {
    assert!(out.status.success(), "{out:?}");
    serde_json::from_slice::<Value>(&out.stdout).unwrap()["scores"].take()
}

fn refused(out: Output) {
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
}

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn v1_reader_can_reuse_exact_packet_bytes_before_and_after_dataset_relay() {
    let dir = setup();
    let root = dir.path();
    let before = scores(legacy(root, "plan.json"));
    assert_eq!(before["quality"]["crate:core"]["rules"]["covered"], "pass");
    assert_eq!(scores(export(root)), before);
    let manifest = read(&root.join("export/dataset.json"));
    let parts = manifest["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0]["type"], "seikika.observations/1");
    assert_eq!(parts[0]["source"], "tests");
    let name = format!("{}.json", parts[0]["sha256"].as_str().unwrap());
    let original = root.join(&name);
    let relayed = root.join("export").join(&name);
    assert_eq!(fs::read(&original).unwrap(), fs::read(relayed).unwrap());
    fs::remove_file(original).unwrap();
    let mut cmd = replay(root);
    cmd.args(["--dataset-plan", "plan.json"]);
    assert_eq!(scores(cmd.output().unwrap()), before);
    // A plan travels via a trusted channel. Only the legacy reader needs its
    // own copy beside the packets, so it can resolve <sha256>.json locally.
    assert!(!root.join("export/plan.json").exists());
    fs::copy(root.join("plan.json"), root.join("export/plan.json")).unwrap();
    assert_eq!(scores(legacy(root, "export/plan.json")), before);
}

#[test]
fn a_trusted_plan_still_controls_policy_timestamps_and_admission() {
    let dir = setup();
    let root = dir.path();
    scores(export(root));
    refused(replay(root).output().unwrap());
    let file = root.join("plan.json");
    let mut plan = read(&file);
    plan["sources"][0]["timestamped"] = json!(true);
    let read_with = |plan: &Value| {
        fs::write(&file, plan.to_string()).unwrap();
        replay(root)
            .args(["--dataset-plan", "plan.json"])
            .output()
            .unwrap()
    };
    let with_time = scores(read_with(&plan));
    assert_eq!(
        with_time["quality"]["crate:core"]["rules"]["covered"],
        "fail"
    );
    for (key, bad) in [
        ("sha256", json!("0".repeat(64))),
        ("definition", json!("0".repeat(64))),
        ("issuer", json!("foreign")),
        ("expected", json!({"crate":["crate:core","crate:missing"]})),
        ("fields", json!({"hits":"string"})),
    ] {
        let mut wrong = plan.clone();
        wrong["sources"][0][key] = bad;
        refused(read_with(&wrong));
    }
    plan["scope"] = json!("another-team");
    refused(read_with(&plan));
}

#[test]
fn required_future_semantics_stop_export_even_with_a_matching_packet_pin() {
    let dir = setup();
    let root = dir.path();
    let file = root.join("plan.json");
    let mut plan = read(&file);
    let pin = plan["sources"][0]["sha256"].as_str().unwrap();
    let mut packet = read(&root.join(format!("{pin}.json")));
    packet["requires"] = json!(["future"]);
    let bytes = packet.to_string();
    let pin = digest(bytes.as_bytes());
    plan["sources"][0]["sha256"] = json!(pin);
    fs::write(root.join(format!("{pin}.json")), bytes).unwrap();
    fs::write(&file, plan.to_string()).unwrap();
    for output in [legacy(root, "plan.json"), export(root)] {
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("unsupported required observation"),
            "{output:?}"
        );
        refused(output);
    }
    assert!(!root.join("export/dataset.json").exists());
}

#[test]
fn an_approved_manifest_does_not_replace_the_operator_packet_pins() {
    let dir = setup();
    let root = dir.path();
    scores(export(root));
    let replay_with_plan = || {
        replay(root)
            .args(["--dataset-plan", "plan.json"])
            .output()
            .unwrap()
    };
    let file = root.join("export/dataset.json");
    let manifest = read(&file);
    for (field, other) in [("scope", "foreign"), ("issuer", "untrusted")] {
        let mut changed = manifest.clone();
        changed[field] = json!(other);
        fs::write(&file, changed.to_string()).unwrap();
        refused(replay_with_plan());
    }

    // Give the dataset a fresh, structurally valid but different packet.
    // Both manifest and part hashes now agree. The external plan still
    // requires the original packet, even though it remains on disk nearby.
    let mut changed = manifest;
    let pin = changed["parts"][0]["sha256"].as_str().unwrap();
    let mut row = read(&root.join(format!("{pin}.json")));
    row["id"] = json!("unexpected");
    row["records"][0]["data"]["hits"] = json!(0);
    let bytes = row.to_string();
    let new_pin = digest(bytes.as_bytes());
    fs::write(root.join(format!("export/{new_pin}.json")), bytes).unwrap();
    changed["parts"][0]["sha256"] = json!(new_pin);
    fs::write(file, changed.to_string()).unwrap();
    let result = replay_with_plan();
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("observation digest mismatch"),
        "{result:?}"
    );
    refused(result);
}

#[test]
fn packet_files_survive_output_aliases_even_on_an_early_error() {
    let dir = setup();
    let root = dir.path();
    let pin = read(&root.join("plan.json"))["sources"][0]["sha256"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = root.join(format!("{pin}.json"));
    let bytes = fs::read(&path).unwrap();
    for (output, state) in [
        ("--verdict", "tree:bad"),
        ("--out", "tree:rev"),
        ("--html", "tree:rev"),
    ] {
        let out = report(root, CLI)
            .args([
                "--export-dataset",
                "export",
                "--input-state",
                state,
                "--dataset-plan",
                "plan.json",
                "--dataset-id",
                "run-15",
                "--dataset-scope",
                "team",
                "--dataset-issuer",
                "ci",
                output,
            ])
            .arg(&path)
            .output()
            .unwrap();
        refused(out);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert!(!root.join("export").exists());
    }
}
