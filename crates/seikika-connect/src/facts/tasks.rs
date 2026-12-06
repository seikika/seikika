//! What a CI step runs when it calls a task: `mise run NAME` in a workflow stands for the `run`
//! body of task NAME in the checkout's `mise.toml`. Facts that ask whether CI runs a command or a
//! script ("is the conformance kit run on this connector?", "does a workflow run this script?")
//! read workflow text, so a check moved behind a task would otherwise disappear from them
//! (docs/design/task-runners.md §5).
//!
//! Why not mise itself: `mise tasks ls --json` needs mise installed, and these facts are read in
//! environments without it. The reader takes the `run` value of `[tasks.NAME]` and
//! `[tasks."NAME"]` tables as written: a string, a multi-line string or an array of strings. It
//! does not follow `depends` or `{ task = ... }` entries.

use std::collections::HashMap;
use std::path::Path;

/// The `run` text of each task in `mise.toml` at `root`, keyed by task name; empty when the file
/// is missing or names no tasks.
pub fn mise_task_bodies(root: &Path) -> HashMap<String, String> {
    std::fs::read_to_string(root.join("mise.toml"))
        .map(|text| parse_bodies(&text))
        .unwrap_or_default()
}

/// [`mise_task_bodies`] on the text of a `mise.toml`.
pub fn parse_bodies(text: &str) -> HashMap<String, String> {
    let mut bodies = HashMap::new();
    let mut task: Option<String> = None;
    let mut body: Option<String> = None;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('[') && !line.starts_with(' ') && !line.starts_with('\t') {
            finish(&mut bodies, &task, &mut body);
            task = task_name(trimmed);
        } else if task.is_some() && is_key(line) {
            finish(&mut bodies, &task, &mut body);
            if let Some(value) = trimmed.strip_prefix("run").map(str::trim_start)
                && let Some(value) = value.strip_prefix('=')
            {
                body = Some(value.trim().to_owned());
            }
        } else if let Some(text) = body.as_mut() {
            text.push('\n');
            text.push_str(line);
        }
    }
    finish(&mut bodies, &task, &mut body);
    bodies
}

/// `line` with each `mise run NAME` (or `mise r NAME`) call followed by the body of task NAME,
/// on the same line, so a line-based fact sees the call's arguments and what it runs together.
pub fn expand_mise_runs(line: &str, bodies: &HashMap<String, String>) -> String {
    let mut expanded = line.to_owned();
    let words: Vec<&str> = line.split_whitespace().collect();
    for pair in words.windows(2).enumerate() {
        let (i, [first, second]) = pair else { continue };
        if *first != "mise" || !matches!(*second, "run" | "r") {
            continue;
        }
        let name = words[i + 2..].iter().find(|w| !w.starts_with('-'));
        if let Some(body) = name.and_then(|n| bodies.get(*n)) {
            expanded.push(' ');
            expanded.push_str(&body.replace('\n', " "));
        }
    }
    expanded
}

fn finish(bodies: &mut HashMap<String, String>, task: &Option<String>, body: &mut Option<String>) {
    if let (Some(name), Some(text)) = (task, body.take()) {
        bodies.insert(name.clone(), text);
    }
}

/// `NAME` from a `[tasks.NAME]` or `[tasks."NAME"]` header; `None` for any other table.
fn task_name(header: &str) -> Option<String> {
    let inner = header.strip_prefix("[tasks.")?.split(']').next()?.trim();
    let quoted = inner.starts_with('"');
    let name = inner.trim_matches('"');
    (!name.is_empty() && (quoted || !name.contains('.'))).then(|| name.to_owned())
}

/// Whether a line starts a `key = value` pair of the current table.
fn is_key(line: &str) -> bool {
    let Some((key, _)) = line.split_once('=') else {
        return false;
    };
    !line.starts_with([' ', '\t'])
        && !key.trim().is_empty()
        && key
            .trim()
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '"' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MISE: &str = r#"min_version = "2026.11.14"
[env]
_.path = ["target/debug"]

[tasks."test:connector"]
description = "Conformance"
usage = '''
arg "<name>"
'''
run = "seikika connector test --name {{usage.name | quote}}"
tags = ["x"]

[tasks.otel]
run = [
  "experiments/otel-testbed/scripts/score.sh",
  "echo done",
]

[tasks.group]
depends = ["otel"]
"#;

    #[test]
    fn reads_string_and_array_bodies() {
        let bodies = parse_bodies(MISE);
        assert_eq!(
            bodies["test:connector"],
            r#""seikika connector test --name {{usage.name | quote}}""#
        );
        assert!(bodies["otel"].contains("experiments/otel-testbed/scripts/score.sh"));
        assert!(!bodies["otel"].contains("tags"));
        assert!(!bodies.contains_key("group"));
        assert!(!bodies.contains_key("env"));
    }

    #[test]
    fn expands_calls_on_the_same_line() {
        let bodies = parse_bodies(MISE);
        let line = "mise run test:connector workspace target/debug/seikika-connector-workspace";
        let expanded = expand_mise_runs(line, &bodies);
        assert!(expanded.contains("seikika-connector-workspace"));
        assert!(expanded.contains("connector test"));
        let quiet = expand_mise_runs("OTEL=1 mise run -q otel", &bodies);
        assert!(quiet.contains("score.sh"));
        assert_eq!(
            expand_mise_runs("mise run missing", &bodies),
            "mise run missing"
        );
        assert_eq!(expand_mise_runs("echo mise", &bodies), "echo mise");
    }
}
