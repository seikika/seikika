//! A private input capture must survive removal of the original data and producers.
//! Exercise the CLI boundary, including the public projection at each federation hop.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::process::Command;

const PORTAL: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: example, owner: group:owners, seikika: "0.1"}
connectors:
  - {name: inventory, package: inventory, runtime: remote, records: [project]}
kinds:
  - name: Project
    identityFrom: [connector:inventory]
    fields: {title: {type: string}, tier: {type: integer}}
    sources: {default: [connector:inventory], fields: {tier: [native]}}
    relations: {parent: {to: Project, many: false}}
    map:
      - from: inventory/project
        id: "'project:' + record.name"
        set: "{'title': record.name}"
        relations: {parent: "has(record.parent) ? ['project:' + record.parent] : []"}
scorecards:
  - name: quality
    kind: Project
    owner: group:owners
    levels: [gold]
    rules:
      - {name: critical, level: gold, check: "entity.tier == 1", fix: "Check the tier."}
"#;

fn fixture(root: &Path, tier: u32, extra: &str) {
    let dir = root.join("fixtures");
    fs::create_dir_all(&dir).unwrap();
    fs::write(root.join("seikika.yaml"), format!("{PORTAL}{extra}")).unwrap();
    fs::write(dir.join("inventory.ndjson"), r#"{"type":"record","kind":"project","externalId":"project:core","data":{"name":"core"}}
{"type":"record","kind":"project","externalId":"project:api","data":{"name":"api","parent":"core"},"observed_at":"2020-11-05T09:00:00Z"}
"#).unwrap();
    let native = json!([{"entity":"project:api","field":"tier","value":tier,"revision":3,"author":"user:operator"}]);
    fs::write(dir.join("native.json"), native.to_string()).unwrap();
}

fn report(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_seikika"));
    cmd.current_dir(root)
        .env("SEIKIKA_CONNECTORS_DIR", root)
        .env_remove("SEIKIKA_INTERNAL_SELF_PLAN")
        .env_remove("SEIKIKA_INTERNAL_SELF_SHA256")
        .env_remove("SEIKIKA_INTERNAL_SELF_CAPTURE")
        .env_remove("SEIKIKA_CONNECTOR_CONFIG_OVERRIDES")
        .args(["report", "."]);
    cmd
}

fn ok(cmd: &mut Command) -> Value {
    let out = cmd.output().unwrap();
    assert!(out.status.success(), "{out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

fn refused(cmd: &mut Command) -> String {
    let out = cmd.output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    String::from_utf8(out.stderr).unwrap()
}

fn capture(root: &Path) -> Command {
    let mut cmd = report(root);
    cmd.args([
        "--capture-inputs",
        "capture.json",
        "--input-state",
        "tree:abc",
    ]);
    cmd
}

fn digest(root: &Path) -> String {
    Sha256::digest(fs::read(root.join("capture.json")).unwrap())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn replay(root: &Path, pin: &str, state: &str, age: &str) -> Command {
    let mut cmd = report(root);
    cmd.args([
        "--replay-inputs",
        "capture.json",
        "--inputs-sha256",
        pin,
        "--input-state",
        state,
        "--max-input-age",
        age,
    ]);
    cmd
}

const TREE: [&str; 4] = ["--tree", "--fixtures", "-o", "snapshot"];

#[test]
fn captured_inputs_cannot_restore_a_replaced_scoring_policy() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fixture(root, 1, "");
    let args = TREE;
    let original = ok(capture(root).args(args));
    let pin = digest(root);
    assert_eq!(
        original["scores"]["quality"]["project:api"]["level"],
        "gold"
    );
    assert_eq!(
        ok(replay(root, &pin, "tree:abc", "3600").args(args))["scores"],
        original["scores"]
    );

    fs::write(
        root.join("seikika.yaml"),
        PORTAL.replace("tier == 1", "tier == 2"),
    )
    .unwrap();
    let current = ok(report(root).args(args));
    assert_eq!(
        current["scores"]["quality"]["project:api"]["rules"]["critical"],
        "fail"
    );
    let error = refused(replay(root, &pin, "tree:abc", "3600").args(args));
    assert!(error.contains("portal definition changed"), "{error}");
}

#[test]
fn three_levels_keep_native_values_relations_and_distinct_same_named_portals() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fixture(
        root,
        1,
        "federation: {components: {layer: {directory: layer, portal: seikika.yaml}, peer: {directory: peer, portal: seikika.yaml}}}",
    );
    fixture(
        &root.join("layer"),
        2,
        "federation: {components: {leaf: {directory: leaf, portal: seikika.yaml}}}",
    );
    fixture(&root.join("layer/leaf"), 1, "");
    fixture(&root.join("peer"), 2, "");
    let original = ok(report(root).args(TREE));
    let captured = ok(capture(root).args(TREE));
    let pin = digest(root);
    for path in [".", "layer", "layer/leaf", "peer"] {
        fs::remove_dir_all(root.join(path).join("fixtures")).unwrap();
    }
    let replayed = ok(replay(root, &pin, "tree:abc", "3600").args(TREE));
    for tree in [&original, &captured, &replayed] {
        let leaf = &tree["children"][0]["report"]["children"][0]["report"];
        let peer = &tree["children"][1]["report"];
        assert_eq!(
            leaf["catalog"]["Project"],
            json!(["project:api", "project:core"])
        );
        assert_eq!(leaf["portalName"], peer["portalName"]);
        assert_eq!(leaf["publication"]["asOf"], "2020-11-05T09:00:00Z");
        let api = &leaf["entities"]["project:api"];
        assert_eq!(api["fields"]["tier"], 1);
        assert_eq!(api["provenance"]["tier"], "native");
        assert_eq!(
            api["relations"]["out"],
            json!([{"relation":"parent","to":"project:core"}])
        );
        assert_eq!(leaf["scores"]["quality"]["project:api"]["level"], "gold");
        assert_eq!(
            peer["scores"]["quality"]["project:api"]["rules"]["critical"],
            "fail"
        );
    }
    assert_eq!(original["federated"]["pages"].as_array().unwrap().len(), 2);
    assert_eq!(original["federated"], replayed["federated"]);
    // A changed descendant invalidates the entire tree, even for an unchanged root.
    fs::write(
        root.join("layer/leaf/seikika.yaml"),
        PORTAL.replace("tier == 1", "tier == 2"),
    )
    .unwrap();
    refused(replay(root, &pin, "tree:abc", "3600").args(TREE));
}

#[test]
fn a_component_with_its_own_publisher_cannot_join_a_private_capture() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fixture(
        root,
        1,
        "federation: {components: {child: {directory: child, portal: seikika.yaml}}}",
    );
    fixture(&root.join("child"), 1, "");
    let declared = PORTAL.replacen(
        "owner: group:owners",
        "owner: group:owners, identity: {provider: github}",
        1,
    );
    fs::write(root.join("child/seikika.yaml"), declared).unwrap();
    let live = ok(report(root).args(TREE));
    assert_eq!(live["children"][0]["key"], "child");
    assert!(refused(capture(root).args(TREE)).contains("publisher"));
    assert!(!root.join("capture.json").exists());
}

#[test]
fn replay_requires_the_same_mode_digest_state_and_age_policy() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fixture(root, 1, "");
    let args = ["--fixtures", "-o", "json"];
    let original = ok(capture(root).args(args));
    let pin = digest(root);
    let good = || replay(root, &pin, "tree:abc", "3600");
    assert_eq!(ok(good().args(args))["scores"], original["scores"]);
    refused(good().args(["-o", "json"]));
    refused(good().args(TREE));
    refused(replay(root, &pin, "tree:other", "3600").args(args));
    refused(replay(root, &pin, "tree:abc", "0").args(args));
    refused(replay(root, &"0".repeat(64), "tree:abc", "3600").args(args));
    // Preserve the writer's encoding. Re-pin the changed timestamp so expiry and
    // future-time checks run independently of digest verification.
    let path = root.join("capture.json");
    let original = fs::read_to_string(&path).unwrap();
    let started = serde_json::from_str::<Value>(&original).unwrap()["started"].clone();
    for (timestamp, reason) in [(1, "expired"), (u64::MAX, "future")] {
        let changed = original.replacen(
            &format!("\"started\":{started}"),
            &format!("\"started\":{timestamp}"),
            1,
        );
        fs::write(&path, changed).unwrap();
        let other = digest(root);
        assert_ne!(pin, other);
        assert!(refused(good().args(args)).contains("digest"));
        assert!(refused(replay(root, &other, "tree:abc", "3600").args(args)).contains(reason));
    }
}

#[cfg(unix)]
#[test]
fn accepted_children_are_frozen_without_refreshing_or_exporting_private_reports() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fixture(root, 1, "");
    let publication = ok(report(root).args(TREE)).to_string();
    fs::write(root.join("public.json"), &publication).unwrap();
    fs::write(
        root.join("private.json"),
        publication.replace("project:api", "project:private-canary"),
    )
    .unwrap();
    fixture(
        root,
        2,
        r#"federation:
  reportSources:
    release: {title: Published, audience: public, command: [sh, -c, 'echo read >> invoked; cat public.json']}
    internal: {title: Confidential, path: private.json}
"#,
    );
    let captured = ok(capture(root).args(TREE));
    let pin = digest(root);
    fs::remove_file(root.join("public.json")).unwrap();
    let replayed = ok(replay(root, &pin, "tree:abc", "3600").args(TREE));
    assert_eq!(fs::read_to_string(root.join("invoked")).unwrap(), "read\n");
    assert_eq!(captured["children"], replayed["children"]);
    let children = replayed["children"].as_array().unwrap();
    assert_eq!(children.len(), 1);
    assert_eq!(children[0]["key"], "release");
    assert_eq!(
        children[0]["report"]["entities"]["project:api"]["fields"]["tier"],
        1
    );
    assert_eq!(children[0]["source"]["asOf"], "2020-11-05T09:00:00Z");
    assert!(
        !fs::read_to_string(root.join("capture.json"))
            .unwrap()
            .contains("private-canary")
    );
    fs::remove_file(root.join("capture.json")).unwrap();
    refused(capture(root).args(TREE));
    assert!(!root.join("capture.json").exists());
}

#[cfg(unix)]
#[test]
fn a_live_producer_runs_once_and_never_as_a_replay_fallback() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let manifest = PORTAL
        .replace(
            "package: inventory, runtime: remote",
            "package: builtin:runner, runtime: in-image",
        )
        .replace("tier: [native]", "tier: [connector:inventory]")
        .replace(
            "'title': record.name",
            "'title': record.name, 'tier': record.tier",
        );
    fs::write(root.join("seikika.yaml"), manifest).unwrap();
    let runner = root.join("seikika-connector-runner");
    fs::write(
        &runner,
        r#"#!/bin/sh
set -eu
echo run >> executions
echo '{"type":"register","connector":"runner","version":"1","instance":"test","capabilities":{}}'
read -r command
echo '{"type":"record","kind":"project","externalId":"project:api","data":{"name":"api","tier":1}}'
echo '{"type":"snapshot_complete","kind":"project","command_id":"cmd_report"}'
echo '{"type":"complete","status":"succeeded","command_id":"cmd_report"}'
"#,
    )
    .unwrap();
    fs::set_permissions(&runner, fs::Permissions::from_mode(0o700)).unwrap();
    let args = ["--skip", "seikika,seikika-assessments", "-o", "json"];
    let captured = ok(capture(root).args(args));
    let pin = digest(root);
    let git = root.join("git");
    fs::write(&git, "#!/bin/sh\necho git >> executions\n").unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o700)).unwrap();
    let good = || {
        let mut cmd = replay(root, &pin, "tree:abc", "3600");
        cmd.env("PATH", root);
        cmd
    };
    let replayed = ok(good().args(args));
    assert_eq!(
        replayed["scores"]["quality"]["project:api"]["level"],
        "gold"
    );
    assert_eq!(replayed["scores"], captured["scores"]);
    assert!(replayed["sourceRevision"].is_null());
    refused(good().args(["-o", "json"]));
    refused(replay(root, &pin, "tree:other", "3600").args(args));
    assert_eq!(
        fs::read_to_string(root.join("executions")).unwrap(),
        "run\n"
    );
}

#[test]
fn public_outputs_cannot_overwrite_or_contain_private_inputs() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fixture(root, 1, "");
    fs::create_dir_all(root.join("site/subdir")).unwrap();
    // Publishing a directory can expose every file under it, including files
    // that Seikika does not link from the generated page.
    refused(report(root).args([
        "--fixtures",
        "--capture-inputs",
        "site/subdir/private",
        "--input-state",
        "tree:abc",
        "-o",
        "web",
        "--out",
        "site",
    ]));
    assert!(!root.join("site/subdir/private").exists());
    assert!(!root.join("site/report.json").exists());
    for arg in ["--out", "--html", "--verdict"] {
        refused(capture(root).args(["--fixtures", "-o", "json", arg, "./capture.json"]));
        assert!(!root.join("capture.json").exists());
    }
    ok(capture(root).args(["--fixtures", "-o", "json"]));
    let pin = digest(root);
    let read = || replay(root, &pin, "tree:abc", "3600");
    for arg in ["--out", "--html", "--verdict"] {
        refused(read().args(["--fixtures", "-o", "json", arg, "./capture.json"]));
        assert_eq!(digest(root), pin);
    }
    refused(read().args(["--fixtures", "-o", "web", "--out", "."]));
    assert!(!root.join("report.json").exists());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(".", root.join("alias")).unwrap();
        refused(read().args(["--fixtures", "-o", "json", "--out", "alias/capture.json"]));
        assert_eq!(digest(root), pin);
    }
    let result = read()
        .args(["--fixtures", "-o", "web", "--out", "site"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(root.join("site/report.json").is_file());
    assert_eq!(digest(root), pin);
}

#[test]
fn restricted_child_fields_never_move_into_the_public_tree() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fixture(root, 1, "");
    let manifest = PORTAL
        .replace(
            "title: {type: string}",
            "title: {type: string, facet: owner}, report: {type: object, facet: security}",
        )
        .replace(
            "{'title': record.name}",
            "{'title': 'private-title', 'report': {'note':'private-body'}}",
        );
    fs::write(
        root.join("seikika.yaml"),
        format!("{manifest}\nfederation: {{portals: Project}}\n"),
    )
    .unwrap();
    let tree = ok(capture(root).args(TREE));
    let replayed = ok(replay(root, &digest(root), "tree:abc", "3600").args(TREE));
    for result in [tree, replayed] {
        assert!(!result["children"].to_string().contains("private-"));
    }
}

#[test]
fn generated_paths_can_move_but_package_or_federation_changes_require_recapture() {
    let temp = tempfile::tempdir().unwrap();
    let writer = temp.path().join("writer");
    fixture(
        &writer,
        1,
        "include: [{package: kit}]\nfederation: {children: [{git: 'https://example.org/one.git'}]}\n",
    );
    let kit = writer.join("kit");
    fs::create_dir_all(kit.join("fragments")).unwrap();
    fs::write(
        kit.join("seikika-package.yaml"),
        "apiVersion: seikika.com/package/v0\nname: kit\n",
    )
    .unwrap();
    let fragment = r#"connectors:
  - name: extra
    runtime: in-image
    package: builtin:runner
    records: [stats]
    config: {root: "${seikika:package}", portal: "${seikika:portal}"}
"#;
    fs::write(kit.join("fragments/a.yaml"), fragment).unwrap();
    let published = ok(report(&writer).args(TREE));
    let record = json!({"type":"record","kind":"portal","externalId":"portal:one","data":{"key":"one","report":published}});
    fs::write(
        writer.join("fixtures/federation.ndjson"),
        record.to_string(),
    )
    .unwrap();
    let live = ok(report(&writer).args(TREE));
    assert_eq!(live["children"][0]["report"]["portalName"], "example");
    let captured = ok(capture(&writer).args(TREE));
    assert_eq!(captured["children"][0]["report"]["portalName"], "example");
    let reader = temp.path().join("reader");
    fs::rename(&writer, &reader).unwrap();
    let pin = digest(&reader);
    let command = || replay(&reader, &pin, "tree:abc", "3600");
    let result = ok(command().args(TREE));
    assert_eq!(result["children"][0]["report"]["portalName"], "example");
    let path = reader.join("kit/fragments/a.yaml");
    fs::write(&path, fragment.replace("extra", "changed")).unwrap();
    refused(command().args(TREE));
    fs::write(&path, fragment).unwrap();
    let path = reader.join("seikika.yaml");
    fs::write(
        &path,
        fs::read_to_string(&path)
            .unwrap()
            .replace("one.git", "two.git"),
    )
    .unwrap();
    refused(command().args(TREE));
}

#[test]
fn local_plan_cannot_request_remote_inputs() {
    let temp = tempfile::tempdir().unwrap();
    fixture(temp.path(), 1, "");
    let plan = |mode: &str| {
        Command::new(env!("CARGO_BIN_EXE_seikika"))
            .current_dir(temp.path())
            .args(["plan", "--base", "seikika.yaml", mode])
            .output()
            .unwrap()
    };
    let local = plan("--local");
    assert!(local.status.success(), "{local:?}");
    assert!(!local.stdout.is_empty());
    // `--remote URL` plans against a running portal (which this test has none of);
    // here just confirm the flag requires its URL value rather than reading fixtures.
    let remote = plan("--remote");
    assert_eq!(remote.status.code(), Some(2));
    assert!(remote.stdout.is_empty());
    assert!(String::from_utf8_lossy(&remote.stderr).contains("--remote"));
}
