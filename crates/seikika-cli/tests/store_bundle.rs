//! Exercise the pinned, read-only store path and remove the adapter before replay.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const PORTAL: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: org, owner: group:owners, seikika: "0.1"}
connectors:
  - {name: inventory, package: inventory, runtime: remote, records: [project]}
kinds:
  - name: Project
    identityFrom: [connector:inventory]
    fields: {tier: {type: integer}}
    sources: {default: [connector:inventory], fields: {tier: [native]}}
    map:
      - from: inventory/project
        id: "'project:' + record.name"
        set: "{}"
scorecards:
  - name: quality
    kind: Project
    owner: group:owners
    levels: [gold]
    rules:
      - {name: critical, level: gold, check: "entity.tier == 1", fix: "Check tier."}
"#;

const ADAPTER: &str = r#"
import json, sys
done=False
mode=sys.argv[1]
for line in sys.stdin:
    op=json.loads(line)["op"]
    with open("operations","a") as f:
        print(op,file=f)
    if op=="hello":
        answer={"protocol":1}
    elif op=="epoch":
        answer={"epoch":"replaced" if done and mode=="reset" else "db-a"}
    elif op=="version":
        answer={"version":8 if done and mode=="advance" else 7}
    elif op=="snapshot":
        done=True
        row={"connector":"inventory","kind":"project","externalId":"project:api","data":{"name":"api"}}
        native={"entity":"project:api","field":"tier","value":1,"revision":3,"author":"user:alice"}
        if mode=="future":
            row["observedAt"]="2099-09-25T12:00:00Z"
        if mode=="zero":
            native["revision"]=0
        if mode=="child":
            native["value"]=2
        answer={"version":6 if mode=="stale" else 7,"records":[row],"native":[native]}
    else:
        raise AssertionError(op)
    print(json.dumps(answer),flush=True)
"#;

fn setup(root: &Path, mode: &str) -> String {
    fs::write(root.join("seikika.yaml"), PORTAL).unwrap();
    fs::write(root.join("adapter.py"), ADAPTER).unwrap();
    json!({"command":["python3","adapter.py",mode,"operator-token"],"epoch":"db-a","version":7})
        .to_string()
}

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .current_dir(root)
        .env("SEIKIKA_CONNECTORS_DIR", root)
        .env_remove("SEIKIKA_INTERNAL_SELF_PLAN")
        .env_remove("SEIKIKA_INTERNAL_SELF_SHA256")
        .env_remove("SEIKIKA_INTERNAL_SELF_CAPTURE")
        .env_remove("SEIKIKA_CONNECTOR_CONFIG_OVERRIDES")
        .args([
            "report",
            ".",
            "-o",
            if args.contains(&"--tree") {
                "snapshot"
            } else {
                "json"
            },
            "--input-state",
            "sql:deployment",
        ])
        .args(args)
        .output()
        .unwrap()
}

fn capture(root: &Path, config: &str) -> Output {
    fs::write(root.join("stores.json"), config).unwrap();
    run(
        root,
        &[
            "--capture-inputs",
            "bundle.json",
            "--input-stores",
            "stores.json",
        ],
    )
}

fn report(output: Output) -> Value {
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn reads_one_pinned_store_and_replays_offline() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let config = setup(root, "stable");
    let original = report(capture(root, &format!(r#"{{".":{config}}}"#)));
    let operations = fs::read_to_string(root.join("operations")).unwrap();
    assert_eq!(
        operations.lines().collect::<Vec<_>>(),
        ["hello", "epoch", "version", "snapshot", "version", "epoch"]
    );
    let bytes = fs::read(root.join("bundle.json")).unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(!text.contains("operator-token") && !text.contains("adapter.py"));
    assert!(text.contains("db-a") && text.contains("user:alice"));
    for path in ["adapter.py", "operations", "stores.json"] {
        fs::remove_file(root.join(path)).unwrap();
    }
    let digest = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let replay = report(run(
        root,
        &[
            "--replay-inputs",
            "bundle.json",
            "--inputs-sha256",
            &digest,
            "--max-input-age",
            "3600",
        ],
    ));
    assert_eq!(
        original["scores"]["quality"]["project:api"]["rules"]["critical"],
        "pass"
    );
    assert_eq!(replay["scores"], original["scores"]);
    assert!(!root.join("operations").exists());
}

#[test]
fn refuses_reset_advance_and_stale_snapshot() {
    for mode in ["reset", "advance", "stale", "zero", "future"] {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let config = setup(root, mode);
        let output = capture(root, &format!(r#"{{".":{config}}}"#));
        assert_eq!(output.status.code(), Some(2), "{mode} {output:?}");
        assert!(
            fs::read_to_string(root.join("operations"))
                .unwrap()
                .contains("snapshot")
        );
        assert!(!root.join("bundle.json").exists());
    }
}

#[test]
fn rejects_a_malformed_map_before_any_adapter_runs() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let spec = setup(root, "stable");
    for config in [
        "{}".into(),
        format!(r#"{{".":{spec},"./unknown":{spec}}}"#),
        format!(r#"{{".":{spec},"\u002e":{spec}}}"#),
        format!(r#"{{".":{spec}}}"#).replace(r#""version":7"#, r#""version":6,"version":7"#),
        format!(r#"{{".":{spec}}}"#).replace("db-a", ""),
        r#"{".":[["python3","adapter.py","stable"],"db-a",7]}"#.into(),
    ] {
        let output = capture(root, &config);
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(!root.join("operations").exists(), "{config}");
        assert!(!root.join("bundle.json").exists());
    }
}

#[test]
fn mismatched_store_pins_stop_before_the_snapshot() {
    for (key, value) in [("epoch", json!("different")), ("version", json!(6))] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut spec: Value = serde_json::from_str(&setup(root, "stable")).unwrap();
        spec[key] = value;
        let output = capture(root, &json!({".":spec}).to_string());
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(
            !fs::read_to_string(root.join("operations"))
                .unwrap()
                .contains("snapshot")
        );
        assert!(!root.join("bundle.json").exists());
    }
}

#[test]
fn same_named_portals_use_independent_component_bindings() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let parent = setup(root, "stable");
    let child = setup(root, "child");
    fs::create_dir(root.join("app")).unwrap();
    fs::write(root.join("app/seikika.yaml"), PORTAL).unwrap();
    let edge = "federation: {components: {billing: {directory: app, portal: seikika.yaml}}}";
    fs::write(root.join("seikika.yaml"), format!("{PORTAL}{edge}")).unwrap();
    let config = format!(r#"{{".":{parent},"./billing":{child}}}"#);
    fs::write(root.join("stores.json"), config).unwrap();
    let tree = report(run(
        root,
        &[
            "--tree",
            "--capture-inputs",
            "bundle.json",
            "--input-stores",
            "stores.json",
        ],
    ));
    assert_eq!(
        tree["scores"]["quality"]["project:api"]["rules"]["critical"],
        "pass"
    );
    let billing = &tree["children"][0]["report"];
    assert_eq!(
        billing["scores"]["quality"]["project:api"]["rules"]["critical"],
        "fail"
    );
}
