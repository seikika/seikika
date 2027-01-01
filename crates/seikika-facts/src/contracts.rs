//! CI evidence for testing contracts, decision guards and stage checks.
//! Contracts can bind a specific workflow and job set. Other declarations
//! can cite checks anywhere in the checkout, including local actions.
use crate::measure::{string_list, strings};
use crate::workflows::{disabled, read_yaml, workflows};
use serde_json::{Value, json};
use std::borrow::Cow;
use std::cell::OnceCell;
use std::path::{Path, PathBuf};

/// Parsed inputs for one invocation, shared across declaration files.
pub struct Contracts<'a> {
    root: &'a Path,
    root_package: OnceCell<Value>,
    docs: Vec<(PathBuf, Value)>,
    commands: String,
    tasks: Value,
}

impl<'a> Contracts<'a> {
    /// Read workflows, local actions and mise tasks for the selected checkout.
    pub fn read(root: &'a Path) -> Self {
        let actions = walkdir::WalkDir::new(root.join("actions"))
            .into_iter()
            .flatten();
        let mut commands = String::new();
        let docs = workflows(root)
            .chain(actions)
            .filter(|e| e.file_type().is_file())
            .filter_map(|e| {
                let doc = read_yaml(e.path())?;
                executed(&doc, &Value::Null, &mut commands);
                Some((e.path().strip_prefix(root).ok()?.to_owned(), doc))
            })
            .collect();
        let tasks = std::fs::read_to_string(root.join("mise.toml"))
            .ok()
            .and_then(|s| toml::from_str::<Value>(&s).ok())
            .unwrap_or_default();
        Self {
            root,
            root_package: OnceCell::new(),
            docs,
            commands,
            tasks,
        }
    }

    /// Check structured bindings before publishing their string form for CEL.
    pub fn measure(&self, entry: &Value, fields: &[String], data: &mut Value) {
        data["notInCi"] = json!(self.not_in_ci(entry, fields));
        if let Some(jobs) = entry["ciCommands"].as_object() {
            let bindings: Vec<_> = jobs
                .iter()
                .flat_map(|(job, commands)| {
                    string_list(commands).map(move |command| format!("{job}: {command}"))
                })
                .collect();
            data["ciCommands"] = json!(bindings);
        }
    }

    fn commands_for(&self, workflow: Option<&str>, bindings: &Value) -> (&Value, Cow<'_, str>) {
        if workflow.is_none() && !bindings.is_object() {
            return (&Value::Null, Cow::Borrowed(&self.commands));
        }
        let mut scoped = String::new();
        let mut declared = &Value::Null;
        for (path, doc) in &self.docs {
            if workflow.is_none_or(|w| path == Path::new(w)) {
                executed(doc, bindings, &mut scoped);
                declared = doc;
            }
        }
        (declared, Cow::Owned(scoped))
    }

    fn not_in_ci(&self, entry: &Value, fields: &[String]) -> Vec<String> {
        let workflow = entry["ci"]
            .as_str()
            .filter(|_| fields.iter().any(|f| f == "tests"));
        let (declared, ci) = self.commands_for(workflow, &entry["ciCommands"]);
        let mut missing = match (workflow, entry.get("ciCommands")) {
            (Some(_), Some(bindings)) => missing_commands(declared, bindings),
            _ => Vec::new(),
        };
        for field in fields {
            for path in strings(&entry[field]) {
                let self_test = field == "tests" && path.starts_with(".github/workflows/");
                let selected = if self_test {
                    workflow == Some(path) && entry["ciCommands"].is_object() && missing.is_empty()
                } else {
                    let target = nested_test_target(self.root, path).filter(|_| field == "tests");
                    let target = target.as_deref().unwrap_or(path);
                    self.configured_for(&ci, target, field == "tests")
                        && (!matches!(field.as_str(), "tests" | "check")
                            || rust_source_selected(self.root, path))
                };
                if !selected {
                    missing.push(path.to_owned());
                }
            }
        }
        missing
    }

    /// Resolve task bodies as TOML values, keeping their working directory. Only
    /// follow literal task names. A reference in a description or comment is inert.
    fn configured_for(&self, ci: &str, path: &str, tests: bool) -> bool {
        let selected_path = if tests {
            test_selected
        } else {
            check_referenced
        };
        if selected_path(ci, path) {
            return true;
        }
        ci.lines().any(|line| {
            // Jobs can set PGDIR or other environment variables on the same line.
            let words: Vec<_> = line
                .split_whitespace()
                .skip_while(|w| {
                    w.split_once('=').is_some_and(|(name, _)| {
                        !name.is_empty()
                            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    })
                })
                .collect();
            let ["mise", "run" | "r", name, ..] = words.as_slice() else {
                return line.trim_start().starts_with("pnpm ") && self.pnpm_selects(line, path);
            };
            let task = &self.tasks["tasks"][*name];
            let relative = match task["dir"].as_str() {
                None | Some(".") => path,
                Some(dir) => match path.strip_prefix(&format!("{dir}/")) {
                    Some(p) => p,
                    None => return false,
                },
            };
            let selected = |command: &str| {
                selected_path(command, relative)
                    || (tests && self.bats_selects(command, relative, path))
                    || (relative == path
                        && command.starts_with("pnpm ")
                        && self.pnpm_selects(command, path))
            };
            strings(&task["run"]).any(selected)
        })
    }

    // Bats discovers immediate .bats files in a directory. Only credit a
    // literal, unfiltered invocation and an actual test in the checkout.
    fn bats_selects(&self, command: &str, relative: &str, path: &str) -> bool {
        let words: Vec<_> = command.split_whitespace().collect();
        let ["bats", target] = words.as_slice() else {
            return false;
        };
        let file = Path::new(relative);
        if file.extension().is_none_or(|ext| ext != "bats")
            || file
                .file_name()
                .is_none_or(|name| name.to_string_lossy().starts_with('.'))
            || (file != Path::new(target) && file.parent() != Some(Path::new(target)))
            || !Path::new(path)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            return false;
        }
        let candidate = self.root.join(path);
        candidate.canonicalize().is_ok_and(|resolved| {
            self.root
                .canonicalize()
                .is_ok_and(|root| resolved.starts_with(root))
                && std::fs::read_to_string(resolved).is_ok_and(|text| {
                    text.lines()
                        .any(|line| line.trim_start().starts_with("@test "))
                })
        })
    }

    /// Follow a root script and one exact workspace filter. Only read package
    /// manifests under the checkout and match the selected package by name.
    fn pnpm_selects(&self, line: &str, path: &str) -> bool {
        if Path::new(path)
            .components()
            .any(|p| !matches!(p, std::path::Component::Normal(_)))
        {
            return false;
        }
        let words: Vec<_> = line.split_whitespace().collect();
        let command = match words.as_slice() {
            ["pnpm", script] => {
                let pkg = self
                    .root_package
                    .get_or_init(|| crate::manifest::read_json(self.root, "package.json"));
                pkg["scripts"][*script].as_str().unwrap_or_default()
            }
            _ => line,
        };
        let words: Vec<_> = command.split_whitespace().collect();
        let ["pnpm", "--filter", name, script] = words.as_slice() else {
            return false;
        };
        Path::new(path).ancestors().skip(1).any(|dir| {
            let Some(relative) = path.strip_prefix(&format!("{}/", dir.display())) else {
                return false;
            };
            let pkg = crate::manifest::read_json(&self.root.join(dir), "package.json");
            pkg["name"] == *name
                && pkg["scripts"][*script]
                    .as_str()
                    .is_some_and(|body| test_selected(body, relative))
        })
    }
}

// Cargo builds `tests/NAME/main.rs` as the target NAME. A module beside it runs with that target
// when `main.rs` declares it. Returns the path the target would have as a single file.
fn nested_test_target(root: &Path, path: &str) -> Option<String> {
    let (package, relative) = path.split_once("/tests/")?;
    let (target, module) = relative.strip_suffix(".rs")?.split_once('/')?;
    let main = format!("{package}/tests/{target}/main.rs");
    let reached = root.join(path).is_file()
        && (module == "main"
            || (!module.contains('/') && declares(root, &root.join(main), module)));
    reached.then(|| format!("{package}/tests/{target}.rs"))
}

// Conventional source modules need a chain of declarations from a crate
// root. Cargo may select the package while an orphan source file never compiles.
fn rust_source_selected(root: &Path, path: &str) -> bool {
    if !path.ends_with(".rs") || !path.contains("/src/") || !root.join(path).is_file() {
        return true;
    }
    let Some((package, relative)) = path.split_once("/src/") else {
        return true;
    };
    let dir = root.join(package).join("src");
    if matches!(relative, "main.rs" | "lib.rs") {
        return true;
    }
    let mut parents = vec![dir.join("main.rs"), dir.join("lib.rs")];
    let mut base = dir;
    let module = relative
        .strip_suffix("/mod.rs")
        .unwrap_or_else(|| relative.trim_end_matches(".rs"));
    for part in module.split('/') {
        if !parents.iter().any(|file| declares(root, file, part)) {
            return false;
        }
        base = base.join(part);
        parents = vec![base.with_extension("rs"), base.join("mod.rs")];
    }
    true
}

fn declares(root: &Path, file: &Path, part: &str) -> bool {
    let Ok(resolved) = file.canonicalize() else {
        return false;
    };
    if !root.canonicalize().is_ok_and(|r| resolved.starts_with(r)) {
        return false;
    }
    let Ok(text) = std::fs::read_to_string(resolved) else {
        return false;
    };
    let Ok(syntax) = syn::parse_file(&text) else {
        return false;
    };
    syntax.items.iter().any(|item| {
        let syn::Item::Mod(m) = item else {
            return false;
        };
        m.ident == part && m.content.is_none() && !m.attrs.iter().any(|a| a.path().is_ident("path"))
    })
}

// A contractual command is a literal argv prefix of a run line in a named job.
// It is a selection check. The workflow itself has to retain the run's outcome.
fn missing_commands(doc: &Value, commands: &Value) -> Vec<String> {
    let mut missing = Vec::new();
    let Some(jobs) = commands.as_object().filter(|m| !m.is_empty()) else {
        return vec!["missing CI job bindings".into()];
    };
    for (name, required) in jobs {
        let job = &doc["jobs"][name];
        let Some(prefixes) = required.as_array().filter(|a| !a.is_empty()) else {
            missing.push(format!("{name}: missing commands"));
            continue;
        };
        for prefix in prefixes {
            let prefix = prefix.as_str().unwrap_or_default().trim();
            let matches = |step: &Value| {
                enabled(step)
                    && step["run"]
                        .as_str()
                        .is_some_and(|text| text.lines().any(|line| matches_prefix(line, prefix)))
            };
            if !enabled(job) || !job["steps"].as_array().into_iter().flatten().any(matches) {
                missing.push(format!("{name}: {prefix}"));
            }
        }
    }
    missing
}

fn matches_prefix(line: &str, prefix: &str) -> bool {
    let line = line.trim();
    !prefix.is_empty()
        && !line.contains("||")
        && (line == prefix
            || line
                .strip_prefix(prefix)
                .is_some_and(|s| s.starts_with(' ')))
}

fn enabled(item: &Value) -> bool {
    !disabled(item) && (item["continue-on-error"].is_null() || item["continue-on-error"] == false)
}

/// Keep executable step fields. A label or an arbitrary action input can name a test
/// without selecting it. The local report action takes the portal directory as input.
fn executed(v: &Value, bindings: &Value, out: &mut String) {
    let required = bindings.as_object();
    let jobs = v["jobs"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, _)| required.is_none_or(|jobs| jobs.contains_key(*name)))
        .map(|(_, job)| job);
    let mut emit = |s: &Value| {
        if let Some(text) = s.as_str() {
            out.push(' ');
            out.push_str(text);
            out.push('\n');
        }
    };
    for job in jobs.chain(std::iter::once(&v["runs"])) {
        if !enabled(job) {
            continue;
        }
        emit(&job["uses"]);
        for step in job["steps"].as_array().into_iter().flatten() {
            if !enabled(step) {
                continue;
            }
            emit(&step["run"]);
            emit(&step["uses"]);
            if step["uses"] == "./actions/report" {
                emit(&step["with"]["portal"])
            }
        }
    }
}

/// Static selection for the virtual workspace's conventional crate and integration
/// target names. Filters and unknown flags need stronger evidence. Even a matching
/// invocation does not establish that a case ran, or that a module is reachable.
fn cargo_selects(line: &str, path: &str) -> bool {
    let Some((package, target)) = path.strip_prefix("crates/").and_then(|p| p.split_once('/'))
    else {
        return false;
    };
    let integration = target
        .strip_prefix("tests/")
        .and_then(|s| s.strip_suffix(".rs"))
        .filter(|s| !s.contains('/'));
    if integration.is_none() && !target.starts_with("src/") {
        return false;
    }
    let mut flags = line.split_whitespace();
    if flags.next() != Some("cargo") || flags.next() != Some("test") {
        return false;
    }
    let mut packages = Vec::new();
    let mut tests = Vec::new();
    while let Some(flag) = flags.next() {
        match flag {
            "--locked" | "--workspace" | "--all-features" | "--all-targets" | "--no-fail-fast" => {}
            "-p" | "--package" | "--test" => {
                let Some(value) = flags.next().filter(|s| !s.starts_with('-')) else {
                    return false;
                };
                if flag == "--test" {
                    tests.push(value)
                } else {
                    packages.push(value)
                }
            }
            _ => return false,
        }
    }
    (packages.is_empty() || packages.contains(&package))
        && (tests.is_empty() || integration.is_some_and(|name| tests.contains(&name)))
}

/// A test file must occupy an execution position. Reading, printing, compiling
/// or checking the presence of a path does not select the corresponding test.
fn test_selected(ci: &str, path: &str) -> bool {
    // ClusterFuzzLite runs every target its build script leaves behind.
    if path.starts_with("fuzz/fuzz_targets/") && path.ends_with(".rs") {
        return ci.lines().any(|line| {
            line.trim_start()
                .starts_with("google/clusterfuzzlite/actions/run_fuzzers@")
        });
    }
    if path.ends_with(".rs") || path.starts_with(".github/workflows/") {
        return path.starts_with(".github/workflows/")
            || ci.lines().any(|line| cargo_selects(line, path));
    }
    let matches = |word: &str| {
        let word = word.trim_matches(['\'', '"']).trim_start_matches("./");
        word == path
            || (word.contains('*')
                && seikika_connect::files::glob(word).is_ok_and(|g| g.is_match(path)))
    };
    // Only split simple command chains. Quoting, escapes or comments can
    // turn what looks like a second command into display text.
    ci.lines()
        .flat_map(|line| {
            let code = line.split('#').next().unwrap_or_default();
            let simple = !code.contains(['"', '\'', '`', '\\']);
            code.split("&&").take(if simple { usize::MAX } else { 1 })
        })
        .any(|cmd| {
            let words = cmd
                .split_whitespace()
                .take_while(|s| !s.starts_with('#'))
                .collect::<Vec<_>>();
            match words.as_slice() {
                ["node", "--test", paths @ ..] => paths.iter().any(|s| matches(s)),
                ["node" | "python" | "python3" | "bash" | "sh", script, ..] => matches(script),
                [script, ..] => matches(script),
                [] => false,
            }
        })
}

/// Decision guards and stage checks may name inputs consumed by a suite (a JSON
/// fixture or a Rust submodule), unlike the test targets of a testing contract.
/// Retain the directory convention for these indirect references.
fn check_referenced(ci: &str, path: &str) -> bool {
    if path.starts_with(".github/workflows/") || ci.contains(path) {
        return true;
    }
    if let Some((package, rest)) = path.strip_prefix("crates/").and_then(|p| p.split_once('/'))
        && (rest.starts_with("src/") || rest.starts_with("tests/"))
        && ci
            .lines()
            .any(|line| cargo_selects(line, &format!("crates/{package}/src/lib.rs")))
    {
        return true;
    }
    Path::new(path).ancestors().skip(1).any(|d| {
        let d = d.to_string_lossy();
        !d.is_empty()
            && (ci.contains(&format!("./{d}"))
                || ci.contains(&format!(" {d}\n"))
                || ci.contains(&format!(" {d} "))
                || ci.ends_with(&format!(" {d}"))
                || ci.contains(&format!(" {d}/*")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch;

    #[test]
    fn unfiltered_bats_tasks_discover_only_immediate_test_files() {
        let tmp = scratch(&[
            (
                "mise.toml",
                "[tasks.all]\nrun='bats tests/shell'\n[tasks.some]\nrun='bats -f one tests/shell'",
            ),
            ("tests/shell/tool.bats", "@test \"one\" { true; }"),
            ("tests/shell/empty.bats", "# no tests here"),
            ("tests/shell/nested/tool.bats", "@test \"two\" { true; }"),
        ]);
        let ci = Contracts::read(tmp.path());
        let path = "tests/shell/tool.bats";
        assert!(ci.configured_for("mise run all", path, true));
        assert!(!ci.configured_for("mise run some", path, true));
        for other in [
            "tests/shell/nested/tool.bats",
            "tests/shell/empty.bats",
            "tests/shell/absent.bats",
        ] {
            assert!(!ci.configured_for("mise run all", other, true));
        }
    }

    #[test]
    fn check_directories_do_not_imply_test_execution() {
        let tmp = scratch(&[("mise.toml", "[tasks.suite]\nrun='bats tests/shell'")]);
        let ci = Contracts::read(tmp.path());
        let selected = |tests| ci.configured_for("mise run suite", "tests/shell/abc.bats", tests);
        assert!(selected(false));
        assert!(!selected(true));
        let fixture = "crates/model/tests/cases.json";
        assert!(check_referenced("cargo test -p model", fixture));
        assert!(!check_referenced("cargo test -p api", fixture));
    }

    #[test]
    fn directory_and_filtered_workspace_scripts_select_only_their_tests() {
        let tmp = scratch(&[
            (
                "mise.toml",
                "[tasks.ui]
run=['pnpm probe']
[tasks.reference]
dir='ref'
run='python tools/test.py'",
            ),
            (
                "package.json",
                r#"{"scripts":{"probe":"pnpm --filter app check"}}"#,
            ),
            (
                "ui/package.json",
                r#"{"name":"app","scripts":{"check":"node --test *.test.mjs"}}"#,
            ),
        ]);
        let inputs = Contracts::read(tmp.path());
        let selected = |ci, path| inputs.configured_for(ci, path, true);
        assert!(selected("mise run ui", "ui/a.test.mjs"));
        assert!(selected(
            "PGDIR=$RUNNER_TEMP/pg mise run ui",
            "ui/a.test.mjs"
        ));
        assert!(!selected("echo mise run ui", "ui/a.test.mjs"));
        assert!(!selected("mise run ui", "ui/a.mjs"));
        assert!(!selected("pnpm --filter other check", "ui/a.test.mjs"));
        assert!(selected("mise run reference", "ref/tools/test.py"));
        assert!(!selected("mise run reference", "other/tools/test.py"));
    }

    #[test]
    fn an_orphan_rust_module_is_not_selected_by_the_workspace_run() {
        let file = "crates/demo/src/unused.rs";
        let tmp = scratch(&[
            (file, "#[test] fn unreachable() { assert!(check()); }"),
            ("crates/demo/src/lib.rs", "// mod unused;"),
        ]);
        assert!(!rust_source_selected(tmp.path(), file));
        std::fs::write(tmp.path().join("crates/demo/src/lib.rs"), "pub mod unused;").unwrap();
        assert!(rust_source_selected(tmp.path(), file));
    }

    #[test]
    fn a_named_job_must_run_the_required_command() {
        let commands = json!({"security":["mise run check:security"]});
        for (step, pass) in [
            (json!({"run":"mise run check:security"}), true),
            (json!({"run":"echo mise run check:security"}), false),
            (json!({"run":"mise run check:security:other"}), false),
            (json!({"run":"mise run check:security","if":false}), false),
            (
                json!({"run":"mise run check:security","if":"${{false}}"}),
                false,
            ),
            (
                json!({"run":"mise run check:security","continue-on-error":true}),
                false,
            ),
        ] {
            let doc = json!({"jobs":{"security":{"steps":[step]},"other":{"steps":[{"run":"mise run check:security"}]}}});
            assert_eq!(missing_commands(&doc, &commands).is_empty(), pass);
        }
    }

    #[test]
    fn tests_cannot_borrow_another_workflows_invocation() {
        let tmp = scratch(&[
            (
                ".github/workflows/ci.yml",
                "jobs: {suite: {steps: [{run: 'cargo test --locked'}]}}",
            ),
            (
                ".github/workflows/other.yml",
                "jobs: {suite: {steps: [{run: 'echo tests'}]}}",
            ),
        ]);
        let ci = Contracts::read(tmp.path());
        let path = "crates/api/tests/authz.rs";
        let missing = |workflow: &str| {
            let entry = json!({"tests":[path],"ci":workflow});
            ci.not_in_ci(&entry, &["tests".into()])
        };
        assert_eq!(missing(".github/workflows/other.yml"), [path]);
        assert!(missing(".github/workflows/ci.yml").is_empty());
    }

    #[test]
    fn real_mise_command_selects_a_workspace_integration_test() {
        let workflow = "jobs: {suite: {steps: [{run: 'mise run test:rust'}]}}";
        let tmp = scratch(&[(".github/workflows/ci.yml", workflow)]);
        let root = tmp.path();
        let contract = json!({"tests":["crates/api/tests/authz.rs"]});
        for (command, missing) in [("cargo test --locked", 0), ("cargo test -p other", 1)] {
            let task = format!("[tasks.\"test:rust\"]\nrun = \"{command}\"\n");
            std::fs::write(root.join("mise.toml"), task).unwrap();
            let ci = Contracts::read(root);
            assert_eq!(ci.not_in_ci(&contract, &["tests".into()]).len(), missing);
        }
    }

    #[test]
    fn a_module_of_a_test_target_runs_when_its_main_declares_it() {
        let workflow = "jobs: {suite: {steps: [{run: 'cargo test --locked'}]}}";
        let tmp = scratch(&[
            (".github/workflows/ci.yml", workflow),
            ("crates/api/tests/probes/main.rs", "mod compat;"),
            ("crates/api/tests/probes/compat.rs", ""),
            ("crates/api/tests/probes/orphan.rs", ""),
            ("crates/api/tests/fixtures/sample.rs", ""),
        ]);
        let ci = Contracts::read(tmp.path());
        let missing = |file: &str| {
            let path = format!("crates/api/tests/{file}");
            ci.not_in_ci(&json!({"tests":[path]}), &["tests".into()])
                .len()
        };
        assert_eq!(missing("probes/main.rs"), 0);
        assert_eq!(missing("probes/compat.rs"), 0);
        assert_eq!(missing("probes/orphan.rs"), 1);
        assert_eq!(missing("probes/absent.rs"), 1);
        assert_eq!(missing("fixtures/sample.rs"), 1);
    }

    #[test]
    fn fuzz_targets_need_a_step_that_runs_them() {
        for (uses, missing) in [
            ("google/clusterfuzzlite/actions/run_fuzzers@884713a", 0),
            ("google/clusterfuzzlite/actions/build_fuzzers@884713a", 1),
        ] {
            let workflow = format!("jobs: {{fuzz: {{steps: [{{uses: '{uses}'}}]}}}}");
            let tmp = scratch(&[(".github/workflows/fuzz.yml", &workflow)]);
            let ci = Contracts::read(tmp.path());
            let contract = json!({"tests":["fuzz/fuzz_targets/cel.rs"]});
            assert_eq!(ci.not_in_ci(&contract, &["tests".into()]).len(), missing);
        }
    }

    #[test]
    fn rust_discovery_respects_package_target_and_execution_flags() {
        let script = "scripts/security-smoke.py";
        for command in [
            "echo ready # && python scripts/security-smoke.py",
            "echo 'setup && python scripts/security-smoke.py'",
            "test -f scripts/security-smoke.py",
            "python -m py_compile scripts/security-smoke.py",
            "echo scripts/security-smoke.py",
            "cat scripts/security-smoke.py",
        ] {
            assert!(!test_selected(command, script), "{command}");
        }
        assert!(test_selected("python3 scripts/security-smoke.py", script));
        let case = "crates/api/tests/authz.rs";
        for line in [
            "echo cargo test",
            "echo crates/api/tests/authz.rs",
            "cargo test --no-run",
            "cargo test --workspace --exclude api",
            "cargo test -p other",
            "cargo test --test other",
            "cargo test -- --skip authz",
            "cargo test unrelated",
        ] {
            assert!(!test_selected(line, case), "{line}");
        }
        assert!(test_selected("cargo test --locked", case));
        assert!(test_selected(
            "cargo test -p other --package api --test authz",
            case
        ));
        assert!(!test_selected(
            "cargo test --test authz",
            "crates/api/src/authz.rs"
        ));
        assert!(!test_selected(
            "cargo test",
            "crates/api/tests/fixtures/unused.rs"
        ));
        let doc = json!({"jobs":{
            "suite":{"if":false,"steps":[{"run":"python scripts/security-smoke.py"}]},
            "test":{"strategy":{"matrix":{"run":"cargo test"}},
                "steps":[{"uses":"./actions/report","with":{"label":"scripts/smoke.py","run":"cargo test"}}]}
        }});
        let mut ci = String::new();
        executed(&doc, &Value::Null, &mut ci);
        assert!(!test_selected(&ci, script));
        assert!(!test_selected(&ci, case));
        let smoke = "scripts/smoke.py";
        assert!(!test_selected(&ci, smoke));
        assert!(!test_selected("echo scripts/smoke.py", smoke));
        assert!(!test_selected("python scripts/smoke.py.bak", smoke));
        assert!(test_selected("python scripts/smoke.py", smoke));
    }
}
