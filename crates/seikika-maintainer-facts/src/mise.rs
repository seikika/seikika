//! The commands behind `mise run <task>` calls in CI (D01M94XJB5Q7H95Y1S8HVWW5G2P,
//! docs/design/task-runner-standards.md T5).
//!
//! When a workflow runs `mise run test:rust`, the check `AGENTS.md` names (`cargo test`) runs in
//! CI through the task. [`expand`] appends each called task's commands, and those of the tasks it
//! depends on, to the workflow text, so `checks-run-in-ci` sees them. It reads `mise.toml`
//! statically, like the `Cargo.toml` reader in `connectors.rs`: one-line `run` strings, `run`
//! arrays of strings or `{ task = "…" }` steps, and `depends` arrays. A multi-line `run` string
//! adds nothing, so its commands still count as missing: never a false pass.

use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Default)]
struct Task {
    commands: Vec<String>,
    calls: Vec<String>,
    /// It runs a script this reader can't follow: a `file`, or a multi-line `run` string.
    unread: bool,
}

/// `workflows` followed by the commands of every task it runs with `mise run`, and a
/// `mise run <task>` line for each aggregate (a task that only runs other tasks) whose tasks all
/// run that way.
pub(crate) fn expand(root: &Path, workflows: &str) -> String {
    let Ok(config) = std::fs::read_to_string(root.join("mise.toml")) else {
        return workflows.to_owned();
    };
    let tasks = tasks(&config);
    let call = Regex::new(r"\bmise\s+run\s+(?:-{1,2}[A-Za-z-]+\s+)*([A-Za-z0-9][A-Za-z0-9:_.-]*)")
        .expect("pattern");
    let mut seen = BTreeSet::new();
    let mut pending: Vec<String> = call
        .captures_iter(workflows)
        .map(|c| c[1].to_owned())
        .collect();
    let mut out = workflows.to_owned();
    while let Some(name) = pending.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(task) = tasks.get(&name) else {
            continue;
        };
        for command in &task.commands {
            out.push('\n');
            out.push_str(command);
        }
        pending.extend(task.calls.iter().cloned());
    }
    // An aggregate such as `check` runs in CI when everything it runs does, step by step.
    loop {
        let covered: Vec<String> = tasks
            .iter()
            .filter(|(name, task)| {
                !seen.contains(*name)
                    && !task.unread
                    && task.commands.is_empty()
                    && !task.calls.is_empty()
                    && task.calls.iter().all(|c| seen.contains(c))
            })
            .map(|(name, _)| name.clone())
            .collect();
        if covered.is_empty() {
            break;
        }
        for name in covered {
            out.push_str("\nmise run ");
            out.push_str(&name);
            seen.insert(name);
        }
    }
    out
}

fn tasks(config: &str) -> BTreeMap<String, Task> {
    let header = Regex::new(r#"^\[tasks\.(?:"([^"]+)"|([A-Za-z0-9_-]+))\]\s*$"#).expect("pattern");
    let key = Regex::new(r"^(run|depends|file)\s*=\s*(.+)$").expect("pattern");
    let mut tasks = BTreeMap::new();
    let mut current: Option<String> = None;
    // An array value continues until its brackets close.
    let mut open: Option<(String, String)> = None;
    for line in config.lines() {
        let line = line.trim();
        if let Some((field, mut value)) = open.take() {
            value.push(' ');
            value.push_str(line);
            if depth(&value) <= 0 {
                if let Some(name) = &current {
                    add(tasks.entry(name.clone()).or_default(), &field, &value);
                }
            } else {
                open = Some((field, value));
            }
            continue;
        }
        if line.starts_with('[') {
            current = header
                .captures(line)
                .and_then(|c| c.get(1).or_else(|| c.get(2)))
                .map(|m| m.as_str().to_owned());
            continue;
        }
        let (Some(name), Some(kv)) = (current.as_ref(), key.captures(line)) else {
            continue;
        };
        let value = kv[2].trim();
        if value.starts_with('[') && depth(value) > 0 {
            open = Some((kv[1].to_owned(), value.to_owned()));
            continue;
        }
        add(tasks.entry(name.clone()).or_default(), &kv[1], value);
    }
    tasks
}

/// Opening `[` minus closing `]`, outside quoted strings.
fn depth(value: &str) -> i64 {
    let string = Regex::new(r#""(?:[^"\\]|\\.)*"|'[^']*'"#).expect("pattern");
    let bare = string.replace_all(value, "");
    bare.matches('[').count() as i64 - bare.matches(']').count() as i64
}

fn add(task: &mut Task, field: &str, value: &str) {
    let string = Regex::new(r#""((?:[^"\\]|\\.)*)"|'([^']*)'"#).expect("pattern");
    let step = Regex::new(r#"\{\s*task\s*=\s*"([^"]+)"\s*\}"#).expect("pattern");
    if field == "file" || value.starts_with(r#"""""#) || value.starts_with("'''") {
        task.unread = true;
        return;
    }
    if field == "depends" {
        task.calls.extend(strings(&string, value));
    } else if value.starts_with('[') {
        task.calls
            .extend(step.captures_iter(value).map(|c| c[1].to_owned()));
        task.commands
            .extend(strings(&string, &step.replace_all(value, "")));
    } else {
        task.commands
            .extend(strings(&string, value).into_iter().take(1));
    }
}

fn strings(pattern: &Regex, value: &str) -> Vec<String> {
    pattern
        .captures_iter(value)
        .filter_map(|c| c.get(1).or_else(|| c.get(2)))
        .map(|m| m.as_str().replace("\\\"", "\""))
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#"
[tools]
python = "3.13"

[tasks."test:rust"]
description = "Run the tests"
run = "cargo test --locked"

[tasks.lint]
run = ['cargo clippy --all-targets', "cargo fmt --all --check"]

[tasks."seikika:check"]
depends = ["seikika:validate"]
run = [{ task = "build" }, "seikika test .seikika"]

[tasks."seikika:validate"]
run = "seikika validate .seikika"

[tasks.build]
run = """
cargo build
"""

[tasks.check]
depends = [
  "test:rust",
  "lint",
]

[tasks.release]
depends = ["test:rust"]
run = """
scripts/release.sh
"""

[tasks.fmt]
run = [
  "cargo fmt",
  "taplo fmt"]

[tasks.doc]
run = "cargo doc"
"#;

    fn expanded(workflows: &str) -> String {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("mise.toml"), CONFIG).expect("write");
        expand(dir.path(), workflows)
    }

    #[test]
    fn a_task_call_adds_its_commands() {
        let out = expanded("steps:\n  - run: mise run test:rust\n");
        assert!(
            out.ends_with("mise run test:rust\n\ncargo test --locked"),
            "{out}"
        );
        let lint = expanded("run: mise run --quiet lint");
        assert!(lint.contains("cargo clippy --all-targets") && lint.contains("cargo fmt --all"));
    }

    #[test]
    fn dependencies_and_task_steps_are_followed_once() {
        let out = expanded("mise run seikika:check && mise run seikika:check");
        assert!(out.contains("seikika test .seikika"));
        assert_eq!(out.matches("seikika validate .seikika").count(), 1);
    }

    #[test]
    fn an_aggregate_runs_when_all_it_depends_on_does() {
        assert!(expanded("mise run test:rust\nmise run lint").ends_with("\nmise run check"));
        assert!(!expanded("mise run test:rust").contains("mise run check"));
    }

    #[test]
    fn a_task_with_an_unread_script_is_not_an_aggregate() {
        assert!(!expanded("mise run test:rust").contains("mise run release"));
    }

    #[test]
    fn an_array_closes_where_its_brackets_do() {
        let out = expanded("mise run fmt");
        assert!(out.contains("taplo fmt"), "{out}");
        assert!(!out.contains("cargo doc"), "{out}");
    }

    #[test]
    fn unread_shapes_and_unknown_tasks_add_nothing() {
        assert_eq!(expanded("mise run build"), "mise run build");
        assert_eq!(expanded("mise run nope"), "mise run nope");
        let dir = tempfile::tempdir().expect("tempdir");
        assert_eq!(expand(dir.path(), "mise run lint"), "mise run lint");
    }

    #[test]
    fn this_repository_runs_its_checks_through_tasks() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let out = expand(&root, "mise run lint:rust\nmise run seikika:check");
        assert!(out.contains("cargo clippy"), "{out}");
        assert!(out.contains("seikika test .seikika"), "{out}");
        assert!(out.contains("seikika validate .seikika"), "{out}");
        // Fixture tasks select their binary at runtime (scripts/test_local.py).
        // The full report always builds from source, even outside CI.
        let report = expand(&root, "mise run report:self");
        assert!(report.contains("cargo build --locked"), "{report}");
    }
}
