//! A trusted plan can feed independent consumers without starting any producer.
use seikika_connect::evidence::digest;
use serde_json::{Value, json};
use std::path::Path;
use std::process::{Command, Output};

const MANIFEST: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: demo, owner: group:owners, seikika: "0.1"}
connectors:
  - name: rust-coverage
    package: builtin:missing
    runtime: in-image
    records: [crate-coverage]
kinds:
  - name: Crate
    identityFrom: [connector:rust-coverage]
    fields: {percent: {type: integer}}
    sources: {default: [connector:rust-coverage]}
    map:
      - {from: rust-coverage/crate-coverage, id: "'crate:' + record.name", set: "{'percent': record.linePercent}"}
scorecards:
  - name: quality
    kind: Crate
    owner: group:owners
    levels: [gold]
    rules:
      - {name: covered, level: gold, check: "entity.percent == 100", fix: "Cover code."}
"#;

fn setup(dir: &Path, percent: u64) -> Value {
    std::fs::write(dir.join("seikika.yaml"), MANIFEST).unwrap();
    let observed = seikika_connect::hub::rfc3339(seikika_connect::hub::now() - 30);
    let artifact = json!({
        "format":"seikika-evidence/v1","status":"completed","subject":"candidate","task":"suite",
        "producer":"ci","attempt":"job-1","observedAt":observed,
        "records":[{"type":"record","kind":"crate-coverage","externalId":"crate:one",
                    "data":{"name":"one","linePercent":percent}}]
    })
    .to_string();
    std::fs::write(dir.join("records.json"), &artifact).unwrap();
    let plan = json!({"format":"seikika-evidence-plan/v1","mode":"only","portal":"demo","sources":[{
        "connector":"rust-coverage","component":".","subject":"candidate","task":"suite",
        "maxAgeSeconds":600,"expected":{"crate-coverage":["crate:one"]},
        "parts":[{"path":"records.json","producer":"ci","attempt":"job-1",
                  "sha256":digest(artifact.as_bytes())}]
    }]});
    std::fs::write(dir.join("plan.json"), plan.to_string()).unwrap();
    plan
}

fn command(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_seikika"));
    command
        .args(args)
        .args(["--skip", "seikika,seikika-assessments"])
        .env("SEIKIKA_EVIDENCE_PLAN", "plan.json")
        .env("SEIKIKA_EVIDENCE_TRACE", "1")
        .env_remove("SEIKIKA_EVIDENCE_SHA256")
        .env("SEIKIKA_CONNECTORS_DIR", dir)
        .current_dir(dir);
    command
}

fn run(dir: &Path, args: &[&str]) -> Output {
    command(dir, args).output().unwrap()
}

fn succeeds(out: Output) -> Value {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn replay_supplies_tree_gate_and_assessment_queue_without_a_runner() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    setup(dir, 100);
    let tree = succeeds(run(dir, &["report", ".", "--tree"]));
    assert_eq!(tree["scores"]["quality"]["crate:one"]["level"], "gold");
    let base = succeeds(run(
        dir,
        &[
            "report",
            ".",
            "-o",
            "json",
            "--baseline",
            "base.json",
            "--update",
        ],
    ));
    assert_eq!(base["scores"], tree["scores"]);
    assert_eq!(base["evidence"]["mode"], "only");
    succeeds(run(
        dir,
        &[
            "assess",
            "check",
            ".",
            "--queue",
            "--run-manifest",
            "run.json",
            "-o",
            "json",
        ],
    ));
    let recorded: Value =
        serde_json::from_slice(&std::fs::read(dir.join("run.json")).unwrap()).unwrap();
    assert_eq!(recorded["connectors"]["rust-coverage"]["status"], "reused");
    setup(dir, 70);
    let failed = run(dir, &["report", ".", "--baseline", "base.json", "--ci"]);
    assert_eq!(
        failed.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&failed.stderr)
    );
}

#[test]
fn an_absent_stale_or_corrupt_part_cannot_fall_back_to_live_execution() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let plan = setup(dir, 100);
    for (pointer, value, reason) in [
        ("/portal", json!("another"), "portal"),
        ("/sources/0/component", json!("./wrong"), "component"),
        (
            "/sources/0/expected/crate-coverage/0",
            json!("crate:two"),
            "roster",
        ),
        ("/sources/0/maxAgeSeconds", json!(1), "stale"),
        ("/sources/0/subject", json!("old"), "subject"),
        ("/sources/0/parts/0/path", json!("absent"), "absent"),
        ("/sources/0/parts/0/sha256", json!("bad"), "digest"),
        ("/sources", json!([]), "rust-coverage"),
    ] {
        let mut changed = plan.clone();
        *changed.pointer_mut(pointer).unwrap() = value;
        std::fs::write(dir.join("plan.json"), changed.to_string()).unwrap();
        let out = run(dir, &["report", "."]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{err}");
        assert!(
            err.contains(reason) && !err.contains("cannot start"),
            "{reason}: {err}"
        );
    }
}

#[test]
fn changing_policy_reuses_evidence_and_recomputes_the_verdict() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    setup(dir, 80);
    let args = ["report", ".", "-o", "json"];
    let before = succeeds(run(dir, &args));
    std::fs::write(
        dir.join("seikika.yaml"),
        MANIFEST.replace("== 100", ">= 80"),
    )
    .unwrap();
    let after = succeeds(run(dir, &args));
    assert_ne!(before["scores"], after["scores"]);
    assert_eq!(
        before["evidence"]["planSha256"],
        after["evidence"]["planSha256"]
    );
    assert_ne!(
        before["evidence"]["manifestSha256"],
        after["evidence"]["manifestSha256"]
    );
}

#[test]
fn a_pinned_plan_is_required_even_in_mixed_mode() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let mut plan = setup(dir, 100);
    plan["mode"] = json!("mixed");
    let path = dir.join("plan.json");
    std::fs::write(&path, plan.to_string()).unwrap();
    let pin = digest(&std::fs::read(&path).unwrap());
    let args = ["report", ".", "-o", "json"];
    let pinned = || {
        command(dir, &args)
            .env("SEIKIKA_EVIDENCE_SHA256", &pin)
            .output()
            .unwrap()
    };
    succeeds(pinned());
    std::fs::write(&path, plan.to_string() + " ").unwrap();
    let failed = pinned();
    assert_eq!(failed.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&failed.stderr).contains("plan digest mismatch"));
    for flag in ["--fixtures", "--cache"] {
        let failed = run(dir, &["report", ".", flag]);
        assert_eq!(failed.status.code(), Some(2));
    }
    let failed = run(dir, &["report", ".", "--skip", "rust-coverage"]);
    assert!(String::from_utf8_lossy(&failed.stderr).contains("cannot skip required"));
    plan["checkout"] = json!("wrong");
    std::fs::write(&path, plan.to_string()).unwrap();
    assert_eq!(run(dir, &args).status.code(), Some(2));
}

#[test]
fn components_with_the_same_connector_have_independent_evidence() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let child = dir.join("service");
    std::fs::create_dir(&child).unwrap();
    let mut plan = setup(dir, 100);
    let mut other = setup(&child, 70)["sources"][0].clone();
    other["component"] = json!("./service");
    other["parts"][0]["path"] = json!("service.json");
    std::fs::rename(child.join("records.json"), dir.join("service.json")).unwrap();
    std::fs::write(
        child.join("seikika.yaml"),
        MANIFEST.replace("name: demo", "name: child"),
    )
    .unwrap();
    std::fs::write(dir.join("seikika.yaml"),format!("{MANIFEST}\nfederation:\n  components:\n    service: {{directory: service, portal: .}}\n")).unwrap();
    plan["sources"].as_array_mut().unwrap().push(other);
    std::fs::write(dir.join("plan.json"), plan.to_string()).unwrap();
    let tree = succeeds(run(dir, &["report", ".", "--tree"]));
    assert_eq!(tree["scores"]["quality"]["crate:one"]["level"], "gold");
    let nested = &tree["children"][0]["report"];
    assert!(nested["scores"]["quality"]["crate:one"].is_object());
    assert_ne!(nested["scores"]["quality"]["crate:one"]["level"], "gold");
    std::fs::remove_file(dir.join("service.json")).unwrap();
    let failed = run(dir, &["report", ".", "--tree"]);
    assert_eq!(failed.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&failed.stderr).contains("./service"));
}

#[test]
fn plain_assessment_records_scope_pruning_without_fetching_the_artifact() {
    assert_pruned("in-image");
    assert_pruned("remote");
}

fn assert_pruned(runtime: &str) {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    setup(dir, 100);
    std::fs::write(
        dir.join("seikika.yaml"),
        MANIFEST.replace("in-image", runtime),
    )
    .unwrap();
    std::fs::remove_file(dir.join("records.json")).unwrap();
    succeeds(run(
        dir,
        &[
            "assess",
            "check",
            ".",
            "--run-manifest",
            "run.json",
            "-o",
            "json",
        ],
    ));
    let recorded: Value =
        serde_json::from_slice(&std::fs::read(dir.join("run.json")).unwrap()).unwrap();
    assert_eq!(recorded["connectors"]["rust-coverage"]["status"], "pruned");
    let queue = run(dir, &["assess", "check", ".", "--queue"]);
    assert_eq!(queue.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&queue.stderr).contains("records.json"));
}

#[cfg(unix)]
fn commit_component(repo: &Path) -> String {
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .args(args)
            .current_dir(repo)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "-q"]);
    git(&["add", "component"]);
    git(&[
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.org",
        "commit",
        "-qm",
        "component",
    ]);
    git(&["rev-parse", "HEAD"])
}

#[cfg(unix)]
#[test]
fn checkout_pin_runs_live_connectors_in_the_component_and_reads_parts_beside_the_plan() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let repo = dir.join("checkout");
    let portal = repo.join("component/.seikika");
    let staged = dir.join("inputs");
    std::fs::create_dir_all(&portal).unwrap();
    std::fs::create_dir(&staged).unwrap();
    let mut plan = setup(&staged, 100);
    let manifest = MANIFEST.replace(
        "connectors:",
        r#"connectors:
  - name: probe
    package: builtin:probe
    runtime: in-image
    records: [note]"#,
    );
    std::fs::write(portal.join("seikika.yaml"), &manifest).unwrap();
    plan["checkout"] = json!(commit_component(&repo));
    plan["mode"] = json!("mixed");
    std::fs::write(staged.join("plan.json"), plan.to_string()).unwrap();
    let program = dir.join("seikika-connector-probe");
    std::fs::write(&program, r#"#!/bin/sh
set -eu
test -f .seikika/seikika.yaml
echo '{"type":"register","connector":"probe","version":"1","instance":"test","capabilities":{"resync":["note"]}}'
read -r command
echo '{"type":"snapshot_complete","kind":"note","command_id":"cmd_report"}'
echo '{"type":"complete","status":"succeeded","command_id":"cmd_report"}'
"#).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let run = |args: &[&str]| {
        let mut cmd = command(dir, args);
        cmd.env("SEIKIKA_EVIDENCE_PLAN", "inputs/plan.json")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_COMMON_DIR")
            .env_remove("GIT_INDEX_FILE");
        cmd
    };
    let path = "checkout/component/.seikika";
    succeeds(run(&["report", path, "-o", "json"]).output().unwrap());
    succeeds(
        run(&["assess", "check", path, "--queue", "-o", "json"])
            .output()
            .unwrap(),
    );

    // Git environment inherited from another worktree must not authenticate this copy.
    std::fs::create_dir(dir.join(".seikika")).unwrap();
    std::fs::write(dir.join(".seikika/seikika.yaml"), manifest).unwrap();
    let failed = run(&["report", ".seikika"])
        .env("GIT_DIR", repo.join(".git"))
        .env("GIT_WORK_TREE", &repo)
        .output()
        .unwrap();
    assert_eq!(failed.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&failed.stderr).contains("checkout"));
    std::fs::write(repo.join("untracked"), "").unwrap();
    let dirty = run(&["report", path]).output().unwrap();
    assert_eq!(dirty.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&dirty.stderr).contains("clean checkout"));
}

#[cfg(unix)]
#[test]
fn live_and_imported_results_agree_and_only_live_starts_the_process() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    setup(dir, 100);
    let program = dir.join("seikika-connector-missing");
    std::fs::write(&program,r#"#!/bin/sh
set -eu
echo started >> calls
echo '{"type":"register","connector":"missing","version":"1","instance":"test","capabilities":{"resync":["crate-coverage"]}}'
read -r command
echo '{"type":"record","kind":"crate-coverage","externalId":"crate:one","data":{"name":"one","linePercent":100}}'
echo '{"type":"snapshot_complete","kind":"crate-coverage","command_id":"cmd_report"}'
echo '{"type":"complete","status":"succeeded","command_id":"cmd_report"}'
"#).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let args = ["report", ".", "-o", "json"];
    let live = succeeds(
        command(dir, &args)
            .env_remove("SEIKIKA_EVIDENCE_PLAN")
            .output()
            .unwrap(),
    );
    let imported = succeeds(run(dir, &args));
    assert_eq!(live["results"], imported["results"]);
    assert_eq!(live["scores"], imported["scores"]);
    assert_eq!(
        std::fs::read_to_string(dir.join("calls")).unwrap(),
        "started\n"
    );
}
