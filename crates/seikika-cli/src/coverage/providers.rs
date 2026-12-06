//! Read producer artifacts as data. Commands embedded in traces are never executed.
use super::evidence::{Artifact, Observation, Run, State, repo_path};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Observations = BTreeMap<String, Observation>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trace {
    id: String,
    plugin_name: String,
    plugin_version: String,
    qlty_cli_version: String,
    verb: String,
    exit_result: String,
    driver_name: String,
    targets_count: usize,
    target_paths: Vec<String>,
}

fn validate_sarif(doc: &Value, native: &Value, run: &Run) -> Result<(), String> {
    if run.provider != "qlty"
        || doc["version"] != "2.1.0"
        || doc["runs"].as_array().map(Vec::len) != Some(1)
        || native["tool"]["driver"]["name"] != "qlty"
        || native["tool"]["driver"]["semanticVersion"] != run.provider_version
        || native["invocations"].as_array().map(Vec::len) != Some(1)
        || native["invocations"][0]["executionSuccessful"] != true
        || !native["results"].is_array()
    {
        return Err("expected a successful, single-engine Qlty SARIF 2.1.0 run matching the producer version".into());
    }
    Ok(())
}

fn invocations<'a>(doc: &'a Value, run: &Run) -> Result<BTreeSet<&'a str>, String> {
    let native = &doc["runs"][0];
    validate_sarif(doc, native, run)?;
    if native["results"].as_array().into_iter().flatten().any(|r| {
        r.get("baselineState").is_some()
            || r.get("kind").is_some_and(|kind| kind != "fail")
            || r["locations"][0]["physicalLocation"]["artifactLocation"]
                .get("uriBaseId")
                .is_some()
    }) {
        return Err("supply unbaselined Qlty findings with checkout-relative locations".into());
    }
    let notifications = native["invocations"][0]["toolExecutionNotifications"]
        .as_array()
        .ok_or("missing Qlty notifications")?;
    let prefix = format!("Successfully ran {} in ", run.engine);
    let mut ids = BTreeSet::new();
    for note in notifications {
        if note["descriptor"]["id"] != "qlty:message:invocation.concluded.success" {
            if note["level"] == "error"
                || note["descriptor"]["id"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("qlty:message:invocation.concluded."))
            {
                return Err("incomplete Qlty invocation".into());
            }
            continue;
        }
        let msg = note["message"]["text"].as_str().unwrap_or("");
        let id = msg
            .strip_prefix(&prefix)
            .and_then(|s| s.rsplit_once(" ["))
            .and_then(|(_, s)| s.strip_suffix(']'))
            .ok_or("use a Qlty run filtered to the declared engine")?;
        if !ids.insert(id) {
            return Err("duplicate Qlty invocation notification".into());
        }
    }
    if ids.is_empty() {
        return Err("no successful Qlty invocation to correlate".into());
    }
    Ok(ids)
}

fn read_traces(
    base: &Path,
    run: &Run,
    traces: Vec<Artifact>,
    ids: &mut BTreeSet<&str>,
) -> Result<Observations, String> {
    let mut out = BTreeMap::new();
    for artifact in traces {
        let trace: Trace =
            serde_norway::from_slice(&artifact.read(base)?).map_err(|e| e.to_string())?;
        if !ids.remove(trace.id.as_str())
            || trace.plugin_name != run.engine
            || trace.plugin_version != run.engine_version
            || trace.qlty_cli_version != run.provider_version
            || trace.exit_result != "EXIT_RESULT_SUCCESS"
            || trace.verb != "EXECUTION_VERB_CHECK"
            || trace.driver_name != "lint"
            || trace.target_paths.len() != trace.targets_count
        {
            return Err(
                "Qlty trace identity, version, driver, targets or completion did not match".into(),
            );
        }
        for path in trace.target_paths {
            out.insert(repo_path(&path)?, Observation::new(State::Targeted));
        }
    }
    if !ids.is_empty() {
        return Err("missing trace for Qlty invocation".into());
    }
    Ok(out)
}

pub(super) fn qlty(
    root: &Path,
    base: &Path,
    run: &Run,
    sarif: Artifact,
    traces: Vec<Artifact>,
    verified: Vec<String>,
) -> Result<Observations, String> {
    let bytes = sarif.read(base)?;
    let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    let doc: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut ids = invocations(&doc, run)?;
    let mut out = read_traces(base, run, traces, &mut ids)?;
    for path in verified {
        let row = out
            .get_mut(&path)
            .ok_or_else(|| format!("verified file {path} was not targeted by Qlty"))?;
        row.state = State::Evaluated;
    }
    let rule_prefix = format!("{}:", run.engine);
    for (path, findings) in seikika_connect::sarif::by_file(text, root)? {
        if findings.is_empty() {
            continue;
        }
        let row = out
            .get_mut(&path)
            .ok_or_else(|| format!("finding outside Qlty invocation targets: {path}"))?;
        row.state = State::Evaluated;
        for f in findings {
            let id = f["ruleId"]
                .as_str()
                .filter(|s| s.starts_with(&rule_prefix))
                .ok_or("unexpected Qlty rule namespace")?;
            if f["suppressed"] != true {
                row.state = State::Findings;
                row.rules.insert(id.into());
            }
        }
    }
    Ok(out)
}

fn mega_state(row: &Value, file: &str) -> Result<State, String> {
    if row["fixed"] != false {
        return Err(format!("expected a check-only MegaLinter row for {file}"));
    }
    let state = match (row["status"].as_str(), row["status_code"].as_i64()) {
        (Some("success"), Some(0))
            if row["errors_number"] == 0
                && row["warnings_number"].as_u64().is_some_and(|n| n > 0) =>
        {
            State::Findings
        }
        (Some("success"), Some(0)) if row["errors_number"] == 0 && row["warnings_number"] == 0 => {
            State::Evaluated
        }
        (Some("error"), Some(_)) => State::Error,
        (None, None)
            if row.get("status") == Some(&Value::Null)
                && row.get("status_code") == Some(&Value::Null) =>
        {
            State::Targeted
        }
        _ => return Err(format!("invalid MegaLinter file result for {file}")),
    };
    Ok(state)
}

pub(super) fn megalinter(
    base: &Path,
    run: &Run,
    artifact: Artifact,
    descriptor: &str,
    workspace: Option<&str>,
) -> Result<Observations, String> {
    let doc: Value = serde_json::from_slice(&artifact.read(base)?).map_err(|e| e.to_string())?;
    let linters = doc["linters"]
        .as_array()
        .ok_or("missing MegaLinter linters array")?;
    let mut matches = linters
        .iter()
        .filter(|l| l["name"] == descriptor && l["linter_name"] == run.engine);
    let selected = matches
        .next()
        .ok_or("MegaLinter descriptor/engine not found")?;
    if run.provider != "megalinter" || matches.next().is_some() || selected["is_active"] != true {
        return Err("expected one active MegaLinter descriptor".into());
    }
    if doc["has_updated_sources"] == true {
        return Err("MegaLinter modified the checkout".into());
    }
    let rows = selected["files_lint_results"]
        .as_array()
        .ok_or("missing MegaLinter file results")?;
    let mut out = BTreeMap::new();
    for row in rows {
        let file = row["file"].as_str().ok_or("missing MegaLinter filename")?;
        let relative = match workspace {
            Some(root) if file.starts_with('/') => file
                .strip_prefix(&format!("{}/", root.trim_end_matches('/')))
                .ok_or("MegaLinter path outside producer workspace")?,
            _ => file.strip_prefix("./").unwrap_or(file),
        };
        let state = mega_state(row, file)?;
        if out
            .insert(repo_path(relative)?, Observation::new(state))
            .is_some()
        {
            return Err(format!("duplicate MegaLinter result for {file}"));
        }
    }
    Ok(out)
}
