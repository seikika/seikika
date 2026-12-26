//! `doc` and `file` records: the jig bench (docs/design/seikika-and-tools.md §4). Each matching
//! Markdown file or other file, with its size, links, `counts` and `captures`.

use super::Repository;
use regex::Regex;
use seikika_connect::facts::{config, history, markdown};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) struct Capture {
    name: String,
    regex: Regex,
    prefixes: bool,
}

impl Capture {
    pub(crate) fn from_config(cfg: &Value) -> Result<Vec<Self>, String> {
        let captures = config::named_regexes(cfg, "captures")?;
        let prefixes: Vec<String> = match cfg.get("capturePrefixes") {
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|err| format!("capturePrefixes must be a list of capture names: {err}"))?,
            None => Vec::new(),
        };
        for prefix in &prefixes {
            if !captures.iter().any(|(name, _)| name == prefix) {
                return Err(format!("capturePrefixes names unknown capture '{prefix}'"));
            }
        }
        Ok(captures
            .into_iter()
            .map(|(name, regex)| Self {
                prefixes: prefixes.contains(&name),
                name,
                regex,
            })
            .collect())
    }

    fn values(&self, text: &str) -> BTreeSet<String> {
        if !self.prefixes {
            return self
                .regex
                .captures_iter(text)
                .filter_map(|c| c.get(1))
                .map(|m| m.as_str().split_whitespace().collect::<Vec<_>>().join("-"))
                .collect();
        }

        let mut found = BTreeSet::new();
        let mut start = 0;
        while let Some(captures) = self.regex.captures_at(text, start) {
            if let Some(words) = captures.get(1) {
                let mut prefix = String::new();
                for word in words.as_str().split_whitespace() {
                    if !prefix.is_empty() {
                        prefix.push('-');
                    }
                    prefix.push_str(word);
                    found.insert(prefix.clone());
                }
            }
            // A later invocation can start inside the captured words, as in prose.
            let matched_at = captures.get(0).expect("group zero always matches").start();
            let Some(first) = text[matched_at..].chars().next() else {
                break;
            };
            start = matched_at + first.len_utf8();
        }
        found
    }
}

impl Repository {
    /// `captures` and `counts` for a file's text.
    fn scan(&self, text: &str) -> (Value, Value) {
        let mut caps = Map::new();
        for capture in &self.captures {
            caps.insert(capture.name.clone(), json!(capture.values(text)));
        }
        let mut counts = Map::new();
        for (name, re) in &self.counts {
            counts.insert(name.clone(), json!(re.find_iter(text).count()));
        }
        (Value::Object(caps), Value::Object(counts))
    }

    pub(crate) fn doc_record(&self, rel: &str) -> Option<Value> {
        let text = std::fs::read_to_string(self.root.join(rel)).ok()?;
        let (captures, counts) = self.scan(&text);
        let title = text
            .lines()
            .find_map(|l| l.strip_prefix("# "))
            .unwrap_or(rel)
            .trim()
            .to_owned();
        let (links, broken) = markdown::links_in(&self.root, rel, &text);
        let spans: BTreeSet<&str> = self
            .code_span
            .captures_iter(&text)
            .filter_map(|c| c.get(1))
            .map(|m| m.as_str().trim())
            .collect();
        Some(json!({
            "path": rel,
            "title": title,
            "words": text.split_whitespace().count(),
            "links": links,
            "brokenLinks": broken,
            "codeSpans": spans,
            "captures": captures,
            "counts": counts,
            "lastChange": history::last_change(&self.root, rel),
        }))
    }

    /// A Markdown page as a portal shows it, in the shape a kind's `documents` rule takes
    /// (docs/design/documents.md). `None` for a file of another kind.
    pub(crate) fn document_record(&self, rel: &str) -> Option<Value> {
        if Path::new(rel).extension().is_none_or(|e| e != "md") {
            return None;
        }
        let content = std::fs::read_to_string(self.root.join(rel)).ok()?;
        let directory = rel.rsplit_once('/').map_or("", |(directory, _)| directory);
        let folder = directory.rsplit('/').next();
        Some(json!({
            "path": rel,
            "directory": directory,
            "folder": folder,
            "format": "markdown",
            "content": content,
        }))
    }

    /// For each `counts` regex, the 1-based line of every match (so evidence can say where).
    fn match_lines(&self, text: &str) -> Value {
        let starts: Vec<usize> = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        let line = |at: usize| starts.partition_point(|&s| s <= at);
        let out: Map<String, Value> = self
            .counts
            .iter()
            .map(|(name, re)| {
                let lines: Vec<usize> = re.find_iter(text).map(|m| line(m.start())).collect();
                (name.clone(), json!(lines))
            })
            .collect();
        Value::Object(out)
    }

    pub(crate) fn file_record(&self, rel: &str) -> Option<Value> {
        let text = std::fs::read_to_string(self.root.join(rel)).ok()?;
        let (captures, counts) = self.scan(&text);
        Some(json!({
            "path": rel,
            "extension": Path::new(rel).extension().map(|e| e.to_string_lossy().into_owned()),
            "lines": text.lines().count(),
            "captures": captures,
            "counts": counts,
            "matchLines": self.match_lines(&text),
            "lastChange": history::last_change(&self.root, rel),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_carries_the_page_and_other_files_are_left_out() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("crates/api")).unwrap();
        std::fs::write(
            dir.path().join("crates/api/README.md"),
            "# Api\n\nRead `this`.\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("guide.md"), "# Guide\n").unwrap();
        std::fs::write(dir.path().join("guide.txt"), "# Not a page\n").unwrap();
        let source = Repository::new(&json!({"root": dir.path()})).unwrap();
        assert_eq!(
            source.document_record("crates/api/README.md"),
            Some(json!({
                "path": "crates/api/README.md", "directory": "crates/api", "folder": "api",
                "format": "markdown", "content": "# Api\n\nRead `this`.\n",
            }))
        );
        assert_eq!(source.document_record("guide.md").unwrap()["directory"], "");
        assert_eq!(source.document_record("guide.txt"), None);
        assert_eq!(source.document_record("missing.md"), None);
    }

    #[test]
    fn prefix_capture_keeps_nested_names_and_later_invocations() {
        let config = json!({
            "captures": {
                "commands": r#"\bseikika"?\s+([a-z][a-z0-9-]*(?:[ \t]+[a-z][a-z0-9-]*)*)"#,
                "label": r"label ([a-z ]+)",
            },
            "capturePrefixes": ["commands"],
        });
        let workspace = Repository::new(&config).unwrap();
        let (captures, _) = workspace.scan(concat!(
            "🚀 seikika catalog\ttransfer dry-run and seikika validate .\n",
            "\"$T/seikika\" catalog transfer dry-run --target staging\n",
            "`seikika\nreport`\n",
            "label one two\n",
        ));
        assert_eq!(
            captures["commands"],
            json!([
                "catalog",
                "catalog-transfer",
                "catalog-transfer-dry-run",
                "catalog-transfer-dry-run-and",
                "catalog-transfer-dry-run-and-seikika",
                "catalog-transfer-dry-run-and-seikika-validate",
                "report",
                "validate",
            ])
        );
        assert_eq!(captures["label"], json!(["one-two"]));
    }
}
