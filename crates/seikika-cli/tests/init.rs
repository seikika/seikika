//! Exercise `seikika init` and load its output with the normal portal commands.

use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(seikika_exec::run::new_id("seikika-init"));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn command(&self, args: &[&str], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .args(args)
            .current_dir(&self.0)
            .env("SEIKIKA_CACHE_DIR", self.0.join("cache"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }

    fn ok(&self, args: &[&str], input: &str) -> String {
        let output = self.command(args, input);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_package(source: &Path, cached: &Path) {
    fs::create_dir_all(cached).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let dest = cached.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_package(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
}

fn install_packages(temp: &Scratch, portal: &str, manifest: &Value) {
    // Seed the usual cache from the checkout so the wizard and install can be tested offline.
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for package in manifest["include"].as_array().unwrap() {
        let spec = seikika_model::package::parse_git(package["package"].as_str().unwrap()).unwrap();
        assert_eq!((&*spec.owner, &*spec.repo), ("seikika", "seikika"));
        assert!(matches!(
            seikika_model::package::git_ref(&spec.version),
            seikika_model::package::GitRef::Commit(_)
        ));
        let subdir = spec.subdir.unwrap();
        let cached = temp
            .0
            .join("cache/packages/seikika/seikika")
            .join(spec.version)
            .join(&subdir);
        copy_package(&repo.join(subdir), &cached);
    }
    temp.ok(&["install", portal], "");
    temp.ok(&["install", portal, "--frozen"], "");
}

#[test]
fn init_defaults_are_scriptable_and_refuse_to_replace_an_existing_portal() {
    let temp = Scratch::new();
    let output = temp.ok(&["init", "--yes"], "");
    for name in ["runner", "assessments", "workspace"] {
        assert!(output.contains(&format!("seikika-connector-{name}")));
    }
    assert!(output.contains("seikika-meta-signals"));
    assert!(output.contains("seikika install .seikika"));
    let path = temp.0.join(".seikika/seikika.yaml");
    let contents = fs::read_to_string(&path).unwrap();
    assert!(contents.contains("builtin:workspace"));
    assert!(contents.contains("links-resolve"));
    let manifest: Value = serde_norway::from_str(&contents).unwrap();
    let packages = manifest["include"].as_array().unwrap();
    assert_eq!(packages.len(), 1);
    assert!(
        packages[0]["package"]
            .as_str()
            .unwrap()
            .starts_with("github:seikika/seikika/packages/meta-scoring@")
    );

    let output = temp.ok(&["init", "interactive"], "\n\n\n\n");
    assert!(output.contains("[meta-scoring]"));
    assert_eq!(
        fs::read_to_string(temp.0.join("interactive/seikika.yaml")).unwrap(),
        contents
    );

    install_packages(&temp, ".seikika", &manifest);
    temp.ok(&["validate", ".seikika"], "");

    let output = temp.command(&["init", "--yes"], "");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("already exists"));
    assert_eq!(fs::read_to_string(path).unwrap(), contents);
}

#[test]
fn init_scaffolds_a_runnable_sarif_ratchet_and_protects_existing_workflows() {
    let temp = Scratch::new();
    let args = ["init", "--ratchet-sarif", r#"["cat", "lint output.sarif"]"#];
    let workflow = temp.0.join(".github/workflows/seikika-ratchet.yml");
    fs::create_dir_all(workflow.parent().unwrap()).unwrap();
    fs::write(&workflow, "owner's workflow").unwrap();
    assert_eq!(temp.command(&args, "").status.code(), Some(2));
    assert_eq!(fs::read_to_string(&workflow).unwrap(), "owner's workflow");
    assert!(!temp.0.join(".seikika/seikika.yaml").exists());
    fs::remove_file(&workflow).unwrap();

    let output = temp.ok(&args, "");
    assert!(output.contains("seikika-connector-runner, seikika-connector-assessments"));
    assert!(output.contains("--baseline .seikika/results.json --update"));
    let text = fs::read_to_string(temp.0.join(".seikika/seikika.yaml")).unwrap();
    let manifest: Value = serde_norway::from_str(&text).unwrap();
    assert_eq!(
        manifest["connectors"][0]["config"]["jobs"][0]["command"],
        json!(["cat", "lint output.sarif"])
    );
    assert!(
        fs::read_to_string(workflow)
            .unwrap()
            .contains("actions/ratchet@")
    );
    temp.ok(&["validate", ".seikika"], "");
    replay_sarif_gate(&temp);
}

fn replay_sarif_gate(temp: &Scratch) {
    let fixtures = temp.0.join(".seikika/fixtures");
    fs::create_dir_all(&fixtures).unwrap();
    let result = |messages: &[&str]| {
        let findings: Vec<_> = messages.iter().enumerate().map(|(index, message)| {
            json!({"line": index + 1, "ruleId": "F401", "message": message, "suppressed": false})
        }).collect();
        fs::write(
            fixtures.join("runner.ndjson"),
            json!({
                "type": "record", "kind": "lint", "externalId": "lint:app.py",
                "data": {"path": "app.py", "findings": findings, "command": "ruff check"}
            })
            .to_string(),
        )
        .unwrap();
    };
    result(&["existing import"]);
    let command = [
        "report",
        ".seikika",
        "--fixtures",
        "--baseline",
        ".seikika/results.json",
    ];
    temp.ok(&[command.as_slice(), &["--update"]].concat(), "");
    let ci = [command.as_slice(), &["--ci"]].concat();
    result(&["existing import", "new import"]);
    let blocked = temp.command(&ci, "");
    assert_eq!(blocked.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&blocked.stdout).contains("+ at line 2: F401 new import"));
    result(&["existing import"]);
    temp.ok(&ci, "");
}

#[test]
fn init_can_start_empty_and_cancel_without_writing() {
    let temp = Scratch::new();
    let output = temp.command(&["init", "canceled"], "portal\ngroup:platform\n");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("setup canceled"));
    assert!(!temp.0.join("canceled").exists());

    let output = temp.ok(&["init", "blank"], "\n\nnone\nnone\n");
    assert!(!output.contains("seikika-meta-signals"));
    temp.ok(&["validate", "blank"], "");
    let manifest = temp.0.join("blank/seikika.yaml");
    assert!(
        !fs::read_to_string(&manifest)
            .unwrap()
            .contains("meta-scoring")
    );
    let alternate = temp.0.join("blank/seikika.yml");
    fs::rename(&manifest, &alternate).unwrap();
    let output = temp.command(&["init", "blank", "--yes"], "");
    assert_eq!(output.status.code(), Some(2));
    assert!(alternate.is_file());
    assert!(!manifest.exists());
}

#[test]
fn init_combines_connectors_and_packages_into_an_installable_portal() {
    let temp = Scratch::new();
    let answers = concat!(
        "demo\ngroup:platform\n",
        "unlisted\n2, gitlab, git-files, runner, scim, 2\n",
        "1,2,3,4,5,6,7,8,9\n",
        "[\"src/**/*.rs\"]\n-1\n120\n",       // file-size
        "acme\ndemo\n\n",                     // github-actions
        "[\"src/**/*.rs\"]\n[\nlegacy_api\n", // pattern-count
        "py-lint\nPythonFile\nruff\n0.14.0\n[\"ruff\",\"check\",\"--output-format\",\"sarif\"]\n",
        ".semgrep/rules\n\n",                          // semgrep
        "checkout\ngroup:platform\n[\"readiness\"]\n", // sre
        "acme\nacme/platform\nacme\n\n[\"checks\"]\n", // connector settings
    );
    let output = temp.ok(&["init", "new portal"], answers);
    assert!(output.contains("Choose from the options above"));
    assert!(output.contains("Enter a positive whole number"));
    assert!(output.contains("Enter a valid Rust regular expression"));
    assert!(output.contains("Adding Workspace for github-actions"));
    assert!(output.contains("seikika install -- 'new portal'"));

    let text = fs::read_to_string(temp.0.join("new portal/seikika.yaml")).unwrap();
    let manifest: Value = serde_norway::from_str(&text).unwrap();
    assert_eq!(manifest["portal"]["owner"], "group:platform");
    let connectors = manifest["connectors"].as_array().unwrap();
    assert_eq!(connectors.len(), 6);
    assert_eq!(connectors[0]["config"]["token"], "${env:GITHUB_TOKEN}");
    let workspace = connectors
        .iter()
        .find(|c| c["name"] == "workspace")
        .unwrap();
    assert_eq!(
        workspace["records"],
        json!([
            "doc",
            "workflow",
            "action-ref",
            "js-workspace",
            "expo-app",
            "storybook"
        ])
    );
    assert_eq!(manifest["include"][0]["with"]["limit"], 120);

    install_packages(&temp, "new portal", &manifest);
    temp.ok(&["validate", "new portal"], "");
}
