//! Declared records (`data` config): YAML or JSON files whose entries become records of a configured
//! kind, for facts that live in a repository as data rather than in code, such as SDLC stages, a
//! service's runbook links or a team roster. Each file is a list of objects, or `{records: [...]}`;
//! each object needs a string `id`.
//!
//! Every record also carries `file` (where it was declared), `hash` (the first 12 hex digits of the
//! SHA-256 of the entry as written: what an assessment of it is versioned by) and `missingPaths`
//! (values of the configured `paths` fields that name no file or directory under the root).
//! Fields configured in `hashPaths` also version the entry by the contents of those files.
//! Optionally, `unresolvedCommands` (values of the `commands` fields whose program is neither a
//! known tool nor a file under the root) and `notInCi` (values of the `ci` fields that no GitHub
//! Actions workflow or action file executes) and `notNaming` (documents in the `naming` fields that
//! never mention the entry's `name`, and `namedIn`, those that exist and do), so a declaration
//! can't claim what isn't there.

use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

/// One `data` source: the record kind, the files, and the fields holding repo-relative paths.
pub struct Source {
    pub kind: String,
    pub globs: Vec<Regex>,
    pub paths: Vec<String>,
    /// Fields holding repo-relative files whose contents version the record.
    pub hash_paths: Vec<String>,
    /// Fields holding shell commands, resolved to a known program or a file under the root.
    pub commands: Vec<String>,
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
        let list = |key: &str| -> Vec<String> {
            s[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p.as_str().map(str::to_owned))
                .collect()
        };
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
        let values: Vec<&str> = match &entry[f] {
            Value::String(s) => vec![s.as_str()],
            Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
            _ => vec![],
        };
        for v in values {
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

/// Values of `fields` (a string or a list of strings).
fn values<'a>(entry: &'a Value, fields: &[String]) -> Vec<&'a str> {
    fields
        .iter()
        .flat_map(|f| match &entry[f] {
            Value::String(s) => vec![s.as_str()],
            Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
            _ => vec![],
        })
        .collect()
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
        .into_iter()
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

fn workflow_commands(root: &Path, workflow: Option<&str>, entry: &Value) -> (Value, String) {
    let mut ci = String::new();
    let mut declared = Value::Null;
    for dir in [".github/workflows", "actions"] {
        for e in walkdir::WalkDir::new(root.join(dir)).into_iter().flatten() {
            if workflow.is_some_and(|w| e.path().strip_prefix(root).ok() != Some(Path::new(w))) {
                continue;
            }
            if let Some(mut doc) = workflow_doc(&e, dir) {
                if let Some(required) = entry["ciCommands"].as_object()
                    && let Some(jobs) = doc["jobs"].as_object_mut()
                {
                    jobs.retain(|key, _| required.contains_key(key));
                }
                executed(&doc, &mut ci);
                if workflow.is_some() {
                    declared = doc;
                }
            }
        }
    }
    (declared, ci)
}

fn workflow_doc(entry: &walkdir::DirEntry, dir: &str) -> Option<Value> {
    let path = entry.path();
    if !entry.file_type().is_file()
        || (dir != "actions" && entry.depth() != 1)
        || !matches!(path.extension()?.to_str()?, "yml" | "yaml")
    {
        return None;
    }
    serde_norway::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// Unselected paths and missing job commands for contracts and stage checks.
fn not_in_ci(root: &Path, entry: &Value, fields: &[String]) -> Vec<String> {
    // A contract owns its workflow. Other declarations (such as stage guards)
    // can still refer to checks anywhere in the checkout.
    let workflow = fields
        .iter()
        .any(|f| f == "tests")
        .then(|| entry["ci"].as_str())
        .flatten();
    let (declared, ci) = workflow_commands(root, workflow, entry);
    let tasks = std::fs::read_to_string(root.join("mise.toml"))
        .ok()
        .and_then(|s| toml::from_str::<Value>(&s).ok())
        .unwrap_or_default();
    let mut missing = if workflow.is_some() && entry.get("ciCommands").is_some() {
        missing_commands(&declared, &entry["ciCommands"])
    } else {
        Vec::new()
    };
    for field in fields {
        for path in values(entry, std::slice::from_ref(field)) {
            let self_test = field == "tests" && path.starts_with(".github/workflows/");
            let selected = if self_test {
                workflow == Some(path) && entry["ciCommands"].is_object() && missing.is_empty()
            } else {
                configured_for(root, &tasks, &ci, path, field == "tests")
                    && (field != "tests" || rust_source_selected(root, path))
            };
            if !selected {
                missing.push(path.to_owned());
            }
        }
    }
    missing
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

pub(super) fn disabled(item: &Value) -> bool {
    let test = item["if"].as_str().unwrap_or_default().trim();
    let expression = test
        .strip_prefix("${{")
        .and_then(|s| s.strip_suffix("}}"))
        .unwrap_or(test);
    item["if"] == false || expression.trim().eq_ignore_ascii_case("false")
}

fn enabled(item: &Value) -> bool {
    !disabled(item) && (item["continue-on-error"].is_null() || item["continue-on-error"] == false)
}

/// Resolve task bodies as TOML values, keeping their working directory. Only
/// follow literal task names. A reference in a description or comment is inert.
fn configured_for(root: &Path, tasks: &Value, ci: &str, path: &str, tests: bool) -> bool {
    let selected_path = |line: &str, p: &str| {
        if tests {
            test_selected(line, p)
        } else {
            check_referenced(line, p)
        }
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
                    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                })
            })
            .collect();
        let ["mise", "run" | "r", name, ..] = words.as_slice() else {
            return line.trim_start().starts_with("pnpm ") && pnpm_selects(root, line, path);
        };
        let task = &tasks["tasks"][*name];
        let relative = match task["dir"].as_str() {
            None | Some(".") => path,
            Some(dir) => match path.strip_prefix(&format!("{dir}/")) {
                Some(p) => p,
                None => return false,
            },
        };
        let selected = |command: &str| {
            selected_path(command, relative)
                || (relative == path
                    && command.starts_with("pnpm ")
                    && pnpm_selects(root, command, path))
        };
        match &task["run"] {
            Value::String(s) => selected(s),
            Value::Array(commands) => commands.iter().filter_map(Value::as_str).any(selected),
            _ => false,
        }
    })
}

/// Follow a root script and one exact workspace filter. Only read package
/// manifests under the checkout and match the selected package by name.
fn pnpm_selects(root: &Path, line: &str, path: &str) -> bool {
    if Path::new(path)
        .components()
        .any(|p| !matches!(p, std::path::Component::Normal(_)))
    {
        return false;
    }
    let package = |dir: &Path| -> Value {
        std::fs::read_to_string(root.join(dir).join("package.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    };
    let root_pkg = package(Path::new(""));
    let words: Vec<_> = line.split_whitespace().collect();
    let command = match words.as_slice() {
        ["pnpm", script] => root_pkg["scripts"][*script].as_str().unwrap_or_default(),
        _ => line,
    };
    let words: Vec<_> = command.split_whitespace().collect();
    let ["pnpm", "--filter", name, script] = words.as_slice() else {
        return false;
    };
    Path::new(path).ancestors().skip(1).any(|dir| {
        let pkg = package(dir);
        pkg["name"] == *name
            && pkg["scripts"][*script].as_str().is_some_and(|body| {
                path.strip_prefix(&format!("{}/", dir.display()))
                    .is_some_and(|rel| test_selected(body, rel))
            })
    })
}

/// Keep executable step fields. A label or an arbitrary action input can name a test
/// without selecting it. The local report action takes the portal directory as input.
fn executed(v: &Value, out: &mut String) {
    let jobs = v["jobs"].as_object().into_iter().flat_map(|m| m.values());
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
    let words: Vec<_> = line.split_whitespace().collect();
    let ["cargo", "test", args @ ..] = words.as_slice() else {
        return false;
    };
    let mut flags = args.iter().copied();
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

/// Documents in `fields` that exist but never mention the entry's `name` (case-insensitive): a
/// shared design doc listed for a stage it doesn't describe.
fn not_naming(root: &Path, entry: &Value, fields: &[String]) -> Vec<String> {
    let name = entry["name"].as_str().unwrap_or_default().to_lowercase();
    values(entry, fields)
        .into_iter()
        .filter(|v| {
            let path = v.split('#').next().unwrap_or(v);
            std::fs::read_to_string(root.join(path))
                .is_ok_and(|text| name.is_empty() || !text.to_lowercase().contains(&name))
        })
        .map(str::to_owned)
        .collect()
}

/// The records declared in one file: `(external id, data)`, or why the file was skipped.
pub fn records(root: &Path, rel: &str, src: &Source) -> Result<Vec<(String, Value)>, String> {
    let text = std::fs::read_to_string(root.join(rel)).map_err(|e| e.to_string())?;
    let doc: Value = serde_norway::from_str(&text).map_err(|e| e.to_string())?;
    let entries = match &doc {
        Value::Array(a) => a.clone(),
        _ => doc["records"].as_array().cloned().unwrap_or_default(),
    };
    let mut out = Vec::new();
    for (i, e) in entries.into_iter().enumerate() {
        let Some(id) = e["id"].as_str().map(str::to_owned) else {
            return Err(format!("entry {i} has no string `id`"));
        };
        let mut data = e.clone();
        data["file"] = json!(rel);
        data["hash"] = json!(hash(root, &e, &src.hash_paths));
        data["missingPaths"] = json!(missing(root, &e, &src.paths));
        if !src.commands.is_empty() {
            data["unresolvedCommands"] = json!(unresolved(root, &e, &src.commands));
        }
        if !src.ci.is_empty() {
            data["notInCi"] = json!(not_in_ci(root, &e, &src.ci));
            if let Some(jobs) = e["ciCommands"].as_object() {
                // Publish a list of strings for CEL. Validate and hash the structured
                // source above, so malformed commands remain visible in notInCi.
                let mut bindings = Vec::new();
                for (job, commands) in jobs {
                    for command in commands
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                    {
                        bindings.push(format!("{job}: {command}"));
                    }
                }
                data["ciCommands"] = json!(bindings);
            }
        }
        if !src.naming.is_empty() {
            let silent = not_naming(root, &e, &src.naming);
            let missing = missing(root, &e, &src.naming);
            // Documents that exist and name the entry: what describes it.
            let named: Vec<&str> = values(&e, &src.naming)
                .into_iter()
                .filter(|v| !silent.iter().any(|s| s == v) && !missing.iter().any(|m| m == v))
                .collect();
            data["namedIn"] = json!(named);
            data["notNaming"] = json!(silent);
        }
        out.push((format!("{}:{id}", src.kind), data));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_directories_do_not_imply_test_execution() {
        let tasks = json!({"tasks":{"suite":{"run":"bats tests/shell"}}});
        let configured = |tests| {
            configured_for(
                Path::new("."),
                &tasks,
                "mise run suite",
                "tests/shell/abc.bats",
                tests,
            )
        };
        assert!(configured(false));
        assert!(!configured(true));
        assert!(check_referenced(
            "cargo test -p model",
            "crates/model/tests/cases.json"
        ));
        assert!(!check_referenced(
            "cargo test -p api",
            "crates/model/tests/cases.json"
        ));
    }

    #[test]
    fn directory_and_filtered_workspace_scripts_select_only_their_tests() {
        let configured = |root: &Path, tasks: &Value, ci: &str, path: &str| {
            configured_for(root, tasks, ci, path, true)
        };
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir(root.join("ui")).unwrap();
        std::fs::write(
            root.join("package.json"),
            r#"{"scripts":{"probe":"pnpm --filter app check"}}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("ui/package.json"),
            r#"{"name":"app","scripts":{"check":"node --test *.test.mjs"}}"#,
        )
        .unwrap();
        let tasks = json!({"tasks":{"ui":{"run":["pnpm probe"]},"reference":{"dir":"ref","run":"python tools/test.py"}}});
        assert!(configured(root, &tasks, "mise run ui", "ui/a.test.mjs"));
        assert!(configured(
            root,
            &tasks,
            "PGDIR=$RUNNER_TEMP/pg mise run ui",
            "ui/a.test.mjs"
        ));
        assert!(!configured(
            root,
            &tasks,
            "echo mise run ui",
            "ui/a.test.mjs"
        ));
        assert!(!configured(root, &tasks, "mise run ui", "ui/a.mjs"));
        assert!(!configured(
            root,
            &tasks,
            "pnpm --filter other check",
            "ui/a.test.mjs"
        ));
        assert!(configured(
            root,
            &tasks,
            "mise run reference",
            "ref/tools/test.py"
        ));
        assert!(!configured(
            root,
            &tasks,
            "mise run reference",
            "other/tools/test.py"
        ));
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

    #[test]
    fn an_orphan_rust_module_is_not_selected_by_the_workspace_run() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("crates/demo/src");
        std::fs::create_dir_all(&dir).unwrap();
        let file = "crates/demo/src/unused.rs";
        std::fs::write(
            tmp.path().join(file),
            "#[test] fn unreachable() { assert!(check()); }",
        )
        .unwrap();
        std::fs::write(dir.join("lib.rs"), "// mod unused;").unwrap();
        assert!(!rust_source_selected(tmp.path(), file));
        std::fs::write(dir.join("lib.rs"), "pub mod unused;").unwrap();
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
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".github/workflows");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("ci.yml"),
            "jobs: {suite: {steps: [{run: 'cargo test --locked'}]}}",
        )
        .unwrap();
        std::fs::write(
            dir.join("other.yml"),
            "jobs: {suite: {steps: [{run: 'echo tests'}]}}",
        )
        .unwrap();
        let mut contract =
            json!({"tests":["crates/api/tests/authz.rs"],"ci":".github/workflows/other.yml"});
        assert_eq!(
            not_in_ci(tmp.path(), &contract, &["tests".into()]),
            ["crates/api/tests/authz.rs"]
        );
        contract["ci"] = json!(".github/workflows/ci.yml");
        assert!(not_in_ci(tmp.path(), &contract, &["tests".into()]).is_empty());
    }

    #[test]
    fn real_mise_command_selects_a_workspace_integration_test() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".github/workflows")).unwrap();
        std::fs::write(
            root.join(".github/workflows/ci.yml"),
            "jobs: {suite: {steps: [{run: 'mise run test:rust'}]}}",
        )
        .unwrap();
        let contract = json!({"tests":["crates/api/tests/authz.rs"]});
        for (command, missing) in [("cargo test --locked", 0), ("cargo test -p other", 1)] {
            std::fs::write(
                root.join("mise.toml"),
                format!("[tasks.\"test:rust\"]\nrun = \"{command}\"\n"),
            )
            .unwrap();
            assert_eq!(not_in_ci(root, &contract, &["tests".into()]).len(), missing);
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
        let mut disabled = String::new();
        executed(
            &json!({"jobs":{"suite":{"if":false,"steps":[{"run":"python scripts/security-smoke.py"}]}}}),
            &mut disabled,
        );
        assert!(!test_selected(&disabled, script));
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
        let mut ci = String::new();
        executed(
            &json!({"jobs":{"test":{"strategy":{"matrix":{"run":"cargo test"}},
            "steps":[{"uses":"./actions/report","with":{"label":"scripts/smoke.py","run":"cargo test"}}]}}}),
            &mut ci,
        );
        assert!(!test_selected(&ci, "scripts/smoke.py"));
        assert!(!test_selected(&ci, case));
        assert!(!test_selected("echo scripts/smoke.py", "scripts/smoke.py"));
        assert!(!test_selected(
            "python scripts/smoke.py.bak",
            "scripts/smoke.py"
        ));
        assert!(test_selected("python scripts/smoke.py", "scripts/smoke.py"));
    }

    #[test]
    fn declared_records_with_hash_and_missing_paths() {
        let dir = std::env::temp_dir().join(format!("seikika-data-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        std::fs::write(dir.join("docs/a.md"), "# A").unwrap();
        std::fs::write(
            dir.join("stages.yaml"),
            "records:\n  - {id: m/build, docs: [docs/a.md#x, docs/gone.md], check: ci.yml}\n",
        )
        .unwrap();
        let src = Source {
            kind: "stage".into(),
            globs: vec![],
            paths: vec!["docs".into(), "check".into()],
            hash_paths: vec![],
            commands: vec!["commands".into()],
            ci: vec![],
            naming: vec![],
        };
        let r = records(&dir, "stages.yaml", &src).unwrap();
        assert_eq!(r[0].0, "stage:m/build");
        assert_eq!(r[0].1["missingPaths"], json!(["docs/gone.md", "ci.yml"]));
        assert_eq!(r[0].1["file"], "stages.yaml");
        assert_eq!(r[0].1["hash"].as_str().unwrap().len(), 12);
        let hashed_src = Source {
            hash_paths: vec!["docs".into()],
            ..src
        };
        let before = records(&dir, "stages.yaml", &hashed_src).unwrap();
        std::fs::write(dir.join("docs/a.md"), "# Changed").unwrap();
        let after = records(&dir, "stages.yaml", &hashed_src).unwrap();
        assert_ne!(before[0].1["hash"], after[0].1["hash"]);
        let src = Source {
            hash_paths: vec![],
            ..hashed_src
        };
        assert_eq!(r, records(&dir, "stages.yaml", &src).unwrap());
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(dir.join("scripts/ok.sh"), "").unwrap();
        std::fs::write(
            dir.join("cmds.yaml"),
            "- {id: x, commands: [echo hi, 'A=1 ./scripts/ok.sh', cargo test, scripts/gone.sh]}\n",
        )
        .unwrap();
        let r = records(&dir, "cmds.yaml", &src).unwrap();
        assert_eq!(
            r[0].1["unresolvedCommands"],
            json!(["echo hi", "scripts/gone.sh"])
        );
        std::fs::create_dir_all(dir.join(".github/workflows")).unwrap();
        std::fs::write(
            dir.join(".github/workflows/ci.yml"),
            "jobs:\n  t:\n    steps:\n      - name: uses rust-toolchain.toml\n        run: scripts/ok.sh --fast\n      - uses: ./actions/report\n        with: {portal: portal}\n",
        )
        .unwrap();
        let ci_src = Source {
            ci: vec!["checks".into()],
            naming: vec!["docs".into()],
            ..src
        };
        std::fs::write(
            dir.join("ci.yaml"),
            "- {id: y, checks: [scripts/ok.sh, rust-toolchain.toml, actions/report/action.yml, portal/tests/a.yaml]}\n",
        )
        .unwrap();
        let r = records(&dir, "ci.yaml", &ci_src).unwrap();
        assert_eq!(r[0].1["notInCi"], json!(["rust-toolchain.toml"]));
        std::fs::write(
            dir.join("named.yaml"),
            "- {id: z, name: Pack, docs: [docs/a.md, docs/pack.md, docs/gone.md]}\n",
        )
        .unwrap();
        std::fs::write(dir.join("docs/pack.md"), "# How we pack\n").unwrap();
        let r = records(&dir, "named.yaml", &ci_src).unwrap();
        assert_eq!(r[0].1["notNaming"], json!(["docs/a.md"]));
        assert_eq!(r[0].1["namedIn"], json!(["docs/pack.md"]));
        std::fs::write(dir.join("bad.yaml"), "- {name: no-id}\n").unwrap();
        assert!(records(&dir, "bad.yaml", &ci_src).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
