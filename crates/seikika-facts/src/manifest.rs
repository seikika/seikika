//! Manifest and dependency conventions shared by JavaScript measurement tools.
use serde_json::Value;
use std::path::Path;

/// Read a manifest, returning null if unavailable or invalid.
pub fn read_json(root: &Path, rel: &str) -> Value {
    std::fs::read_to_string(root.join(rel))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

/// Return the declared version without range prefixes.
pub fn dep_version(pkg: &Value, name: &str) -> String {
    for section in ["dependencies", "devDependencies", "peerDependencies"] {
        if let Some(v) = pkg[section][name].as_str() {
            return v.trim().trim_start_matches(['^', '~', '=']).to_owned();
        }
    }
    String::new()
}

/// Does the spec refer to a local package?
pub fn is_local(spec: &str) -> bool {
    let s = spec.trim();
    ["workspace:", "file:", "link:", "portal:"]
        .iter()
        .any(|p| s.starts_with(p))
}

/// Does the spec allow an unbounded version?
pub fn is_wildcard(spec: &str) -> bool {
    if is_local(spec) {
        return false;
    }
    let s = spec.trim();
    if s.is_empty() || s == "*" || s == "x" || s == "X" || s.eq_ignore_ascii_case("latest") {
        return true;
    }
    if s.starts_with('>') {
        return true;
    }
    s.split([' ', '|']).any(|part| {
        let p = part.trim().trim_start_matches(['^', '~', '=']);
        p == "*"
            || p == "x"
            || p == "X"
            || p.ends_with(".x")
            || p.ends_with(".X")
            || p.ends_with(".*")
    })
}

/// Does the spec name a remote repository or archive?
pub fn is_remote(spec: &str) -> bool {
    if is_local(spec) {
        return false;
    }
    let s = spec.trim();
    [
        "git+",
        "git:",
        "github:",
        "gitlab:",
        "bitbucket:",
        "http://",
        "https://",
    ]
    .iter()
    .any(|p| s.starts_with(p))
        || s.contains("git+")
}
