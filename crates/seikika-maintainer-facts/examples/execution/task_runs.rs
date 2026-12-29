//! Check root task commands before the shell interprets them (friction #415 and #416).
use regex::Regex;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

type Error = Box<dyn std::error::Error>;

fn output(tool: &str, args: &[&str]) -> Result<Vec<u8>, Error> {
    let result = Command::new(tool).args(args).output()?;
    if !result.status.success() {
        return Err(format!("{tool} failed: {}", String::from_utf8_lossy(&result.stderr)).into());
    }
    Ok(result.stdout)
}

pub(super) fn run() -> Result<(), Error> {
    let root = std::env::current_dir()?.join("mise.toml").canonicalize()?;
    let listing = output("git", &["ls-files", "--stage", "-z"])?;
    let mut modes = BTreeMap::new();
    for entry in listing.split(|&b| b == 0).filter(|s| !s.is_empty()) {
        // A non-UTF-8 filename cannot be spelled literally in mise.toml.
        let Ok(line) = std::str::from_utf8(entry) else {
            continue;
        };
        let (meta, path) = line.split_once('\t').ok_or("missing index path")?;
        modes.insert(path, meta.split_once(' ').ok_or("missing index mode")?.0);
    }
    let tasks: Vec<Value> = serde_json::from_slice(&output(
        "mise",
        &["tasks", "ls", "--all", "--hidden", "--json"],
    )?)?;
    let mut checked = 0;
    let mut failures = Vec::new();
    for task in &tasks {
        if task["source"].as_str().map(Path::new) != Some(root.as_path()) {
            continue;
        }
        let name = task["name"].as_str().ok_or("missing task name")?;
        let commands = task["run"].as_array().ok_or("missing run array")?;
        checked += 1;
        failures.extend(problems(name.trim_start_matches("//:"), commands, &modes));
    }
    if checked == 0 {
        return Err("mise did not list any root tasks".into());
    }
    if !failures.is_empty() {
        return Err(failures.join("\n").into());
    }
    Ok(())
}

fn problems(name: &str, commands: &[Value], modes: &BTreeMap<&str, &str>) -> Vec<String> {
    use std::sync::LazyLock;
    static USAGE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\{\{([^{}]*\busage\.[^{}]*)\}\}").unwrap());
    let mut found = Vec::new();
    // Task references have their own entries. Check every line of the literal commands.
    for line in commands
        .iter()
        .filter_map(Value::as_str)
        .flat_map(str::lines)
    {
        let Some(first) = line.split_whitespace().next() else {
            continue;
        };
        let program = first.strip_prefix("./").unwrap_or(first);
        if let Some(&mode) = modes.get(program)
            && mode != "100755"
        {
            found.push(format!("{name}: {program} is not executable in git (mode {mode}); run `git update-index --chmod=+x {program}` or start the line with its interpreter"));
        }
        for capture in USAGE.captures_iter(line) {
            let expr = capture[1].trim();
            if expr
                .rsplit_once('|')
                .is_none_or(|(_, filter)| filter.trim() != "quote")
            {
                found.push(format!(
                    "{name}: {{{{{expr}}}}} is substituted unquoted; end it with `| quote`"
                ));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn executable_mode_matters_only_for_direct_calls() {
        let modes = BTreeMap::from([("run.sh", "100755"), ("stage.sh", "100644")]);
        let commands = [
            json!("run.sh"),
            json!({"task":"other"}),
            json!("bash stage.sh\n\n ./stage.sh out\ncargo test"),
        ];
        let errors = problems("stage", &commands, &modes);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("git update-index --chmod=+x stage.sh"));
    }

    #[test]
    fn every_usage_expression_must_end_with_quote() {
        let commands = [
            json!("tool {{usage.out}} {{usage.dir | quote | trim}}"),
            json!(
                "tool {{usage.out | quote}} {{ usage.base|quote }} {{ usage.dir | default(value='.') | quote }}"
            ),
        ];
        let errors = problems("out", &commands, &BTreeMap::new());
        assert_eq!(errors.len(), 2);
        assert!(errors.iter().all(|e| e.contains("end it with `| quote`")));
    }
}
