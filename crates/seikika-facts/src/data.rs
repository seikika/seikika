//! YAML and JSON declarations carry their source file, a version hash and missing paths.
//! Configured fields can also check program names and which documents mention an entry.
//! The declaration command adds CI evidence separately, after hashing the original entry.

mod binding;

use crate::measure::{string_list, strings};
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

/// One `data` source: the record kind, the files, and the fields holding repo-relative paths.
pub struct Source {
    pub kind: String,
    pub globs: Vec<Regex>,
    paths: Vec<String>,
    /// Fields holding repo-relative files whose contents version the record.
    pub hash_paths: Vec<String>,
    /// Fields holding shell commands, resolved to a known program or a file under the root.
    commands: Vec<String>,
    /// Fields holding paths that a CI workflow must run (or be).
    pub ci: Vec<String>,
    /// Fields holding documents that must mention the entry's `name`.
    pub naming: Vec<String>,
}

/// `data: [{kind, globs: [glob], paths?: [field]}]`.
pub fn sources(cfg: &Value) -> Result<Vec<Source>, String> {
    let mut out = Vec::new();
    for (i, s) in cfg["data"].as_array().into_iter().flatten().enumerate() {
        let kind = s["kind"]
            .as_str()
            .ok_or(format!("data[{i}].kind must be a string"))?;
        let globs = s["globs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|g| seikika_connect::files::glob(g.as_str().unwrap_or_default()))
            .collect::<Result<Vec<_>, _>>()?;
        let list = |key: &str| string_list(&s[key]).map(str::to_owned).collect();
        out.push(Source {
            kind: kind.to_owned(),
            globs,
            paths: list("paths"),
            hash_paths: list("hashPaths"),
            commands: list("commands"),
            ci: list("ci"),
            naming: list("naming"),
        });
    }
    Ok(out)
}

/// Version a Markdown specification by the named ATX section, including
/// subsections. Unknown or ambiguous anchors must not select an arbitrary slice.
fn section<'a>(text: &'a str, anchor: &str) -> Option<&'a str> {
    let mut found = None;
    let mut offset = 0;
    let mut fence = None;
    let mut end = text.len();
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim_start();
        if let Some(marker) = fence {
            if trimmed.trim_end() == marker {
                fence = None;
            }
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fence = Some(&trimmed[..3]);
            continue;
        }
        let Some((marks, title)) = line.split_once(' ') else {
            continue;
        };
        if !(1..=6).contains(&marks.len()) || !marks.bytes().all(|b| b == b'#') {
            continue;
        }
        if let Some((_, depth)) = found
            && marks.len() <= depth
        {
            end = end.min(start);
        }
        let slug = title
            .trim()
            .to_lowercase()
            .replace(' ', "-")
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
            .collect::<String>();
        if slug == anchor && found.replace((start, marks.len())).is_some() {
            return None;
        }
    }
    found.map(|(start, _)| &text[start..end])
}

fn contents(root: &Path, path: &str, specification: bool) -> Option<Vec<u8>> {
    let (file, anchor) = path.split_once('#').unwrap_or((path, ""));
    let resolved = root.join(file).canonicalize().ok()?;
    if !resolved.starts_with(root) || !resolved.is_file() {
        return None;
    }
    let bytes = std::fs::read(resolved).ok()?;
    if specification && file.ends_with(".md") && !anchor.is_empty() {
        return Some(
            section(std::str::from_utf8(&bytes).ok()?, anchor)?
                .as_bytes()
                .to_vec(),
        );
    }
    Some(bytes)
}

fn hash(root: &Path, entry: &Value, fields: &[String]) -> String {
    let mut hash = Sha256::new();
    hash.update(serde_json::to_vec(entry).unwrap_or_default());
    if !fields.is_empty() {
        let root = root.canonicalize().ok();
        for path in values(entry, fields) {
            let contents = root
                .as_ref()
                .and_then(|r| contents(r, path, entry["specification"] == path));
            match contents {
                Some(bytes) => {
                    hash.update([1]);
                    hash.update(Sha256::digest(bytes));
                }
                None => hash.update([0]),
            }
        }
    }
    hash.finalize()
        .iter()
        .take(6)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Path values of `fields` in `entry` (a string or a list of strings; `#anchors` ignored) that
/// don't exist under `root`.
fn missing(root: &Path, entry: &Value, fields: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for f in fields {
        for v in strings(&entry[f]) {
            let path = v.split('#').next().unwrap_or(v);
            let bad_section = f == "specification"
                && v.contains(".md#")
                && root
                    .canonicalize()
                    .ok()
                    .and_then(|r| contents(&r, v, true))
                    .is_none();
            if bad_section || (!path.is_empty() && !root.join(path).exists()) {
                out.push(v.to_owned());
            }
        }
    }
    out
}

fn values<'a>(entry: &'a Value, fields: &'a [String]) -> impl Iterator<Item = &'a str> {
    fields.iter().flat_map(|field| strings(&entry[field]))
}

/// Programs a stage's command may start with, besides a path under the root.
const PROGRAMS: [&str; 21] = [
    "seikika",
    "cargo",
    "npm",
    "pnpm",
    "npx",
    "node",
    "python",
    "python3",
    "git",
    "dist",
    "yamark",
    "bash",
    "make",
    "ruff",
    "zizmor",
    "actionlint",
    "fga",
    "scorecard",
    "docker",
    "gh",
    "skills-ref",
];

/// Commands whose program (the first word after any `VAR=value` assignments) is neither a known
/// tool nor a file under the root: `echo`, a typo, or a script that was never written.
fn unresolved(root: &Path, entry: &Value, fields: &[String]) -> Vec<String> {
    values(entry, fields)
        .filter(|cmd| {
            let program = cmd
                .split_whitespace()
                .find(|w| !w.contains('=') || w.starts_with('-'))
                .unwrap_or_default();
            let path = program.trim_start_matches("./");
            !(PROGRAMS.contains(&program) || (path.contains('/') && root.join(path).exists()))
        })
        .map(str::to_owned)
        .collect()
}

/// Documents in `fields` that exist but never mention the entry's `name` (case-insensitive): a
/// shared design doc listed for a stage it doesn't describe.
fn not_naming(kind: &str, root: &Path, entry: &Value, fields: &[String]) -> Vec<String> {
    let name = entry["name"].as_str().unwrap_or_default().to_lowercase();
    values(entry, fields)
        .filter(|v| {
            let path = v.split('#').next().unwrap_or(v);
            std::fs::read_to_string(root.join(path)).map_or(kind == "decision-guard", |text| {
                if kind == "decision-guard" {
                    !binding::resolves(root, entry, path, &text)
                } else {
                    name.is_empty() || !text.to_lowercase().contains(&name)
                }
            })
        })
        .map(str::to_owned)
        .collect()
}

impl Source {
    /// Version the original entry and any hashPaths contents with the first
    /// 12 hex digits of SHA-256. Derived evidence does not change that version.
    pub fn measure(&self, root: &Path, rel: &str, e: &Value) -> Value {
        let mut data = e.clone();
        data["file"] = json!(rel);
        data["hash"] = json!(hash(root, e, &self.hash_paths));
        data["missingPaths"] = json!(missing(root, e, &self.paths));
        if !self.commands.is_empty() {
            data["unresolvedCommands"] = json!(unresolved(root, e, &self.commands));
        }
        if !self.naming.is_empty() {
            let silent = not_naming(&self.kind, root, e, &self.naming);
            let missing = missing(root, e, &self.naming);
            // Documents that exist and name the entry: what describes it.
            let named: Vec<&str> = values(e, &self.naming)
                .filter(|v| !silent.iter().any(|s| s == v) && !missing.iter().any(|m| m == v))
                .collect();
            data["namedIn"] = json!(named);
            data["notNaming"] = json!(silent);
        }
        data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_live_but_unrelated_check_does_not_resolve_a_guard() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let src = sources(&json!({"data":[{"kind":"decision-guard","globs":["guards.yaml"],"naming":["policy","check"]}]})).unwrap().remove(0);
        let mut entry = json!({"basis":"measured","name":"test_pin","check":"test_release.py"});
        let silent = |e: &Value| src.measure(root, "guards.yaml", e)["notNaming"].clone();
        std::fs::write(root.join("test_release.py"), "def test_pin(): pass").unwrap();
        std::fs::write(
            root.join("test_lines.py"),
            "# test_pin\ndef test_lines(): pass",
        )
        .unwrap();
        assert_eq!(silent(&entry), json!([]));
        entry["check"] = json!("test_lines.py");
        assert_eq!(silent(&entry), json!(["test_lines.py"]));
        std::fs::write(root.join("test_lines.py"), [0xff]).unwrap();
        assert_eq!(silent(&entry), json!(["test_lines.py"]));
    }

    #[test]
    fn specification_changes_only_invalidate_the_referenced_section() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let entry = json!({"specification":"rules.md#the-rule"});
        let fields = ["specification".into()];
        let version = |text| {
            std::fs::write(root.join("rules.md"), text).unwrap();
            hash(root, &entry, &fields)
        };
        let v = version("## The rule\n### Edge\nOne\n## Another\n");
        assert_eq!(
            v,
            version("# Intro\n## The rule\n### Edge\nOne\n## Other\n")
        );
        assert_ne!(v, version("## The rule\n### Edge\nTwo\n## Other\n"));
        assert_ne!(v, version("## Renamed\n"));
        assert_eq!(missing(root, &entry, &fields), ["rules.md#the-rule"]);
    }
}
