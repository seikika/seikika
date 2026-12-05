//! The `runner` connector (in-image, stdio): runs local commands and reports their results.
//! Where the `workspace` connector reads files, this one *executes* things, so its records are
//! slower to produce and are refreshed per entity: `refresh_entity crate:seikika-derive` reruns
//! only that crate's jobs (docs/design/seikika-for-seikika.md §3).
//!
//! `SEIKIKA_CONNECTOR_CONFIG`: `{"name"?: "runner", "root"?: ".", "jobs": [job]}` where a job is
//! `{"name", "command": [argv], "per"?: "crate" | "unit" | "once", "parse": "cargo-test" | "clippy" | "ndjson" | "tally" | "sarif" | "eslint" | "codequality" | "print-config" | "zizmor" | "actionlint" | "semgrep" | "scorecard"}`, and `"tracked": true` to run in an export of the git-tracked files.
//! `units: [marker file names]` (such as `package.json`) makes a lint job report per package
//! instead of per file: one `<name>:<unit>` record per unit (the deepest directory holding a marker
//! that contains a file) with its files' counts summed, its top rules and worst files
//! (`seikika_connect::lint::roll_up`); an issue-only format (`sarif`, `codequality`) with no
//! `files` cannot list clean files, so every unit gets a row (`listsCleanFiles: false`). `eslint` reads ESLint's built-in
//! `-f json`, which lists every linted file; `codequality` reads GitLab Code Quality (Biome's
//! `--reporter=gitlab`, Oxlint's `-f gitlab`); `print-config` runs `per: unit`, `{unit}` in the
//! command replaced by each unit directory, and reads `--print-config`'s rules on and off.
//! In `per: crate` jobs, `{crate}` in the command is replaced by each workspace member's name and
//! the job emits one record of kind `<name>` with external id `<name>:<crate>`. `ndjson` jobs print
//! connector `record` messages themselves (e.g. `seikika describe`); they are passed through, and
//! the job declares their `kinds`. `sarif` jobs run any tool that prints SARIF 2.1.0 (or writes it
//! to `output`), the standard slot (docs/design/seikika-and-tools.md); `zizmor`, `actionlint` and
//! `semgrep` are fittings for those tools' own JSON. Every lint record carries `command`, the
//! command that reproduces its findings with the tool alone. These jobs run that linter and
//! report one record per file matching their `files` globs, and for semgrep per file it scanned
//! (findings with severity and line, counts, and `suppressed`/`active`: findings marked
//! `nosemgrep` inline, when semgrep runs with `--disable-nosem`). An
//! argument that is exactly `{files}` expands to those files, so a linter gets only paths that
//! exist; with none, the job doesn't run. `optional: true` skips a job whose program isn't installed. `tally` jobs run their command, then count the lines of the NDJSON
//! `file` it wrote by the value of `key` (one record per value: `{<key>, calls, errors}`, where a
//! line with `"error": true` is an error, and a line with `"declared": true` only declares the key,
//! so keys nothing used are reported with zero calls); the file is removed before each run.

mod lint;
mod scorecard;

use regex::Regex;
use seikika_connect::sdk::{Out, Source, run_stdio};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Clone)]
struct Job {
    name: String,
    command: Vec<String>,
    per_crate: bool,
    parse: String,
    /// Record kinds an `ndjson` job produces (for refresh routing and resync deletions).
    kinds: Vec<String>,
    /// `tally` jobs: the NDJSON file the command writes, and the field to count by.
    file: Option<String>,
    key: Option<String>,
    /// `zizmor` / `actionlint` jobs: the files they cover (globs); each gets a record.
    files: Vec<Regex>,
    /// A missing program is skipped with a log line instead of failing the command; its records
    /// are then absent, so rules over them evaluate to `unknown`, not `fail`.
    optional: bool,
    /// Lint jobs: the file the tool writes its report to (relative to the root), instead of stdout.
    output: Option<String>,
    /// Run in an export of the git-tracked files (with their uncommitted edits), as a fresh CI
    /// checkout would be, for tools that walk the whole directory (Scorecard's `--local`).
    tracked: bool,
    /// File names that mark a package (such as `package.json`): lint records gain `unit`, the
    /// deepest such directory holding the file, and `per: unit` jobs run once per such directory.
    units: Vec<String>,
}

impl Job {
    /// One entry of `jobs`, checked: a known parser, and the fields that parser needs.
    fn from_value(j: &Value) -> Result<Job, String> {
        let name = j["name"]
            .as_str()
            .ok_or("every job needs a `name`")?
            .to_owned();
        let command = strings(&j["command"]);
        if !j["command"].is_array() {
            return Err(format!("job {name}: `command` must be a list"));
        }
        if command.is_empty() {
            return Err(format!("job {name}: empty command"));
        }
        let parse = j["parse"].as_str().unwrap_or("ndjson").to_owned();
        let s = |k: &str| j[k].as_str().map(str::to_owned);
        let units = strings(&j["units"]);
        check_job(&name, &parse, j, &units)?;
        let files = j["files"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|g| seikika_connect::files::glob(g.as_str().unwrap_or("")))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Job {
            per_crate: j["per"] == "crate",
            files,
            optional: j["optional"].as_bool().unwrap_or(false),
            output: s("output"),
            tracked: j["tracked"].as_bool().unwrap_or(false),
            units,
            file: s("file"),
            key: s("key"),
            kinds: strings(&j["kinds"]),
            name,
            command,
            parse,
        })
    }

    /// Jobs whose record ids carry the job name (`<job>:<…>`), as opposed to `ndjson` jobs.
    fn prefixed(&self) -> bool {
        self.per_crate || self.parse != "ndjson"
    }

    fn is_lint(&self) -> bool {
        matches!(
            self.parse.as_str(),
            "sarif" | "zizmor" | "actionlint" | "semgrep" | "eslint" | "codequality"
        )
    }
}

/// The strings in a JSON list; anything else gives none.
fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a.as_str().map(str::to_owned))
        .collect()
}

/// The parsers a job may name, and the settings each one requires.
fn check_job(name: &str, parse: &str, j: &Value, units: &[String]) -> Result<(), String> {
    const PARSERS: [&str; 13] = [
        "cargo-test",
        "clippy",
        "ndjson",
        "tally",
        "sarif",
        "zizmor",
        "actionlint",
        "semgrep",
        "scorecard",
        "exit",
        "eslint",
        "codequality",
        "print-config",
    ];
    if !PARSERS.contains(&parse) {
        return Err(format!("job {name}: unknown parser {parse}"));
    }
    if parse == "exit" && j["per"] == "crate" {
        return Err(format!("job {name}: exit parser requires a single command"));
    }
    if parse == "tally" && (!j["file"].is_string() || !j["key"].is_string()) {
        return Err(format!("job {name}: tally needs `file` and `key`"));
    }
    let per_unit = j["per"] == "unit";
    if (parse == "print-config") != per_unit || (per_unit && units.is_empty()) {
        return Err(format!(
            "job {name}: `parse: print-config` runs `per: unit`, which needs `units`"
        ));
    }
    Ok(())
}

struct Runner {
    /// The connector's name in the manifest (`name` in the config; default `runner`).
    name: String,
    root: PathBuf,
    jobs: Vec<Job>,
}

/// Captured output of one command.
struct Run {
    ok: bool,
    exit_code: Option<i32>,
    stdout: String,
    stderr: String,
    millis: u64,
}

/// The last `max` characters of `s`, on a line boundary.
fn tail(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_owned();
    }
    let start = s.len() - max;
    let start = (start..s.len())
        .find(|&i| s.is_char_boundary(i))
        .unwrap_or(s.len());
    let cut = &s[start..];
    cut.find('\n').map_or(cut, |i| &cut[i + 1..]).to_owned()
}

/// Sum of `test result:` lines from `cargo test`.
fn parse_cargo_test(run: &Run) -> Value {
    let re = Regex::new(r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored").unwrap();
    let (mut passed, mut failed, mut ignored, mut suites) = (0u64, 0u64, 0u64, 0u64);
    let text = format!("{}\n{}", run.stdout, run.stderr);
    for c in re.captures_iter(&text) {
        suites += 1;
        passed += c[1].parse::<u64>().unwrap_or(0);
        failed += c[2].parse::<u64>().unwrap_or(0);
        ignored += c[3].parse::<u64>().unwrap_or(0);
    }
    let status = match (run.ok, failed) {
        (true, _) => "pass",
        (false, n) if n > 0 => "fail",
        _ => "error",
    };
    let mut v = json!({"status": status, "passed": passed, "failed": failed, "ignored": ignored,
                       "suites": suites, "durationMs": run.millis});
    if status != "pass" {
        v["output"] = json!(tail(&text, 2000));
    }
    v
}

/// Warnings and errors from `cargo clippy --message-format=json` that belong to `manifest`.
fn parse_clippy(run: &Run, manifest: &str) -> Value {
    let (mut warnings, mut errors, mut messages) = (0u64, 0u64, Vec::new());
    for line in run.stdout.lines() {
        let Ok(m) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if m["reason"] != "compiler-message" || m["manifest_path"] != manifest {
            continue;
        }
        let msg = &m["message"];
        match msg["level"].as_str() {
            Some("warning") => warnings += 1,
            Some("error") => errors += 1,
            _ => continue,
        }
        if messages.len() < 20 {
            let span = msg["spans"].get(0);
            let at = span.map_or(String::new(), |s| {
                format!(
                    "{}:{}",
                    s["file_name"].as_str().unwrap_or("?"),
                    s["line_start"]
                )
            });
            let code = msg["code"]["code"].as_str().unwrap_or("");
            messages.push(format!(
                "{at} {code} {}",
                msg["message"].as_str().unwrap_or("")
            ));
        }
    }
    let status = if !run.ok || errors > 0 {
        "error"
    } else if warnings > 0 {
        "fail"
    } else {
        "pass"
    };
    let mut v = json!({"status": status, "warnings": warnings, "errors": errors,
                       "messages": messages, "durationMs": run.millis});
    if !run.ok && errors == 0 {
        v["output"] = json!(tail(&run.stderr, 2000));
    }
    v
}

/// The SDK's output, narrowed to what a command asked for: on refresh only the requested ids, on a
/// resync of named kinds only those kinds (the conformance kit checks both). Remembers what it
/// emitted, so ids nothing produced are reported `not_found`.
struct Sink<'o> {
    out: &'o mut Out,
    ids: Option<Vec<String>>,
    kinds: Option<Vec<String>>,
    emitted: std::collections::BTreeSet<String>,
}

impl<'o> Sink<'o> {
    fn new(out: &'o mut Out, ids: Option<Vec<String>>, kinds: Option<Vec<String>>) -> Self {
        Sink {
            out,
            ids,
            kinds,
            emitted: Default::default(),
        }
    }

    fn wanted_kind(&self, kind: &str) -> bool {
        self.kinds
            .as_ref()
            .is_none_or(|k| k.iter().any(|x| x == kind))
    }

    fn wants_any(&self, kinds: &[&str]) -> bool {
        kinds.iter().any(|k| self.wanted_kind(k))
    }

    fn record(&mut self, kind: &str, id: &str, data: Value) {
        if self.wanted_kind(kind)
            && self
                .ids
                .as_ref()
                .is_none_or(|ids| ids.iter().any(|i| i == id))
        {
            self.emitted.insert(id.to_owned());
            self.out.record(kind, id, data);
        }
    }

    fn finish_refresh(&mut self, ids: &[String]) {
        let requested = self
            .kinds
            .as_ref()
            .and_then(|kinds| kinds.first())
            .map(String::as_str);
        for id in ids {
            if self.emitted.insert(id.clone()) {
                // Legacy commands without kind used the ID prefix as the kind.
                let kind = requested.unwrap_or_else(|| {
                    id.split_once(':').map_or(id.as_str(), |(prefix, _)| prefix)
                });
                self.out.not_found(kind, id);
            }
        }
    }

    fn snapshot_complete(&mut self, kind: &str) {
        if self.wanted_kind(kind) {
            self.out.snapshot_complete(kind);
        }
    }

    fn log(&mut self, level: &str, message: &str) {
        self.out.log(level, message);
    }
}

impl Runner {
    fn from_env() -> Result<Self, String> {
        let cfg: Value = serde_json::from_str(
            &std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into()),
        )
        .map_err(|e| format!("SEIKIKA_CONNECTOR_CONFIG: {e}"))?;
        Self::from_config(&cfg)
    }

    fn from_config(cfg: &Value) -> Result<Self, String> {
        let jobs = cfg["jobs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(Job::from_value)
            .collect::<Result<_, _>>()?;
        Ok(Runner {
            name: cfg["name"].as_str().unwrap_or("runner").to_owned(),
            root: PathBuf::from(cfg["root"].as_str().unwrap_or(".")),
            jobs,
        })
    }

    async fn run(&self, argv: &[String]) -> Run {
        self.run_in(argv, &self.root).await
    }

    async fn run_in(&self, argv: &[String], dir: &std::path::Path) -> Run {
        let start = Instant::now();
        // Source builds and release bundles put the CLI and the first-party tools (`seikika-*`,
        // such as `seikika-meta-signals`) next to this connector.
        let first_party = argv[0] == "seikika"
            || (argv[0].starts_with("seikika-") && !argv[0].contains(['/', '\\']));
        let bundled = first_party
            .then(std::env::current_exe)
            .and_then(Result::ok)
            .map(|path| path.with_file_name(format!("{}{}", argv[0], std::env::consts::EXE_SUFFIX)))
            .filter(|path| path.is_file());
        let program = bundled
            .as_deref()
            .unwrap_or_else(|| std::path::Path::new(&argv[0]));
        let out = tokio::process::Command::new(program)
            .args(&argv[1..])
            .current_dir(dir)
            .output()
            .await;
        let millis = start.elapsed().as_millis() as u64;
        match out {
            Ok(o) => Run {
                ok: o.status.success(),
                exit_code: o.status.code(),
                stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
                millis,
            },
            Err(e) => Run {
                ok: false,
                exit_code: None,
                stdout: String::new(),
                stderr: format!("cannot run {}: {e}", argv[0]),
                millis,
            },
        }
    }

    /// Workspace members: name → manifest path.
    async fn crates(&self) -> Result<BTreeMap<String, String>, String> {
        let run = self
            .run(&["cargo", "metadata", "--no-deps", "--format-version", "1"].map(String::from))
            .await;
        if !run.ok {
            return Err(format!("cargo metadata: {}", run.stderr.trim()));
        }
        let meta: Value = serde_json::from_str(&run.stdout).map_err(|e| e.to_string())?;
        Ok(meta["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| {
                Some((
                    p["name"].as_str()?.to_owned(),
                    p["manifest_path"].as_str()?.to_owned(),
                ))
            })
            .collect())
    }

    async fn run_for_crate(&self, job: &Job, name: &str, manifest: &str, out: &mut Sink<'_>) {
        let argv: Vec<String> = job
            .command
            .iter()
            .map(|a| a.replace("{crate}", name))
            .collect();
        let run = self.run(&argv).await;
        let mut data = match job.parse.as_str() {
            "cargo-test" => parse_cargo_test(&run),
            _ => parse_clippy(&run, manifest),
        };
        data["crate"] = json!(name);
        out.record(&job.name, &format!("{}:{name}", job.name), data);
    }

    /// Run a linter over the repository and emit one record per covered file (`<job>:<path>`),
    /// clean files included, or one per package with `units`. A missing optional program emits
    /// nothing (its rules become unknown).
    async fn run_lint(&self, job: &Job, out: &mut Sink<'_>) -> Result<(), String> {
        let files = seikika_connect::files::matching(&self.root, &job.files);
        let Some(argv) = with_files(&job.command, &files) else {
            return Ok(()); // `{files}` and nothing to lint: no records, nothing failed
        };
        let run = self.run(&argv).await;
        if let Some(skipped) = missing_program(job, &run, out) {
            return skipped;
        }
        let by_file = self.lint_findings(job, &run)?;
        let lists_clean_files =
            matches!(job.parse.as_str(), "eslint" | "semgrep") || !files.is_empty();
        let records = file_records(job, files, by_file);
        // With `units`, one record per package instead of one per file.
        if let Some(units) = self.unit_dirs(job) {
            let whole = shell_words(&argv);
            for (unit, mut rec) in
                seikika_connect::lint::roll_up(&records, &units, lists_clean_files, ".")
            {
                rec["report"] = json!(job.name);
                rec["via"] = json!(job.parse);
                rec["command"] = json!(whole);
                out.record(&job.name, &format!("{}:{unit}", job.name), rec);
            }
            return Ok(());
        }
        for (path, rec) in records {
            out.record(&job.name, &format!("{}:{path}", job.name), rec);
        }
        Ok(())
    }

    /// A lint run's findings by file, from the file the tool wrote (`output`) or its stdout.
    fn lint_findings(&self, job: &Job, run: &Run) -> Result<seikika_connect::lint::ByFile, String> {
        let text = match &job.output {
            Some(f) => std::fs::read_to_string(self.root.join(f))
                .map_err(|e| format!("job {}: {f}: {e}", job.name))?,
            None => run.stdout.clone(),
        };
        let locate = |p: &str| self.locate(p);
        match job.parse.as_str() {
            "sarif" => lint::sarif(&text, &self.root),
            "eslint" => seikika_connect::lint::eslint_json(&text, locate),
            "codequality" => seikika_connect::lint::code_quality(&text, locate),
            "zizmor" => lint::zizmor(&text),
            "semgrep" => lint::semgrep(&text, &self.root),
            _ => lint::actionlint(&text),
        }
        .map_err(|e| {
            format!(
                "job {}: {e}; stderr: {}",
                job.name,
                tail(&run.stderr, 500).trim()
            )
        })
    }

    /// A path a tool printed (absolute, or relative to the root), relative to the root; `None`
    /// outside it.
    fn locate(&self, path: &str) -> Option<String> {
        let rel = seikika_connect::sarif::sarif_path(path, &self.root);
        (!rel.is_empty() && !rel.starts_with('/') && !rel.starts_with("../")).then_some(rel)
    }

    /// The job's unit directories (`units` markers found under the root), if it declares any.
    fn unit_dirs(&self, job: &Job) -> Option<std::collections::BTreeSet<String>> {
        (!job.units.is_empty()).then(|| {
            let paths = seikika_connect::files::walk(&self.root);
            seikika_connect::lint::unit_dirs(paths.iter().map(String::as_str), &job.units)
        })
    }

    /// ESLint's `--print-config`, once per unit (`{unit}` in the command): the rules the unit's
    /// configuration turns on and off, as ESLint computes them (`<job>:<unit>`).
    async fn run_print_config(&self, job: &Job, out: &mut Sink<'_>) -> Result<(), String> {
        for unit in self.unit_dirs(job).unwrap_or_default() {
            // The root's `{unit}/x` is `x`, as the GitLab connector names artifacts.
            let argv: Vec<String> = job
                .command
                .iter()
                .map(|a| {
                    if a.contains("{unit}") {
                        a.replace("{unit}", &unit)
                            .trim_start_matches("./")
                            .to_owned()
                    } else {
                        a.clone()
                    }
                })
                .collect();
            let run = self.run(&argv).await;
            if let Some(skipped) = missing_program(job, &run, out) {
                return skipped;
            }
            let mut data = if run.ok {
                match seikika_connect::lint::print_config(&run.stdout) {
                    Ok(Some(rules)) => rules,
                    Ok(None) => json!({"error": "no configuration matches the file"}),
                    Err(e) => json!({"error": e}),
                }
            } else {
                json!({"error": tail(&run.stderr, 500).trim()})
            };
            data["unit"] = json!(unit);
            data["report"] = json!(job.name);
            data["command"] = json!(shell_words(&argv));
            out.record(&job.name, &format!("{}:{unit}", job.name), data);
        }
        Ok(())
    }

    /// Run the command, then count the lines of its NDJSON `file` by `key`.
    async fn run_tally(&self, job: &Job, out: &mut Sink<'_>) -> Result<(), String> {
        let (file, key) = (
            job.file.as_deref().unwrap_or(""),
            job.key.as_deref().unwrap_or(""),
        );
        let path = self.root.join(file);
        let _ = std::fs::remove_file(&path);
        let run = self.run(&job.command).await;
        if !run.ok {
            return Err(format!(
                "job {}: {}",
                job.name,
                tail(&run.stderr, 500).trim()
            ));
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let mut counts: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        for line in text.lines() {
            let Ok(v) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            if let Some(k) = v[key].as_str() {
                let c = counts.entry(k.to_owned()).or_default();
                if v["declared"] == true {
                    continue; // a declared key: reported even with no lines counted
                }
                c.0 += 1;
                c.1 += u64::from(v["error"] == true);
            }
        }
        for (k, (calls, errors)) in counts {
            out.record(
                &job.name,
                &format!("{}:{k}", job.name),
                json!({key: k, "calls": calls, "errors": errors}),
            );
        }
        Ok(())
    }

    /// OpenSSF Scorecard: one record per check (`<job>:<check>`). With `tracked`, it runs in an
    /// export of the tracked files, so untracked build output doesn't count as binaries.
    async fn run_scorecard(&self, job: &Job, out: &mut Sink<'_>) -> Result<(), String> {
        let export = if job.tracked {
            Some(export_tracked(&self.root)?)
        } else {
            None
        };
        let run = self
            .run_in(
                &job.command,
                export
                    .as_ref()
                    .map_or(self.root.as_path(), |d| d.0.as_path()),
            )
            .await;
        drop(export);
        if !run.ok {
            if job.optional && run.stderr.starts_with("cannot run ") {
                out.log(
                    "warn",
                    &format!("job {}: {}; skipped (optional)", job.name, run.stderr),
                );
                return Ok(());
            }
            return Err(format!(
                "job {}: {}",
                job.name,
                tail(&run.stderr, 500).trim()
            ));
        }
        let mut command = shell_words(&job.command);
        if job.tracked {
            // The same export as `export_tracked`, as one shell command a person can paste.
            command = format!(
                "d=$(mktemp -d); rev=$(git stash create); git archive \"${{rev:-HEAD}}\" | tar -x -C \"$d\" && cd \"$d\" && {command}"
            );
        }
        for (check, mut data) in
            scorecard::checks(&run.stdout).map_err(|e| format!("job {}: {e}", job.name))?
        {
            data["command"] = json!(command);
            out.record(&job.name, &format!("{}:{check}", job.name), data);
        }
        Ok(())
    }

    /// Run a repository check whose ordinary exit code is its verdict.
    async fn run_exit(&self, job: &Job, out: &mut Sink<'_>) -> Result<(), String> {
        let run = self.run(&job.command).await;
        let Some(code) = run.exit_code else {
            if job.optional && run.stderr.starts_with("cannot run ") {
                out.log(
                    "warn",
                    &format!("job {}: {}; skipped (optional)", job.name, run.stderr),
                );
                return Ok(());
            }
            return Err(format!(
                "job {} did not exit normally: {}",
                job.name,
                tail(&run.stderr, 500)
            ));
        };
        let evidence: Vec<String> = if code == 0 {
            Vec::new()
        } else {
            [run.stderr.as_str(), run.stdout.as_str()]
                .into_iter()
                .map(|output| tail(output, 2000).trim().to_owned())
                .filter(|output| !output.is_empty())
                .collect()
        };
        out.record(
            &job.name,
            &format!("{}:check", job.name),
            json!({
                "name": job.name, "command": shell_words(&job.command), "exitCode": code, "evidence": evidence
            }),
        );
        Ok(())
    }

    async fn run_ndjson(&self, job: &Job, out: &mut Sink<'_>) -> Result<(), String> {
        let run = self.run(&job.command).await;
        if !run.ok {
            return Err(format!(
                "job {}: {}",
                job.name,
                tail(&run.stderr, 500).trim()
            ));
        }
        for line in run.stdout.lines().filter(|l| !l.trim().is_empty()) {
            let m: Value =
                serde_json::from_str(line).map_err(|e| format!("job {}: {e}", job.name))?;
            if m["type"] == "record" {
                let (Some(kind), Some(id)) = (m["kind"].as_str(), m["externalId"].as_str()) else {
                    continue;
                };
                out.record(kind, id, m["data"].clone());
            }
        }
        Ok(())
    }

    async fn run_job(&self, job: &Job, out: &mut Sink<'_>) -> Result<(), String> {
        match job.parse.as_str() {
            "tally" => self.run_tally(job, out).await,
            "exit" => self.run_exit(job, out).await,
            "scorecard" => self.run_scorecard(job, out).await,
            "print-config" => self.run_print_config(job, out).await,
            _ if job.is_lint() => self.run_lint(job, out).await,
            _ => self.run_ndjson(job, out).await,
        }
    }

    /// Run every job (resync), or only the jobs and crates named by `ids` (refresh).
    async fn execute(
        &self,
        ids: Option<&[String]>,
        out: &mut Sink<'_>,
        resync: bool,
    ) -> Result<(), String> {
        // Only per-crate jobs need Cargo: zizmor, actionlint and NDJSON jobs run in any repository.
        let crates = if self
            .jobs
            .iter()
            .any(|j| j.per_crate && out.wanted_kind(&j.name))
        {
            self.crates().await?
        } else {
            BTreeMap::new()
        };
        for job in &self.jobs {
            if !out.wants_any(&self.kinds_of(job)) {
                continue;
            }
            if job.per_crate {
                self.execute_per_crate(job, &crates, ids, out).await;
            } else if self.selected(job, ids, out.kinds.is_some()) {
                self.run_job(job, out).await?;
            } else {
                continue;
            }
            if resync {
                for k in self.kinds_of(job) {
                    out.snapshot_complete(k);
                }
            }
        }
        if let Some(ids) = ids {
            out.finish_refresh(ids);
        }
        Ok(())
    }

    /// A per-crate job for every crate (resync) or the crates its refresh ids name.
    async fn execute_per_crate(
        &self,
        job: &Job,
        crates: &BTreeMap<String, String>,
        ids: Option<&[String]>,
        out: &mut Sink<'_>,
    ) {
        for (name, manifest) in crates {
            let id = format!("{}:{name}", job.name);
            if ids.is_none_or(|ids| ids.contains(&id)) {
                self.run_for_crate(job, name, manifest, out).await;
            }
        }
    }

    /// Whether a once-per-run job runs: always on resync; on refresh when an id is its own (tally
    /// ids carry the job name; ndjson ids are whatever the command printed).
    fn selected(&self, job: &Job, ids: Option<&[String]>, scoped: bool) -> bool {
        let Some(ids) = ids else { return true };
        if job.prefixed() {
            ids.iter().any(|i| i.starts_with(&format!("{}:", job.name)))
        } else if scoped {
            // The caller matched this job by the requested kind. An NDJSON
            // record can use any external ID prefix, including another job's.
            !ids.is_empty()
        } else {
            self.owns_any(ids)
        }
    }

    /// The record kinds a job produces.
    fn kinds_of<'a>(&self, job: &'a Job) -> Vec<&'a str> {
        if job.prefixed() {
            vec![job.name.as_str()]
        } else {
            job.kinds.iter().map(String::as_str).collect()
        }
    }

    /// Whether a refresh names a record that this ndjson job produced (its ids carry no job name,
    /// so any id without a `<per-crate job>:` prefix belongs to the ndjson jobs).
    fn owns_any(&self, ids: &[String]) -> bool {
        ids.iter().any(|id| {
            !self
                .jobs
                .iter()
                .any(|j| j.prefixed() && id.starts_with(&format!("{}:", j.name)))
        })
    }
}

impl Source for Runner {
    fn name(&self) -> &str {
        &self.name
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        let kinds: Vec<&str> = self.jobs.iter().flat_map(|j| self.kinds_of(j)).collect();
        let refresh: serde_json::Map<String, Value> = kinds
            .iter()
            .map(|k| (k.to_string(), json!(["external_ids"])))
            .collect();
        json!({"refresh": refresh, "resync": kinds, "max_concurrency": 1})
    }

    async fn handle(&mut self, cmd: &Value, out: &mut Out) -> Result<(), String> {
        match cmd["command"].as_str() {
            Some("resync") => {
                let kinds: Option<Vec<String>> = cmd["kinds"].as_array().map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                });
                let mut sink = Sink::new(out, None, kinds);
                self.execute(None, &mut sink, true).await
            }
            Some("refresh") => {
                let ids: Vec<String> = cmd["external_ids"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect();
                let kinds = cmd["kind"].as_str().map(|kind| vec![kind.to_owned()]);
                let mut sink = Sink::new(out, Some(ids.clone()), kinds);
                self.execute(Some(&ids), &mut sink, false).await
            }
            other => Err(format!("unsupported command {other:?}")),
        }
    }
}

/// `command` with an argument that is exactly `{files}` replaced by `files`; `None` when it asks for
/// files and there are none.
/// A temporary directory removed when dropped: on success, on any error after it was made, and when
/// the job's future is cancelled, so a failed or interrupted export never accumulates on disk.
struct TempTree(PathBuf);

impl Drop for TempTree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The git-tracked files under `root`, with their uncommitted edits (`git stash create`), exported
/// to a new temporary directory: the tree a fresh CI checkout sees, without untracked build output.
fn export_tracked(root: &std::path::Path) -> Result<TempTree, String> {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .map_err(|e| format!("git: {e}"))
    };
    let stash = git(&["stash", "create"])?;
    let rev = String::from_utf8_lossy(&stash.stdout).trim().to_owned();
    let rev = if rev.is_empty() {
        "HEAD".to_owned()
    } else {
        rev
    };
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = TempTree(
        std::env::temp_dir().join(format!("seikika-tracked-{}-{nanos}", std::process::id())),
    );
    std::fs::create_dir_all(&dir.0).map_err(|e| format!("{}: {e}", dir.0.display()))?;
    let tar = dir.0.join(".tracked.tar");
    let archive = git(&[
        "archive",
        "--format=tar",
        "-o",
        &tar.to_string_lossy(),
        &rev,
    ])?;
    if !archive.status.success() {
        return Err(format!(
            "git archive: {}",
            String::from_utf8_lossy(&archive.stderr).trim()
        ));
    }
    let untar = std::process::Command::new("tar")
        .arg("-xf")
        .arg(&tar)
        .arg("-C")
        .arg(&dir.0)
        .status()
        .map_err(|e| format!("tar: {e}"))?;
    let _ = std::fs::remove_file(&tar);
    if !untar.success() {
        return Err("tar: could not unpack the tracked files".into());
    }
    Ok(dir)
}

/// One lint record per file: every file in `files` (clean ones included), then any other file
/// the tool reported, such as an action a workflow uses or each file ESLint walked.
fn file_records(
    job: &Job,
    files: Vec<String>,
    mut by_file: seikika_connect::lint::ByFile,
) -> BTreeMap<String, Value> {
    // Take-it-out: each record names the command that gives its file's findings with the tool
    // alone (`{files}` as that one file; a whole-tree run as it was run).
    let record = |path: &str, findings| {
        let command =
            shell_words(&with_files(&job.command, &[path.to_owned()]).unwrap_or_default());
        lint::record(path, &command, &job.parse, findings)
    };
    let mut records = BTreeMap::new();
    for path in files {
        let findings = by_file.remove(&path).unwrap_or_default();
        records.insert(path.clone(), record(&path, findings));
    }
    for (path, findings) in by_file {
        if !path.is_empty() {
            records.insert(path.clone(), record(&path, findings));
        }
    }
    records
}

/// When the job's program could not be started: `Ok` after a warning for an optional job, an
/// error otherwise. `None` when it ran.
fn missing_program(job: &Job, run: &Run, out: &mut Sink<'_>) -> Option<Result<(), String>> {
    if !run.stderr.starts_with("cannot run ") {
        return None;
    }
    if job.optional {
        out.log(
            "warn",
            &format!("job {}: {}; skipped (optional)", job.name, run.stderr),
        );
        return Some(Ok(()));
    }
    Some(Err(format!("job {}: {}", job.name, run.stderr)))
}

/// An argv as one shell command line: words that need it are single-quoted.
fn shell_words(argv: &[String]) -> String {
    argv.iter()
        .map(|a| {
            if !a.is_empty()
                && a.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_./=:,+@%".contains(c))
            {
                a.clone()
            } else {
                format!("'{}'", a.replace('\'', "'\\''"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn with_files(command: &[String], files: &[String]) -> Option<Vec<String>> {
    if !command.iter().any(|a| a == "{files}") {
        return Some(command.to_vec());
    }
    if files.is_empty() {
        return None;
    }
    Some(
        command
            .iter()
            .flat_map(|a| {
                if a == "{files}" {
                    files.to_vec()
                } else {
                    vec![a.clone()]
                }
            })
            .collect(),
    )
}

#[tokio::main]
async fn main() {
    match Runner::from_env() {
        Ok(src) => run_stdio(src).await,
        Err(e) => {
            eprintln!("seikika-connector-runner: {e}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ok: bool, stdout: &str) -> Run {
        Run {
            ok,
            exit_code: Some(if ok { 0 } else { 1 }),
            stdout: stdout.into(),
            stderr: String::new(),
            millis: 5,
        }
    }

    #[test]
    fn print_config_jobs_run_per_unit_and_lint_jobs_take_units() {
        let job = |j: Value| Runner::from_config(&json!({"jobs": [j]}));
        let ok = job(
            json!({"name": "c", "command": ["eslint", "--print-config", "{unit}/index.js"],
                            "parse": "print-config", "per": "unit", "units": ["package.json"]}),
        )
        .unwrap();
        assert_eq!(ok.jobs[0].units, ["package.json"]);
        for bad in [
            json!({"name": "c", "command": ["eslint"], "parse": "print-config"}),
            json!({"name": "c", "command": ["eslint"], "parse": "print-config", "per": "unit"}),
            json!({"name": "c", "command": ["eslint"], "parse": "eslint", "per": "unit", "units": ["package.json"]}),
        ] {
            assert!(job(bad).is_err());
        }
        let lint = job(
            json!({"name": "e", "command": ["eslint", "-f", "json", "."], "parse": "eslint",
                              "units": ["package.json"]}),
        )
        .unwrap();
        assert!(lint.jobs[0].is_lint() && lint.jobs[0].prefixed());
    }

    /// A missing optional program is skipped with a log line whose level the connector message
    /// schema allows (`debug`, `info`, `warn`, `error`): the CLI rejects any other, and a
    /// `warning` once failed every report on a machine without OpenSSF Scorecard.
    #[tokio::test]
    async fn a_missing_optional_program_logs_a_warning_the_protocol_accepts() {
        let runner = Runner::from_config(&json!({"jobs": [
            {"name": "card", "command": ["seikika-no-such-program"], "parse": "scorecard", "optional": true},
            {"name": "check", "command": ["seikika-no-such-program"], "parse": "exit", "optional": true},
            {"name": "lint", "command": ["seikika-no-such-program"], "parse": "eslint", "optional": true}]}))
        .unwrap();
        for job in &runner.jobs {
            let mut out = Out::for_test();
            let mut sink = Sink::new(&mut out, None, None);
            runner.run_job(job, &mut sink).await.unwrap();
            let levels: Vec<&Value> = out.messages().iter().map(|m| &m["level"]).collect();
            assert_eq!(
                levels,
                [&json!("warn")],
                "{}: {:?}",
                job.name,
                out.messages()
            );
        }
    }

    #[tokio::test]
    async fn an_eslint_job_with_units_reports_each_package_it_linted() {
        let dir = std::env::temp_dir().join(format!("runner-eslint-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("apps/web/src")).unwrap();
        for f in [
            "package.json",
            "apps/web/package.json",
            "apps/web/src/a.js",
            "lib.js",
        ] {
            std::fs::write(dir.join(f), "{}").unwrap();
        }
        let report = json!([
            {"filePath": dir.join("apps/web/src/a.js"), "messages": [{"ruleId": "no-undef", "severity": 2, "line": 1, "message": "x"}]},
            {"filePath": dir.join("lib.js"), "messages": []},
            {"filePath": "/elsewhere/x.js", "messages": []}
        ]);
        std::fs::write(dir.join("report.json"), report.to_string()).unwrap();
        let runner = Runner::from_config(&json!({"root": dir, "jobs": [
            {"name": "eslint", "command": ["true"], "parse": "eslint", "output": "report.json", "units": ["package.json"]}]}))
        .unwrap();
        let mut out = Out::for_test();
        let mut sink = Sink::new(&mut out, None, None);
        runner.run_lint(&runner.jobs[0], &mut sink).await.unwrap();
        let records: Vec<Value> = out
            .messages()
            .iter()
            .filter(|m| m["type"] == "record")
            .cloned()
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        let by_id: BTreeMap<&str, &Value> = records
            .iter()
            .map(|m| (m["externalId"].as_str().unwrap(), &m["data"]))
            .collect();
        assert_eq!(
            by_id.keys().copied().collect::<Vec<_>>(),
            ["eslint:.", "eslint:apps/web"]
        );
        let web = by_id["eslint:apps/web"];
        assert_eq!(
            (web["files"].as_u64(), web["activeCounts"]["error"].as_u64()),
            (Some(1), Some(1))
        );
        assert_eq!(
            (
                web["report"].as_str(),
                web["via"].as_str(),
                web["command"].as_str()
            ),
            (Some("eslint"), Some("eslint"), Some("true"))
        );
        assert_eq!(web["rules"], json!(["no-undef: 1"]));
        assert_eq!(
            (
                by_id["eslint:."]["files"].as_u64(),
                by_id["eslint:."]["active"].as_u64()
            ),
            (Some(1), Some(0))
        );
    }

    #[test]
    fn sums_test_results_across_suites() {
        let r = parse_cargo_test(&run(
            false,
            "test result: ok. 3 passed; 0 failed; 1 ignored; 0 measured\n\
             test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured\n",
        ));
        assert_eq!(
            (
                r["status"].as_str(),
                r["passed"].as_u64(),
                r["failed"].as_u64()
            ),
            (Some("fail"), Some(5), Some(1))
        );
        let r = parse_cargo_test(&run(false, "error[E0425]: cannot find value"));
        assert_eq!(r["status"], "error");
    }

    #[test]
    fn counts_only_this_crates_clippy_messages() {
        let mine = r#"{"reason":"compiler-message","manifest_path":"/w/a/Cargo.toml","message":{"level":"warning","message":"x","code":{"code":"clippy::needless_return"},"spans":[{"file_name":"src/lib.rs","line_start":3}]}}"#;
        let other = r#"{"reason":"compiler-message","manifest_path":"/w/b/Cargo.toml","message":{"level":"warning","message":"y","code":null,"spans":[]}}"#;
        let r = parse_clippy(&run(true, &format!("{mine}\n{other}\n")), "/w/a/Cargo.toml");
        assert_eq!(
            (r["status"].as_str(), r["warnings"].as_u64()),
            (Some("fail"), Some(1))
        );
        assert_eq!(r["messages"][0], "src/lib.rs:3 clippy::needless_return x");
    }

    #[test]
    fn a_failed_tracked_export_leaves_no_directory_behind() {
        let tmp = std::env::temp_dir();
        let before = |p: &str| {
            std::fs::read_dir(&tmp)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with(p))
                .count()
        };
        let prefix = format!("seikika-tracked-{}-", std::process::id());
        let n = before(&prefix);
        let not_git = tmp.join(format!("seikika-not-git-{}", std::process::id()));
        std::fs::create_dir_all(&not_git).unwrap();
        assert!(super::export_tracked(&not_git).is_err());
        assert_eq!(before(&prefix), n, "the export directory was removed");
        let _ = std::fs::remove_dir_all(&not_git);
    }
}
