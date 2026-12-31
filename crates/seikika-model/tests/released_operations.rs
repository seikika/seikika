//! What deployments, dashboards and workflows name, compared with the last release: the environment
//! variables that its documentation lists, the words it gives them, and the inputs and outputs of
//! its GitHub steps. Nobody can edit those files for their owners, so a name goes only after a
//! release that announces it (docs/design/operations-contract.md).
//!
//! `scripts/version-packages.sh` rewrites `released/operations.json` at each release, with the
//! last release's lists of commands and metrics, which the crates that own them compare.

use serde::{Deserialize, Serialize};
use serde_norway::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize)]
struct Released {
    actions: BTreeMap<String, Step>,
    /// Each variable with the words that the documentation gives it, such as `off`.
    variables: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Serialize, Deserialize)]
struct Step {
    inputs: BTreeMap<String, Input>,
    outputs: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Input {
    default: Option<String>,
}

fn released() -> Released {
    serde_json::from_str(include_str!("released/operations.json")).unwrap()
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &Path, extensions: &[&str], out: &mut Vec<String>) {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            files(&path, extensions, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| extensions.contains(&e))
        {
            out.push(std::fs::read_to_string(&path).unwrap());
        }
    }
}

/// The product code of every crate by file, without the unit tests at the end of one.
fn product_code(root: &Path) -> Vec<String> {
    let mut code = Vec::new();
    for entry in std::fs::read_dir(root.join("crates")).unwrap() {
        let source = entry.unwrap().path().join("src");
        if source.is_dir() {
            files(&source, &["rs"], &mut code);
        }
    }
    for text in &mut code {
        let end = text.find("#[cfg(test)]\nmod tests {").unwrap_or(text.len());
        text.truncate(end);
    }
    code
}

/// Whether one file reads the variable and, unless it is empty, knows the word.
fn reads(code: &[String], name: &str, word: &str) -> bool {
    let quoted = |s: &str| format!("\"{s}\"");
    code.iter().any(|text| {
        text.contains(&quoted(name)) && (word.is_empty() || text.contains(&quoted(word)))
    })
}

/// This finds a renamed or removed variable, and a word that the code no longer has beside it. It
/// can't tell whether either still means the same.
#[test]
fn every_variable_and_word_of_the_last_release_is_still_read() {
    let (code, variables) = (product_code(&repository()), released().variables);
    assert!(variables.len() > 40, "{}", variables.len());
    let words: usize = variables.values().map(BTreeSet::len).sum();
    assert!(words > 5, "{words}");
    let mut gone = Vec::new();
    for (name, words) in &variables {
        if !reads(&code, name, "") {
            gone.push(name.clone());
        }
        gone.extend(
            words
                .iter()
                .filter(|word| !reads(&code, name, word))
                .map(|word| format!("{name}={word}")),
        );
    }
    assert!(gone.is_empty(), "{gone:?}");
}

/// The variables that a checkout documents and its code reads.
fn variables(root: &Path) -> BTreeMap<String, BTreeSet<String>> {
    let (code, mut docs) = (product_code(root), Vec::new());
    files(
        &root.join("npm/site/src/content/docs"),
        &["md", "mdx"],
        &mut docs,
    );
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for text in &docs {
        for (at, _) in text.match_indices("SEIKIKA_") {
            let rest = &text[at..];
            let end = |s: &str, more: &str| {
                s.find(|c: char| !c.is_ascii_alphanumeric() && !more.contains(c))
                    .unwrap_or(s.len())
            };
            let (name, rest) = rest.split_at(end(rest, "_"));
            if !reads(&code, name, "") {
                continue;
            }
            let words = out.entry(name.to_owned()).or_default();
            let Some(rest) = rest.strip_prefix('=') else {
                continue;
            };
            let (word, after) = rest.split_at(end(rest, "-"));
            let address = after.starts_with("://");
            if !word.is_empty() && !address && reads(&code, name, word) {
                words.insert(word.to_owned());
            }
        }
    }
    out
}

fn steps(root: &Path) -> BTreeMap<String, Step> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(root.join("actions")).unwrap() {
        let dir = entry.unwrap().path();
        let Ok(text) = std::fs::read_to_string(dir.join("action.yml")) else {
            continue; // scripts that the steps share
        };
        let now: Value = serde_norway::from_str(&text).unwrap();
        let entries = |key: &str| now[key].as_mapping().cloned().unwrap_or_default();
        let inputs = entries("inputs").into_iter().map(|(name, input)| {
            let default = input.get("default").and_then(Value::as_str);
            let default = default.map(str::to_owned);
            (name.as_str().unwrap().to_owned(), Input { default })
        });
        let outputs = entries("outputs");
        let outputs = outputs.keys().map(|k| k.as_str().unwrap().to_owned());
        let name = dir.file_name().unwrap().to_str().unwrap().to_owned();
        let step = Step {
            inputs: inputs.collect(),
            outputs: outputs.collect(),
        };
        out.insert(name, step);
    }
    out
}

/// A metric's name, type, unit and labels: the columns of the catalog without its notes.
fn metrics(catalog: &str) -> String {
    let rows = catalog.lines().filter(|l| l.starts_with("| `seikika_"));
    rows.map(|row| row.split('|').take(5).collect::<Vec<_>>().join("|") + "|\n")
        .collect()
}

/// Rewrites what the last release named. `SEIKIKA_RELEASED_FROM` names another checkout, for an
/// older release. The list of commands is a copy, because this crate can't run the program.
#[test]
#[ignore = "scripts/version-packages.sh runs this at release: rewrites tests/released/"]
fn write_released_operations() {
    let here = repository();
    let root =
        std::env::var_os("SEIKIKA_RELEASED_FROM").map_or_else(|| here.clone(), PathBuf::from);
    let names = Released {
        actions: steps(&root),
        variables: variables(&root),
    };
    let text = serde_json::to_string_pretty(&names).unwrap() + "\n";
    let released = "crates/seikika-model/tests/released/operations.json";
    std::fs::write(here.join(released), text).unwrap();

    let catalog = root.join("crates/seikika-telemetry/METRIC_CATALOG.md");
    let catalog = std::fs::read_to_string(catalog).unwrap();
    let released = "crates/seikika-telemetry/tests/released/metrics.txt";
    std::fs::write(here.join(released), metrics(&catalog)).unwrap();

    let commands = root.join("crates/seikika-cli/tests/commands.json");
    if commands.is_file() {
        let released = here.join("crates/seikika-cli/tests/released/commands.json");
        std::fs::copy(commands, released).unwrap();
    }
}

/// `version-packages.sh` sets the version and writes every snapshot. If the two differ, a release
/// went out without them, and the tests compare with something older.
#[test]
fn the_snapshots_are_of_this_version() {
    let kinds = repository().join("crates/seikika-model/reserved/released.json");
    let kinds: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(kinds).unwrap()).unwrap();
    assert_eq!(kinds["release"], concat!("v", env!("CARGO_PKG_VERSION")));
}

#[test]
fn github_steps_keep_the_inputs_defaults_and_outputs_of_the_last_release() {
    let mut problems = Vec::new();
    for (name, step) in released().actions {
        let path = repository().join(format!("actions/{name}/action.yml"));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        let now: Value = serde_norway::from_str(&text).unwrap();
        for (input, was) in &step.inputs {
            match now["inputs"].get(input.as_str()) {
                None => problems.push(format!("{name}: input {input} is gone")),
                // An input without a default and one with an empty default read the same.
                Some(is) => {
                    let default = is.get("default").and_then(Value::as_str);
                    if default.unwrap_or_default() != was.default.as_deref().unwrap_or_default() {
                        problems.push(format!("{name}: input {input} defaults to {default:?}"));
                    }
                }
            }
        }
        for (input, is) in now["inputs"].as_mapping().into_iter().flatten() {
            let input = input.as_str().unwrap();
            if is["required"] == Value::Bool(true) {
                problems.push(format!("{name}: input {input} is now required"));
            }
        }
        for output in &step.outputs {
            if now["outputs"].get(output.as_str()).is_none() {
                problems.push(format!("{name}: output {output} is gone"));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The words of `mode` in 0.21.0. A workflow that sets one of them stops when a step refuses it.
#[cfg(unix)]
#[test]
fn github_steps_still_take_every_mode_of_0_21_0() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("seikika");
    std::fs::write(&program, "#!/bin/sh\necho \"called with $*\" >&2\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::create_dir(dir.path().join("portal")).unwrap();
    std::fs::write(dir.path().join("portal/seikika.yaml"), "").unwrap();
    std::fs::write(dir.path().join("portal/results.json"), "{}").unwrap();

    let actions = repository().join("actions").canonicalize().unwrap();
    let ratchet = std::fs::read_to_string(actions.join("ratchet/action.yml")).unwrap();
    let ratchet: Value = serde_norway::from_str(&ratchet).unwrap();
    let ratchet = ratchet["runs"]["steps"][0]["run"].as_str().unwrap();
    let report = "bash \"$GITHUB_ACTION_PATH/run.sh\"";
    // Whether the step got as far as calling the program.
    let takes = |step: &str, script: &str, mode: &str| {
        let path = std::env::var("PATH").unwrap();
        let out = std::process::Command::new("bash")
            .args(["-c", script])
            .current_dir(dir.path())
            .env("PATH", format!("{}:{path}", dir.path().display()))
            .env("GITHUB_ACTION_PATH", actions.join(step))
            .env("GITHUB_OUTPUT", dir.path().join("output"))
            .env("GITHUB_STEP_SUMMARY", dir.path().join("summary"))
            .env("RUNNER_TEMP", dir.path())
            .env("INPUT_WORKING_DIRECTORY", ".")
            .env("INPUT_PORTAL", "portal")
            .env("INPUT_MODE", mode)
            .env_remove("SEIKIKA_BIN")
            .output()
            .unwrap();
        let text = [out.stdout, out.stderr].concat();
        String::from_utf8_lossy(&text).contains("called with report")
    };
    for (step, script, modes) in [
        ("ratchet", ratchet, &["ci", "check"] as &[&str]),
        ("report", report, &["ci", "check", "update", "report"]),
    ] {
        for mode in modes {
            assert!(takes(step, script, mode), "{step} refuses mode: {mode}");
        }
        assert!(!takes(step, script, "nonsense"), "{step} takes any mode");
    }
}
