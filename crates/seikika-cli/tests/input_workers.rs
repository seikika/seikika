//! A trusted operator can delegate a single source without granting a dataset execution rights.
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{Duration, Instant},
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

const STUB: &str = r#"
import json, os, subprocess, sys, time
mode = sys.argv[1]
print("private diagnostic", file=sys.stderr)
assert "OPERATOR_SECRET" not in os.environ
if mode == "blocked":
    time.sleep(30)
job = json.load(sys.stdin)
with open("jobs", "a") as f:
    print(json.dumps(job), file=f)
if mode == "slow": time.sleep(3)
now = int(time.time())
row = dict(type="record", kind="project", externalId="project:api",
           data=dict(name="api", tier=1),
           observed_at=time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(now-3)))
out = dict(format="seikika.input-result/1", job=job, status="complete",
           observed=now, records=[row])
if mode in ("state", "task", "issuer", "attempt", "component", "connector"):
    job[mode] = "substitution"
if mode == "child": row["data"]["tier"] = 2
if mode in ("empty", "expired"): out["records"] = []
if mode == "expired": out["observed"] -= 600
if mode == "duplicate": out["records"].append(row)
if mode == "missing": del row["observed_at"]
if mode == "future": out["observed"] = now+86400
if mode == "stale": row["observed_at"] = "2001-01-01T00:00:00Z"
if mode == "ordering": out["observed"] -= 10
if mode == "partial": out["status"] = "partial"
if mode == "subject": row["externalId"] = "project:other"
if mode == "control": row["command"] = "reload"
if mode == "duplicate_key": print('{"status":"complete",' + json.dumps(out)[1:])
elif mode == "too_big": print("x" * (16*1024*1024+1))
else: print(json.dumps(out))
if mode == "failed": sys.exit(1)
if mode == "inherited":
    subprocess.Popen([sys.executable, "-c", "import time;time.sleep(30)"])
"#;

fn setup(dir: &Path, mode: &str) -> Value {
    fs::write(dir.join("seikika.yaml"), PORTAL).unwrap();
    fs::write(dir.join("worker.py"), STUB).unwrap();
    let plan = json!({"format":"seikika.inputs/1","policy":"live",
        "sources":[{"component":".","connector":"inventory","procedure":"read-v1",
            "expected":{"project":["project:api"]},"maxAgeSeconds":120}]});
    fs::write(dir.join("plan.json"), plan.to_string()).unwrap();
    json!({"format":"seikika.workers/1","bindings":[{
        "component":".","connector":"inventory","issuer":"ci",
        "command":["python3","-I","worker.py",mode,"private argument"],
        "timeoutSeconds":5
    }]})
}

fn plan(dir: &Path, change: impl FnOnce(&mut Value)) {
    let file = dir.join("plan.json");
    let mut doc = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    change(&mut doc);
    fs::write(file, doc.to_string()).unwrap();
}

fn run(dir: &Path, config: &Value, extra: &[&str]) -> Output {
    fs::write(dir.join("workers.json"), config.to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .current_dir(dir)
        .env("OPERATOR_SECRET", "confidential")
        .env("SEIKIKA_CONNECTORS_DIR", dir)
        .env_remove("SEIKIKA_INTERNAL_SELF_PLAN")
        .env_remove("SEIKIKA_INTERNAL_SELF_SHA256")
        .env_remove("SEIKIKA_INTERNAL_SELF_CAPTURE")
        .env_remove("SEIKIKA_CONNECTOR_CONFIG_OVERRIDES")
        .args([
            "report",
            ".",
            "-o",
            if extra.contains(&"--tree") {
                "snapshot"
            } else {
                "json"
            },
            "--skip",
            "seikika,seikika-assessments",
            "--input-plan",
            "plan.json",
            "--input-state",
            "git:abc",
            "--input-workers",
            "workers.json",
        ])
        .args(extra)
        .output()
        .unwrap();
    for bytes in [&out.stdout, &out.stderr] {
        let message = String::from_utf8_lossy(bytes);
        assert!(!message.contains("private argument") && !message.contains("private diagnostic"));
    }
    out
}

fn jobs(dir: &Path) -> Vec<Value> {
    fs::read_to_string(dir.join("jobs"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn plan_is_inert_and_a_single_checked_pull_feeds_report_and_export() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let map = setup(dir, "ok");
    let preview = run(dir, &map, &["--plan-inputs"]);
    assert!(preview.status.success(), "{preview:?}");
    assert!(!dir.join("jobs").exists());
    let preview: Value = serde_json::from_slice(&preview.stdout).unwrap();
    assert_eq!(preview["sources"][0]["worker"], true);
    let out = run(
        dir,
        &map,
        &[
            "--export-dataset",
            "export",
            "--dataset-issuer",
            "ci",
            "--dataset-id",
            "one",
            "--dataset-scope",
            "org",
        ],
    );
    assert!(out.status.success(), "{out:?}");
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["scores"]["quality"]["project:api"]["level"], "gold");
    assert!(dir.join("export/dataset.json").is_file());
    let jobs = jobs(dir);
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0]["task"], preview["sources"][0]["task"]);
    assert_eq!(jobs[0]["portal"], "org");
    assert_eq!(jobs[0]["state"], "git:abc");
    assert!(!jobs[0].to_string().contains("private argument"));
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(log.contains(jobs[0]["task"].as_str().unwrap()));
}

#[test]
fn retries_keep_task_change_attempt_and_rebind_on_grant_or_procedure_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut map = setup(dir, "ok");
    for _ in 0..2 {
        assert!(run(dir, &map, &[]).status.success());
    }
    map["bindings"][0]["issuer"] = json!("changed");
    assert!(run(dir, &map, &[]).status.success());
    plan(dir, |p| p["sources"][0]["procedure"] = json!("read-v2"));
    assert!(run(dir, &map, &[]).status.success());
    let jobs = jobs(dir);
    assert_eq!(jobs.len(), 4);
    assert_eq!(jobs[0]["task"], jobs[1]["task"]);
    assert_ne!(jobs[0]["attempt"], jobs[1]["attempt"]);
    assert_ne!(jobs[1]["task"], jobs[2]["task"]);
    assert_ne!(jobs[2]["task"], jobs[3]["task"]);
}

#[test]
fn bad_grants_fail_before_dispatch() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let map = setup(dir, "ok");
    let mut second = map["bindings"][0].clone();
    for component in [".", "./absent"] {
        second["component"] = json!(component);
        let mut invalid = map.clone();
        invalid["bindings"]
            .as_array_mut()
            .unwrap()
            .push(second.clone());
        assert!(!run(dir, &invalid, &[]).status.success());
    }
    for (field, value) in [
        ("connector", json!("seikika")),
        ("issuer", json!("")),
        ("command", json!([])),
        ("timeoutSeconds", json!(0)),
        ("unknown", json!(true)),
    ] {
        let mut invalid = map.clone();
        invalid["bindings"][0][field] = value;
        assert!(!run(dir, &invalid, &[]).status.success(), "{field}");
    }
    for (field, value) in [
        ("expected", json!({"project":["a","a"]})),
        ("expected", json!({"other":["a"]})),
        ("expected", json!({})),
        ("procedure", json!("")),
        ("maxAgeSeconds", json!(0)),
    ] {
        let map = setup(dir, "ok");
        plan(dir, |p| p["sources"][0][field] = value);
        assert!(!run(dir, &map, &[]).status.success(), "{field}");
    }
    assert!(!dir.join("jobs").exists());
}

#[test]
fn incomplete_replayed_or_untrusted_responses_never_publish() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for mode in [
        "state",
        "task",
        "issuer",
        "attempt",
        "component",
        "connector",
        "empty",
        "duplicate",
        "missing",
        "future",
        "stale",
        "ordering",
        "partial",
        "subject",
        "control",
        "duplicate_key",
        "too_big",
        "failed",
    ] {
        let map = setup(dir, mode);
        let out = run(dir, &map, &[]);
        assert!(
            !out.status.success() && out.stdout.is_empty(),
            "{mode} {out:?}"
        );
    }
    assert_eq!(jobs(dir).len(), 18);
}

#[test]
fn an_explicit_empty_inventory_can_succeed() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut map = setup(dir, "empty");
    plan(dir, |p| p["sources"][0]["expected"]["project"] = json!([]));
    let out = run(dir, &map, &[]);
    assert!(out.status.success(), "{out:?}");
    map["bindings"][0]["command"][3] = json!("expired");
    assert!(!run(dir, &map, &[]).status.success());
}

#[test]
fn timeout_covers_both_pipes_including_inherited_handles() {
    for mode in ["inherited", "blocked"] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut map = setup(dir, mode);
        map["bindings"][0]["timeoutSeconds"] = json!(1);
        if mode == "blocked" {
            let ids: Vec<_> = (0..8192).map(|n| format!("project:service{n}")).collect();
            plan(dir, |p| p["sources"][0]["expected"]["project"] = json!(ids));
        }
        let start = Instant::now();
        let out = run(dir, &map, &[]);
        assert!(start.elapsed() < Duration::from_secs(15));
        assert!(!out.status.success() && out.stdout.is_empty(), "{mode}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("timed out"),
            "{out:?}"
        );
    }
}

#[test]
fn a_cache_hit_skips_dispatch_and_retains_the_original_measurement_clock() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut map = setup(dir, "ok");
    fs::create_dir(dir.join("cache")).unwrap();
    plan(dir, |p| p["policy"] = json!("prefer-existing"));
    let cached = |m: &Value| run(dir, m, &["--input-cache", "cache"]);
    assert!(cached(&map).status.success());
    plan(dir, |p| p["policy"] = json!("require-existing"));
    assert!(cached(&map).status.success());
    assert_eq!(jobs(dir).len(), 1);
    plan(dir, |p| p["sources"][0]["maxAgeSeconds"] = json!(1));
    assert!(!cached(&map).status.success());
    plan(dir, |p| p["sources"][0]["maxAgeSeconds"] = json!(120));
    map["bindings"][0]["issuer"] = json!("another");
    assert!(!cached(&map).status.success());
    map["bindings"][0]["issuer"] = json!("ci");
    map["bindings"][0]["command"][4] = json!("other");
    assert!(!cached(&map).status.success());
    assert_eq!(jobs(dir).len(), 1);
}

#[test]
fn same_named_federated_sources_validate_before_dispatch_and_route_independently() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut map = setup(dir, "ok");
    add_child(dir);
    assert!(!run(dir, &map, &["--tree"]).status.success());
    assert!(!dir.join("jobs").exists());
    let mut child = map["bindings"][0].clone();
    child["component"] = json!("./billing");
    child["command"][3] = json!("child");
    map["bindings"].as_array_mut().unwrap().push(child);
    let out = run(dir, &map, &["--tree"]);
    assert!(out.status.success(), "{out:?}");
    let tree: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        tree["scores"]["quality"]["project:api"]["rules"]["critical"],
        "pass"
    );
    assert_eq!(
        tree["children"][0]["report"]["scores"]["quality"]["project:api"]["rules"]["critical"],
        "fail"
    );
    let jobs = jobs(dir);
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[1]["component"], "./billing");
    assert_ne!(jobs[0]["task"], jobs[1]["task"]);
}

#[cfg(unix)]
#[test]
fn delegating_an_in_image_connector_never_falls_back_to_the_local_program() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut map = setup(dir, "ok");
    let manifest = PORTAL.replace(
        "package: inventory, runtime: remote",
        "package: builtin:runner, runtime: in-image",
    );
    fs::write(dir.join("seikika.yaml"), manifest).unwrap();
    let local = dir.join("seikika-connector-runner");
    fs::write(&local, "#!/bin/sh\necho unexpected >> local\nexit 1\n").unwrap();
    fs::set_permissions(&local, fs::Permissions::from_mode(0o700)).unwrap();
    let result = run(dir, &map, &[]);
    assert!(result.status.success(), "{result:?}");
    map["bindings"][0]["command"][3] = json!("failed");
    assert!(!run(dir, &map, &[]).status.success());
    assert_eq!(jobs(dir).len(), 2);
    assert!(!dir.join("local").exists());
}

fn add_child(dir: &Path) {
    fs::create_dir(dir.join("app")).unwrap();
    fs::write(dir.join("app/seikika.yaml"), PORTAL).unwrap();
    let edge = "federation: {components: {billing: {directory: app, portal: seikika.yaml}}}";
    fs::write(dir.join("seikika.yaml"), format!("{PORTAL}{edge}")).unwrap();
    plan(dir, |p| {
        let mut child = p["sources"][0].clone();
        child["component"] = json!("./billing");
        p["sources"].as_array_mut().unwrap().push(child);
    });
}

#[test]
fn delayed_child_invalidates_an_empty_parent_before_publication() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut map = setup(dir, "empty");
    add_child(dir);
    fs::create_dir(dir.join("cache")).unwrap();
    plan(dir, |p| {
        p["policy"] = json!("prefer-existing");
        p["sources"][0]["expected"]["project"] = json!([]);
        p["sources"][0]["maxAgeSeconds"] = json!(2);
    });
    let mut child = map["bindings"][0].clone();
    child["component"] = json!("./billing");
    child["command"][3] = json!("slow");
    child["timeoutSeconds"] = json!(15);
    map["bindings"].as_array_mut().unwrap().push(child);
    let out = run(
        dir,
        &map,
        &[
            "--tree",
            "--input-cache",
            "cache",
            "--export-dataset",
            "export",
            "--dataset-issuer",
            "ci",
            "--dataset-id",
            "one",
            "--dataset-scope",
            "org",
        ],
    );
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert_eq!(jobs(dir).len(), 2);
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("expired planned input"),
        "{out:?}"
    );
    assert!(!dir.join("export/dataset.json").exists());
    assert!(
        fs::read_dir(dir.join("cache"))
            .unwrap()
            .all(|e| e.unwrap().file_name() == ".input-lock")
    );
}

#[cfg(unix)]
#[test]
fn sqlite_example_collects_once_and_replays_without_worker_access() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/input-workers");
    let bin = Path::new(env!("CARGO_BIN_EXE_seikika")).parent().unwrap();
    let paths = std::env::var_os("PATH").unwrap();
    let path = std::env::join_paths(
        std::iter::once(bin.to_path_buf()).chain(std::env::split_paths(&paths)),
    )
    .unwrap();
    let output = Command::new("python3")
        .args(["-I", "-B", "demo.py"])
        .env("PATH", path)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}
