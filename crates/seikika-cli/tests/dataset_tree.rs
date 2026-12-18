//! Exercise public dataset admission at the CLI boundary. The reader loses its
//! source data before replay, and every modified child gets a fresh parent pin.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PORTAL: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: example, owner: group:owners, seikika: "0.1"}
connectors:
  - {name: inventory, package: inventory, runtime: remote, records: [project]}
kinds:
  - name: Project
    identityFrom: [connector:inventory]
    fields: {hash: {type: string}, tier: {type: integer}, notes: {type: string, facet: security}}
    sources: {default: [connector:inventory], fields: {tier: [native]}}
    map:
      - from: inventory/project
        id: "'project:' + record.name"
        set: "{'hash': record.hash, 'notes': record.notes}"
rubrics:
  - name: project-review
    kind: Project
    criteria: [{name: useful, question: Is it useful?}]
"#;

const TREE: &str = "federation: {components: {sales: {directory: service, portal: seikika.yaml}}}";
const LEAF: &str = r#"federation:
  reportSources:
    partner: {title: Partner, audience: public, path: public.json}
    staff: {title: Staff, path: internal.json}
"#;

fn prepare(root: &Path) {
    fs::create_dir(root.join(".git")).unwrap();
    for (path, tier, extra) in [("portal", 1, TREE), ("portal/service", 2, LEAF)] {
        let dir = root.join(path);
        fs::create_dir_all(dir.join("fixtures")).unwrap();
        fs::write(dir.join("seikika.yaml"), format!("{PORTAL}{extra}")).unwrap();
        let row = json!({
            "type":"record","kind":"project","externalId":"project:a",
            "observed_at":"2020-11-05T09:00:00Z",
            "data":{"name":"a","hash":"0123456789ab","notes":"withheld-canary"}
        });
        fs::write(dir.join("fixtures/inventory.ndjson"), row.to_string()).unwrap();
        let native = json!([{"entity":"project:a","field":"tier","value":tier,"revision":3}]);
        fs::write(dir.join("fixtures/native.json"), native.to_string()).unwrap();
    }
    for (file, title) in [("public", "Partner"), ("internal", "staff-canary")] {
        let body = json!({"portal":title,"catalog":{},"scorecards":{},"scores":{}});
        fs::write(
            root.join(format!("portal/service/{file}.json")),
            body.to_string(),
        )
        .unwrap();
    }
    fs::create_dir(root.join("portal/assessments")).unwrap();
    fs::write(root.join("notes.md"), "No tests yet.").unwrap();
    fs::write(
        root.join("portal/assessments/review.yaml"),
        r#"apiVersion: seikika.com/assessment/v1
entity: project:a
rubric: project-review
subjectHash: "0123456789ab"
assessor: {kind: agent, name: reviewer}
at: "2026-11-20"
verdicts:
  - criterion: useful
    verdict: fail
    reason: No tests yet.
    quotes: [{path: notes.md, line: 1, text: "No tests yet."}]
"#,
    )
    .unwrap();
}

fn cli(root: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_seikika"));
    cmd.current_dir(root)
        .env("SEIKIKA_CONNECTORS_DIR", root.join("missing"))
        .env_remove("SEIKIKA_INTERNAL_SELF_PLAN")
        .env_remove("SEIKIKA_INTERNAL_SELF_SHA256")
        .env_remove("SEIKIKA_INTERNAL_SELF_CAPTURE")
        .env_remove("SEIKIKA_CONNECTOR_CONFIG_OVERRIDES")
        .args(args)
        .args(["--fixtures", "--input-state", "tree:abc"]);
    cmd
}

fn ok(cmd: &mut Command) -> Value {
    let result = cmd.output().unwrap();
    assert!(result.status.success(), "{result:?}");
    serde_json::from_slice(&result.stdout).unwrap()
}

fn refused(cmd: &mut Command) {
    let result = cmd.output().unwrap();
    assert_eq!(result.status.code(), Some(2), "{result:?}");
    assert!(result.stdout.is_empty(), "{result:?}");
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn capture(root: &Path) -> Command {
    let mut cmd = cli(root, &["report", "portal", "--tree"]);
    cmd.args([
        "--export-dataset",
        "data",
        "--dataset-scope",
        "company",
        "--dataset-issuer",
        "ci",
        "--dataset-id",
        "run-1",
    ]);
    cmd
}

fn replay(root: &Path, pin: &str, args: &[&str]) -> Command {
    let mut cmd = cli(root, args);
    cmd.args([
        "--dataset",
        "data",
        "--inputs-sha256",
        pin,
        "--max-input-age",
        "3600",
    ]);
    cmd
}

const REPORT: &[&str] = &["report", "portal", "--tree"];
const CHECK: &[&str] = &[
    "assess",
    "check",
    "portal",
    "--queue",
    "--with-briefs",
    "-o",
    "json",
];
const BRIEF: &[&str] = &[
    "assess",
    "brief",
    "project:a",
    "--portal",
    "portal",
    "-o",
    "json",
];
const DATASET: &str = "seikika.dataset/1";
const MANIFEST: &str = "data/dataset.json";

fn load(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn part<'a>(manifest: &'a Value, kind: &str, source: &str) -> &'a Value {
    manifest["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["type"] == kind && p["source"] == source)
        .unwrap()
}

fn artifact(root: &Path, descriptor: &Value, ext: &str) -> PathBuf {
    root.join(format!(
        "data/{}.{ext}",
        descriptor["sha256"].as_str().unwrap()
    ))
}

fn child(root: &Path) -> Value {
    load(&artifact(
        root,
        part(&load(&root.join(MANIFEST)), DATASET, "sales"),
        "json",
    ))
}

// A new version of the child must reach validation through a correct digest chain.
fn pin_child(root: &Path, sales: &Value) -> String {
    let mut manifest = load(&root.join(MANIFEST));
    let descriptor = manifest["parts"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|p| p["type"] == DATASET)
        .unwrap();
    let bytes = serde_json::to_vec_pretty(sales).unwrap();
    descriptor["sha256"] = json!(digest(&bytes));
    fs::write(artifact(root, descriptor, "json"), bytes).unwrap();
    let root_bytes = serde_json::to_vec(&manifest).unwrap();
    fs::write(root.join(MANIFEST), &root_bytes).unwrap();
    digest(&root_bytes)
}

#[test]
fn same_named_portals_replay_distinct_native_values_receipts_and_review_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    prepare(root);
    let first = ok(&mut capture(root));
    let manifest = load(&root.join(MANIFEST));
    assert_eq!(manifest["format"], DATASET);
    assert_eq!(manifest["id"], "run-1");
    let pin = digest(&fs::read(root.join(MANIFEST)).unwrap());
    let sales = child(root);
    // These pins came from the declarations and report source in the
    // pre-dataset CLI. Catch both sides drifting to a new hash together.
    assert_eq!(
        manifest["snapshot"]["definition"],
        "3f3329079ad988a4652825a18440bef46e6e58d6c769b5d8514534aaaddf74ac"
    );
    assert_eq!(
        sales["snapshot"]["definition"],
        "2c3dd21b491ad07431a4e9c0ef6e80eb5e1a0e4466a22505c3b2775e5580c19f"
    );
    let native = load(&artifact(
        root,
        part(&sales, "seikika.native/1", "."),
        "ndjson",
    ));
    assert_eq!(native["revision"], 3);
    let published = load(&artifact(
        root,
        part(&sales, "seikika.publications/1", "."),
        "json",
    ));
    assert_eq!(published["reports"].as_array().unwrap().len(), 1);
    assert_eq!(published["reports"][0]["source"], "partner");
    assert_eq!(
        published["reports"][0]["binding"],
        "7a99722e0b4a59e33e057878275db2a6b6e3e16377254696a8f091f26f8eaf4f"
    );
    assert!(!published.to_string().contains("staff-canary"));
    let reviews = load(&artifact(
        root,
        part(&manifest, "seikika.assessments/1", "."),
        "json",
    ));
    assert_eq!(reviews["documents"][0]["document"]["entity"], "project:a");

    for path in ["fixtures", "service/fixtures", "assessments"] {
        fs::remove_dir_all(root.join("portal").join(path)).unwrap();
    }
    fs::remove_file(root.join("notes.md")).unwrap();
    for path in ["service/public.json", "service/internal.json"] {
        fs::remove_file(root.join("portal").join(path)).unwrap();
    }
    let again = ok(&mut replay(root, &pin, REPORT));
    for tree in [&first, &again] {
        assert!(!tree.to_string().contains("withheld-canary"));
        assert_eq!(tree["entities"]["project:a"]["fields"]["tier"], 1);
        let team = &tree["children"][0]["report"];
        assert_eq!(team["publication"]["asOf"], "2020-11-05T09:00:00Z");
        assert_eq!(team["entities"]["project:a"]["fields"]["tier"], 2);
        assert_eq!(team["children"][0]["report"]["portal"], "Partner");
    }
    let queue = ok(&mut replay(root, &pin, CHECK));
    assert_eq!(queue["queue"][0]["state"], "fresh");
    assert_eq!(queue["queue"][0]["verdict"], "fail");
    let brief = ok(&mut replay(root, &pin, BRIEF));
    assert_eq!(brief["openFindings"]["useful"], "2026-11-20");
}

#[test]
fn future_optional_child_metadata_is_opaque_but_new_semantics_stop_all_consumers() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    prepare(root);
    let original = ok(&mut capture(root));
    let mut sales = child(root);
    sales["extensions"]["future"] = json!({"units":"extra","enabled":false});
    let pin = pin_child(root, &sales);
    let again = ok(&mut replay(root, &pin, REPORT));
    let before = &original["children"][0]["report"];
    let after = &again["children"][0]["report"];
    assert_eq!(before["entities"], after["entities"]);
    assert_eq!(
        before["children"][0]["report"],
        after["children"][0]["report"]
    );
    let check = ok(&mut replay(root, &pin, CHECK));
    assert_eq!(check["queue"][0]["entity"], "project:a");
    assert_eq!(child(root), sales);
    let mut required = sales.clone();
    required["requires"] = json!(["future"]);
    let mut unknown = sales.clone();
    unknown["format"] = json!("seikika.dataset/2");
    let mut extra = sales.clone();
    extra["parts"][0]["type"] = json!("seikika.unknown/1");
    let mut wrong = sales.clone();
    wrong["portal"] = json!("different");
    let mut issuer = sales.clone();
    issuer["issuer"] = json!("vendor");
    let mut state = sales.clone();
    state["state"]["value"] = json!("unrelated");
    let mut incomplete = sales.clone();
    incomplete["parts"]
        .as_array_mut()
        .unwrap()
        .retain(|p| p["source"] != "inventory");
    let mut duplicate = sales;
    let again = duplicate["parts"][0].clone();
    duplicate["parts"].as_array_mut().unwrap().push(again);
    for bad in [
        required, unknown, extra, wrong, issuer, state, incomplete, duplicate,
    ] {
        let pin = pin_child(root, &bad);
        refused(&mut replay(root, &pin, REPORT));
        refused(&mut replay(root, &pin, CHECK));
    }
}

#[test]
fn every_part_is_pinned_and_descendant_declarations_are_bound() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    prepare(root);
    ok(&mut capture(root));
    let pin = digest(&fs::read(root.join(MANIFEST)).unwrap());
    refused(&mut replay(root, &"0".repeat(64), REPORT));
    let path = artifact(root, part(&child(root), "seikika.native/1", "."), "ndjson");
    let bytes = fs::read(&path).unwrap();
    let mut changed = bytes.clone();
    changed.push(b' ');
    fs::write(&path, changed).unwrap();
    refused(&mut replay(root, &pin, REPORT));
    refused(&mut replay(root, &pin, BRIEF));
    fs::write(&path, bytes).unwrap();
    let good = ok(&mut replay(root, &pin, REPORT));
    assert_eq!(good["children"][0]["key"], "sales");
    fs::write(
        root.join("portal/service/seikika.yaml"),
        format!("{PORTAL}{LEAF}\n# changed\n"),
    )
    .unwrap();
    refused(&mut replay(root, &pin, REPORT));
    refused(&mut replay(root, &pin, CHECK));
}

#[test]
fn protected_paths_include_manifest_parts_even_on_early_error() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    prepare(root);
    ok(&mut capture(root));
    let manifest = fs::read(root.join(MANIFEST)).unwrap();
    let pin = digest(&manifest);
    let part = artifact(root, part(&child(root), "seikika.native/1", "."), "ndjson");
    let bytes = fs::read(&part).unwrap();
    refused(&mut capture(root));
    refused(replay(root, &pin, REPORT).args(["--html", MANIFEST]));
    refused(replay(root, &pin, REPORT).args(["-o", "web", "--out", "data/site"]));
    for hash in [&pin, &"0".repeat(64)] {
        refused(replay(root, hash, REPORT).arg("--verdict").arg(&part));
        refused(replay(root, hash, CHECK).arg("--run-manifest").arg(&part));
    }
    assert_eq!(fs::read(root.join(MANIFEST)).unwrap(), manifest);
    assert_eq!(fs::read(part).unwrap(), bytes);
    assert!(!root.join("data/site").exists());
}

#[test]
fn repinning_a_child_cannot_expand_its_audience_or_rollback_its_receipt_clock() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    prepare(root);
    ok(&mut capture(root));
    let mut sales = child(root);
    let descriptor = part(&sales, "seikika.publications/1", ".");
    let published = load(&artifact(root, descriptor, "json"));
    for (field, bad) in [
        ("source", json!("staff")),
        ("binding", json!("0".repeat(64))),
        ("confirmedAt", json!(1)),
        ("acceptedAt", json!(1_000_000_000_000u64)),
    ] {
        let mut forged = published.clone();
        forged["reports"][0][field] = bad;
        let bytes = serde_json::to_vec(&forged).unwrap();
        let descriptor = sales["parts"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|p| p["type"] == "seikika.publications/1")
            .unwrap();
        descriptor["sha256"] = json!(digest(&bytes));
        fs::write(artifact(root, descriptor, "json"), bytes).unwrap();
        let pin = pin_child(root, &sales);
        refused(&mut replay(root, &pin, REPORT));
    }
}

#[cfg(unix)]
#[test]
fn a_valid_digest_never_follows_a_link_outside_the_dataset() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    prepare(root);
    ok(&mut capture(root));
    let pin = digest(&fs::read(root.join(MANIFEST)).unwrap());
    let path = artifact(root, part(&child(root), "seikika.native/1", "."), "ndjson");
    fs::rename(&path, root.join("external")).unwrap();
    std::os::unix::fs::symlink("../external", &path).unwrap();
    refused(&mut replay(root, &pin, REPORT));
    refused(&mut replay(root, &pin, CHECK));
}

#[test]
fn a_private_record_deeper_than_the_wire_limit_cannot_publish_an_unreadable_export() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    prepare(root);
    let path = root.join("portal/service/fixtures/inventory.ndjson");
    let mut row = load(&path);
    let mut nested = json!(1);
    for _ in 0..70 {
        nested = Value::Array(vec![nested]);
    }
    row["data"]["extra"] = nested;
    fs::write(path, row.to_string()).unwrap();
    let control = ok(cli(root, REPORT).args(["--capture-inputs", "private"]));
    assert_eq!(control["children"][0]["key"], "sales");
    refused(&mut capture(root));
    assert!(!root.join(MANIFEST).exists());
}
