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
    /// What each value of the Helm chart is when nobody sets it, by its path.
    chart: BTreeMap<String, Value>,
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

/// The chart's values with their defaults. An empty map or list is a default too.
fn chart(root: &Path) -> BTreeMap<String, Value> {
    fn walk(at: String, value: &Value, out: &mut BTreeMap<String, Value>) {
        match value.as_mapping().filter(|m| !m.is_empty()) {
            None => {
                out.insert(at, value.clone());
            }
            Some(map) => {
                for (key, value) in map {
                    walk(format!("{at}.{}", key.as_str().unwrap()), value, out);
                }
            }
        }
    }
    let text = std::fs::read_to_string(root.join("charts/seikika/values.yaml")).unwrap();
    let mut out = BTreeMap::new();
    walk(
        String::new(),
        &serde_norway::from_str(&text).unwrap(),
        &mut out,
    );
    out
}

/// `helm upgrade` with the same values file keeps the same deployment. The names and types are in
/// the chart's schema, which `released_manifest.rs` compares.
#[test]
fn the_chart_keeps_its_defaults() {
    let (released, now) = (released().chart, chart(&repository()));
    assert!(released.len() > 10, "{}", released.len());
    let changed: Vec<_> = released
        .iter()
        .filter(|(name, was)| now.get(*name) != Some(*was))
        .map(|(name, was)| format!("{name}: {was:?} is now {:?}", now.get(name)))
        .collect();
    assert!(changed.is_empty(), "{changed:#?}");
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
        chart: chart(&root),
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

/// Runs GitHub steps with a pretended `seikika`, which answers what `verdict.json` and `exit` hold.
#[cfg(unix)]
struct Job {
    dir: tempfile::TempDir,
    actions: PathBuf,
}

#[cfg(unix)]
impl Job {
    fn new() -> Self {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("seikika");
        let script = r#"#!/bin/sh
echo "called with $*" >&2
at=$(dirname "$0")
while [ $# -gt 0 ]; do
  if [ "$1" = --verdict ] && [ -f "$at/verdict.json" ]; then cp "$at/verdict.json" "$2"; fi
  case "$1" in --out|--html) echo written > "$2" ;; esac
  shift
done
exit "$(cat "$at/exit" 2>/dev/null || echo 0)"
"#;
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::create_dir(dir.path().join("portal")).unwrap();
        std::fs::write(dir.path().join("portal/seikika.yaml"), "").unwrap();
        std::fs::write(dir.path().join("portal/results.json"), "{}").unwrap();
        let actions = repository().join("actions").canonicalize().unwrap();
        Job { dir, actions }
    }

    fn steps(&self, action: &str) -> Vec<Value> {
        let text = std::fs::read_to_string(self.actions.join(action).join("action.yml")).unwrap();
        let action: Value = serde_norway::from_str(&text).unwrap();
        action["runs"]["steps"].as_sequence().unwrap().clone()
    }

    /// The outputs of the action, with the expression that gives each its value.
    fn outputs(&self, action: &str) -> BTreeMap<String, String> {
        let text = std::fs::read_to_string(self.actions.join(action).join("action.yml")).unwrap();
        let action: Value = serde_norway::from_str(&text).unwrap();
        let outputs = action["outputs"].as_mapping().unwrap().iter();
        let text = |v: &Value| v.as_str().unwrap().to_owned();
        outputs
            .map(|(name, output)| (text(name), text(&output["value"])))
            .collect()
    }

    /// The variables that a step gets from the action's inputs, which are the defaults or `given`.
    fn inputs(&self, action: &str, step: &Value, given: &[(&str, &str)]) -> Vec<(String, String)> {
        let text = std::fs::read_to_string(self.actions.join(action).join("action.yml")).unwrap();
        let action: Value = serde_norway::from_str(&text).unwrap();
        let word = |v: &Value| match v {
            Value::String(text) => text.clone(),
            Value::Null => String::new(),
            other => serde_json::to_string(other).unwrap(),
        };
        let input = |name: &str| match given.iter().find(|(n, _)| *n == name) {
            Some((_, value)) => (*value).to_owned(),
            None => word(&action["inputs"][name]["default"]),
        };
        let variables = step["env"].as_mapping().unwrap().iter();
        variables
            .filter(|(name, _)| name.as_str().unwrap().starts_with("INPUT_"))
            .map(|(name, value)| {
                let value = word(value);
                let named = value
                    .strip_prefix("${{ inputs.")
                    .and_then(|v| v.strip_suffix(" }}"));
                (word(name), named.map_or(value.clone(), input))
            })
            .collect()
    }

    /// Runs the step with this `id`, as a workflow with the inputs `given` does.
    fn run(&self, action: &str, id: &str, given: &[(&str, &str)]) -> std::process::Output {
        let steps = self.steps(action);
        let step = steps.iter().find(|s| s["id"] == *id).unwrap();
        let path = std::env::var("PATH").unwrap();
        let at = self.dir.path();
        let _ = std::fs::remove_file(at.join("output"));
        std::process::Command::new("bash")
            .args(["-c", step["run"].as_str().unwrap()])
            .current_dir(at)
            .env("PATH", format!("{}:{path}", at.display()))
            .env("GITHUB_ACTION_PATH", self.actions.join(action))
            .env("GITHUB_OUTPUT", at.join("output"))
            .env("GITHUB_STEP_SUMMARY", at.join("summary"))
            .env("RUNNER_TEMP", at)
            .envs(self.inputs(action, step, given))
            .env_remove("SEIKIKA_BIN")
            .output()
            .unwrap()
    }

    /// Runs the whole action: whether the job goes on, and the outputs of the step `id`.
    fn passes(&self, action: &str, id: &str) -> (bool, BTreeMap<String, String>) {
        let mut ok = self
            .run(action, id, &[("portal", "portal")])
            .status
            .success();
        let text = std::fs::read_to_string(self.dir.path().join("output")).unwrap_or_default();
        let outputs: BTreeMap<_, _> = text
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
        let steps = self.steps(action);
        let after = steps.iter().skip_while(|s| s["id"] != *id).skip(1);
        for step in after.filter(|s| s["run"].is_string()) {
            // The one condition these steps use. With another one, this test has to learn it.
            let condition = step["if"].as_str().unwrap_or_default();
            assert_eq!(condition, format!("steps.{id}.outputs.exit-code != '0'"));
            if outputs["exit-code"] != "0" {
                assert!(step["continue-on-error"].is_null());
                let script = step["run"].as_str().unwrap();
                let run = std::process::Command::new("bash")
                    .args(["-e", "-c", script])
                    .output();
                ok &= run.unwrap().status.success();
            }
        }
        (ok, outputs)
    }
}

/// The words of `mode` in 0.21.0. A workflow that sets one of them stops when a step refuses it.
#[cfg(unix)]
#[test]
fn github_steps_still_take_every_mode_of_0_21_0() {
    let job = Job::new();
    // Whether the step got as far as calling the program.
    let takes = |action: &str, id: &str, mode: &str| {
        let out = job.run(action, id, &[("portal", "portal"), ("mode", mode)]);
        let text = [out.stdout, out.stderr].concat();
        String::from_utf8_lossy(&text).contains("called with report")
    };
    for (action, id, modes) in [
        ("ratchet", "score", &["ci", "check"] as &[&str]),
        ("report", "run", &["ci", "check", "update", "report"]),
    ] {
        for mode in modes {
            assert!(takes(action, id, mode), "{action} refuses mode: {mode}");
        }
        assert!(!takes(action, id, "nonsense"), "{action} takes any mode");
    }
}

/// What the steps of 0.21.0 asked the program for. Without `--ci` a gate lets more through, and an
/// input that the step no longer passes on is ignored without a word.
#[cfg(unix)]
#[test]
fn github_steps_pass_their_inputs_on_as_0_21_0_did() {
    let job = Job::new();
    let called = |action: &str, id: &str, given: &[(&str, &str)]| {
        let given = [given, &[("portal", "portal")]].concat();
        let out = job.run(action, id, &given);
        let text = String::from_utf8_lossy(&out.stderr).into_owned();
        let args = text.lines().find_map(|l| l.strip_prefix("called with "));
        let args = args.unwrap_or_else(|| panic!("{action} {given:?}: {text}"));
        // The step writes into a new directory each time.
        let words = args.split(' ').map(|word| match word.rsplit_once('/') {
            Some((dir, file)) if dir.contains("/seikika-report.") => format!("OUT/{file}"),
            _ => word.to_owned(),
        });
        words.collect::<Vec<_>>().join(" ")
    };
    let report = "report portal -o md --out OUT/report.md --verdict OUT/verdict.json";
    let gate = "--baseline portal/results.json --ci";
    for (action, id, html) in [
        ("ratchet", "score", ""),
        ("report", "run", " --html OUT/report.html"),
    ] {
        for (given, rest) in [
            (&[] as &[(&str, &str)], format!("{html} {gate}")),
            (&[("mode", "ci")], format!("{html} {gate}")),
            (
                &[("mode", "check")],
                format!("{html} --baseline portal/results.json"),
            ),
            (
                &[("skip", "runner,github")],
                format!(" --skip runner,github{html} {gate}"),
            ),
            (
                &[("baseline", "portal/other.json")],
                format!("{html} --baseline portal/other.json --ci"),
            ),
        ] {
            assert_eq!(
                called(action, id, given),
                format!("{report}{rest}"),
                "{action} {given:?}"
            );
        }
    }
    // The portal is looked for in the working directory, and the step refuses a portal that isn't there.
    std::fs::create_dir_all(job.dir.path().join("work/other")).unwrap();
    std::fs::write(job.dir.path().join("work/other/seikika.yaml"), "").unwrap();
    for (action, id) in [("ratchet", "score"), ("report", "run")] {
        let given = [("working-directory", "work"), ("portal", "other")];
        let args = called(action, id, &given);
        assert!(args.starts_with("report other "), "{action}: {args}");
    }
    for (given, rest) in [
        (
            ("mode", "update"),
            " --html OUT/report.html --baseline portal/results.json --update",
        ),
        (("mode", "report"), " --html OUT/report.html"),
        (("html", "false"), " --baseline portal/results.json --ci"),
    ] {
        assert_eq!(
            called("report", "run", &[given]),
            format!("{report}{rest}"),
            "{given:?}"
        );
    }
}

/// A workflow relies on these steps to stop a pull request, and branches on the word in `result`.
/// `seikika-cli`'s released outputs hold the words that the program itself writes.
#[cfg(unix)]
#[test]
fn github_steps_fail_the_job_and_name_the_result_as_0_21_0_did() {
    let job = Job::new();
    for (result, exit) in [
        ("pass", 0),
        ("stale", 0),
        ("stale", 1),
        ("regressed", 1),
        ("missing-baseline", 1),
        ("unknown", 1),
        ("incomplete", 1),
        ("error", 2),
    ] {
        let verdict = serde_json::json!({"result": result, "regressions": [], "exitCode": exit});
        let verdict = serde_json::to_string_pretty(&verdict).unwrap();
        std::fs::write(job.dir.path().join("verdict.json"), verdict).unwrap();
        std::fs::write(job.dir.path().join("exit"), exit.to_string()).unwrap();
        for (action, id) in [("ratchet", "score"), ("report", "run")] {
            let (ok, outputs) = job.passes(action, id);
            assert_eq!(ok, exit == 0, "{action}: {result} with exit status {exit}");
            assert_eq!(outputs["result"], result, "{action}");
            assert_eq!(outputs["exit-code"], exit.to_string(), "{action}");
            for name in ["verdict", "report"] {
                assert!(Path::new(&outputs[name]).is_file(), "{action}: {name}");
            }
        }
    }
    // Each output that the action offers gets a value from the step.
    let baseline = std::fs::canonicalize(job.dir.path().join("portal/results.json")).unwrap();
    for (action, id) in [("ratchet", "score"), ("report", "run")] {
        let (_, set) = job.passes(action, id);
        for (name, value) in job.outputs(action) {
            let from = value
                .strip_prefix(&format!("${{{{ steps.{id}.outputs."))
                .and_then(|v| v.strip_suffix(" }}"))
                .unwrap_or_else(|| panic!("{action}: {name} comes from {value}"));
            let set = set.get(from).map(String::as_str).unwrap_or_default();
            assert!(!set.is_empty(), "{action}: nothing sets {name}");
        }
        assert_eq!(Path::new(&set["baseline"]), baseline, "{action}");
    }
    // A program that ends without a verdict is an error too.
    std::fs::remove_file(job.dir.path().join("verdict.json")).unwrap();
    let (ok, outputs) = job.passes("report", "run");
    assert!(!ok && outputs["result"] == "error", "{outputs:?}");
}
