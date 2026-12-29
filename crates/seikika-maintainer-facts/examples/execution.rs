//! Reconcile the workspace job's libtest transcript with the Rust sources named
//! in correctness contracts. Cargo's artifact stream disambiguates binaries with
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
    let observed = results(&fs::read_to_string(temp.join("workspace.log"))?);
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
    let mut report = json!({"rust":receipts});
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

fn results(log: &str) -> Cases {
    let mut observed = Cases::new();
    let mut target = None;
    let mut pending = Vec::new();
    for line in log.lines() {
        if let Some(run) = line.trim_start().strip_prefix("Running ") {
            pending.clear();
            target = run
                .strip_suffix(')')
                .and_then(|s| s.rsplit_once('/'))
                .map(|(_, name)| name);
        } else if let Some(binary) = target {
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
                target = None;
            }
        }
    }
    observed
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
    fn absent_ignored_truncated_duplicate_and_wrong_binary_fail() {
        let file = "crates/checkout/src/add.rs";
        let names = expected(file, "mod tests { #[tokio::test] async fn rejects() {} }").unwrap();
        let bins = BTreeMap::from([
            ("checkout-1".into(), "crates/checkout/src/lib.rs".into()),
            ("other-2".into(), "crates/other/src/lib.rs".into()),
        ]);
        let log = "     Running unittests src/lib.rs (target/debug/deps/checkout-1)\ntest add::tests::rejects ... ok\ntest result: ok. 1 passed; 0 failed\n";
        let run = |log: &str| verify(file, &names, &bins, &results(log));
        assert_eq!(run(log).unwrap()[0]["case"], "add::tests::rejects");
        for bad in [
            log.replace(" ... ok", " ... ignored"),
            log.replace(" ... ok", " ... FAILED"),
            log.replace("checkout-1", "other-2"),
            log.replace("rejects", "skips"),
            log.replace("result: ok", "result: FAILED"),
            log.repeat(2),
        ] {
            assert!(run(&bad).is_err(), "{bad}");
        }
        assert!(expected(file, "fn unused() {}").is_err());
        assert!(verify("crates/checkout/src/main.rs", &names, &bins, &results(log)).is_err());
    }
}
