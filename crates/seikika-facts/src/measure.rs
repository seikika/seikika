//! Helpers for standalone NDJSON tools. No connector lifecycle or portal is required.
use seikika_connect::facts::{config, history};
use seikika_connect::files;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Parse a single JSON argument or use defaults when invoked without arguments.
///
/// # Errors
/// Reject malformed input, extra arguments, and non-object configurations.
pub(crate) fn options(defaults: Value) -> Result<Value, String> {
    let mut args = std::env::args().skip(2);
    match (args.next().as_deref(), args.next(), args.next()) {
        (None, None, None) => Ok(defaults),
        (Some("--json"), Some(raw), None) => {
            let v: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
            if v.is_object() {
                Ok(v)
            } else {
                Err("expected a JSON object".into())
            }
        }
        _ => Err("expected --json CONFIG".into()),
    }
}

/// Resolve the measurement root and configure file history for this process.
pub(crate) fn root(cfg: &Value) -> PathBuf {
    history::set_enabled(cfg["lastChange"].as_bool().unwrap_or(true));
    PathBuf::from(cfg["root"].as_str().unwrap_or("."))
}

/// List checkout paths after exclusions.
///
/// # Errors
/// Invalid exclusion patterns fail the run.
pub(crate) fn paths(root: &Path, cfg: &Value) -> Result<Vec<String>, String> {
    let exclude = config::globs(cfg, "exclude", root.canonicalize().ok().as_deref())?;
    let mut paths = files::walk(root);
    paths.retain(|p| !config::matches(&exclude, p));
    Ok(paths)
}

/// Print one record, preserving the producer's external ID.
pub(crate) fn record(kind: &str, id: &str, data: &Value) {
    println!(
        "{}",
        json!({"type":"record","kind":kind,"externalId":id,"data":data})
    );
}

/// Read the string elements of a list. A scalar is not a list.
pub(crate) fn string_list(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

/// Declaration fields and mise commands may also be single strings.
pub(crate) fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value.as_str().into_iter().chain(string_list(value))
}
