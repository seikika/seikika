//! Repository-specific checks independent of aggregate scores and scanner counts.
use serde_json::{Value, json};
use std::path::Path;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}
fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap()
}
fn portal() -> Value {
    serde_norway::from_str(&read(".seikika/seikika.yaml")).unwrap()
}

#[test]
fn rollup_population_changes_need_review() {
    let mut actual = portal()["policies"]["repoRollup"]
        .as_array()
        .unwrap()
        .clone();
    actual.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
    assert_eq!(
        json!(actual),
        json!([
            "maintainer-action-deps",
            "maintainer-agent-doc",
            "maintainer-ci-security",
            "maintainer-connector",
            "maintainer-dependency",
            "maintainer-docs",
            "maintainer-example",
            "maintainer-package",
            "maintainer-plugin",
            "maintainer-schema",
            "maintainer-site",
            "maintainer-skill",
            "maintainer-supply-chain"
        ]),
        "Explain the effect of each added or removed constituent on repository rank"
    );
}

fn reviewed_osv(entry: &Value) -> bool {
    // These transitive notices have a documented dependency path and exit condition.
    let terms = match entry["id"].as_str() {
        Some("RUSTSEC-2026-0543") => ["chrono is unmaintained", "when cel releases it"],
        Some("RUSTSEC-2026-0555") => ["chrono-tz is unmaintained", "cel-rust#461"],
        Some("RUSTSEC-2020-0163") => ["term_size is unmaintained", "when tokei moves it"],
        Some("RUSTSEC-2026-0559") => [
            "chrono-tz-build is unmaintained",
            "tokei release without tera",
        ],
        _ => return false,
    };
    entry["reason"]
        .as_str()
        .is_some_and(|s| terms.iter().all(|t| s.contains(t)))
}

#[test]
fn osv_exceptions_identify_a_reviewed_notice_and_exit() {
    let config: Value = toml::from_str(&read("osv-scanner.toml")).unwrap();
    for entry in config["IgnoredVulns"].as_array().into_iter().flatten() {
        assert!(
            reviewed_osv(entry),
            "Review {} against the RustSec pin and record its exit",
            entry["id"]
        );
    }
    assert!(!reviewed_osv(
        &json!({"id":"RUSTSEC-2026-0543","reason":"chrono is unmaintained"})
    ));
    assert!(!reviewed_osv(&json!({"id":"RUSTSEC-2026-0543"})));
}

fn reviewed_ruff(config: &Value) -> bool {
    let lint = &config["lint"];
    for key in [
        "ignore",
        "extend-ignore",
        "extend-per-file-ignores",
        "extend",
        "select",
    ] {
        if lint.get(key).is_some() || config.get(key).is_some() {
            return false;
        }
    }
    if config.get("per-file-ignores").is_some() {
        return false;
    }
    // Compact statements in the tested reference oracle are the only exception.
    lint.get("per-file-ignores").is_none_or(|table| {
        table.as_object().is_some_and(|m| {
            m.iter().all(|(path, codes)| {
                path == "examples/reference-portal/tools/*.py"
                    && codes.as_array().is_some_and(|a| {
                        a.iter().all(|code| {
                            matches!(code.as_str(), Some("E401" | "E701" | "E702" | "E741"))
                        })
                    })
            })
        })
    })
}

#[test]
fn ruff_cannot_hide_unused_imports_by_file() {
    let config = portal();
    let ruff = config["include"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["with"]["name"] == "maintainer-python")
        .unwrap();
    assert!(
        ruff["with"]["command"]
            .as_array()
            .unwrap()
            .windows(2)
            .any(|w| w[0] == "--config" && w[1] == "ruff.toml")
    );
    assert!(!reviewed_ruff(&json!({"lint":{"select":["E"]}})));
    assert!(!reviewed_ruff(&json!({"extend":"elsewhere.toml"})));
    assert!(reviewed_ruff(&toml::from_str(&read("ruff.toml")).unwrap()));
    assert!(!reviewed_ruff(
        &json!({"lint":{"per-file-ignores":{"scripts/*.py":["F401"]}}})
    ));
    assert!(!reviewed_ruff(&json!({"lint":{"extend-ignore":["F401"]}})));
}

fn reviewed_shell(path: &str, line: &str) -> bool {
    let comment = line.trim_start().trim_start_matches('#').trim_start();
    comment.split_whitespace().next() != Some("shellcheck")
        || !comment.contains("disable")
        || (path == "scripts/self-report.sh"
            && comment
                == "shellcheck disable=SC2016 # $PATH expands where the caller evals the line")
}

#[test]
fn shell_disables_need_a_reviewed_script_code_and_reason() {
    let config = portal();
    let shell = config["include"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["with"]["name"] == "maintainer-shell")
        .unwrap();
    // Use the package's exact pathspec interpretation, including nested scripts.
    let output = std::process::Command::new("git")
        .current_dir(root())
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
        ])
        .args(
            shell["with"]["files"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap()),
        )
        .output()
        .unwrap();
    assert!(output.status.success());
    let paths = String::from_utf8(output.stdout).unwrap();
    assert!(paths.split('\0').any(|p| p == "actions/report/run.sh"));
    for path in paths
        .split('\0')
        .filter(|p| !p.is_empty() && root().join(p).is_file())
    {
        for dir in Path::new(path).ancestors().skip(1) {
            for name in [".shellcheckrc", "shellcheckrc"] {
                assert!(
                    !root().join(dir).join(name).exists(),
                    "Review {name} affecting {path}"
                );
            }
        }
        for (i, line) in read(path).lines().enumerate() {
            assert!(
                reviewed_shell(path, line),
                "{path}:{} review ShellCheck directive and reason",
                i + 1
            );
        }
    }
    assert!(!reviewed_shell(
        "scripts/self-report.sh",
        "# shellcheck disable=SC2034"
    ));
    assert!(!reviewed_shell(
        "scripts/self-report.sh",
        "# shellcheck disable=all # silence"
    ));
}

// Maximum grants for this checkout. A new recipient or scope needs a fresh
// justification. Deleting an unnecessary grant never fails this test.
fn approved_writes(file: &str, job: &str) -> &'static [&'static str] {
    match (file, job) {
        // Cloud provider federation and trusted publishing.
        ("cloudflare-previews.yml", "reconcile")
        | ("publish-crates.yml" | "publish-npm.yml" | "publish-pypi.yml", "publish") => {
            &["id-token"]
        }
        ("pages.yml", "deploy") => &["pages", "id-token"],
        ("codeql.yml", "analyze" | "analyze-experiments") => &["security-events"],
        // Container publication and artifact provenance.
        ("image.yml", "image") | ("release.yml", "custom-image") => {
            &["packages", "id-token", "attestations"]
        }
        ("release.yml", "build-local-artifacts") => &["id-token", "attestations"],
        // Release tag, assets, announcement and recovery.
        ("release.yml", "plan" | "host" | "announce" | "recover-host") => &["contents"],
        ("publish-crates.yml", "release-tag") => &["contents", "actions"],
        // Re-run checks, dispatch recovery or request a downstream refresh.
        ("fresh-assessments.yml", "rerun-ci")
        // Main push only. test_ci_changes pins the dispatch as the only step.
        | ("ci.yml" | "publish-crates.yml", "inspect-capacity")
        | ("release-recovery.yml", "recover")
        | ("release.yml", "refresh-docs")
        | ("version-packages.yml", "request-refresh") => &["actions"],
        _ => &[],
    }
}

fn excessive(file: &str, workflow: &Value) -> Vec<String> {
    let mut gaps = Vec::new();
    for (name, job) in workflow["jobs"].as_object().unwrap() {
        let grants = job.get("permissions").unwrap_or(&workflow["permissions"]);
        if grants == "write-all" {
            gaps.push(format!("{file}/{name} write-all"));
        }
        for (scope, mode) in grants.as_object().into_iter().flatten() {
            if mode == "write" && !approved_writes(file, name).contains(&scope.as_str()) {
                gaps.push(format!("{file}/{name} {scope}"));
            }
        }
    }
    gaps
}

#[test]
fn each_effective_workflow_write_has_a_reviewed_job_and_scope() {
    for entry in std::fs::read_dir(root().join(".github/workflows")).unwrap() {
        let path = entry.unwrap().path();
        if !matches!(
            path.extension().and_then(|s| s.to_str()),
            Some("yaml" | "yml")
        ) {
            continue;
        }
        let doc = serde_norway::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let gaps = excessive(path.file_name().unwrap().to_str().unwrap(), &doc);
        assert!(gaps.is_empty(), "Review excessive write grants {gaps:?}");
    }
    let overreach = json!({"jobs":{
        "inspect-capacity":{"permissions":{"actions":"write","contents":"write"}},
        "changes":{"permissions":{"actions":"write"}}}});
    let mut denied = excessive("ci.yml", &overreach);
    denied.sort();
    assert_eq!(
        denied,
        ["ci.yml/changes actions", "ci.yml/inspect-capacity contents"]
    );
    let trial = json!({"permissions":{"contents":"write"},"jobs":{
        "deploy":{"permissions":{"pages":"write"}},"build":{},"extra":{"permissions":"write-all"}}});
    assert_eq!(
        excessive("pages.yml", &trial),
        ["pages.yml/build contents", "pages.yml/extra write-all"]
    );
}
