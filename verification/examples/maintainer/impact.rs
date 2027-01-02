use super::{Result, Value, json, text};
use std::{collections::BTreeSet, fmt::Write, process::Command};

fn git(args: &[&str]) -> Result<String> {
    let output = Command::new("git").args(args).output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn matches(path: &str, scope: &str) -> bool {
    let scope = scope.trim_end_matches('/');
    path == scope || path.strip_prefix(scope).is_some_and(|s| s.starts_with('/'))
}

fn guards(base: &str, paths: &BTreeSet<&str>) -> Result<Vec<Value>> {
    if base.len() != 40 || !base.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("expected the full base SHA".into());
    }
    let mut linked = vec![];
    for file in git(&[
        "ls-tree",
        "-r",
        "--name-only",
        base,
        "--",
        ".seikika/guards/",
    ])?
    .lines()
    .filter(|f| f.ends_with(".yaml"))
    {
        let data = git(&["show", &format!("{base}:{file}")])?;
        let source: Value = serde_norway::from_str(&data)?;
        for g in source["records"]
            .as_array()
            .ok_or("missing guard records")?
        {
            let touched: Vec<_> = paths
                .iter()
                .filter(|p| {
                    g["scope"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .any(|s| matches(p, s))
                        || g["check"].as_str() == Some(**p)
                        || g["evidence"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .any(|e| e["check"].as_str() == Some(**p))
                })
                .collect();
            if touched.is_empty() {
                continue;
            }
            linked.push(
                json!({"guard":g["id"],"source":file,"paths":touched,"requirement":g["statement"],
                "decisions":g.get("decisions").cloned().unwrap_or_else(||json!([g["decision"]])),
                "basis":g["basis"],"checks":g.get("evidence").cloned()
                    .unwrap_or_else(||json!([{"check":g["check"],"name":g["name"]}]))}),
            );
        }
    }
    // Put evidence edited by this change ahead of directory-wide obligations.
    linked.sort_by_key(|link| {
        let direct = link["checks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c["check"].as_str())
            .any(|c| paths.contains(c));
        (!direct, link["paths"].as_array().map_or(0, Vec::len))
    });
    Ok(linked)
}

// A review points back to the existing contract. It confers no assessment or gate credit.
fn prompts(paths: &BTreeSet<&str>) -> Vec<(&'static str, &'static str)> {
    let mut output = vec![];
    for (prefixes, clause, question) in [
        (
            &["crates/"][..],
            "crate-review",
            "If a public boundary changed, link the decision, alternatives and consumer impact.",
        ),
        (
            &["npm/ui/", "npm/report-ui/"][..],
            "review-design",
            "For a changed journey, record the audience, task, observed confusion and completion separately from browser checks.",
        ),
        (
            &[".agents/", "plugins/"][..],
            "agent-guidance",
            "For changed instructions, compare task outcomes and constraint violations with and without guidance.",
        ),
        (
            &[
                ".seikika/standards/",
                ".seikika/rubrics/",
                "verification/standards/",
            ][..],
            "clause-review",
            "Challenge changed criteria with a shared example, counterexample and disagreement record.",
        ),
        (
            &["benchmark/", "experiments/", ".seikika/benchmarks/"][..],
            "benchmark-results",
            "Link the comparator and raw data. Distinguish calibration from an independent trial.",
        ),
        (
            &[
                "scripts/release/",
                "scripts/retrospectives/",
                ".seikika/release-retrospectives/",
            ][..],
            "release-learning",
            "Record attempts, intervention, prior follow-up and next owner in the release record.",
        ),
        (
            &["crates/", "tests/", "scripts/", "npm/"][..],
            "testing-review",
            "Identify the breach that should fail a test. Show the failure and the passing repair.",
        ),
    ] {
        if paths
            .iter()
            .any(|p| prefixes.iter().any(|pre| p.starts_with(pre)))
        {
            output.push((clause, question));
        }
    }
    output
}

pub fn render(plan: Value) -> Result<(Value, String)> {
    if !matches!(
        plan["format"].as_str(),
        Some("seikika-worktree-plan/v1" | "seikika-pr-assessment-plan/v1")
    ) {
        return Err("expected a Seikika plan".into());
    }
    let base = plan["base"].as_str().ok_or("no base")?;
    let mut paths = BTreeSet::new();
    for change in plan["changes"].as_array().ok_or("missing changed paths")? {
        for p in change["paths"].as_array().ok_or("invalid change")? {
            paths.insert(p.as_str().ok_or("invalid path")?);
        }
    }
    let links = guards(base, &paths)?;
    let unmapped = plan["unmappedPaths"].as_array().ok_or("missing scope")?;
    let fallback = plan["scope"] != "scoped"
        || !unmapped.is_empty()
        || paths.iter().any(|p| {
            p.starts_with(".seikika/")
                || p.starts_with("verification/standards/")
                || matches!(
                    *p,
                    "Cargo.toml" | "Cargo.lock" | "pnpm-lock.yaml" | "mise.toml"
                )
        });
    let mut md = format!(
        "# What to verify\n\nChanged paths {} · Decision guards {} · Unmapped paths {}\n\nBase `{}`. This is a plan. No test or assessment has run.\n\n",
        paths.len(),
        links.len(),
        unmapped.len(),
        base
    );
    if fallback {
        md.push_str("**Broader checks needed.** Run `mise run check` and the full CI suite. Ask the scope owner to triage unmatched paths.\n\n");
        for p in unmapped.iter().take(10) {
            writeln!(md, "- {}", text(p.as_str().ok_or("invalid path")?))?;
        }
    }
    let checks = plan["checks"]
        .as_array()
        .ok_or("missing checks")?
        .iter()
        .map(|v| v.as_str().ok_or("invalid check ID"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    writeln!(
        md,
        "\nScope owner {} · Selected probes {}\n",
        text(plan["scopeOwner"].as_str().unwrap_or("unassigned")),
        if checks.is_empty() {
            "none selected".to_string()
        } else {
            text(&checks.join(", "))
        }
    )?;
    if !checks.is_empty() {
        if plan["format"] == "seikika-pr-assessment-plan/v1" {
            let head = plan["head"].as_str().ok_or("missing head")?;
            if head.len() != 40 || !head.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err("expected full head SHA".into());
            }
            writeln!(
                md,
                "From a clean checkout of the reviewed candidate with prerequisites built, run `mise run assessments:check -- --base {base} --head {head} --evidence-dir target/focus/checks`.\n"
            )?;
        } else {
            md.push_str("Run the affected native tests now. Commit the candidate before running the selected probes. See docs/design/pr-assessments.md.\n\n");
        }
    }
    for (path, command) in [
        (
            "crates/seikika-model/schema/",
            r#"jq -s -e 'all(.[]; ."$id" | startswith("https://"))' crates/seikika-model/schema/*.schema.json"#,
        ),
        (
            "crates/seikika-model/src/package",
            "cargo test --locked -p seikika-model --test package_pins",
        ),
        (
            "crates/seikika-surface-backstage/",
            "cargo test --locked -p seikika-surface-backstage",
        ),
        (
            "verification/examples/maintainer",
            "cargo test --locked --manifest-path verification/Cargo.toml --example maintainer",
        ),
        (
            "scripts/assessment-pr.py",
            "python3 -B scripts/test-assessment-pr.py",
        ),
    ] {
        if paths.iter().any(|p| p.starts_with(path)) {
            writeln!(md, "- Quick check for {} · `{command}`", text(path))?;
        }
    }
    md.push_str("\n## Start with the affected decisions\n\n");
    for link in links.iter().take(12) {
        writeln!(
            md,
            "- **{}** {}",
            text(link["guard"].as_str().ok_or("missing guard ID")?),
            text(link["requirement"].as_str().ok_or("missing statement")?)
        )?;
        let decisions = link["decisions"]
            .as_array()
            .ok_or("invalid decision list")?
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(
            md,
            "  - {} · {}",
            text(&decisions),
            text(link["paths"][0].as_str().unwrap())
        )?;
        for check in link["checks"].as_array().ok_or("invalid checks")? {
            writeln!(
                md,
                "  - {} · {}",
                text(check["check"].as_str().unwrap_or("Review")),
                text(check["name"].as_str().unwrap_or("see source"))
            )?;
        }
    }
    if links.is_empty() {
        md.push_str(
            "No exact file or directory guard found. Check the affected behavior directly.\n",
        );
    }
    if links.len() > 12 {
        md.push_str("See report.json for all affected guards.\n");
    }
    md.push_str("\n## Review requests\n\n");
    for r in plan["selected"].as_array().ok_or("missing routes")? {
        writeln!(
            md,
            "- {} · {} · {}",
            text(r["risk"].as_str().ok_or("risk")?),
            text(r["owner"].as_str().ok_or("owner")?),
            text(r["subject"].as_str().ok_or("subject")?)
        )?;
    }
    let questions = prompts(&paths);
    md.push_str("\n## Evidence to attach when applicable\n\n");
    let mut contracts = vec![];
    for (name, q) in questions {
        let file = format!("verification/standards/{name}.yaml");
        let clause: Value = serde_norway::from_str(&git(&["show", &format!("{base}:{file}")])?)?;
        writeln!(
            md,
            "- {q} [Source](https://github.com/seikika/seikika/blob/{base}/{file})"
        )?;
        contracts.push(
            json!({"clause":clause["id"], "evidence":clause["evidence"],"edition":base,"source":file,"prompt":q}),
        );
    }
    Ok((
        json!({"type":"plan","plan":plan,"guards":links,"fallback":fallback,"contracts":contracts}),
        md,
    ))
}

#[test]
fn path_components_are_not_prefixes() {
    assert!(matches("a/b/test.rs", "a/b"));
    assert!(!matches("a/broken.rs", "a/b"));
    assert!(matches("a/b", "a/b"));
}
