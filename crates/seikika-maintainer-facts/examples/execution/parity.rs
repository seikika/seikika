//! Run the CLI and the independent Python oracle on the same reference fixtures.
#[path = "../../../seikika-model/tests/reference/case.rs"]
mod case;

use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::{env, fs};

type Error = Box<dyn std::error::Error>;
const PORTAL: &str = "examples/reference-portal";

fn oracle(dir: &Path) -> Result<bool, Error> {
    let python = env::var_os("SEIKIKA_PARITY_PYTHON").unwrap_or_else(|| "python3".into());
    let output = Command::new(&python)
        .args(["-I", "examples/reference-portal/tools/validate.py"])
        .arg(dir)
        .output()?;
    // Python exits 1 for both rejection and a crash. Require the final summary.
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !matches!(output.status.code(), Some(0 | 1))
        || !stdout
            .lines()
            .last()
            .is_some_and(|s| s.starts_with("validated seikika.yaml + "))
    {
        return Err(format!("{}\n{stdout}\nInstall dependencies with {python:?} -m pip install --require-hashes -r examples/reference-portal/tools/requirements.txt",String::from_utf8_lossy(&output.stderr)).into());
    }
    Ok(!output.status.success())
}

fn compare(dir: &Path, case: Option<&Value>) -> Result<bool, Error> {
    let rejected = oracle(dir).unwrap_or_else(|error| {
        eprintln!("Python oracle failed for {}: {error}", dir.display());
        std::process::exit(2);
    });
    let cli = env::var_os("SEIKIKA_BIN").unwrap_or_else(|| "target/debug/seikika".into());
    let output = Command::new(cli)
        .arg("validate")
        .arg(dir)
        .args(["--format", "json"])
        .output()?;
    let report: Value = serde_json::from_slice(&output.stdout).map_err(|e| {
        format!(
            "invalid validator report: {e}\n{}",
            String::from_utf8_lossy(&output.stderr)
        )
    })?;
    let codes: Vec<_> = report["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["code"].as_str())
        .collect();
    let (name, expected, ok) = if let Some(case) = case {
        let code = case["code"].as_str().ok_or("missing diagnostic code")?;
        (
            case["name"].as_str().ok_or("missing case name")?,
            code,
            output.status.code() == Some(1)
                && codes.contains(&code)
                && case["python"].as_bool() == Some(rejected),
        )
    } else {
        (
            "reference portal",
            "accept",
            output.status.success() && !rejected,
        )
    };
    println!(
        "{name}: expected {expected}, Python rejected={rejected}, CLI {} {codes:?}{}",
        output.status,
        if ok { "" } else { " <-- MISMATCH" }
    );
    Ok(ok)
}

pub(super) fn run() -> Result<(), Error> {
    let data: Value = serde_json::from_slice(&fs::read("crates/seikika-model/tests/cases.json")?)?;
    let cases = data["cases"]
        .as_array()
        .filter(|v| !v.is_empty())
        .ok_or("no parity cases")?;
    let portal = Path::new(PORTAL);
    let mut bad = usize::from(!compare(portal, None)?);
    for fixture in cases {
        let scratch = case::scratch_copy(portal);
        case::apply(scratch.path(), fixture);
        bad += usize::from(!compare(scratch.path(), Some(fixture))?);
    }
    println!("{} checks, {bad} mismatch(es)", cases.len() + 1);
    if bad != 0 {
        return Err("validator mismatch".into());
    }
    Ok(())
}
