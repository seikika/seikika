//! Exercise trust boundaries and gates through the public command.
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use tempfile::TempDir;

struct Repo {
    root: TempDir,
    revision: String,
}

fn command(root: &Path, bin: &str, args: &[&str]) -> Output {
    Command::new(bin)
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}
fn write(root: &Path, path: &str, value: &Value) {
    fs::write(root.join(path), serde_json::to_vec(value).unwrap()).unwrap();
}
impl Repo {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("one.py"), "").unwrap();
        fs::write(root.path().join("two.py"), "").unwrap();
        for args in [
            &["init", "-q"][..],
            &["add", "."],
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=x@example.invalid",
                "commit",
                "-qm",
                "initial",
            ],
        ] {
            assert!(command(root.path(), "git", args).status.success());
        }
        let revision =
            String::from_utf8(command(root.path(), "git", &["rev-parse", "HEAD"]).stdout)
                .unwrap()
                .trim()
                .to_owned();
        write(
            root.path(),
            "policy.json",
            &json!({"format":"seikika-capabilities/v1","requirements":[{"team":"sdk","capability":"lint","files":["**/*.py"]}]}),
        );
        Self { root, revision }
    }
    fn bundle(&self) -> Value {
        json!({"format":"seikika-check-runs/v1","revision":self.revision,"runs":[
            {"id":"r","team":"sdk","capability":"lint","engine":"any","provider":"any",
             "providerVersion":"1","engineVersion":"1","scope":"patch","status":"completed","source":{
                "kind":"outcomes","subjects":[{"path":"one.py","state":"findings","rules":["R1"]},{"path":"two.py","state":"evaluated"}]}}]})
    }
    fn run(&self, bundle: &Value, code: i32) -> Value {
        write(self.root.path(), "bundle.json", bundle);
        let result = command(
            self.root.path(),
            env!("CARGO_BIN_EXE_seikika"),
            &[
                "tools",
                "coverage",
                "runs",
                "--policy",
                "policy.json",
                "--evidence",
                "bundle.json",
                "--fail-on-gap",
                "--format",
                "json",
            ],
        );
        assert_eq!(
            result.status.code(),
            Some(code),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        if code == 2 {
            assert!(result.stdout.is_empty());
            assert!(!result.stderr.is_empty());
            Value::Null
        } else {
            serde_json::from_slice(&result.stdout).unwrap()
        }
    }
}

#[test]
fn committed_scope_deduplicates_implementations_and_preserves_findings() {
    let repo = Repo::new();
    fs::write(repo.root.path().join("untracked.py"), "").unwrap();
    fs::remove_file(repo.root.path().join("one.py")).unwrap();
    let mut b = repo.bundle();
    let mut extra = b["runs"][0].clone();
    extra["id"] = json!("r2");
    b["runs"].as_array_mut().unwrap().push(extra);
    let doc = repo.run(&b, 0);
    let row = &doc["requirements"][0];
    assert_eq!(row["expected"], 2);
    assert_eq!(row["evaluated"], 2);
    assert_eq!(row["implementations"]["any / any"], 2);
    assert_eq!(
        doc["runs"]["r"]["subjects"]["one.py"]["rules"],
        json!(["R1"])
    );
    assert_eq!(repo.run(&b, 0), doc);
}

#[test]
fn skipped_error_targeted_and_missing_stay_open() {
    let repo = Repo::new();
    for state in ["skipped", "error", "targeted"] {
        let mut b = repo.bundle();
        b["runs"][0]["source"]["subjects"] = json!([{"path":"one.py","state":state}]);
        assert_eq!(
            repo.run(&b, 1)["requirements"][0]["missing"],
            json!(["one.py", "two.py"])
        );
    }
    let mut b = repo.bundle();
    b["runs"] = json!([]);
    assert_eq!(repo.run(&b, 1)["requirements"][0]["evaluated"], 0);
    write(
        repo.root.path(),
        "policy.json",
        &json!({"format":"seikika-capabilities/v1","requirements":[{"team":"sdk","capability":"lint","files":["**/*.go"]}]}),
    );
    assert_eq!(repo.run(&b, 1)["requirements"][0]["expected"], 0);
}

#[test]
fn rejects_stale_misattributed_and_inconsistent_evidence() {
    let repo = Repo::new();
    for (pointer, value) in [
        ("/revision", json!("stale")),
        ("/runs/0/team", json!("other")),
        ("/runs/0/status", json!("skipped")),
        ("/runs/0/status", json!("error")),
        ("/runs/0/source/subjects/1/path", json!("one.py")),
        ("/runs/0/source/subjects/1/path", json!("../secret")),
        ("/runs/0/source/subjects/0/state", json!("evaluated")),
        ("/runs/0/engineVersion", json!("")),
    ] {
        let mut b = repo.bundle();
        *b.pointer_mut(pointer).unwrap() = value;
        repo.run(&b, 2);
    }
    let mut b = repo.bundle();
    b["runs"][0]["typo"] = json!(true);
    repo.run(&b, 2);
    let mut b = repo.bundle();
    let duplicate = b["runs"][0].clone();
    b["runs"].as_array_mut().unwrap().push(duplicate);
    repo.run(&b, 2);
}

#[test]
fn mega_batch_and_errors_yield_no_file_credit_and_corrupt_artifacts_fail() {
    use sha2::{Digest, Sha256};
    let repo = Repo::new();
    let mut b = repo.bundle();
    b["runs"][0]["provider"] = json!("megalinter");
    let report = json!({"linters":[{"name":"PYTHON_CUSTOM","is_active":true,"linter_name":"any","files_lint_results":[
        {"file":"one.py","fixed":false,"status":null,"status_code":null},
        {"file":"two.py","fixed":false,"status":"error","status_code":1}]}]});
    let bytes = serde_json::to_vec(&report).unwrap();
    fs::write(repo.root.path().join("mega.json"), &bytes).unwrap();
    let sha: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    b["runs"][0]["source"] = json!({"kind":"megalinter","descriptor":"PYTHON_CUSTOM","report":{"path":"mega.json","sha256":sha}});
    let doc = repo.run(&b, 1);
    assert_eq!(doc["runs"]["r"]["subjects"]["one.py"]["state"], "targeted");
    assert_eq!(doc["runs"]["r"]["subjects"]["two.py"]["state"], "error");
    b["runs"][0]["source"]["descriptor"] = json!("MISSING");
    repo.run(&b, 2);
    b["runs"][0]["source"]["descriptor"] = json!("PYTHON_CUSTOM");
    fs::write(repo.root.path().join("mega.json"), "{}").unwrap();
    repo.run(&b, 2);
}

#[test]
fn discovery_distinguishes_plugins_hooks_and_ci_environment_overrides() {
    let repo = Repo::new();
    for (path, text) in [
        (
            ".qlty/qlty.toml",
            "[[plugin]]\nname='ruff'\n[[plugin]]\nname='off'\nmode='disabled'\n",
        ),
        (
            ".trunk/trunk.yaml",
            "lint: {enabled: [ruff@1, eslint@2], disabled: [eslint]}",
        ),
        (
            ".pre-commit-config.yaml",
            "repos: [{repo: local, hooks: [{id: check-mine}]}]",
        ),
        (".mega-linter.yml", "ENABLE_LINTERS: [PYTHON_RUFF]"),
        (
            ".github/workflows/check.yml",
            "env: {VALIDATE_RUST: true, VALIDATE_PYTHON_RUFF: true}\njobs:\n  lint:\n    steps:\n      - uses: super-linter/super-linter/slim@v8\n        env: {VALIDATE_RUST: false}\n",
        ),
    ] {
        let p = repo.root.path().join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    let result = command(
        repo.root.path(),
        env!("CARGO_BIN_EXE_seikika"),
        &["tools", "find", "--format", "json"],
    );
    assert!(result.status.success());
    let doc: Value = serde_json::from_slice(&result.stdout).unwrap();
    let providers = doc["providers"].as_array().unwrap();
    for (name, want) in [
        ("qlty", "ruff"),
        ("trunk", "ruff"),
        ("megalinter", "PYTHON_RUFF"),
        ("super-linter", "PYTHON_RUFF"),
        ("pre-commit", "check-mine"),
    ] {
        let provider = providers.iter().find(|p| p["name"] == name).unwrap();
        assert_eq!(provider["declarations"], json!([want]));
    }
    let ruff = doc["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["tool"] == "ruff")
        .unwrap();
    assert!(ruff["next"].as_str().unwrap().contains("existing runner"));
}
