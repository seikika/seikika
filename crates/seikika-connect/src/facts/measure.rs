//! Helpers for standalone NDJSON tools. No connector lifecycle or portal is required.
use super::{config, history};
use crate::files;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Parse a single JSON argument or use defaults when invoked without arguments.
///
/// # Errors
/// Reject malformed input, extra arguments, and non-object configurations.
pub fn options(defaults: Value) -> Result<Value, String> {
    let mut args = std::env::args().skip(1);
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
pub fn root(cfg: &Value) -> PathBuf {
    history::set_enabled(cfg["lastChange"].as_bool().unwrap_or(true));
    PathBuf::from(cfg["root"].as_str().unwrap_or("."))
}

/// List checkout paths after exclusions.
///
/// # Errors
/// Invalid exclusion patterns fail the run.
pub fn paths(root: &Path, cfg: &Value) -> Result<Vec<String>, String> {
    let exclude = config::globs(cfg, "exclude", root.canonicalize().ok().as_deref())?;
    let mut paths = files::walk(root);
    paths.retain(|p| !config::matches(&exclude, p));
    Ok(paths)
}

/// Print one record, preserving the producer's external ID.
pub fn record(kind: &str, id: &str, data: &Value) {
    println!(
        "{}",
        json!({"type":"record","kind":kind,"externalId":id,"data":data})
    );
}
