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
/// `zizmor/severity`; else the level), the first line in each primary file, the message, `suppressed`
/// (SARIF `suppressions` not rejected, e.g. semgrep's `nosemgrep`) and the result's
/// `properties`. Files listed in `artifacts` are keys even with no results.
///
/// # Errors
///
/// Reject incomplete runs and findings without a file before inferring any clean files.
pub fn by_file(text: &str, root: &std::path::Path) -> Result<BTreeMap<String, Vec<Value>>, String> {
    let doc: Value = serde_json::from_str(text).map_err(|e| format!("SARIF: {e}"))?;
    from_report(&doc, |location| {
        Ok(sarif_path(location["uri"].as_str().unwrap_or(""), root))
    })
}

/// A receipt travels between machines. Require a relative UTF-8 URI and decode it
/// once, without consulting the reader's working directory or filesystem.
pub(crate) fn staged(doc: &Value) -> Result<BTreeMap<String, Vec<Value>>, String> {
    from_report(doc, |location| {
        if location.get("uriBaseId").is_some() {
            return Err("SARIF: resolve uriBaseId before staging".into());
        }
        let uri = location["uri"]
            .as_str()
            .ok_or("SARIF: missing relative URI")?;
        if uri.contains(['?', '#']) {
            return Err("SARIF: unexpected query or fragment".into());
        }
        let mut path = Vec::new();
        for segment in uri.trim_start_matches("./").split('/') {
            let name = decode_segment(segment)?;
            if matches!(name.as_str(), "" | "." | "..") || name.contains(['/', '\\', ':', '\0']) {
                return Err("SARIF: expected a relative file URI".into());
            }
            path.push(name);
        }
        Ok(path.join("/"))
    })
}

fn decode_segment(segment: &str) -> Result<String, String> {
    let mut bytes = segment.bytes();
    let mut decoded = Vec::new();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let mut digit = || {
                bytes
                    .next()
                    .and_then(|b| char::from(b).to_digit(16))
                    .ok_or("SARIF: invalid percent escape")
            };
            decoded.push((16 * digit()? + digit()?) as u8);
        } else {
            decoded.push(byte);
        }
    }
    String::from_utf8(decoded).map_err(|_| "SARIF: expected UTF-8 file URI".into())
}

/// Both the live runner and staged receipts require the same evidence of completion.
fn from_report(
    doc: &Value,
    resolve: impl Fn(&Value) -> Result<String, String>,
) -> Result<BTreeMap<String, Vec<Value>>, String> {
    let runs = doc["runs"]
        .as_array()
        .ok_or("SARIF: expected a runs array")?;
    if runs.is_empty() || doc["version"] != "2.1.0" {
        return Err("SARIF: expected 2.1.0 with at least one run".into());
    }
    let mut by_file: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for run in runs {
        if let Some(invocations) = run.get("invocations") {
            for invocation in invocations.as_array().ok_or("SARIF: invalid invocations")? {
                if invocation["executionSuccessful"] != true {
                    return Err("SARIF: invocation did not complete successfully".into());
                }
            }
        }
        let results = run["results"]
            .as_array()
            .ok_or("SARIF: expected run results")?;
        for a in run["artifacts"].as_array().into_iter().flatten() {
            if a["location"]["uri"].is_string() {
                by_file.entry(resolve(&a["location"])?).or_default();
            }
        }
        for r in results {
            let locations = r["locations"]
                .as_array()
                .filter(|v| !v.is_empty())
                .ok_or("SARIF: missing finding locations")?;
            let mut files = BTreeMap::new();
            for location in locations {
                let loc = &location["physicalLocation"];
                let path = resolve(&loc["artifactLocation"])?;
                if path.is_empty() {
                    return Err("SARIF: cannot attribute a finding to a file".into());
                }
                files
                    .entry(path)
                    .or_insert_with(|| loc["region"]["startLine"].as_u64().unwrap_or(0));
            }
            for (path, line) in files {
                by_file
                    .entry(path)
                    .or_default()
                    .push(result_finding(r, line)?);
            }
        }
    }
    Ok(by_file)
}

fn suppression_status(result: &Value) -> Result<bool, String> {
    let Some(list) = result.get("suppressions") else {
        return Ok(false);
    };
    let mut suppressed = false;
    for suppression in list.as_array().ok_or("SARIF: invalid suppressions")? {
        if !matches!(suppression["kind"].as_str(), Some("inSource" | "external")) {
            return Err("SARIF: invalid suppression kind".into());
        }
        match suppression.get("status") {
            None => suppressed = true,
            Some(status) if status == "accepted" || status == "underReview" => suppressed = true,
            Some(status) if status == "rejected" => {}
            Some(_) => return Err("SARIF: invalid suppression status".into()),
        }
    }
    Ok(suppressed)
}

fn result_finding(r: &Value, line: u64) -> Result<Value, String> {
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
    let suppressed = suppression_status(r)?;
    let mut f = finding(
        short,
        &severity,
        line,
        r["message"]["text"].as_str().unwrap_or(""),
    );
    f["ruleId"] = json!(id);
    f["level"] = json!(level);
    f["suppressed"] = json!(suppressed);
    if !props.is_null() {
        f["properties"] = props;
    }
    Ok(f)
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
    fn staged_findings_never_use_the_readers_checkout() {
        let root = std::env::current_dir().unwrap();
        let base = reqwest::Url::from_directory_path(&root).unwrap();
        let local = base.join("a.py").unwrap();
        let read = |uri: &str| {
            let doc = serde_json::json!({"version":"2.1.0","runs":[{"results":[{"locations":[
                {"physicalLocation":{"artifactLocation":{"uri":uri}}}]}]}]});
            super::staged(&doc)
        };
        for uri in [
            local.as_str(),
            "/a.py",
            "../a.py",
            "%2e%2e/a.py",
            "dir%2fa.py",
        ] {
            assert!(read(uri).is_err(), "{uri}");
        }
        let rows = read("./new%20team/a%2520b.py").unwrap();
        assert_eq!(rows["new team/a%20b.py"].len(), 1);
    }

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
