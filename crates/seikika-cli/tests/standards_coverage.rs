//! Exercise `seikika tools coverage` through its reviewer CLI and the JSON contract an agent consumes.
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
    assert_eq!(patch["files"][0]["recommendations"], json!(["stylelint"]));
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
    assert_eq!(r["tools"]["stylelint"]["count"], 1);
    for (tool, role) in [
        ("node-test", "tester"),
        ("rustfmt", "formatter"),
        ("npm-package-json-lint", "linter"),
        ("osv-scanner", "security"),
    ] {
        assert_eq!(r["tools"][tool]["role"], role);
    }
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
    assert!(r["tools"].get("stylelint").is_none());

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
    assert_eq!(types[".zig"]["tools"], json!([]));
    assert_eq!(types[".zig"]["introduced"], true);
    assert_eq!(
        types[".go"]["tools"],
        json!(["go-vet", "gofmt", "golangci-lint"])
    );
    assert_eq!(types["go.mod"]["tools"], json!(["go-test"]));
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
