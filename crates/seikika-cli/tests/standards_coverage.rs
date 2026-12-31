//! Exercise `seikika tools overview` on plain checkouts and `seikika tools coverage` against
//! the enrolled policy. Check the JSON contracts and the limits of supplied evidence.
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn write(root: &Path, path: &str, contents: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, contents).unwrap();
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn invoke(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["tools", "coverage"])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap()
}

fn json_output(root: &Path, args: &[&str], code: i32) -> Value {
    let output = invoke(root, args);
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn overview_reports_declarations_and_scoped_runs_on_plain_checkouts() {
    let temp = tempfile::tempdir().unwrap();
    let rust = temp.path().join("rust workspace");
    let js = temp.path().join("js");
    for root in [&rust, &js] {
        fs::create_dir(root).unwrap();
        git(root, &["init", "-q"]);
    }
    write(
        &rust,
        "Cargo.toml",
        "[package]\nname = 'example'\nversion = '0.1.0'\n",
    );
    write(&rust, "src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    write(
        &rust,
        ".github/workflows/ci.yml",
        r#"
jobs:
  clippy:
    name: Clippy
    steps:
      - uses: setup/tool@v1
        with: {components: clippy}
  fmt:
    steps:
      - run: touch command-was-executed && cargo fmt --all --check
  reusable:
    uses: example/ci/.github/workflows/quality.yml@v1
  local:
    uses: ./.github/workflows/invalid.yaml
"#,
    );
    write(&rust, ".github/workflows/invalid.yaml", "jobs: [");
    write(
        &js,
        "package.json",
        r#"{"name":"tiny","scripts":{"test":"xo && ava && tsd"}}"#,
    );
    write(&js, "index.js", "export const answer = 42;\n");
    for root in [&rust, &js] {
        git(root, &["add", "."]);
        git(
            root,
            &[
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-qm",
                "fixture",
            ],
        );
    }
    let revision = git(&js, &["rev-parse", "HEAD"]);
    let name = "run evidence.json";
    write(temp.path(), name, &json!({
        "format":"seikika-check-runs/v1", "revision":revision,
        "runs":[{"id":"syntax-1","team":"tiny","capability":"syntax","provider":"local",
            "engine":"node","engineVersion":"24.0","providerVersion":"1","scope":"explicit","status":"completed",
            "source":{"kind":"outcomes","subjects":[{"path":"index.js","state":"evaluated"}]}}]
    }).to_string());
    let bundle = temp.path().join(name);
    write(&js, "index.js", "export const answer = 43;\n");
    let overview = || {
        let mut cli = Command::new(env!("CARGO_BIN_EXE_seikika"));
        cli.args(["tools", "overview"])
            .arg(&rust)
            .arg(&js)
            .args(["--format", "json"]);
        cli
    };
    let result = overview()
        .arg("--evidence")
        .arg(&js)
        .arg(&bundle)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let doc: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(doc["totals"]["packageUnits"], 2);
    assert_eq!(doc["runCountBasis"], "receipt-reported");
    assert_eq!(doc["totals"]["detectableBytes"], 55);
    assert_eq!(
        doc["totals"]["programmingLanguages"],
        json!([
            {"name":"Rust", "files":1, "share":52.7},
            {"name":"JavaScript", "files":1, "share":47.3}
        ])
    );
    assert_eq!(doc["inventoryScope"], "working-tree");
    assert_eq!(doc["languageShareBasis"], "linguist-detectable-bytes");
    let r = &doc["checkouts"][0];
    assert_eq!(doc["format"], "seikika-checkout-overview/v4");
    for row in doc["checkouts"].as_array().unwrap() {
        for field in [
            "sourceReferences",
            "configurationReferences",
            "candidateTools",
            "unreadableSources",
        ] {
            assert!(row.get(field).is_none(), "{field}: {row}");
        }
    }
    assert_eq!(r["observedRuns"], json!([]));
    assert!(!rust.join("command-was-executed").exists());
    assert!(!rust.join(".seikika").exists());
    let j = &doc["checkouts"][1];
    assert_eq!(j["revision"], revision);
    assert_eq!(j["workingTreeChanged"], true);
    assert_eq!(j["runCount"], 1);
    assert_eq!(j["observedRuns"][0]["scope"], "explicit");
    assert_eq!(j["observedRuns"][0]["evaluatedFiles"], 1);
    assert_eq!(
        j["observedRuns"][0]["bundlePath"],
        bundle.canonicalize().unwrap().to_string_lossy().as_ref()
    );
    assert_eq!(
        j["observedRuns"][0]["bundleSha256"].as_str().unwrap().len(),
        64
    );

    let wrong_checkout = overview()
        .arg("--evidence")
        .arg(&rust)
        .arg(&bundle)
        .output()
        .unwrap();
    assert_eq!(wrong_checkout.status.code(), Some(2));
    assert!(wrong_checkout.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&wrong_checkout.stderr)
            .contains("expected seikika-check-runs/v1 for")
    );
}

#[cfg(unix)]
#[test]
fn overview_reports_an_unserializable_root_without_panicking() {
    use std::os::unix::ffi::OsStrExt;
    let temp = tempfile::tempdir().unwrap();
    let root = temp
        .path()
        .join(std::ffi::OsStr::from_bytes(b"checkout-\xff"));
    fs::create_dir(&root).unwrap();
    git(&root, &["init", "-q"]);
    let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["tools", "overview", "--format", "json"])
        .arg(root)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("render overview JSON"));
}

#[test]
fn coverage_is_a_join_by_identity_and_preserves_rule_outcomes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    git(root, &["init", "-q"]);
    write(root, "package.json", "{}");
    write(root, ".gitignore", "/ignored/\n/evidence.json\n");
    write(root, "ignored/site.css", "");
    write(root, "archived/package.json", "{}");
    write(root, ".seikika/coverage.json", &json!({
        "format":"seikika-coverage-policy/v1","portal":"demo",
        "assignments":[{"scorecard":"packages","files":["**/package.json"],"exclude":["archived/**"],"prefix":"pkg:"},
                       {"scorecard":"meta","files":["standard.yaml"],"definition":"rule"}]
    }).to_string());
    write(
        root,
        "standard.yaml",
        "scorecards:\n  - name: package\n    rules: [{name: named}, {name: pinned}]\n",
    );
    git(root, &["add", "."]);
    git(
        root,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            "fixture",
        ],
    );
    let revision = git(root, &["rev-parse", "HEAD"]);
    let mut report = json!({"format":"seikika-report/v1","portal":"demo","sourceRevision":revision,"fixtures":false,
        "skippedConnectors":[],"snapshot":"one","scores":{
        "packages":{"pkg:package.json":{"level":"none","rules":{"name":"fail","release":"waived"}}},
        "meta":{"rule:demo/package/named":{"level":"gold","rules":{"tested":"pass"}},
                "rule:demo/package/unrelated":{"level":"gold","rules":{"tested":"pass"}}}
    }});
    write(root, "evidence.json", &report.to_string());
    let args = [
        "--report",
        "evidence.json",
        "--format",
        "json",
        "--fail-on-gap",
    ];
    let result = json_output(root, &args, 1);
    assert_eq!(result["summary"]["expected"], 3);
    assert_eq!(result["summary"]["evaluated"], 2);
    let markdown = String::from_utf8(invoke(root, &["--report", "evidence.json"]).stdout).unwrap();
    assert!(markdown.contains("2/3 fully evaluated (66.7%)"));
    assert!(markdown.contains("Subjects with failing rules: 1."));
    assert!(markdown.contains("Coverage is incomplete."));
    assert!(!markdown.contains("source links"));
    let rows = result["files"].as_array().unwrap();
    let named = |name: &str| rows.iter().find(|v| v["path"] == name).unwrap();
    assert_eq!(
        named("archived/package.json")["excluded"],
        json!(["packages"])
    );
    let package = &named("package.json")["observations"][0];
    assert_eq!(package["status"], "evaluated");
    assert_eq!(package["rules"]["release"], "waived");
    assert_eq!(package["rules"]["name"], "fail");
    let missing = &named("standard.yaml")["observations"][1];
    assert_eq!(missing["subject"], "rule:demo/package/pinned");
    assert_eq!(missing["pointer"], "/scorecards/0/rules/1");
    assert_eq!(missing["status"], "missing");
    assert!(rows.iter().all(|r| r["path"] != "ignored/site.css"));
    for (observed, status, code) in [
        (json!({"level":"skipped"}), "skipped", 1),
        (
            json!({"level":"none","rules":{"tested":"unknown"}}),
            "unknown",
            1,
        ),
        (
            json!({"level":"gold","rules":{"tested":"pass"}}),
            "evaluated",
            0,
        ),
    ] {
        report["scores"]["meta"]["rule:demo/package/pinned"] = observed;
        write(root, "evidence.json", &report.to_string());
        let r = json_output(root, &args, code);
        assert_eq!(
            r["files"]
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["path"] == "standard.yaml")
                .unwrap()["observations"][1]["status"],
            status
        );
    }
    write(root, "deep/path with spaces/first.css", "");
    let patch = json_output(root, &["--changed-since", "HEAD", "--format", "json"], 0);
    assert_eq!(patch["summary"]["files"], 1);
    assert!(patch["files"][0].get("recommendations").is_none());
    assert_eq!(patch["summary"]["expected"], 0);
    let md = invoke(root, &["--changed-since", "HEAD"]);
    assert!(
        String::from_utf8(md.stdout)
            .unwrap()
            .contains("deep/path with spaces/first.css")
    );
    report["portal"] = json!("wrong");
    write(root, "evidence.json", &report.to_string());
    assert_eq!(invoke(root, &args).status.code(), Some(2));
    report["portal"] = json!("demo");
    report["sourceRevision"] = json!("old");
    write(root, "evidence.json", &report.to_string());
    assert_eq!(invoke(root, &args).status.code(), Some(2));
    write(
        root,
        "evidence.json",
        r#"{"format":"seikika-report/v1","results":{}}"#,
    );
    assert_eq!(invoke(root, &args).status.code(), Some(2));
}

#[test]
fn coverage_discovery_guides_the_retry_without_promising_links() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    git(root, &["init", "-q"]);
    write(root, "package.json", "{}");
    write(
        root,
        ".seikika/coverage.json",
        &json!({
            "format":"seikika-coverage-policy/v1","portal":"demo",
            "assignments":[{"scorecard":"packages","files":["package.json"],"prefix":"pkg:"}]
        })
        .to_string(),
    );
    let discovery = invoke(root, &["--path", "package.json"]);
    assert!(discovery.status.success());
    let md = String::from_utf8(discovery.stdout).unwrap();
    assert!(!md.contains("source links"));
    assert!(md.contains("seikika report PORTAL -o json --out FILE"));
    assert!(md.contains("--report FILE"));
    assert!(md.contains("Path `package.json`"));
    assert!(md.contains("no commit"));
    assert!(!md.contains("Definition pointer"));
}

#[test]
fn coverage_markdown_identifies_the_evidence_and_actual_definition() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    git(root, &["init", "-q"]);
    write(
        root,
        ".seikika/coverage.json",
        &json!({
            "format":"seikika-coverage-policy/v1","portal":"demo",
            "assignments":[{"scorecard":"meta","files":["standard.yaml"],"definition":"rule"}]
        })
        .to_string(),
    );
    write(
        root,
        "standard.yaml",
        "scorecards: [{name: source, rules: [{name: named}]}]",
    );
    git(root, &["add", "."]);
    git(
        root,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=a@example.invalid",
            "commit",
            "-qm",
            "fixture",
        ],
    );
    let head = git(root, &["rev-parse", "HEAD"]);
    write(root, "report.json", &json!({
        "format":"seikika-report/v1","portal":"demo","sourceRevision":head,"fixtures":false,
        "skippedConnectors":["a"], "snapshot":"synthetic","scores":{
            "meta":{"rule:demo/source/named":{"level":"none","rules":{"one":"fail","two":"unknown"}}}
        }
    }).to_string());
    let args = ["--report", "report.json", "--path", "standard.yaml"];
    let result = json_output(root, &[args.as_slice(), &["--format", "json"]].concat(), 0);
    let md = String::from_utf8(invoke(root, &args).stdout).unwrap();
    for field in [
        &result["head"],
        &result["policy"]["digest"],
        &result["evidence"]["digest"],
        &result["evidence"]["snapshot"],
    ] {
        assert!(
            md.contains(field.as_str().unwrap()),
            "{field} missing from {md}"
        );
    }
    assert!(md.contains("Definition pointer `/scorecards/0/rules/0`"));
    assert!(md.contains("Skipped connectors: `a`"));
    assert!(md.contains("file owner") && md.contains("scorecard maintainer"));
    assert!(!md.contains("source links"));
}

#[test]
fn discovery_without_a_policy_is_actionable_and_deterministic() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    git(root, &["init", "-q"]);
    for file in [
        "nested/package.json",
        "a/b/c/d/e/f/g/app.css",
        "lib.test.mjs",
        "Cargo.lock",
        "src/lib.rs",
    ] {
        write(root, file, "");
    }
    let args = ["--format", "json"];
    let r = json_output(root, &args, 0);
    assert_eq!(json_output(root, &args, 0), r);
    assert_eq!(r["summary"]["withoutAssignment"], 5);
    assert_eq!(r["format"], "seikika-standards-coverage/v2");
    assert!(r.get("tools").is_none());
    assert!(r["summary"].get("candidateOnly").is_none());
    assert_eq!(r["fileTypes"][".css"]["count"], 1);
    assert!(r["fileTypes"][".css"].get("tools").is_none());
    let md = String::from_utf8(invoke(root, &[]).stdout).unwrap();
    assert!(md.contains("Check outcomes are unobserved."));
    assert!(md.contains("Supply a policy"));
    assert!(!md.contains("--report") && !md.contains("Expected evaluations"));
    assert!(md.contains("file types have no recorded tooling review"));
    assert!(!md.contains("stylelint"));
    write(root, ".seikika/coverage.json", "{broken");
    assert_eq!(invoke(root, &args).status.code(), Some(2));
}

#[test]
fn type_changes_ignore_removed_children_and_duplicate_declarations_fail() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    git(root, &["init", "-q"]);
    write(root, "old/app.css", "");
    git(root, &["add", "old"]);
    fs::remove_dir_all(root.join("old")).unwrap();
    write(root, "old", "now a file");
    let r = json_output(root, &["--format", "json"], 0);
    assert!(r["fileTypes"].get(".css").is_none());
    assert_eq!(r["fileTypes"]["old"]["count"], 1);

    write(
        root,
        ".seikika/coverage.json",
        &json!({
            "format":"seikika-coverage-policy/v1","portal":"demo","assignments":[
                {"scorecard":"meta","files":["*.yaml"],"definition":"scorecard"}]
        })
        .to_string(),
    );
    for file in ["a.yaml", "b.yaml"] {
        write(root, file, "scorecards: [{name: repeated}]");
    }
    let output = invoke(root, &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("duplicate subject")
    );
}

#[test]
fn introducing_a_file_type_requires_review_even_with_a_catalog_candidate() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    git(root, &["init", "-q"]);
    write(root, "docs/first.md", "");
    git(root, &["add", "."]);
    git(
        root,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            "base",
        ],
    );
    write(root, "sdk/main.go", "package main");
    write(root, "sdk/go.mod", "module example");
    write(root, "sdk/first.zig", "");
    write(root, "another.md", "");
    let args = [
        "--changed-since",
        "HEAD",
        "--fail-on-new-type",
        "--format",
        "json",
    ];
    let report = json_output(root, &args, 1);
    let types = &report["fileTypes"];
    assert_eq!(types[".md"]["introduced"], false);
    assert_eq!(types[".go"]["introduced"], true);
    assert_eq!(types[".zig"]["introduced"], true);
    assert_eq!(types["go.mod"]["introduced"], true);
    assert_eq!(types[".go"]["review"], Value::Null);
    let text = invoke(root, &["--changed-since", "HEAD", "--fail-on-new-type"]);
    assert!(
        String::from_utf8(text.stdout)
            .unwrap()
            .contains("sdk/first.zig")
    );
    let policy = json!({
        "format":"seikika-coverage-policy/v1", "portal":"demo", "assignments":[],
        "fileTypeReviews":{".go":"CI checks Go formatting", "go.mod":"Module test suite", ".zig":"Protocol fixture reviewed by maintainers", ".json":"Configuration reviewed by maintainers"}
    });
    write(root, ".seikika/coverage.json", &policy.to_string());
    let updated = json_output(root, &args, 0);
    assert_eq!(updated["summary"]["evaluated"], 0);
    assert_eq!(
        updated["fileTypes"][".go"]["review"],
        "CI checks Go formatting"
    );
}

#[test]
fn experiment_promoted_to_maintained_code_needs_its_own_review() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    git(root, &["init", "-q"]);
    write(
        root,
        ".seikika/coverage.json",
        r#"{"format":"seikika-coverage-policy/v1","portal":"sdk","assignments":[],"fileTypeReviewExclude":["experiments/**"]}"#,
    );
    write(root, "experiments/build-cost/main.go", "");
    git(root, &["add", "."]);
    git(
        root,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            "experiment",
        ],
    );
    let args = [
        "--changed-since",
        "HEAD",
        "--fail-on-new-type",
        "--format",
        "json",
    ];
    write(root, "experiments/second.go", "");
    assert_eq!(
        json_output(root, &args, 0)["fileTypes"][".go"]["inScope"],
        0
    );
    write(root, "sdk/main.go", "");
    let report = json_output(root, &args, 1);
    let go = &report["fileTypes"][".go"];
    assert_eq!(go["introduced"], true);
    assert_eq!(go["inScope"], 1);
    assert_eq!(go["example"], "sdk/main.go");
    assert_eq!(go["count"], 2);
}

// The standards suite owns each verdict. Reuse its real fixture inventory and change
// just one rule outcome at a time so a sibling assertion cannot mask a missing check.
#[test]
fn decision_fixtures_reject_false_passes() {
    use seikika_derive::{DerivedState, FullRecompute, testing};
    use std::sync::Arc;

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.seikika");
    let source = seikika_model::load::load(&root).unwrap();
    let (manifest, errors) = seikika_model::validate_source(&source);
    assert!(errors.is_empty(), "{errors:?}");
    let manifest = manifest.unwrap();
    let snapshot = seikika_store::load_fixtures(&root).unwrap().snapshot();
    let baseline = Arc::new(FullRecompute.recompute(&manifest, &snapshot));
    let file = String::from("tests/standards.test.yaml");
    assert!(manifest.tests.contains(&file));
    let run = |state| testing::run(&root, std::slice::from_ref(&file), state).unwrap();
    let clean = run(baseline.clone());
    let roster: Value = serde_norway::from_str(
        &fs::read_to_string(root.join("dispositions/standards-fixtures.yaml")).unwrap(),
    )
    .unwrap();
    let [suite] = roster["records"].as_array().unwrap().as_slice() else {
        panic!("expected the standards fixture suite");
    };
    assert_eq!(suite["suite"], format!(".seikika/{file}"));
    let guards = suite["cases"].as_array().unwrap();
    assert!(!guards.is_empty());
    let boolean = seikika_expr::Expr::compile("false")
        .unwrap()
        .eval(&[])
        .unwrap();
    let rejected = format!("evaluated to {boolean:?}");
    for guard in guards {
        let name = guard["name"].as_str().unwrap();
        let mut cases = clean.iter().filter(|case| case.name == name);
        assert!(
            cases.next().is_some_and(|case| case.passed) && cases.next().is_none(),
            "{name}"
        );
        let [card, subject, rules @ ..] = guard["probe"].as_array().unwrap().as_slice() else {
            panic!("missing probe for {name}");
        };
        assert!(!rules.is_empty(), "{name}");
        for rule in rules {
            let mut changed = baseline.clone();
            let result = Arc::make_mut(&mut changed)
                .scores
                .get_mut(card.as_str().unwrap())
                .unwrap()
                .get_mut(subject.as_str().unwrap())
                .unwrap()
                .rules
                .as_mut()
                .unwrap()
                .get_mut(rule.as_str().unwrap())
                .unwrap();
            assert_eq!(result, "fail", "{name} / {rule}");
            "pass".clone_into(result);
            let case = run(changed)
                .into_iter()
                .find(|case| case.name == name)
                .unwrap();
            assert_eq!(
                case.error.as_ref(),
                Some(&rejected),
                "{name} accepted a false pass for {rule}"
            );
        }
    }
}
