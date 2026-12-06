//! `doc` and `file` records: the jig bench (docs/design/seikika-and-tools.md §4). Each matching
//! Markdown file or other file, with its size, links, `counts` and `captures`.

use crate::Workspace;
use regex::Regex;
use seikika_connect::facts::{history, markdown};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;

impl Workspace {
    /// `captures` and `counts` for a file's text.
    fn scan(&self, text: &str) -> (Value, Value) {
        let mut caps = Map::new();
        for (name, re) in &self.captures {
            let found: BTreeSet<String> = re
                .captures_iter(text)
                .filter_map(|c| c.get(1))
                .map(|m| m.as_str().split_whitespace().collect::<Vec<_>>().join("-"))
                .collect();
            caps.insert(name.clone(), json!(found));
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
        let span = Regex::new(r"`([^`\n]{1,80})`").unwrap();
        let spans: BTreeSet<&str> = span
            .captures_iter(&text)
            .map(|c| c.get(1).unwrap().as_str().trim())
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
