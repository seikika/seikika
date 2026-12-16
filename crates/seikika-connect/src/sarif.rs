//! Shared SARIF ingestion for tools whose findings are keyed by file.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// A finding, reduced to what scorecards and agents need.
fn finding(rule: &str, severity: &str, line: u64, message: &str) -> Value {
    json!({"rule": rule, "severity": severity, "line": line, "message": message})
}

fn normalise(path: &str) -> String {
    path.trim_start_matches("./").to_owned()
}

/// Resolve local SARIF artifact URIs, including percent escapes, against the checkout.
fn sarif_path(uri: &str, root: &std::path::Path) -> String {
    if !uri.is_empty()
        && let Ok(root) = root.canonicalize()
        && let Ok(base) = reqwest::Url::from_directory_path(&root)
        && let Ok(url) = base.join(uri)
        && let Ok(path) = url.to_file_path()
        && let Ok(relative) = path.strip_prefix(&root)
    {
        return relative
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
    }
    normalise(uri.strip_prefix("file://").unwrap_or(uri))
}

/// SARIF 2.1.0, the standard slot: every run's results by file. A finding has the rule's short
/// name (`rule`, after the last `/` or `.` of `ruleId`) and its `ruleId`, SARIF's `level`, a
/// `severity` (the tool's own `…severity` result property when it has one, as zizmor's
/// `zizmor/severity`; else the level), the first location's line, the message, `suppressed`
/// (SARIF `suppressions` not rejected, e.g. semgrep's `nosemgrep`) and the result's
/// `properties`. Files listed in `artifacts` are keys even with no results.
pub fn by_file(text: &str, root: &std::path::Path) -> Result<BTreeMap<String, Vec<Value>>, String> {
    let doc: Value = serde_json::from_str(text).map_err(|e| format!("SARIF: {e}"))?;
    let runs = doc["runs"]
        .as_array()
        .ok_or("SARIF: expected a runs array")?;
    let mut by_file: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for run in runs {
        for a in run["artifacts"].as_array().into_iter().flatten() {
            if let Some(uri) = a["location"]["uri"].as_str() {
                by_file.entry(sarif_path(uri, root)).or_default();
            }
        }
        for r in run["results"].as_array().into_iter().flatten() {
            let loc = &r["locations"][0]["physicalLocation"];
            let path = sarif_path(loc["artifactLocation"]["uri"].as_str().unwrap_or(""), root);
            let id = r["ruleId"].as_str().unwrap_or("?");
            let short = id.rsplit('/').next().unwrap_or(id);
            let short = short.rsplit('.').next().unwrap_or(short);
            let level = r["level"].as_str().unwrap_or("warning");
            let props = r["properties"].clone();
            let severity = props
                .as_object()
                .and_then(|o| {
                    o.iter()
                        .find(|(k, v)| k.ends_with("severity") && v.is_string())
                })
                .and_then(|(_, v)| v.as_str())
                .unwrap_or(level)
                .to_lowercase();
            let suppressed = r["suppressions"]
                .as_array()
                .is_some_and(|s| s.iter().any(|x| x["status"] != "rejected"));
            let mut f = finding(
                short,
                &severity,
                loc["region"]["startLine"].as_u64().unwrap_or(0),
                r["message"]["text"].as_str().unwrap_or(""),
            );
            f["ruleId"] = json!(id);
            f["level"] = json!(level);
            f["suppressed"] = json!(suppressed);
            if !props.is_null() {
                f["properties"] = props;
            }
            by_file.entry(path).or_default().push(f);
        }
    }
    Ok(by_file)
}

/// The record for one file: its findings (sorted by line), counts per severity, how many are
/// suppressed inline (`suppressed`) and how many not (`active`), `command`: the command that
/// reproduces this file's findings with the tool alone (take-it-out), and `via`: the slot or
/// fitting that read its output (`sarif`, `zizmor`, …).
pub fn record(path: &str, command: &str, via: &str, mut findings: Vec<Value>) -> Value {
    findings.sort_by_key(|f| (f["line"].as_u64(), f["rule"].as_str().map(str::to_owned)));
    let mut counts = Map::new();
    for sev in [
        "high",
        "medium",
        "low",
        "informational",
        "unknown",
        "error",
        "warning",
        "info",
        "note",
        "none",
    ] {
        counts.insert(sev.into(), json!(0));
    }
    for f in &findings {
        let s = f["severity"].as_str().unwrap_or("unknown").to_owned();
        let n = counts.get(&s).and_then(Value::as_u64).unwrap_or(0) + 1;
        counts.insert(s, json!(n));
    }
    let suppressed = findings.iter().filter(|f| f["suppressed"] == true).count();
    json!({
        "path": path,
        "total": findings.len(),
        "suppressed": suppressed,
        "active": findings.len() - suppressed,
        "counts": counts,
        "findings": findings,
        "command": command,
        "via": via
    })
}

#[cfg(test)]
mod tests {
    use super::sarif_path;

    #[test]
    fn artifact_uris_identify_the_covered_file_without_decoding_twice() {
        let root = std::env::current_dir().unwrap();
        let encoded = "new%20team/a%2520b.py";
        let absolute = reqwest::Url::from_directory_path(&root)
            .unwrap()
            .join(encoded)
            .unwrap();
        assert_eq!(sarif_path(absolute.as_str(), &root), "new team/a%20b.py");
        assert_eq!(sarif_path(encoded, &root), "new team/a%20b.py");
    }
}
