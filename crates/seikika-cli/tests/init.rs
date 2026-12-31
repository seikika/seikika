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
fn operator_router_links_its_guides_and_shows_a_working_validation_example() {
    let skills =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/seikika-operator/skills");
    let router = skills.join("seikika");
    let entries: Vec<_> = fs::read_dir(&skills)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|dir| dir.join("SKILL.md").is_file())
        .collect();
    assert_eq!(entries, std::slice::from_ref(&router));
    let body = fs::read_to_string(router.join("SKILL.md")).unwrap();
    for guide in ["references/build.md", "references/review.md"] {
        assert!(
            body.contains(&format!("]({guide})")),
            "missing route to {guide}"
        );
        assert!(
            !fs::read_to_string(router.join(guide))
                .unwrap()
                .trim()
                .is_empty()
        );
    }

    let temp = Scratch::new();
    temp.ok(&["init"], "\n\nnone\nnone\n");
    assert!(body.contains("```sh\nseikika --help\nseikika validate .seikika\n```"));
    temp.ok(&["validate", ".seikika"], "");
    fs::write(temp.0.join(".seikika/seikika.yaml"), "portal: [").unwrap();
    let invalid = temp.command(&["validate", ".seikika"], "");
    assert_eq!(invalid.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("not valid YAML or JSON"));
}

#[test]
fn init_defaults_are_scriptable_and_refuse_to_replace_an_existing_portal() {
    let temp = Scratch::new();
    let output = temp.ok(&["init", "--yes"], "");
    for name in ["runner", "assessments"] {
        assert!(output.contains(&format!("seikika-connector-{name}")));
    }
    assert!(output.contains("seikika install .seikika"));
    assert!(output.contains("seikika-meta-signals"));
    assert!(output.contains("seikika test .seikika"));
    assert!(output.contains("seikika assess check --queue --with-briefs .seikika"));
    let path = temp.0.join(".seikika/seikika.yaml");
    let contents = fs::read_to_string(&path).unwrap();
    assert!(!output.contains("seikika-connector-workspace"));
    assert!(!contents.contains("inspect:"));
    assert!(output.contains("seikika-facts"));
    assert!(contents.contains("seikika-facts"));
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

    temp.ok(&["init", "blank"], "\n\nnone\nnone\n");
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
    let jobs = workspace["config"]["jobs"].as_array().unwrap();
    assert_eq!(jobs.len(), 4);
    for job in jobs {
        assert!(output.contains(job["command"][0].as_str().unwrap()));
    }
    assert_eq!(manifest["include"][0]["with"]["limit"], 120);

    install_packages(&temp, "new portal", &manifest);
    temp.ok(&["validate", "new portal"], "");
}

#[test]
fn default_portal_inherits_only_package_definitions_and_tests_local_docs() {
    let temp = Scratch::new();
    temp.ok(&["init", "--yes"], "");
    let path = temp.0.join(".seikika/seikika.yaml");
    let mut manifest: Value = serde_norway::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    install_packages(&temp, ".seikika", &manifest);
    temp.ok(&["test", ".seikika"], "");
    let load = || {
        let src = seikika_model::load::load(path.parent().unwrap()).unwrap();
        let (m, errors) = seikika_model::validate_source(&src);
        assert!(errors.is_empty(), "{errors:?}");
        m.unwrap()
    };
    // Resolve packages from this consumer's offline cache in the CLI subprocess.
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/meta-scoring");
    let vendored = temp.0.join(".seikika/packages/meta-scoring");
    copy_package(&package, &vendored);
    manifest["include"][0]["package"] = json!("packages/meta-scoring");
    let save = |v: &Value| fs::write(&path, serde_norway::to_string(v).unwrap()).unwrap();
    save(&manifest);
    let reviews = || seikika_connect::assessment::package::reviews(&load());
    let bound = reviews().unwrap();
    assert_eq!(bound.len(), 21);
    assert!(
        bound
            .iter()
            .all(|r| r.document["entity"] != "scorecard:portal/docs"
                && r.document["entity"] != "portal:portal")
    );
    // Publication gate for this package. The loader must still accept honest
    // negative findings in other bundles.
    for review in &bound {
        let verdicts = review.document["verdicts"].as_array().unwrap();
        assert_eq!(verdicts.len(), 6);
        for verdict in verdicts {
            assert_eq!(verdict["verdict"], "pass", "{} {verdict}", review.source);
        }
    }
    assert_local_priority(&temp, &bound);
    check_guidance_versions(load(), &vendored.join("reviews.json"));
    manifest["include"][0]["with"]["titleChars"] = json!(15);
    save(&manifest);
    let changed = reviews().unwrap();
    assert_eq!(changed.len(), 20);
    assert!(
        changed
            .iter()
            .all(|r| r.document["entity"] != "scorecard:portal/meta-scorecard")
    );
    manifest["include"][0]["reviews"] = json!(false);
    save(&manifest);
    assert!(reviews().unwrap().is_empty());
    manifest["include"][0]["reviews"] = json!(true);
    manifest["include"][0]["with"]
        .as_object_mut()
        .unwrap()
        .remove("titleChars");
    save(&manifest);
    let file = vendored.join("reviews.json");
    let mut data: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let first = data["reviews"][0].clone();
    // The bundle contains the excerpt itself. Neither it nor a copy in
    // a separate file can stand in for the declaration.
    fs::write(
        vendored.join("other.txt"),
        first["verdicts"][0]["quotes"][0]["text"].as_str().unwrap(),
    )
    .unwrap();
    for path in ["reviews.json", "other.txt"] {
        data["reviews"][0]["verdicts"][0]["quotes"][0]["path"] = json!(path);
        fs::write(&file, data.to_string()).unwrap();
        assert!(reviews().is_err(), "{path}");
    }
    data["reviews"][0] = first.clone();
    assert_eq!(data["format"], "seikika.definition-reviews/2");
    // A real quote on another subject used to pass. Replaying the old
    // format also checks that installations pinned to it remain readable.
    let verdict = "/reviews/0/verdicts/0";
    let unrelated = data["reviews"][1]["verdicts"][0]["quotes"].clone();
    data.pointer_mut(verdict).unwrap()["quotes"] = unrelated;
    fs::write(&file, data.to_string()).unwrap();
    assert!(
        reviews()
            .err()
            .unwrap()
            .contains("quote the reviewed definition")
    );
    data["format"] = json!("seikika.definition-reviews/1");
    fs::write(&file, data.to_string()).unwrap();
    assert_eq!(reviews().unwrap().len(), 21);
    data["format"] = json!("seikika.definition-reviews/2");
    let manifest = load();
    let question = &manifest
        .rubrics
        .iter()
        .find(|r| r.name == "scorecard-quality")
        .unwrap()
        .criteria[0]
        .question;
    for copied in [
        json!(question.to_uppercase()),
        first["verdicts"][0]["quotes"][0]["text"].clone(),
    ] {
        data["reviews"][0] = first.clone();
        data.pointer_mut(verdict).unwrap()["reason"] = copied;
        fs::write(&file, data.to_string()).unwrap();
        assert!(reviews().is_err());
    }
    for (pointer, invalid) in [
        ("/verdicts/0/quotes/0/path", json!("../outside")),
        ("/verdicts/0/quotes/0/text", json!("fabricated evidence")),
        ("/name", json!("docs")),
        ("/verdicts", json!([])),
        ("/assessor/name", json!("")),
    ] {
        data["reviews"][0] = first.clone();
        *data["reviews"][0].pointer_mut(pointer).unwrap() = invalid;
        fs::write(&file, data.to_string()).unwrap();
        assert!(reviews().is_err(), "{pointer}");
    }
    data["reviews"][0] = first.clone();
    data["reviews"].as_array_mut().unwrap().push(first);
    fs::write(file, data.to_string()).unwrap();
    assert!(reviews().is_err());
}

#[test]
fn init_preserves_existing_starter_files() {
    let temp = Scratch::new();
    fs::create_dir_all(temp.0.join(".seikika/tests")).unwrap();
    let path = temp.0.join(".seikika/tests/docs.yaml");
    fs::write(&path, "operator data").unwrap();
    assert!(!temp.command(&["init", "--yes"], "").status.success());
    assert_eq!(fs::read_to_string(path).unwrap(), "operator data");
    assert!(!temp.0.join(".seikika/seikika.yaml").exists());
}

fn assert_local_priority(
    temp: &Scratch,
    bound: &[seikika_connect::assessment::package::BoundReview],
) {
    let portal = temp.0.join(".seikika");
    let mut rows = Vec::new();
    for name in ["meta-rule", "docs"] {
        let hash = bound
            .iter()
            .find(|r| r.document["entity"] == format!("scorecard:portal/{name}"))
            .map(|r| r.document["subjectHash"].clone())
            .unwrap_or(json!("0123456789ab"));
        rows.push(json!({"type":"record","kind":"scorecard","externalId":format!("scorecard:portal/{name}"),"data":{"described":true,"explained":true,"fixtureLevels":{"none":1,"ready":1},"hash":hash,"kind":"Thing","levels":["ready"],"links":1,"maxRulesPerLevel":1,"meta":false,"name":name,"owner":"group:demo","portal":"portal","rules":1,"rulesPerLevel":{"ready":1},"tested":true,"title":"Fixture","titleChars":7,"track":"standards"}}).to_string());
    }
    fs::write(portal.join("fixtures/seikika.ndjson"), rows.join("\n")).unwrap();
    let read = |args: &[&str]| -> Value {
        let mut cmd = vec!["assess", "check", ".seikika", "--fixtures", "-o", "json"];
        cmd.extend_from_slice(args);
        serde_json::from_str(&temp.ok(&cmd, "")).unwrap()
    };
    let usage = |local, imported| {
        let row = temp
            .ok(&["describe", "portal", ".seikika"], "")
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|r| r["externalId"] == "rubric:portal/scorecard-quality")
            .unwrap();
        let data = &row["data"];
        assert_eq!(data["assessments"], local);
        assert_eq!(data["refreshVerdicts"], local * 6);
        assert_eq!(data["packageAssessments"], imported);
    };
    usage(0, 18);
    let queue = read(&["--queue", "--with-briefs"]);
    let items = queue["queue"].as_array().unwrap();
    assert_eq!(items[0]["entity"], "scorecard:portal/docs");
    assert!(
        items
            .iter()
            .all(|r| r["entity"] != "scorecard:portal/meta-rule")
    );
    assert!(
        items[0]["assessmentPath"]
            .as_str()
            .unwrap()
            .starts_with("assessments/")
    );
    let current = read(&[]);
    let inherited = current["rubrics"]["scorecard-quality"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["entity"] == "scorecard:portal/meta-rule")
        .unwrap();
    assert!(inherited["packageReview"].is_string());
    assert_eq!(inherited["state"], "fresh");
    assert_eq!(inherited["verdict"], "pass");
    assert_inherited_repair(&portal, &read);
    // The publisher refreshes inherited judgments. A local override transfers
    // that obligation even when the local judgment is stale.
    let mut local = bound
        .iter()
        .find(|r| r.document["entity"] == inherited["entity"])
        .unwrap()
        .document
        .clone();
    local["assessor"]["name"] = json!("local");
    local["subjectHash"] = json!("000000000000");
    fs::create_dir_all(portal.join("assessments")).unwrap();
    fs::write(portal.join("assessments/local.json"), local.to_string()).unwrap();
    usage(1, 17);
    let listing = read(&[]);
    let row = listing["rubrics"]["scorecard-quality"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["entity"] == inherited["entity"])
        .unwrap();
    assert_eq!(row["state"], "stale");
    assert!(row.get("packageReview").is_none());
}

fn assert_inherited_repair(portal: &Path, read: &impl Fn(&[&str]) -> Value) {
    let file = portal.join("packages/meta-scoring/reviews.json");
    let original = fs::read(&file).unwrap();
    let mut data: Value = serde_json::from_slice(&original).unwrap();
    let row = data["reviews"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["name"] == "meta-rule")
        .unwrap();
    row["verdicts"][0]["verdict"] = json!("fail");
    row["verdicts"][0]["suggestion"] = json!("Split unrelated concerns into separate cards.");
    fs::write(&file, data.to_string()).unwrap();
    let queue = read(&["--queue", "--with-briefs"]);
    fs::write(file, original).unwrap();
    let items = queue["queue"].as_array().unwrap();
    assert_eq!(items[0]["entity"], "scorecard:portal/docs");
    let repair = items
        .iter()
        .find(|r| r["entity"] == "scorecard:portal/meta-rule")
        .unwrap();
    assert_eq!(repair["action"], "repair");
    assert!(repair["packageReview"].is_string());
    assert!(
        repair["assessmentPath"]
            .as_str()
            .unwrap()
            .starts_with("assessments/")
    );
}

fn check_guidance_versions(mut m: seikika_model::Manifest, file: &Path) {
    use seikika_connect::assessment::package::{pins, reviews};
    use sha2::{Digest, Sha256};
    let pin = |m: &seikika_model::Manifest| {
        pins(m, "Scorecard", "meta-rubric", "scorecard-quality").unwrap()
    };
    let original = pin(&m);
    let index = m
        .scorecards
        .iter()
        .position(|s| s.name == "meta-rubric")
        .unwrap();
    let mut legacy = m.scorecards[index].clone();
    legacy.owner.clear();
    legacy.track = None;
    let exact = Sha256::digest(serde_json::to_vec(&legacy).unwrap());
    let bytes = fs::read(file).unwrap();
    let mut bundle: Value = serde_json::from_slice(&bytes).unwrap();
    let row = bundle["reviews"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["name"] == "meta-rubric")
        .unwrap();
    row["definitionSha256"] = json!(exact.iter().map(|b| format!("{b:02x}")).collect::<String>());
    fs::write(file, bundle.to_string()).unwrap();
    assert_eq!(reviews(&m).unwrap().len(), 21);

    let guidance = m.scorecards[index].guidance.as_mut().unwrap();
    guidance.source.as_mut().unwrap().version = "99.0.0".into();
    assert_eq!(
        reviews(&m).unwrap().len(),
        20,
        "legacy pins require an exact match"
    );
    fs::write(file, bytes).unwrap();
    let bumped = pin(&m);
    assert_ne!(original["subjectHash"], bumped["subjectHash"]);
    assert_eq!(original["definitionSha256"], bumped["definitionSha256"]);
    assert_eq!(reviews(&m).unwrap().len(), 21);

    m.scorecards[index]
        .guidance
        .as_mut()
        .unwrap()
        .procedure
        .push_str(" Changed.");
    assert_eq!(reviews(&m).unwrap().len(), 20);
}

/// The example's repositories: `org` defines the groups and users, and `web` tries to add mallory
/// to the administrators' group.
fn example_catalog() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/backstage-files")
}

fn init_catalog(temp: &Scratch, args: &[&str]) -> Output {
    let repos = example_catalog().join("repos");
    let mut all = vec!["init", "portal", "--from-catalog", repos.to_str().unwrap()];
    all.extend(args);
    temp.command(&all, "")
}

#[test]
fn init_writes_a_valid_shared_portal_from_catalog_files() {
    let temp = Scratch::new();
    let admin = ["--org-from", "org", "--admin", "Grace@acme.example"];
    let output = init_catalog(&temp, &[&admin[..], &["--name", "acme"]].concat());
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(
        said.contains("Administrator: user:grace@acme.example."),
        "{said}"
    );
    assert!(said.contains("seikika token create --user catalog-reader --scope read"));

    let portal = temp.0.join("portal");
    let written = fs::read_to_string(portal.join("seikika.yaml")).unwrap();
    assert!(!written.contains("__NAME__") && !written.contains("__ADMIN__"));
    let manifest: Value = serde_norway::from_str(&written).unwrap();
    assert_eq!(manifest["portal"]["owner"], "group:default/platform");
    let config = &manifest["connectors"][0]["config"];
    assert_eq!(config["backstage"]["orgFrom"], json!(["org"]));
    assert_eq!(
        config["paths"],
        json!(["catalog-info.yaml"]),
        "a Location names the rest"
    );
    let tuples = &manifest["authz"]["tuples"][0]["static"];
    assert_eq!(tuples[1]["user"], "user:grace@acme.example");
    let model = fs::read_to_string(portal.join("authz/model.fga")).unwrap();
    let example = fs::read_to_string(example_catalog().join("authz/model.fga")).unwrap();
    assert_eq!(model, example, "the example's tests cover this policy");

    let named = Scratch::new();
    let output = init_catalog(&named, &[&admin[..], &["--name", "true"]].concat());
    assert!(output.status.success(), "{output:?}");
    let odd = fs::read_to_string(named.0.join("portal/seikika.yaml")).unwrap();
    let odd: Value = serde_norway::from_str(&odd).unwrap();
    assert_eq!(odd["portal"]["name"], "true");

    // The published package, from the checkout, so that the test needs no network.
    let pinned = concat!(
        "package: github:seikika/seikika/packages/backstage@v",
        env!("CARGO_PKG_VERSION")
    );
    assert!(written.contains(pinned), "{written}");
    let local = written.replace(pinned, "package: ./packages/backstage");
    let package = example_catalog().join("../../packages/backstage");
    copy_package(&package, &portal.join("packages/backstage"));
    fs::write(portal.join("seikika.yaml"), local).unwrap();
    temp.ok(&["validate", "portal"], "");
}

#[test]
fn init_from_catalog_files_never_guesses_who_gets_access() {
    let temp = Scratch::new();
    let refused = |args: &[&str], expected: &[&str]| {
        let output = init_catalog(&temp, args);
        let said = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {said}");
        for text in expected {
            assert!(said.contains(text), "{args:?} should say {text}: {said}");
        }
        assert!(!temp.0.join("portal").exists(), "nothing is written");
    };
    refused(
        &[],
        &[
            "--org-from is needed",
            "org (2 groups, 2 people)",
            "web (1 groups",
        ],
    );
    refused(
        &["--org-from", "org", "--admin", "grace"],
        &[
            "no group or person",
            "ada@acme.example, grace@acme.example",
            "every member an administrator",
            "group:default/platform",
        ],
    );
    refused(
        &["--org-from", "payments", "--admin", "ada@acme.example"],
        &["defines no groups or users"],
    );
    refused(
        &["--org-from", "org", "--owner", "nobody"],
        &["defines no such group", "group:default/"],
    );
    // `web` lists mallory as a member, but no repository the operator trusts defines that person.
    refused(
        &["--org-from", "org", "--admin", "mallory@acme.example"],
        &["no group or person"],
    );
}

#[test]
fn init_from_catalog_files_names_no_administrator_by_itself() {
    let temp = Scratch::new();
    let output = init_catalog(&temp, &["--org-from", "org"]);
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(said.contains("Administrator: none"), "{said}");
    let owner = "Portal owner: group:maintainers, a group that org does not define.";
    assert!(said.contains(owner), "{said}");
    let text = fs::read_to_string(temp.0.join("portal/seikika.yaml")).unwrap();
    let manifest: Value = serde_norway::from_str(&text).unwrap();
    let tuples = &manifest["authz"]["tuples"][0]["static"];
    let tuples = tuples.as_array().unwrap();
    assert_eq!(tuples.len(), 1, "only that everyone may read: {tuples:?}");
    assert_eq!(tuples[0]["relation"], "viewer");
}

#[test]
fn init_from_catalog_files_takes_the_portal_owner_by_its_short_name() {
    let temp = Scratch::new();
    let output = init_catalog(&temp, &["--org-from", "org", "--owner", "platform"]);
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(
        said.contains("Portal owner: group:default/platform."),
        "{said}"
    );
    assert!(said.contains("Administrator: none"), "{said}");
}

#[cfg(unix)]
#[test]
fn init_writes_files_that_strangers_cannot_change() {
    use std::os::unix::fs::PermissionsExt as _;
    let temp = Scratch::new();
    let repos = example_catalog().join("repos");
    let init = "umask 0000; exec \"$0\" init portal --from-catalog \"$1\" --org-from org";
    let output = Command::new("sh")
        .args(["-c", init, env!("CARGO_BIN_EXE_seikika")])
        .arg(repos)
        .current_dir(&temp.0)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    for name in ["", "seikika.yaml", "authz", "authz/model.fga"] {
        let file = temp.0.join("portal").join(name);
        let mode = fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o002, 0, "{} has mode {mode:o}", file.display());
    }
}

#[test]
fn init_from_catalog_files_accepts_a_group_and_finds_other_file_names() {
    let temp = Scratch::new();
    let org = temp.0.join("repos/people");
    fs::create_dir_all(&org).unwrap();
    let team = "apiVersion: backstage.io/v1alpha1\nkind: Group\nmetadata: {name: 'Core # 1', namespace: ops}\n";
    fs::write(org.join("org.yaml"), team).unwrap();
    fs::write(org.join("ci.yaml"), "on: push\n").unwrap();
    let admin = ["--admin", "group:default/ops/core # 1"];
    let args = ["init", "portal", "--from-catalog", "repos"];
    // One repository with people is still the operator's to name: its writers decide access.
    let output = temp.command(&[&args[..], &admin[..]].concat(), "");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("--org-from is needed"), "{said}");
    assert!(!temp.0.join("portal").exists(), "nothing is written");
    let org = ["--org-from", "people"];
    temp.ok(&[&args[..], &org[..], &admin[..]].concat(), "");
    let text = fs::read_to_string(temp.0.join("portal/seikika.yaml")).unwrap();
    let manifest: Value = serde_norway::from_str(&text).unwrap();
    assert_eq!(
        manifest["connectors"][0]["config"]["paths"],
        json!(["catalog-info.yaml", "org.yaml"])
    );
    let tuples = &manifest["authz"]["tuples"][0]["static"];
    assert_eq!(tuples[1]["user"], "group:default/ops/core # 1#member");
    assert_eq!(manifest["portal"]["owner"], "group:default/ops/core # 1");
}

#[test]
fn init_from_catalog_files_works_without_groups_and_lists_people_first() {
    let temp = Scratch::new();
    let write = |repo: &str, text: &str| {
        let file = temp.0.join("repos").join(repo).join("catalog-info.yaml");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, format!("apiVersion: backstage.io/v1alpha1\n{text}\n")).unwrap();
    };
    write(
        "web",
        "kind: Component\nmetadata: {name: web}\nspec: {type: website}",
    );
    let args = ["init", "portal", "--from-catalog", "repos"];
    let output = temp.command(&[&args[..], &["--admin", "ada@acme.example"]].concat(), "");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.contains("no repository defines a group or user"),
        "{said}"
    );
    let said = temp.ok(&args, "");
    assert!(
        said.contains("nobody can sign in to this portal yet"),
        "{said}"
    );
    let text = fs::read_to_string(temp.0.join("portal/seikika.yaml")).unwrap();
    let manifest: Value = serde_norway::from_str(&text).unwrap();
    assert_eq!(
        manifest["connectors"][0]["config"]["backstage"]["orgFrom"],
        json!([])
    );

    // More repositories with a group than the message lists, and one with a person.
    for n in 0..12 {
        write(&format!("a{n:02}"), "kind: Group\nmetadata: {name: x}");
    }
    write(
        "people",
        "kind: User\nmetadata: {name: ada}\nspec: {profile: {email: ada@acme.example}}",
    );
    let output = temp.command(&["init", "other", "--from-catalog", "repos"], "");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.contains("users: people (0 groups, 1 people), a00"),
        "{said}"
    );
}

#[test]
fn init_from_catalog_files_tells_which_files_in_folders_are_not_read() {
    let temp = Scratch::new();
    let write = |path: &str, text: &str| {
        let file = temp.0.join("repos").join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    };
    let entity = |kind: &str, name: &str, spec: &str| {
        format!(
            "apiVersion: backstage.io/v1alpha1\nkind: {kind}\nmetadata: {{name: {name}}}\nspec: {{{spec}}}\n"
        )
    };
    let component = |name: &str| entity("Component", name, "type: service");
    write("org/teams/catalog-info.yaml", &entity("Group", "x", ""));
    write("mono/services/a/catalog-info.yaml", &component("a"));
    write(
        "mono/template/catalog-info.yaml",
        &component("'${{ values.name }}'"),
    );
    let init = |more: &[&str]| {
        let _ = fs::remove_dir_all(temp.0.join("portal"));
        let args = ["init", "portal", "--from-catalog", "repos"];
        temp.command(&[&args[..], &["--org-from", "org"], more].concat(), "")
    };
    let output = init(&[]);
    let said = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{said}");
    assert!(
        said.contains(
            "mono/services/a/catalog-info.yaml, org/teams/catalog-info.yaml: add --also-path"
        ),
        "{said}"
    );
    assert!(
        said.contains("--also-path 'services/**/catalog-info.yaml'"),
        "{said}"
    );
    assert_eq!(init(&["--also-path", "../x"]).status.code(), Some(2));

    let output = init(&["--also-path", "teams/catalog-info.yaml"]);
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(
        said.contains("not read by themselves: mono/services/a/catalog-info.yaml."),
        "{said}"
    );
    let text = fs::read_to_string(temp.0.join("portal/seikika.yaml")).unwrap();
    let manifest: Value = serde_norway::from_str(&text).unwrap();
    assert_eq!(
        manifest["connectors"][0]["config"]["paths"],
        json!(["catalog-info.yaml", "teams/catalog-info.yaml"])
    );

    // A Location adds them, through a second one too.
    let targets = "targets: ['./services/all.yaml']";
    write(
        "mono/catalog-info.yaml",
        &entity("Location", "mono", targets),
    );
    let targets = "target: './*/catalog-info.yaml'";
    write(
        "mono/services/all.yaml",
        &entity("Location", "all", targets),
    );
    let output = init(&["--also-path", "teams/*.yaml"]);
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(!said.contains("not read by themselves"), "{said}");
}

/// Three repositories with owners written in the ways GitHub accepts, one that already has a
/// file, and three whose owner nobody can tell.
fn repositories_without_files(temp: &Scratch) {
    let files = [
        (
            "web/CODEOWNERS",
            "* @acme/Web-Team @grace\n/docs/ @acme/writers\n",
        ),
        (
            "api/.github/CODEOWNERS",
            "* @acme/old\n* @grace @acme/platform # last rule wins\n",
        ),
        ("api/CODEOWNERS", "* @acme/ignored\n"),
        ("Shop/docs/CODEOWNERS", "* @acme/web-team\n"),
        ("kept/catalog-info.yaml", "mine\n"),
        ("kept/CODEOWNERS", "* @acme/platform\n"),
        ("bare/README.md", "# Bare\n"),
        ("personal/CODEOWNERS", "* @grace\n"),
        ("partial/CODEOWNERS", "/docs/ @acme/writers\n"),
    ];
    for (name, text) in files {
        let file = temp.0.join("repos").join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
}

fn drafted(temp: &Scratch, name: &str) -> Vec<Value> {
    let text = fs::read_to_string(temp.0.join("repos").join(name)).unwrap();
    serde_norway::Deserializer::from_str(&text)
        .map(|doc| <Value as serde::Deserialize>::deserialize(doc).unwrap())
        .filter(|doc| !doc.is_null())
        .collect()
}

#[test]
fn catalog_draft_writes_what_codeowners_and_memberships_say() {
    let temp = Scratch::new();
    repositories_without_files(&temp);
    let list = "team,email\n@acme/Web-Team, Grace@acme.example\nplatform,grace@acme.example\nplatform,\"ada@acme.example\"\nplatform,ada@other.example\n";
    fs::write(temp.0.join("teams.csv"), list).unwrap();
    let draft = ["catalog", "draft", "repos", "--members", "teams.csv"];

    let said = temp.ok(&[&draft[..], &["--dry-run"]].concat(), "");
    assert!(
        said.contains("Would write catalog-info.yaml in 3 repositories"),
        "{said}"
    );
    assert!(said.contains("\n  web: web-team\n"), "{said}");
    assert!(
        !temp.0.join("repos/org").exists() && !temp.0.join("repos/web/catalog-info.yaml").exists()
    );

    let said = temp.ok(&draft, "");
    for part in [
        "Left alone: 1 repositories",
        "bare (no CODEOWNERS)",
        "personal (its owner is no team)",
        "partial (no owner for all files)",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    for (repo, owner) in [
        ("web", "web-team"),
        ("api", "platform"),
        ("Shop", "web-team"),
    ] {
        let docs = drafted(&temp, &format!("{repo}/catalog-info.yaml"));
        assert_eq!(docs[0]["metadata"]["name"], repo);
        assert_eq!(docs[0]["spec"]["owner"], owner);
        assert_eq!(docs[0]["spec"]["lifecycle"], "unknown");
    }
    assert_eq!(
        fs::read_to_string(temp.0.join("repos/kept/catalog-info.yaml")).unwrap(),
        "mine\n"
    );
    assert!(!temp.0.join("repos/bare/catalog-info.yaml").exists());

    let org = drafted(&temp, "org/org.yaml");
    let users: Vec<_> = org.iter().filter(|d| d["kind"] == "User").collect();
    assert_eq!(users.len(), 3, "{org:?}");
    let grace = users
        .iter()
        .find(|u| u["metadata"]["name"] == "grace")
        .unwrap();
    assert_eq!(grace["spec"]["memberOf"], json!(["platform", "web-team"]));
    let two = users.iter().filter(|u| {
        u["metadata"]["name"]
            .as_str()
            .unwrap()
            .starts_with("ada.at.")
    });
    assert_eq!(two.count(), 2, "two people share a local part");

    // A repository added later gets its file, and the groups and users stay as they are.
    let before = fs::read_to_string(temp.0.join("repos/org/org.yaml")).unwrap();
    fs::create_dir_all(temp.0.join("repos/late")).unwrap();
    let late = "* @acme/new-team @acme/platform\n";
    fs::write(temp.0.join("repos/late/CODEOWNERS"), late).unwrap();
    let said = temp.ok(&["catalog", "draft", "repos"], "");
    for part in [
        "Wrote catalog-info.yaml in 1 repositories",
        "  late: new-team (CODEOWNERS also names platform)",
        "Left alone: org/org.yaml.\nGroups to add to it: new-team.",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    let after = fs::read_to_string(temp.0.join("repos/org/org.yaml")).unwrap();
    assert_eq!(before, after);

    // `init` accepts what was written, and names the repositories that have no file.
    fs::remove_dir_all(temp.0.join("repos/kept")).unwrap();
    let said = temp.ok(
        &[
            "init",
            "portal",
            "--from-catalog",
            "repos",
            "--org-from",
            "org",
            "--owner",
            "platform",
        ],
        "",
    );
    assert!(
        said.contains("Portal owner: group:default/platform."),
        "{said}"
    );
    assert!(said.contains("in 5 repositories"), "{said}");
    assert!(said.contains("No catalog file at the top of: "), "{said}");
}

/// What `init --from-catalog` writes for three repositories, and what it says.
fn portal_with(annotations: &str) -> (Scratch, String, String) {
    let temp = Scratch::new();
    let file = |repo: &str, text: &str| {
        let dir = temp.0.join("repos").join(repo);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("catalog-info.yaml"), text).unwrap();
    };
    file(
        "org",
        "apiVersion: backstage.io/v1alpha1\nkind: Group\nmetadata: {name: platform}\n",
    );
    file(
        "web",
        &format!(
            "apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata: {{name: web, annotations: {annotations}}}\nspec: {{owner: platform}}\n"
        ),
    );
    let args = "init portal --from-catalog repos --org-from org --owner platform";
    let said = temp.ok(&args.split(' ').collect::<Vec<_>>(), "");
    let written = fs::read_to_string(temp.0.join("portal/seikika.yaml")).unwrap();
    (temp, said, written)
}

#[test]
fn a_catalog_portal_shows_documentation_and_says_which_tools_it_can() {
    let named = "{backstage.io/techdocs-ref: 'dir:.', jira/project-key: WEB, argocd/app-name: web}";
    let (_temp, said, written) = portal_with(named);
    assert!(
        said.contains("Documentation: shown for the component"),
        "{said}"
    );
    assert!(said.contains("name Argo CD (1), Jira (1)."), "{said}");
    let before: Value = serde_norway::from_str(&written).unwrap();
    assert_eq!(before["include"][0]["with"]["techdocs"], "default");
    assert_eq!(before["connectors"][0]["config"]["documents"], true);
    assert_eq!(before["include"].as_array().unwrap().len(), 1);

    // Removing the `# ` in front of a line is all it takes.
    let on: Value = serde_norway::from_str(&written.replace("# - {package", "- {package")).unwrap();
    let packages = on["include"].as_array().unwrap();
    assert_eq!(packages.len(), 3, "{written}");
    assert!(packages[2]["with"]["url"].is_string(), "{written}");
}

#[test]
fn a_catalog_portal_without_annotations_says_what_would_turn_them_on() {
    let (_temp, said, written) = portal_with("{}");
    for part in ["backstage.io/techdocs-ref", "no component names a tool yet"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(written.contains("# Show builds, incidents"), "{written}");
    assert!(!written.contains("__"), "{written}");
}

#[test]
fn the_starter_for_one_repository_names_the_one_for_many() {
    let temp = Scratch::new();
    let said = temp.ok(&["init", "portal", "--yes"], "");
    assert!(
        said.contains("seikika init portal --from-catalog DIR"),
        "{said}"
    );
}

#[test]
fn catalog_draft_adds_the_annotations_that_a_checkout_shows() {
    let temp = Scratch::new();
    for (repo, url) in [
        ("web", "git@github.com:acme/web.git"),
        ("api", "https://token@gitlab.com/acme/group/api"),
        ("evil", "https://notgithub.com/acme/evil"),
    ] {
        let dir = temp.0.join("repos").join(repo);
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::write(dir.join("CODEOWNERS"), "* @acme/platform\n").unwrap();
        let config = format!("[core]\n\tbare = false\n[remote \"origin\"]\n\turl = {url}\n");
        fs::write(dir.join(".git/config"), config).unwrap();
    }
    fs::write(temp.0.join("repos/web/mkdocs.yml"), "site_name: web\n").unwrap();
    fs::write(temp.0.join("teams.csv"), "platform,ada@acme.example\n").unwrap();
    temp.ok(&["catalog", "draft", "repos", "--members", "teams.csv"], "");
    let of = |repo: &str| {
        drafted(&temp, &format!("{repo}/catalog-info.yaml"))[0]["metadata"]["annotations"].clone()
    };
    let web = json!({"github.com/project-slug": "acme/web", "backstage.io/techdocs-ref": "dir:."});
    assert_eq!(of("web"), web);
    assert_eq!(
        of("api"),
        json!({"gitlab.com/project-slug": "acme/group/api"})
    );
    assert_eq!(of("evil"), Value::Null);
}

#[test]
fn catalog_draft_refuses_a_list_it_cannot_read() {
    let temp = Scratch::new();
    repositories_without_files(&temp);
    for (list, why) in [
        ("", "no `team,email` lines"),
        ("platform,ada\n", "no `team,email` lines"),
        (
            "platform,ada@acme.example\nplatform,grace\n",
            "line 2: `grace` is not an email",
        ),
        (
            "platform ada@acme.example\n",
            "line 1: write one `team,email`",
        ),
        (
            "our team,ada@acme.example\n",
            "line 1: `our team` cannot name a group",
        ),
    ] {
        fs::write(temp.0.join("teams.csv"), list).unwrap();
        let output = temp.command(&["catalog", "draft", "repos", "--members", "teams.csv"], "");
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && said.contains(why),
            "{why}: {said}"
        );
        assert!(
            !temp.0.join("repos/org").exists(),
            "{why}: nothing is written"
        );
    }
}

#[test]
fn a_new_portal_scores_its_own_docs_scorecard() {
    let temp = Scratch::new();
    temp.ok(&["init", "--yes"], "");
    let portal = temp.0.join(".seikika");
    let manifest =
        serde_norway::from_str(&fs::read_to_string(portal.join("seikika.yaml")).unwrap()).unwrap();
    install_packages(&temp, ".seikika", &manifest);
    // Feed the portal's own inventory back through its installed scoring package.
    let inventory = temp.ok(&["describe", "portal", ".seikika"], "");
    fs::write(portal.join("fixtures/seikika.ndjson"), inventory).unwrap();
    let report: Value =
        serde_json::from_str(&temp.ok(&["report", ".seikika", "--fixtures", "-o", "json"], ""))
            .unwrap();
    let docs = &report["scores"]["meta-scorecard"]["scorecard:portal/docs"];
    assert_eq!(docs["rules"]["tested"], "pass", "{docs}");
    assert_eq!(docs["rules"]["every-rule-tested"], "pass", "{docs}");
}
