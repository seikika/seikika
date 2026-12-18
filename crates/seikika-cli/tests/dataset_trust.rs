//! Cross-issuer reads at the CLI. Only these test fixtures manufacture their
//! own operator policy and approval from the bytes under test.
use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use seikika_connect::hub::now;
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
"#;
const ROW: &str = r#"{"type":"record","kind":"project","externalId":"project:api","data":{"name":"api","tier":1}}"#;
const ROOT: &str = "declared:example.org/ci";
const CHILD: &str = "declared:example.org/sales";
const READER: &str = "declared:example.org/reader";
const MANIFEST: &str = "data/dataset.json";
const GRANTS: &str = "grants.json";

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

fn policy() -> Value {
    json!({"format":"seikika.dataset-grants/1","reader":READER,
        "revokedKeys":[],"grants":{},"attestations":{}})
}

// The producer signs the original bytes' digest. Format independently of
// the Rust reader to catch changes to order, framing and whitespace.
fn authorize(p: &mut Value, path: &str, bytes: &[u8]) {
    let (publisher, route, seed) = if path == "." {
        (ROOT, "[]".to_owned(), 1)
    } else {
        (CHILD, format!(r#"["{ROOT}"]"#), 2)
    };
    let key = Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap();
    let public = hex(key.public_key().as_ref());
    let digest = sha(bytes);
    let expires = now() + 900;
    let msg = format!(
        r#"["seikika.dataset-attestation/1","{digest}","{path}","{publisher}","{READER}",{route},{expires}]"#
    );
    let m: Value = serde_json::from_slice(bytes).unwrap();
    let mut pins = json!({});
    for part in m["parts"].as_array().unwrap() {
        let source = part["source"].as_str().unwrap();
        let kind = part["type"].as_str().unwrap();
        if source != "inventory" && kind != "seikika.dataset/1" {
            pins[kind][source] = part["sha256"].clone();
        }
    }
    let state = if path == "." {
        "tree:a"
    } else {
        "sql:sales-15"
    };
    p["grants"][path] = json!({
        "publisher":publisher, "key":format!("ed25519:{public}"),
        "issuer": m["issuer"], "scope":m["scope"], "state":state,
        "expiresAt":expires, "pins":pins, "records":{
            "inventory":{"project":{"project:api":{"fields":["name","tier"], "fixed":{"name":"api"}}}}
        }
    });
    p["attestations"][path] = json!({
        "signature":hex(key.sign(msg.as_bytes()).as_ref()),"expiresAt":expires
    });
}

fn report(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_seikika"));
    cmd.current_dir(root)
        .env_remove("SEIKIKA_INTERNAL_SELF_PLAN")
        .env_remove("SEIKIKA_INTERNAL_SELF_SHA256")
        .env_remove("SEIKIKA_INTERNAL_SELF_CAPTURE")
        .env_remove("SEIKIKA_CONNECTOR_CONFIG_OVERRIDES")
        .args(["report", "portal", "--input-state", "tree:a"]);
    cmd
}

fn replay(root: &Path, pin: &str, tree: bool) -> Command {
    let mut cmd = report(root);
    if tree {
        cmd.args(["-o", "snapshot", "--tree", "--fixtures"]);
    } else {
        cmd.args(["-o", "json", "--skip", "seikika,seikika-assessments"]);
    }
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

fn granted(root: &Path, pin: &str, tree: bool, p: &Value) -> Command {
    fs::write(root.join(GRANTS), p.to_string()).unwrap();
    let mut cmd = replay(root, pin, tree);
    cmd.args(["--dataset-grants", GRANTS]);
    cmd
}

fn refused(cmd: &mut Command) {
    let out = cmd.output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
}

fn accepted(cmd: &mut Command) -> Value {
    let out = cmd.output().unwrap();
    assert!(out.status.success(), "{out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

fn tree(root: &Path) -> (Value, String, Value) {
    fs::create_dir(root.join(".git")).unwrap();
    let federation =
        "federation: {components: {sales: {directory: service, portal: seikika.yaml}}}";
    for (name, extra) in [("portal", federation), ("portal/service", "")] {
        let dir = root.join(name);
        fs::create_dir_all(dir.join("fixtures")).unwrap();
        fs::write(dir.join("seikika.yaml"), format!("{PORTAL}{extra}")).unwrap();
        fs::write(dir.join("fixtures/inventory.ndjson"), ROW).unwrap();
    }
    let expected = accepted(report(root).args([
        "-o",
        "snapshot",
        "--tree",
        "--fixtures",
        "--export-dataset",
        "data",
        "--dataset-issuer",
        "ci",
        "--dataset-scope",
        "org",
        "--dataset-id",
        "build-23",
    ]));
    let load = |path| serde_json::from_slice::<Value>(&fs::read(path).unwrap()).unwrap();
    let mut parent = load(root.join(MANIFEST));
    let child = parent["parts"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|p| p["type"] == "seikika.dataset/1")
        .unwrap();
    let original = child["sha256"].as_str().unwrap();
    let mut sales = load(root.join(format!("data/{original}.json")));
    sales["issuer"] = json!("sales");
    sales["scope"] = json!("team");
    sales["state"] = json!({"scheme":"sql","value":"sales-15"});
    let raw = serde_json::to_vec_pretty(&sales).unwrap();
    let digest = sha(&raw);
    fs::write(root.join(format!("data/{digest}.json")), &raw).unwrap();
    child["sha256"] = json!(digest);
    let bytes = serde_json::to_vec_pretty(&parent).unwrap();
    fs::write(root.join(MANIFEST), &bytes).unwrap();
    let mut p = policy();
    authorize(&mut p, ".", &bytes);
    authorize(&mut p, "./sales", &raw);
    (expected, sha(&bytes), p)
}

#[test]
fn each_component_requires_independent_authority_before_derivation() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let (expected, pin, p) = tree(root);
    refused(&mut replay(root, &pin, true));
    let actual = accepted(&mut granted(root, &pin, true, &p));
    assert_eq!(actual["entities"], expected["entities"]);
    assert_eq!(
        actual["children"][0]["report"]["entities"]["project:api"]["fields"]["tier"],
        1
    );
    for (pointer, replacement) in [
        ("/reader", json!("declared:example.org/other")),
        ("/revokedKeys", json!([p["grants"]["./sales"]["key"]])),
        ("/grants/./expiresAt", json!(1)),
        ("/grants/.~1sales/issuer", json!("ci")),
        ("/grants/.~1sales/scope", json!("org")),
        ("/grants/.~1sales/state", json!("tree:a")),
        ("/grants/.~1sales/pins", json!({})),
        ("/grants/.~1sales/records/inventory", json!({})),
        (
            "/attestations/.~1sales/signature",
            p["attestations"]["."]["signature"].clone(),
        ),
        ("/attestations/.~1sales/expiresAt", json!(1)),
    ] {
        let mut bad = p.clone();
        *bad.pointer_mut(pointer).unwrap() = replacement;
        refused(&mut granted(root, &pin, true, &bad));
    }
    let mut extra = p.clone();
    extra["grants"]["./other"] = p["grants"]["./sales"].clone();
    extra["attestations"]["./other"] = p["attestations"]["./sales"].clone();
    refused(&mut granted(root, &pin, true, &extra));
    let mut builtin = p.clone();
    builtin["grants"]["./sales"]["records"]["seikika"] = json!({});
    builtin["grants"]["./sales"]["pins"]["seikika.records/1"]
        .as_object_mut()
        .unwrap()
        .remove("seikika");
    refused(&mut granted(root, &pin, true, &builtin));
}

#[test]
fn standalone_grants_constrain_mapping_fields_and_protect_controller_files() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("portal")).unwrap();
    fs::create_dir(root.join("data")).unwrap();
    fs::write(root.join("portal/seikika.yaml"), PORTAL).unwrap();
    let digest = sha(ROW.as_bytes());
    fs::write(root.join(format!("data/{digest}.ndjson")), ROW).unwrap();
    let m = json!({
        "format":"seikika.dataset/1","issuer":"ci","scope":"org","id":"sample","portal":"org",
        "state":{"scheme":"tree","value":"a"},"createdAt":now(),"extensions":{},"requires":[],
        "parts":[{"source":"inventory","type":"seikika.records/1","sha256":digest}]
    });
    let bytes = serde_json::to_vec_pretty(&m).unwrap();
    let pin = sha(&bytes);
    fs::write(root.join(MANIFEST), &bytes).unwrap();
    let mut p = policy();
    authorize(&mut p, ".", &bytes);
    accepted(&mut granted(root, &pin, false, &p));
    for option in ["--out", "--verdict"] {
        refused(granted(root, &pin, false, &p).args([option, GRANTS]));
        assert_eq!(
            fs::read_to_string(root.join(GRANTS)).unwrap(),
            p.to_string()
        );
    }
    fs::write(root.join("data/untrusted.json"), p.to_string()).unwrap();
    refused(replay(root, &pin, false).args(["--dataset-grants", "data/untrusted.json"]));
    p["grants"]["."]["records"]["inventory"]["project"]["project:api"]["fixed"]["name"] =
        json!("other");
    refused(&mut granted(root, &pin, false, &p));
}

fn remote(root: &Path, pin: &str) -> Command {
    let mut cmd = report(root);
    cmd.args([
        "-o",
        "snapshot",
        "--tree",
        "--fixtures",
        "--dataset",
        "cache",
        "--dataset-origin",
        "origin.json",
        "--inputs-sha256",
        pin,
        "--max-input-age",
        "3600",
    ]);
    cmd
}

#[test]
fn a_warm_cache_never_grants_authority_or_restores_a_revoked_publisher() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let (_, pin, mut p) = tree(root);
    fs::write(
        root.join("origin.json"),
        r#"{"kind":"directory","path":"data"}"#,
    )
    .unwrap();
    let read = || remote(root, &pin);
    fs::write(root.join(GRANTS), p.to_string()).unwrap();
    accepted(read().args(["--dataset-grants", GRANTS]));
    fs::rename(root.join(MANIFEST), root.join("hidden.json")).unwrap();
    let warm = accepted(read().args(["--dataset-grants", GRANTS]));
    assert_eq!(warm["children"][0]["key"], "sales");
    refused(&mut read());
    for disallowed in ["data/grants.json", "cache/grants.json"] {
        fs::write(root.join(disallowed), p.to_string()).unwrap();
        refused(read().args(["--dataset-grants", disallowed]));
    }
    p["revokedKeys"] = json!([p["grants"]["./sales"]["key"]]);
    fs::write(root.join(GRANTS), p.to_string()).unwrap();
    refused(read().args(["--dataset-grants", GRANTS]));
}

#[test]
fn reading_cold_parts_cannot_extend_the_root_grant() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let (_, pin, policy) = tree(root);
    let mut short = policy.clone();
    // Stop only after fetching the root. Its signed expiry is much later,
    // as are both deadlines for the independently authorized child.
    let deadline = now() + 2;
    short["grants"]["."]["expiresAt"] = json!(deadline);
    let script = r#"import pathlib, sys, time
deadline, name = sys.argv[1:]
if name != "dataset.json":
    time.sleep(max(0, int(deadline) - time.time()))
sys.stdout.buffer.write((pathlib.Path("data") / name).read_bytes())"#;
    let origin = json!({"kind":"command","argv":["python3","-I","-c",script,deadline.to_string()]});
    fs::write(root.join("origin.json"), origin.to_string()).unwrap();
    fs::write(root.join(GRANTS), short.to_string()).unwrap();
    refused(remote(root, &pin).args(["--dataset-grants", GRANTS]));
    fs::write(root.join(GRANTS), policy.to_string()).unwrap();
    let renewed = accepted(remote(root, &pin).args(["--dataset-grants", GRANTS]));
    assert_eq!(renewed["children"][0]["key"], "sales");
}
