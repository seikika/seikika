//! Reconcile what each test binary of the workspace job printed (scripts/test-receipt.sh keeps it)
//! with the Rust sources named in correctness contracts. Cargo's artifact stream disambiguates binaries with
//! the same target name. Never infer success from a suite total or a test list.
//! The user-contracts mode verifies the MCP suite against the CLI inventory.
//! The task-runs mode checks root task commands against the Git index.

#[path = "execution/parity.rs"]
mod parity;
#[path = "execution/task_runs.rs"]
mod task_runs;
#[path = "execution/user_contracts.rs"]
mod user_contracts;

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{env, fs};
use syn::Item;

type Cases = BTreeMap<(String, String), Vec<String>>;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    match env::args().nth(1).as_deref() {
        Some("parity") => return parity::run(),
        Some("task-runs") => return task_runs::run(),
        Some("user-contracts") => return user_contracts::run(),
        Some(other) => return Err(format!("unknown check: {other}").into()),
        None => {}
    }
    let contracts: Vec<Value> =
        serde_norway::from_str(&fs::read_to_string(".seikika/testing/contracts.yaml")?)?;
    let temp = PathBuf::from(
        env::var_os("RUNNER_TEMP")
            .filter(|v| !v.is_empty())
            .ok_or("missing RUNNER_TEMP")?,
    );
    let mut observed = Cases::new();
    let receipts = temp.join("receipts");
    let printed = fs::read_dir(&receipts).map_err(|e| format!("{}: {e}", receipts.display()))?;
    for receipt in printed {
        let path = receipt?.path();
        let binary = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("bad receipt name")?;
        results(binary, &fs::read_to_string(&path)?, &mut observed);
    }
    let cargo = std::process::Command::new("cargo")
        .args(["test", "--locked", "--no-run", "--message-format=json"])
        .stderr(std::process::Stdio::inherit())
        .output()?;
    if !cargo.status.success() {
        return Err(format!("Cargo could not identify test binaries ({})", cargo.status).into());
    }
    let binaries = artifacts(std::str::from_utf8(&cargo.stdout)?)?;
    let mut receipts = Vec::new();
    for contract in contracts {
        for path in contract["tests"].as_array().ok_or("missing tests")? {
            let file = path.as_str().ok_or("expected path")?;
            if !file.ends_with(".rs") {
                continue;
            }
            let names = expected(file, &fs::read_to_string(file)?)?;
            let passed = verify(file, &names, &binaries, &observed)?;
            receipts.push(json!({"contract":contract["id"],"file":file,"passed":passed,
                "declaredWorkflow":contract["ci"],"supplemental":contract["ci"]!=".github/workflows/ci.yml"}));
        }
    }
    if receipts.is_empty() {
        return Err("no Rust contracts".into());
    }
    let mut report = json!({"rust":receipts,"guards":guard_receipts(&binaries, &observed)?});
    if env::var_os("GITHUB_ACTIONS").is_some() {
        if env::var("GITHUB_JOB")? != "rust-workspace"
            || env::var("SEIKIKA_REQUIRE_OPENFGA")? != "1"
            || env::var("SEIKIKA_REQUIRE_LANDLOCK")? != "1"
        {
            return Err("expected the service-required workspace lane".into());
        }
        let fga = "reference_fga_tests_pass_through_the_authorizer".to_owned();
        verify(
            "crates/seikika-authz/tests/fga.rs",
            std::slice::from_ref(&fga),
            &binaries,
            &observed,
        )?;
        let landlock = "confine::tests::a_confined_connector_cannot_read_a_sibling".to_owned();
        verify(
            "crates/seikika-api/src/confine.rs",
            std::slice::from_ref(&landlock),
            &binaries,
            &observed,
        )?;
        report["services"] = json!([fga, landlock]);
        for key in [
            "GITHUB_WORKFLOW_REF",
            "GITHUB_JOB",
            "GITHUB_RUN_ID",
            "GITHUB_RUN_ATTEMPT",
            "GITHUB_SHA",
        ] {
            report[key] = env::var(key)?.into();
        }
    }
    fs::write(
        temp.join("execution.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    Ok(())
}

// A selector must identify a case that actually passed in the workspace job.
// Disposable database cases have a separate runner resolved by the facts collector.
fn guard_receipts(
    binaries: &BTreeMap<String, PathBuf>,
    observed: &Cases,
) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let mut receipts = Vec::new();
    for file in fs::read_dir(".seikika/guards")? {
        let path = file?.path();
        if !path.extension().is_some_and(|ext| ext == "yaml") {
            continue;
        }
        let doc: Value = serde_norway::from_str(&fs::read_to_string(path)?)?;
        for guard in doc["records"].as_array().ok_or("missing records")? {
            let Some(file) = guard["check"].as_str().filter(|s| s.ends_with(".rs")) else {
                continue;
            };
            let selector = guard["name"].as_str().ok_or("missing test selector")?;
            let source = fs::read_to_string(file)?;
            let (target, case) = selected(file, &source, selector)?;
            if guard.get("runner").is_some() {
                if !observed.iter().any(|((bin, name), statuses)| {
                    name == &case
                        && binaries.get(bin) == Some(&PathBuf::from(&target))
                        && matches!(statuses.as_slice(), [status] if status.starts_with("ignored"))
                }) {
                    return Err(format!(
                        "{file}: expected explicitly ignored database case {case}"
                    )
                    .into());
                }
                continue;
            }
            let passed = verify(&target, &[case], binaries, observed)?;
            receipts.push(json!({"guard":guard["id"],"file":file,"passed":passed}));
        }
    }
    receipts.sort_by_key(|r| r["guard"].to_string());
    Ok(receipts)
}

fn selected(file: &str, source: &str, selector: &str) -> Result<(String, String), String> {
    let mut cases = expected(file, source)?
        .into_iter()
        .filter(|name| name.rsplit("::").next() == Some(selector));
    let Some(name) = cases.next().filter(|_| cases.next().is_none()) else {
        return Err(format!("{file}: missing or ambiguous selector {selector}"));
    };
    if let Some((parent, module)) = file.rsplit_once('/')
        && parent.contains("/tests/")
        && module != "main.rs"
    {
        return Ok((
            format!("{parent}/main.rs"),
            format!("{}::{name}", module.trim_end_matches(".rs")),
        ));
    }
    Ok((file.to_owned(), name))
}

// Conventional Rust module paths. An unsupported layout needs an explicit
// mapping before it can supply evidence. Do not silently drop cfg/ignored cases.
fn expected(file: &str, source: &str) -> Result<Vec<String>, String> {
    let mut prefix = String::new();
    if let Some((_, module)) = file.split_once("/src/") {
        for part in module.trim_end_matches(".rs").split('/') {
            if !matches!(part, "main" | "lib" | "mod") {
                prefix.push_str(part);
                prefix.push_str("::");
            }
        }
    }
    let syntax = syn::parse_file(source).map_err(|e| format!("{file}: {e}"))?;
    let mut names = Vec::new();
    collect(&syntax.items, &prefix, &mut names);
    if names.is_empty() {
        return Err(format!("{file}: no test functions"));
    }
    Ok(names)
}

fn collect(items: &[Item], prefix: &str, names: &mut Vec<String>) {
    for item in items {
        match item {
            Item::Mod(m) if let Some((_, children)) = &m.content => {
                collect(children, &format!("{prefix}{}::", m.ident), names)
            }
            Item::Fn(f)
                if f.attrs
                    .iter()
                    .any(|a| a.path().segments.last().is_some_and(|s| s.ident == "test")) =>
            {
                names.push(format!("{prefix}{}", f.sig.ident))
            }
            _ => {}
        }
    }
}

fn artifacts(text: &str) -> Result<BTreeMap<String, PathBuf>, String> {
    let mut binaries = BTreeMap::new();
    let root = env::current_dir().map_err(|e| e.to_string())?;
    for line in text.lines() {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        if v["reason"] != "compiler-artifact" || v["profile"]["test"] != true {
            continue;
        }
        let Some(path) = v["executable"].as_str() else {
            continue;
        };
        let name = Path::new(path)
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("bad executable")?;
        let target = Path::new(v["target"]["src_path"].as_str().ok_or("bad target")?);
        if let Ok(path) = target.strip_prefix(&root)
            && binaries.insert(name.into(), path.into()).is_some()
        {
            return Err(format!("ambiguous binary {name}"));
        }
    }
    Ok(binaries)
}

/// The outcomes in what one binary printed, or none unless its suite passed.
fn results(binary: &str, printed: &str, observed: &mut Cases) {
    let mut pending = Vec::new();
    for line in printed.lines() {
        if let Some((case, status)) = line
            .strip_prefix("test ")
            .and_then(|s| s.split_once(" ... "))
        {
            pending.push((case, status));
        } else if line.starts_with("test result: ok. ") {
            for (case, status) in pending.drain(..) {
                observed
                    .entry((binary.into(), case.into()))
                    .or_default()
                    .push(status.into());
            }
        }
    }
}

fn verify(
    file: &str,
    names: &[String],
    binaries: &BTreeMap<String, PathBuf>,
    observed: &Cases,
) -> Result<Vec<Value>, String> {
    let matches = |target: &Path| {
        if matches!(file.rsplit_once('/'), Some((_, "lib.rs" | "main.rs"))) {
            target == Path::new(file)
        } else if let Some((package, _)) = file.split_once("/src/") {
            target.starts_with(Path::new(package).join("src"))
        } else {
            target == Path::new(file)
        }
    };
    let mut passed = Vec::new();
    for name in names {
        let runs: Vec<_> = binaries
            .iter()
            .filter(|(_, target)| matches(target))
            .filter_map(|(bin, _)| {
                observed
                    .get(&(bin.clone(), name.clone()))
                    .map(|status| (bin, status))
            })
            .collect();
        let [(bin, status)] = runs.as_slice() else {
            return Err(format!("{file}: missing or ambiguous {name}"));
        };
        if status.as_slice() != ["ok"] {
            return Err(format!("{file}: {name} {status:?}"));
        }
        passed.push(json!({"binary":bin,"case":name}));
    }
    Ok(passed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_selectors_require_one_case_and_use_the_integration_target() {
        let file = "crates/sdk/tests/probes/compat.rs";
        let source = "#[test] fn checks() {}";
        assert_eq!(
            selected(file, source, "checks").unwrap(),
            (
                "crates/sdk/tests/probes/main.rs".into(),
                "compat::checks".into()
            )
        );
        assert!(selected(file, source, "check").is_err());
        assert!(
            selected(
                file,
                &format!("{source} mod inner {{ {source} }}"),
                "checks"
            )
            .is_err()
        );
    }

    #[test]
    fn absent_ignored_truncated_duplicate_and_wrong_binary_fail() {
        let file = "crates/checkout/src/add.rs";
        let names = expected(file, "mod tests { #[tokio::test] async fn rejects() {} }").unwrap();
        let bins = BTreeMap::from([
            ("checkout-1".into(), "crates/checkout/src/lib.rs".into()),
            ("other-2".into(), "crates/other/src/lib.rs".into()),
        ]);
        let log = "running 1 test\ntest add::tests::rejects ... ok\n\ntest result: ok. 1 passed; 0 failed\n";
        let observed = |binary: &str, log: &str| {
            let mut observed = Cases::new();
            results(binary, log, &mut observed);
            observed
        };
        let run = |log: &str| verify(file, &names, &bins, &observed("checkout-1", log));
        assert_eq!(run(log).unwrap()[0]["case"], "add::tests::rejects");
        assert!(verify(file, &names, &bins, &observed("other-2", log)).is_err());
        for bad in [
            log.replace(" ... ok", " ... ignored"),
            log.replace(" ... ok", " ... FAILED"),
            log.replace("rejects", "skips"),
            log.replace("result: ok", "result: FAILED"),
            log.replace("test result", ""),
            log.repeat(2),
        ] {
            assert!(run(&bad).is_err(), "{bad}");
        }
        assert!(expected(file, "fn unused() {}").is_err());
        assert!(
            verify(
                "crates/checkout/src/main.rs",
                &names,
                &bins,
                &observed("checkout-1", log)
            )
            .is_err()
        );
    }
}
