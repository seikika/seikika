//! Lint results by file, and the package each file belongs to, for connectors that run a linter
//! (the runner) and those that read a report a forge kept (the GitLab connector). The box reads
//! each tool's own published format: ESLint's built-in `json` formatter, GitLab Code Quality
//! (Biome's `--reporter=gitlab`, Oxlint's `-f gitlab`), SARIF ([`crate::sarif`]) and ESLint's
//! `--print-config` output. Nothing here infers a result from configuration.

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Findings keyed by repository-relative path.
pub type ByFile = BTreeMap<String, Vec<Value>>;

const SEVERITIES: [&str; 10] = [
    "high",
    "medium",
    "low",
    "informational",
    "unknown",
    "error",
    "warning",
    "info",
    "note",
    "none",
];

fn finding(rule_id: &str, severity: &str, line: u64, message: &str, suppressed: bool) -> Value {
    let short = rule_id.rsplit('/').next().unwrap_or(rule_id);
    let short = short.rsplit('.').next().unwrap_or(short);
    json!({"rule": short, "ruleId": rule_id, "severity": severity, "line": line,
           "message": message, "suppressed": suppressed})
}

/// The record for one file: its findings (sorted by line), `counts` per severity, `activeCounts`
/// per severity for the findings not suppressed inline, how many are suppressed (`suppressed`)
/// and how many not (`active`), `command`: the command that reproduces this file's findings with
/// the tool alone (take-it-out), and `via`: the slot or fitting that read the tool's output.
pub fn record(path: &str, command: &str, via: &str, mut findings: Vec<Value>) -> Value {
    findings.sort_by_key(|f| (f["line"].as_u64(), f["rule"].as_str().map(str::to_owned)));
    let zeroes = || -> Map<String, Value> {
        SEVERITIES
            .iter()
            .map(|s| ((*s).to_owned(), json!(0)))
            .collect()
    };
    let (mut counts, mut active_counts) = (zeroes(), zeroes());
    for f in &findings {
        let s = f["severity"].as_str().unwrap_or("unknown").to_owned();
        for (map, include) in [
            (&mut counts, true),
            (&mut active_counts, f["suppressed"] != true),
        ] {
            if include {
                let n = map.get(&s).and_then(Value::as_u64).unwrap_or(0) + 1;
                map.insert(s.clone(), json!(n));
            }
        }
    }
    let suppressed = findings.iter().filter(|f| f["suppressed"] == true).count();
    json!({
        "path": path,
        "total": findings.len(),
        "suppressed": suppressed,
        "active": findings.len() - suppressed,
        "counts": counts,
        "activeCounts": active_counts,
        "findings": findings,
        "command": command,
        "via": via
    })
}

/// ESLint's built-in `json` formatter (`eslint -f json`): one entry per linted file, clean files
/// included. `messages` are active findings; `suppressedMessages` (ESLint 8.8+) are findings an
/// `eslint-disable` comment suppressed. Severity 2 is `error`, 1 `warning`; a fatal parse error has
/// no rule id and is reported as rule `fatal`. `locate` turns ESLint's absolute `filePath` into a
/// repository-relative path, or `None` for a file outside the repository, which is skipped.
pub fn eslint_json(text: &str, locate: impl Fn(&str) -> Option<String>) -> Result<ByFile, String> {
    let doc: Value = serde_json::from_str(text).map_err(|e| format!("ESLint JSON: {e}"))?;
    let results = doc
        .as_array()
        .ok_or("ESLint JSON: expected an array of file results")?;
    let mut out = ByFile::new();
    for r in results {
        let file = r["filePath"]
            .as_str()
            .ok_or("ESLint JSON: a result has no filePath")?;
        let Some(path) = locate(file) else { continue };
        let findings = out.entry(path).or_default();
        for (key, suppressed) in [("messages", false), ("suppressedMessages", true)] {
            for m in r[key].as_array().into_iter().flatten() {
                let rule = match m["ruleId"].as_str() {
                    Some(id) => id,
                    None if m["fatal"] == true => "fatal",
                    None => "unknown",
                };
                let severity = if m["severity"].as_u64() == Some(2) {
                    "error"
                } else {
                    "warning"
                };
                findings.push(finding(
                    rule,
                    severity,
                    m["line"].as_u64().unwrap_or(0),
                    m["message"].as_str().unwrap_or(""),
                    suppressed,
                ));
            }
        }
    }
    Ok(out)
}

/// GitLab Code Quality (a JSON array of CodeClimate issues), as Biome (`--reporter=gitlab`) and
/// Oxlint (`-f gitlab`) print it. It lists issues only, so files without issues are absent; a
/// clean run is an empty array. `blocker`, `critical` and `major` are `error`; the rest `warning`.
pub fn code_quality(text: &str, locate: impl Fn(&str) -> Option<String>) -> Result<ByFile, String> {
    let doc: Value = serde_json::from_str(text).map_err(|e| format!("Code Quality: {e}"))?;
    let issues = doc
        .as_array()
        .ok_or("Code Quality: expected an array of issues")?;
    let mut out = ByFile::new();
    for issue in issues {
        let file = issue["location"]["path"]
            .as_str()
            .ok_or("Code Quality: an issue has no location.path")?;
        let Some(path) = locate(file) else { continue };
        let severity = match issue["severity"].as_str() {
            Some("blocker" | "critical" | "major") => "error",
            _ => "warning",
        };
        out.entry(path).or_default().push(finding(
            issue["check_name"].as_str().unwrap_or("unknown"),
            severity,
            issue["location"]["lines"]["begin"].as_u64().unwrap_or(0),
            issue["description"].as_str().unwrap_or(""),
            false,
        ));
    }
    Ok(out)
}

/// `--print-config` from ESLint (`eslint --print-config <file>`: the configuration ESLint computes
/// for that file, after every shared config, plugin and override) or Oxlint (`oxlint
/// --print-config`). Returns the rules it turns on (ESLint severity 1 or 2, `warn` or `error`;
/// Oxlint `warn` or `deny`) and off, each sorted, or `None` when no configuration matches the file
/// (ESLint prints `undefined`).
pub fn print_config(text: &str) -> Result<Option<Value>, String> {
    let text = text.trim();
    if text == "undefined" || text.is_empty() {
        return Ok(None);
    }
    let doc: Value = serde_json::from_str(text).map_err(|e| format!("--print-config: {e}"))?;
    let rules = doc["rules"]
        .as_object()
        .ok_or("--print-config: no rules object")?;
    let (mut on, mut off) = (Vec::new(), Vec::new());
    for (name, setting) in rules {
        let level = match setting {
            Value::Array(a) => a.first().cloned().unwrap_or(Value::Null),
            other => other.clone(),
        };
        let enabled = match &level {
            Value::Number(n) => n.as_u64().unwrap_or(0) > 0,
            Value::String(s) => matches!(s.as_str(), "warn" | "error" | "deny"),
            _ => false,
        };
        if enabled { &mut on } else { &mut off }.push(name.clone());
    }
    on.sort();
    off.sort();
    Ok(Some(json!({"rulesOn": on, "rulesOff": off})))
}

/// The parent directory of a repository-relative path, `.` for the root.
pub fn parent(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((dir, _)) if !dir.is_empty() => dir,
        _ => ".",
    }
}

/// The directories holding a file named one of `markers` (such as `package.json`): the packages
/// a file can belong to. The root is `.`.
pub fn unit_dirs<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    markers: &[String],
) -> BTreeSet<String> {
    paths
        .into_iter()
        .filter(|p| {
            let name = p.rsplit('/').next().unwrap_or(p);
            markers.iter().any(|m| m == name)
        })
        .map(|p| parent(p).to_owned())
        .collect()
}

/// The deepest of `units` that contains `path` (a file or directory), so a file in a monorepo
/// package belongs to that package, not to the root. `None` when no unit contains it.
pub fn unit_of(path: &str, units: &BTreeSet<String>) -> Option<String> {
    let mut dir = parent(path);
    loop {
        if units.contains(dir) {
            return Some(dir.to_owned());
        }
        if dir == "." {
            return None;
        }
        dir = parent(dir);
    }
}

/// The units at or below the package that holds `path`: the packages a file such as a root
/// `eslint.config.js`, a pre-commit hook or an `AGENTS.md` sits above. A file in no package
/// counts from its own directory, and a top-level file or a top-level dot-directory (`.husky/`,
/// `.config/`) counts as the root. Sorted.
pub fn unit_and_below(path: &str, units: &BTreeSet<String>) -> Vec<String> {
    let base = unit_of(path, units).unwrap_or_else(|| {
        let dir = parent(path);
        if dir == "." || dir.starts_with('.') {
            ".".to_owned()
        } else {
            dir.to_owned()
        }
    });
    units
        .iter()
        .filter(|u| base == "." || **u == base || u.starts_with(&format!("{base}/")))
        .cloned()
        .collect()
}

/// Roll per-file records ([`record`]) up to the package each file belongs to: one record per
/// unit with `files` (how many the report names there), `active`, `suppressed`, `counts` and
/// `activeCounts` summed, `rules` (active findings per rule id, most first, as `rule: n`) and
/// `worst` (the files with most active errors, as `path: n errors, m warnings`), at most ten of
/// each. A format that lists clean files (ESLint's `json`) gives a row only to units it linted.
/// One that lists only files with findings (Code Quality, SARIF) cannot tell a clean unit from an
/// unlinted one, so every unit at or below `report_path`'s package gets a row, and
/// `listsCleanFiles: false` says the row is the report's coverage, not the file list's. Files
/// in no unit are left out.
pub fn roll_up(
    files: &BTreeMap<String, Value>,
    units: &BTreeSet<String>,
    lists_clean_files: bool,
    report_path: &str,
) -> BTreeMap<String, Value> {
    let mut by_unit: BTreeMap<String, Vec<(&String, &Value)>> = BTreeMap::new();
    if !lists_clean_files {
        for u in unit_and_below(report_path, units) {
            by_unit.entry(u).or_default();
        }
    }
    for (path, rec) in files {
        if let Some(u) = unit_of(path, units) {
            by_unit.entry(u).or_default().push((path, rec));
        }
    }
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    by_unit
        .into_iter()
        .map(|(unit, recs)| {
            let zeroes = || -> Map<String, Value> { SEVERITIES.iter().map(|s| ((*s).to_owned(), json!(0))).collect() };
            let (mut counts, mut active_counts) = (zeroes(), zeroes());
            let (mut active, mut suppressed) = (0, 0);
            let mut rules: BTreeMap<String, u64> = BTreeMap::new();
            for (_, r) in &recs {
                active += n(&r["active"]);
                suppressed += n(&r["suppressed"]);
                for (sum, key) in [(&mut counts, "counts"), (&mut active_counts, "activeCounts")] {
                    for (s, c) in r[key].as_object().into_iter().flatten() {
                        let total = sum.get(s).map_or(0, n) + n(c);
                        sum.insert(s.clone(), json!(total));
                    }
                }
                for f in r["findings"].as_array().into_iter().flatten() {
                    if f["suppressed"] != true {
                        let id = f["ruleId"].as_str().unwrap_or("unknown").to_owned();
                        *rules.entry(id).or_default() += 1;
                    }
                }
            }
            let mut rules: Vec<(String, u64)> = rules.into_iter().collect();
            rules.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            let mut worst: Vec<(&String, u64, u64)> = recs
                .iter()
                .map(|(p, r)| (*p, n(&r["activeCounts"]["error"]), n(&r["activeCounts"]["warning"])))
                .filter(|(_, e, w)| e + w > 0)
                .collect();
            worst.sort_by(|a, b| (b.1, b.2).cmp(&(a.1, a.2)).then(a.0.cmp(b.0)));
            let plural = |k: u64, word: &str| format!("{k} {word}{}", if k == 1 { "" } else { "s" });
            let row = json!({
                "unit": unit,
                "files": recs.len(),
                "listsCleanFiles": lists_clean_files,
                "active": active,
                "suppressed": suppressed,
                "counts": counts,
                "activeCounts": active_counts,
                "rules": rules.iter().take(10).map(|(r, k)| format!("{r}: {k}")).collect::<Vec<_>>(),
                "worst": worst.iter().take(10)
                    .map(|(p, e, w)| format!("{p}: {}, {}", plural(*e, "error"), plural(*w, "warning")))
                    .collect::<Vec<_>>(),
            });
            (unit, row)
        })
        .collect()
}

/// Resolve a path a tool printed on another machine (such as `/builds/acme/web/app/src/a.js` in a
/// CI job) against the files the repository holds: the longest of `known` that the path is or
/// ends with (after a `/`). `None` when no repository file matches.
pub fn locate_in(path: &str, known: &BTreeSet<String>) -> Option<String> {
    let path = path.trim_start_matches("./");
    if known.contains(path) {
        return Some(path.to_owned());
    }
    let mut rest = path;
    while let Some((_, tail)) = rest.split_once('/') {
        if known.contains(tail) {
            return Some(tail.to_owned());
        }
        rest = tail;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn eslint_json_keeps_clean_files_and_separates_inline_suppressions() {
        // The shape ESLint 10.16.0 prints with `-f json` (trimmed).
        let text = r#"[
          {"filePath": "/builds/acme/web/app/src/clean.js", "messages": [], "suppressedMessages": [], "errorCount": 0},
          {"filePath": "/builds/acme/web/app/src/dirty.js", "messages": [
             {"ruleId": "no-unused-vars", "severity": 2, "message": "'b' is assigned a value but never used.", "line": 1},
             {"ruleId": null, "fatal": true, "severity": 2, "message": "Parsing error", "line": 3}],
           "suppressedMessages": [{"ruleId": "@acme/no-legacy-http", "severity": 1, "message": "Use @acme/http", "line": 2,
             "suppressions": [{"kind": "directive", "justification": ""}]}]},
          {"filePath": "/elsewhere/x.js", "messages": []}]"#;
        let known = set(&["src/clean.js", "src/dirty.js"]);
        let by = eslint_json(text, |p| locate_in(p, &known)).unwrap();
        assert_eq!(
            by.keys().collect::<Vec<_>>(),
            ["src/clean.js", "src/dirty.js"]
        );
        assert!(by["src/clean.js"].is_empty());
        let rec = record(
            "src/dirty.js",
            "eslint src/dirty.js",
            "eslint",
            by["src/dirty.js"].clone(),
        );
        assert_eq!(
            (rec["total"].as_u64(), rec["active"].as_u64()),
            (Some(3), Some(2))
        );
        assert_eq!(rec["activeCounts"]["error"], 2);
        assert_eq!(rec["activeCounts"]["warning"], 0);
        assert_eq!(rec["counts"]["warning"], 1);
        assert_eq!(rec["findings"][1]["rule"], "no-legacy-http");
        assert_eq!(rec["findings"][1]["ruleId"], "@acme/no-legacy-http");
        assert_eq!(rec["findings"][2]["rule"], "fatal");
        assert!(eslint_json("{}", |p| Some(p.into())).is_err());
    }

    #[test]
    fn code_quality_reports_issues_only_with_mapped_severities() {
        // The shape Biome 2.6.10 prints with `--reporter=gitlab` (trimmed).
        let text = r#"[{"description": "Formatter would have printed different content.", "check_name": "format",
            "fingerprint": "1", "severity": "critical", "location": {"path": "src/a.jsx", "lines": {"begin": 1}}},
          {"description": "x", "check_name": "lint/style/useConst", "severity": "minor",
            "location": {"path": "src/a.jsx", "lines": {"begin": 4}}}]"#;
        let known = set(&["src/a.jsx"]);
        let by = code_quality(text, |p| locate_in(p, &known)).unwrap();
        let rec = record("src/a.jsx", "", "codequality", by["src/a.jsx"].clone());
        assert_eq!(
            (
                rec["activeCounts"]["error"].as_u64(),
                rec["activeCounts"]["warning"].as_u64()
            ),
            (Some(1), Some(1))
        );
        assert!(code_quality("[]", |p| Some(p.into())).unwrap().is_empty());
        assert!(code_quality("[1]", |p| Some(p.into())).is_err());
    }

    #[test]
    fn print_config_lists_rules_on_and_off() {
        let text = r#"{"rules": {"no-console": [0, {}], "@acme/no-legacy-http": [2], "eqeqeq": "warn", "semi": "off"}}"#;
        assert_eq!(
            print_config(text).unwrap(),
            Some(
                json!({"rulesOn": ["@acme/no-legacy-http", "eqeqeq"], "rulesOff": ["no-console", "semi"]})
            )
        );
        assert_eq!(print_config("undefined\n").unwrap(), None);
        let oxlint = r#"{"jsPlugins": ["@acme/eslint-plugin"], "rules": {"no-console": "deny", "eqeqeq": "allow", "@acme/no-legacy-http": "warn"}}"#;
        assert_eq!(
            print_config(oxlint).unwrap(),
            Some(
                json!({"rulesOn": ["@acme/no-legacy-http", "no-console"], "rulesOff": ["eqeqeq"]})
            )
        );
        assert!(print_config("{}").is_err());
    }

    #[test]
    fn files_belong_to_their_deepest_package() {
        let units = unit_dirs(
            [
                "package.json",
                "apps/web/package.json",
                "apps/web/src/a.js",
                "node/x/Cargo.toml",
            ],
            &["package.json".to_owned()],
        );
        assert_eq!(units, set(&[".", "apps/web"]));
        assert_eq!(
            unit_of("apps/web/src/a.js", &units).as_deref(),
            Some("apps/web")
        );
        assert_eq!(unit_of("apps/webby/a.js", &units).as_deref(), Some("."));
        assert_eq!(unit_of("eslint-report.json", &units).as_deref(), Some("."));
        assert_eq!(
            unit_of("apps/web/eslint-report.json", &units).as_deref(),
            Some("apps/web")
        );
        assert_eq!(unit_of("lib/a.js", &set(&["apps/web"])), None);
    }

    #[test]
    fn a_file_sits_above_its_own_package_and_those_nested_in_it() {
        let units = set(&[".", "apps/web", "apps/web/widget", "libs/ui"]);
        assert_eq!(
            unit_and_below("eslint.config.js", &units),
            [".", "apps/web", "apps/web/widget", "libs/ui"]
        );
        assert_eq!(
            unit_and_below("apps/web/eslint.config.js", &units),
            ["apps/web", "apps/web/widget"]
        );
        assert_eq!(unit_and_below("libs/ui/src/AGENTS.md", &units), ["libs/ui"]);
        let no_root = set(&["apps/web", "tools/lint"]);
        assert_eq!(
            unit_and_below(".husky/pre-commit", &no_root),
            ["apps/web", "tools/lint"]
        );
        assert_eq!(
            unit_and_below("AGENTS.md", &no_root),
            ["apps/web", "tools/lint"]
        );
        assert_eq!(unit_and_below("tools/x.js", &no_root), ["tools/lint"]);
    }

    #[test]
    fn file_records_roll_up_to_their_packages() {
        let units = set(&[".", "apps/web", "libs/ui"]);
        let f = |rule: &str, sev: &str, suppressed: bool| finding(rule, sev, 1, "m", suppressed);
        let files: BTreeMap<String, Value> = [
            (
                "apps/web/a.js",
                vec![f("no-undef", "error", false), f("eqeqeq", "warning", false)],
            ),
            (
                "apps/web/b.js",
                vec![
                    f("no-undef", "error", false),
                    f("no-undef", "error", false),
                    f("x", "error", true),
                ],
            ),
            ("apps/web/clean.js", vec![]),
            ("scripts/build.js", vec![]),
        ]
        .into_iter()
        .map(|(p, fs)| (p.to_owned(), record(p, "", "eslint", fs)))
        .collect();
        // ESLint lists clean files: only the packages it linted get a row.
        let rows = roll_up(&files, &units, true, "eslint-report.json");
        assert_eq!(rows.keys().collect::<Vec<_>>(), [".", "apps/web"]);
        let web = &rows["apps/web"];
        assert_eq!(
            (
                web["files"].as_u64(),
                web["active"].as_u64(),
                web["suppressed"].as_u64()
            ),
            (Some(3), Some(4), Some(1))
        );
        assert_eq!(web["activeCounts"]["error"], 3);
        assert_eq!(web["counts"]["error"], 4);
        assert_eq!(web["rules"], json!(["no-undef: 3", "eqeqeq: 1"]));
        assert_eq!(
            web["worst"],
            json!([
                "apps/web/b.js: 2 errors, 0 warnings",
                "apps/web/a.js: 1 error, 1 warning"
            ])
        );
        assert_eq!(rows["."]["files"], 1);
        // An issue-only report covers every package under it, clean ones included.
        let rows = roll_up(
            &BTreeMap::new(),
            &units,
            false,
            "libs/ui/gl-code-quality.json",
        );
        assert_eq!(rows.keys().collect::<Vec<_>>(), ["libs/ui"]);
        assert_eq!(
            (
                rows["libs/ui"]["files"].as_u64(),
                rows["libs/ui"]["listsCleanFiles"].as_bool()
            ),
            (Some(0), Some(false))
        );
        assert_eq!(
            rows["libs/ui"]["activeCounts"]["error"], 0,
            "every severity starts at zero"
        );
    }

    #[test]
    fn paths_from_another_machine_resolve_by_their_longest_repository_suffix() {
        let known = set(&["src/a.js", "apps/web/src/a.js"]);
        assert_eq!(
            locate_in("/builds/acme/m/apps/web/src/a.js", &known).as_deref(),
            Some("apps/web/src/a.js")
        );
        assert_eq!(locate_in("./src/a.js", &known).as_deref(), Some("src/a.js"));
        assert_eq!(locate_in("/tmp/other.js", &known), None);
    }
}
