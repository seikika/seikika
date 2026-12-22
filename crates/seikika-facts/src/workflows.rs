//! Workflow inputs shared by the declaration and npm readers.
use serde_json::Value;
use std::path::Path;
use walkdir::{DirEntry, WalkDir};

/// Only immediate children of the workflows directory can define jobs.
pub fn workflows(root: &Path) -> impl Iterator<Item = DirEntry> {
    WalkDir::new(root.join(".github/workflows"))
        .min_depth(1)
        .max_depth(1)
        .into_iter()
        .flatten()
}

/// Skip unreadable files, malformed documents and other extensions.
pub fn read_yaml(path: &Path) -> Option<Value> {
    if !matches!(path.extension()?.to_str()?, "yml" | "yaml") {
        return None;
    }
    serde_norway::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// Recognize literal false conditions on jobs and steps.
pub fn disabled(item: &Value) -> bool {
    let test = item["if"].as_str().unwrap_or_default().trim();
    let expression = test
        .strip_prefix("${{")
        .and_then(|s| s.strip_suffix("}}"))
        .unwrap_or(test);
    item["if"] == false || expression.trim().eq_ignore_ascii_case("false")
}
