//! The `workspace` connector (in-image, stdio): reads a local checkout statically, without
//! building it or using the network, and reports what it finds there
//! (docs/reference/workspace-connector.md, docs/design/workspace-debundling.md):
//!
//! - `file`: one per file matching `files` globs, with lines, `counts`, `matchLines` and `captures`;
//! - `doc`: one per Markdown file matching `docs` globs (title, words, links, broken relative
//!   links, inline code spans, `counts` and `captures`);
//! - `repo` (opt-in, `"repo": true`): the checkout itself — README, LICENSE, `.github` files and
//!   CODEOWNERS parsed into rules — for repository-level standards;
//! - declared records (`data`): entries of YAML or JSON files as records of a configured kind;
//! - `betterer`: one per test in each Betterer results file matching `betterer` globs (issue counts
//!   per file for file tests), so existing Betterer ratchets roll up into scorecards;
//! - `crate` (`"crates": true`, the default): one per Cargo workspace member, from `cargo metadata`
//!   and a `syn` parse of its sources (doc coverage of public items, function length and
//!   complexity, tests, unwraps);
//! - `dependency` (`"dependencies": true`): one per direct external Cargo dependency, with the
//!   requirement, the `Cargo.lock` versions and whether `[workspace.dependencies]` declares it
//!   (docs/design/dependency-standards.md);
//! - `workflow` and `action-ref` (`workflows` globs): GitHub Actions workflows and action metadata
//!   (triggers, permissions, timeouts, `uses:` and how each is pinned), and one record per external
//!   action with every ref used and the files using it;
//! - `package-json` (`packages` globs): one per npm manifest, with its ranges, lockfile and the
//!   scripts CI can run (docs/design/package-standards.md);
//! - `js-workspace` (`"jsWorkspace": true`): one record for the checkout root — pnpm/npm workspace
//!   file, `packageManager` pin, root lockfile, linker, mise pins and frozen CI (packages/pnpm-expo);
//! - `expo-app` (`expoApps` globs): one per Expo `app.json` / `app.config.*`, with SDK deps, EAS,
//!   Metro and doctor-in-CI facts (packages/pnpm-expo);
//! - `storybook` (`storybooks` globs): one per Storybook `main.*` config, with deps, a11y addon,
//!   telemetry, story files and CI build/test signals (packages/storybook).
//!
//! With `units` (marker file names such as `package.json`), `file` and `package-json` records
//! also carry `unit`, the deepest directory holding a marker that contains the file, and
//! `unitAndBelow`, that unit and the units nested in it, so a root config or hook can relate to
//! every package it governs.
//!
//! Child portals and GitHub organizations are the `federation` connector's; assessments are the
//! `assessments` connector's. A config key that moved there is an error naming its new home
//! ([`MOVED`]).
//!
//! `exclude` globs remove paths from every walk; `"lastChange": false` leaves `lastChange` null
//! and skips the history walk. The full reference is docs/reference/workspace-connector.md.
//!
//! `SEIKIKA_CONNECTOR_CONFIG`: `{"root"?: ".", "exclude"?: [glob], "lastChange"?: true,
//! "docs"?: [glob], "files"?: [glob], "captures"?: {name: regex}, "counts"?: {name: regex},
//! "repo"?: false, "data"?: [{kind, globs, paths?, hashPaths?}], "betterer"?: [glob],
//! "crates"?: true, "dependencies"?: false, "workflows"?: [glob], "packages"?: [glob],
//! "jsWorkspace"?: false, "expoApps"?: [glob], "storybooks"?: [glob],
//! "units"?: [file name]}`.

mod betterer;
mod cargo;
mod data;
mod deps;
mod expo;
mod js_workspace;
mod npm;
mod rust;
mod storybook;
mod text;
mod workflows;

use regex::Regex;
use seikika_connect::facts::{self, config};
use seikika_connect::files;
use seikika_connect::sdk::{Out, Source, run_stdio};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Config keys this connector no longer reads, and the connector that reads them now
/// (docs/design/workspace-debundling.md).
pub(crate) const MOVED: &[(&str, &str)] = &[
    ("portals", "builtin:federation"),
    ("git", "builtin:federation"),
    ("githubOrg", "builtin:federation"),
    ("assessments", "builtin:assessments"),
    ("assessmentManifest", "builtin:assessments"),
    ("skills", "builtin:maintainer"),
    ("connectors", "builtin:maintainer"),
    ("agentDocs", "builtin:maintainer"),
    ("plugins", "builtin:maintainer"),
    ("standardPackages", "builtin:maintainer"),
    ("schemas", "builtin:maintainer"),
    ("schemaSources", "builtin:maintainer"),
    ("examples", "builtin:maintainer"),
    ("pages", "builtin:maintainer"),
    ("pageReview", "builtin:maintainer"),
    ("siteDir", "builtin:maintainer"),
];

/// The record kinds this connector can emit, besides `data` kinds. Adding one needs a reason in
/// docs/design/workspace-debundling.md: a reusable fact belongs in a tool a package carries.
pub(crate) const KINDS: &[&str] = &[
    "repo",
    "crate",
    "doc",
    "file",
    "betterer",
    "workflow",
    "action-ref",
    "dependency",
    "package-json",
    "js-workspace",
    "expo-app",
    "storybook",
];

struct Workspace {
    root: PathBuf,
    /// Paths never read, whatever globs match them (generated code, vendored trees, tests).
    exclude: Vec<Regex>,
    docs: Vec<Regex>,
    files: Vec<Regex>,
    betterer: Vec<Regex>,
    /// GitHub Actions workflow and action metadata files (`workflow` and `action-ref` records).
    workflows: Vec<Regex>,
    /// Emit one `dependency` record per direct external Cargo dependency.
    dependencies: bool,
    /// npm manifests (`package-json` records), usually `**/package.json`.
    packages: Vec<Regex>,
    /// Expo app configs (`expo-app` records), e.g. `apps/*/app.json`.
    expo_apps: Vec<Regex>,
    /// Storybook main configs (`storybook` records), e.g. `**/.storybook/main.*`.
    storybooks: Vec<Regex>,
    captures: Vec<(String, Regex)>,
    counts: Vec<(String, Regex)>,
    crates: bool,
    /// Emit one `repo` record for the checkout (opt-in: `"repo": true`).
    repo: bool,
    /// Emit one `js-workspace` record for the checkout root (opt-in: `"jsWorkspace": true`).
    js_workspace: bool,
    /// File names that mark a package (`units`, such as `package.json`): `file` and
    /// `package-json` records gain `unit`, the deepest such directory holding the file, and
    /// `unitAndBelow`, that unit and the units nested in it.
    units: Vec<String>,
    /// Declared records (`data`): YAML or JSON files read into a configured record kind.
    data: Vec<data::Source>,
}

/// An error for each config key that moved to another connector, naming it.
fn moved_keys(cfg: &Value) -> Result<(), String> {
    let moved: Vec<String> = MOVED
        .iter()
        .filter(|(key, _)| cfg.get(*key).is_some())
        .map(|(key, to)| format!("`{key}` is read by {to} now"))
        .collect();
    if moved.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{}: declare that connector for these keys (docs/design/workspace-debundling.md)",
        moved.join("; ")
    ))
}

impl Workspace {
    fn from_env() -> Result<Self, String> {
        let cfg: Value = serde_json::from_str(
            &std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into()),
        )
        .map_err(|e| format!("SEIKIKA_CONNECTOR_CONFIG: {e}"))?;
        Self::from_config(&cfg)
    }

    fn from_config(cfg: &Value) -> Result<Self, String> {
        moved_keys(cfg)?;
        facts::history::set_enabled(cfg["lastChange"].as_bool().unwrap_or(true));
        let root = PathBuf::from(cfg["root"].as_str().unwrap_or("."));
        let base = root.canonicalize().ok();
        let globs = |key: &str| config::globs(cfg, key, base.as_deref());
        Ok(Workspace {
            root,
            exclude: globs("exclude")?,
            docs: globs("docs")?,
            files: globs("files")?,
            betterer: globs("betterer")?,
            workflows: globs("workflows")?,
            dependencies: cfg["dependencies"].as_bool().unwrap_or(false),
            packages: globs("packages")?,
            expo_apps: globs("expoApps")?,
            storybooks: globs("storybooks")?,
            captures: config::named_regexes(cfg, "captures")?,
            counts: config::named_regexes(cfg, "counts")?,
            crates: cfg["crates"].as_bool().unwrap_or(true),
            repo: cfg["repo"].as_bool().unwrap_or(false),
            js_workspace: cfg["jsWorkspace"].as_bool().unwrap_or(false),
            units: cfg["units"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|u| u.as_str().map(str::to_owned))
                .collect(),
            data: data::sources(cfg)?,
        })
    }

    /// Relative paths of every file under the root (skipping build and VCS directories and
    /// `exclude` globs).
    fn walk(&self) -> Vec<String> {
        let mut paths = files::walk(&self.root);
        paths.retain(|p| !Self::matches(&self.exclude, p));
        paths
    }

    fn matches(set: &[Regex], path: &str) -> bool {
        config::matches(set, path)
    }

    /// Whether this configuration produces `kind` (`data` kinds included).
    fn produces(&self, kind: &str) -> bool {
        match kind {
            "repo" => self.repo,
            "crate" => self.crates,
            "doc" => !self.docs.is_empty(),
            "file" => !self.files.is_empty(),
            "betterer" => !self.betterer.is_empty(),
            "workflow" | "action-ref" => !self.workflows.is_empty(),
            "dependency" => self.dependencies,
            "package-json" => !self.packages.is_empty(),
            "js-workspace" => self.js_workspace,
            "expo-app" => !self.expo_apps.is_empty(),
            "storybook" => !self.storybooks.is_empty(),
            other => self.data.iter().any(|d| d.kind == other),
        }
    }
}

impl Workspace {
    /// Every record of the requested kinds (all by default), each kind closed by `snapshot_complete`.
    fn resync(&self, cmd: &Value, out: &mut Out) -> Result<(), String> {
        let mut kinds: Vec<&str> = cmd["kinds"]
            .as_array()
            .map(|k| k.iter().filter_map(Value::as_str).collect())
            .unwrap_or_else(|| KINDS.to_vec());
        if cmd["kinds"].as_array().is_none() {
            kinds.extend(self.data.iter().map(|d| d.kind.as_str()));
        }
        if self.crates && kinds.contains(&"crate") {
            self.emit_crates(None, out)?;
            out.snapshot_complete("crate");
        }
        let paths = self.walk();
        self.emit_repo(&paths, &kinds, out);
        self.emit_docs_and_files(&paths, &kinds, out);
        self.emit_workflows(&paths, &kinds, out);
        self.emit_betterer(&paths, &kinds, out);
        self.emit_data(&paths, &kinds, out);
        self.emit_dependencies(&kinds, out);
        self.emit_packages(&paths, &kinds, out);
        self.emit_expo_apps(&paths, &kinds, out);
        self.emit_storybooks(&paths, &kinds, out);
        self.emit_js_workspace(&paths, &kinds, out);
        Ok(())
    }

    /// The unit directories among `paths`, when `units` is configured.
    fn unit_set(&self, paths: &[String]) -> Option<BTreeSet<String>> {
        (!self.units.is_empty()).then(|| {
            seikika_connect::lint::unit_dirs(paths.iter().map(String::as_str), &self.units)
        })
    }

    /// Add `unit` and `unitAndBelow` to a record of the file at `rel`, when `units` is configured.
    fn with_unit(rec: Option<Value>, rel: &str, units: Option<&BTreeSet<String>>) -> Option<Value> {
        rec.map(|mut r| {
            if let Some(units) = units {
                r["unit"] = json!(seikika_connect::lint::unit_of(rel, units));
                r["unitAndBelow"] = json!(seikika_connect::lint::unit_and_below(rel, units));
            }
            r
        })
    }

    fn emit_packages(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.packages.is_empty() || !kinds.contains(&"package-json") {
            return;
        }
        let units = self.unit_set(paths);
        for rel in paths.iter().filter(|p| Self::matches(&self.packages, p)) {
            let rec = Self::with_unit(Some(npm::analyse(&self.root, rel)), rel, units.as_ref());
            out.record(
                "package-json",
                &format!("package-json:{rel}"),
                rec.unwrap_or_default(),
            );
        }
        out.snapshot_complete("package-json");
    }

    fn refresh_package(&self, id: &str, out: &mut Out) {
        let rel = id.strip_prefix("package-json:").unwrap_or("");
        if Self::matches(&self.packages, rel) && self.root.join(rel).is_file() {
            let units = self.unit_set(&self.walk());
            let rec = Self::with_unit(Some(npm::analyse(&self.root, rel)), rel, units.as_ref());
            out.record("package-json", id, rec.unwrap_or_default());
        } else {
            out.not_found("package-json", id);
        }
    }

    fn refresh(&self, cmd: &Value, out: &mut Out) -> Result<(), String> {
        let requested_kind = cmd["kind"].as_str();
        let mut crates = BTreeSet::new();
        for id in cmd["external_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if let Some(kind) = requested_kind
                && id.split_once(':').is_none_or(|(prefix, _)| prefix != kind)
            {
                out.not_found(kind, id);
                continue;
            }
            self.refresh_id(id, &mut crates, out);
        }
        if !crates.is_empty() {
            self.emit_crates(Some(&crates), out)?;
        }
        Ok(())
    }

    fn refresh_id(&self, id: &str, crates: &mut BTreeSet<String>, out: &mut Out) {
        let kind = id.split(':').next().unwrap_or("record");
        if let Some(src) = self.data.iter().find(|d| d.kind == kind) {
            self.refresh_data(src, id, out);
            return;
        }
        match kind {
            "crate" => {
                if let Some(name) = id.strip_prefix("crate:") {
                    crates.insert(name.to_owned());
                }
            }
            "repo" => self.refresh_repo(id, out),
            "doc" | "file" => self.refresh_text(id, kind, out),
            "workflow" => self.refresh_workflow(id, out),
            "action-ref" => self.refresh_named_action(id, out),
            "dependency" => self.refresh_dependency(id, out),
            "package-json" => self.refresh_package(id, out),
            "expo-app" => self.refresh_expo_app(id, out),
            "storybook" => self.refresh_storybook(id, out),
            "js-workspace" => self.refresh_js_workspace(id, out),
            _ => out.not_found(kind, id),
        }
    }

    fn emit_repo(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.repo && kinds.contains(&"repo") {
            let (name, data) = facts::repo::record(&self.root, paths);
            out.record("repo", &format!("repo:{name}"), data);
            out.snapshot_complete("repo");
        }
    }

    fn emit_docs_and_files(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        let units = self.unit_set(paths);
        for (kind, set) in [("doc", &self.docs), ("file", &self.files)] {
            if !kinds.contains(&kind) {
                continue;
            }
            for rel in paths.iter().filter(|p| Self::matches(set, p)) {
                let rec = if kind == "doc" {
                    self.doc_record(rel)
                } else {
                    Self::with_unit(self.file_record(rel), rel, units.as_ref())
                };
                if let Some(r) = rec {
                    out.record(kind, &format!("{kind}:{rel}"), r);
                }
            }
            out.snapshot_complete(kind);
        }
    }

    fn emit_betterer(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if !kinds.contains(&"betterer") || self.betterer.is_empty() {
            return;
        }
        for rel in paths.iter().filter(|p| Self::matches(&self.betterer, p)) {
            let text = std::fs::read_to_string(self.root.join(rel)).unwrap_or_default();
            for (test, mut data) in betterer::parse(&text) {
                data["path"] = json!(rel);
                out.record("betterer", &format!("betterer:{rel}#{test}"), data);
            }
        }
        out.snapshot_complete("betterer");
    }

    fn emit_dependencies(&self, kinds: &[&str], out: &mut Out) {
        if !self.dependencies || !kinds.contains(&"dependency") {
            return;
        }
        if let Ok(meta) = self.cargo_metadata() {
            for rec in deps::records(&self.root, &meta) {
                let name = rec["name"].as_str().unwrap_or_default();
                let eco = rec["ecosystem"].as_str().unwrap_or("cargo");
                out.record("dependency", &format!("dependency:{eco}:{name}"), rec);
            }
        }
        out.snapshot_complete("dependency");
    }

    /// Declared records for each configured `data` kind that was requested.
    fn emit_data(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        for src in self
            .data
            .iter()
            .filter(|d| kinds.contains(&d.kind.as_str()))
        {
            for rel in paths.iter().filter(|p| Self::matches(&src.globs, p)) {
                match data::records(&self.root, rel, src) {
                    Ok(recs) => {
                        for (id, rec) in recs {
                            out.record(&src.kind, &id, rec);
                        }
                    }
                    Err(e) => out.log("warn", &format!("{rel}: {e}")),
                }
            }
            out.snapshot_complete(&src.kind);
        }
    }

    fn expo_app_paths<'a>(&self, paths: &'a [String]) -> Vec<&'a String> {
        paths
            .iter()
            .filter(|p| Self::matches(&self.expo_apps, p))
            .collect()
    }

    fn emit_expo_apps(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.expo_apps.is_empty() || !kinds.contains(&"expo-app") {
            return;
        }
        for rel in self.expo_app_paths(paths) {
            let rec = expo::analyse(&self.root, rel, paths);
            let dir = rec["path"].as_str().unwrap_or(rel).to_owned();
            out.record("expo-app", &format!("expo-app:{dir}"), rec);
        }
        out.snapshot_complete("expo-app");
    }

    fn storybook_paths<'a>(&self, paths: &'a [String]) -> Vec<&'a String> {
        paths
            .iter()
            .filter(|p| Self::matches(&self.storybooks, p))
            .collect()
    }

    fn emit_storybooks(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.storybooks.is_empty() || !kinds.contains(&"storybook") {
            return;
        }
        for rel in self.storybook_paths(paths) {
            let rec = storybook::analyse(&self.root, rel, paths);
            let dir = rec["path"].as_str().unwrap_or(rel).to_owned();
            out.record("storybook", &format!("storybook:{dir}"), rec);
        }
        out.snapshot_complete("storybook");
    }

    fn emit_js_workspace(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if !self.js_workspace || !kinds.contains(&"js-workspace") {
            return;
        }
        let has_expo = !self.expo_apps.is_empty() && !self.expo_app_paths(paths).is_empty();
        let rec = js_workspace::record(&self.root, paths, has_expo);
        out.record("js-workspace", "js-workspace:.", rec);
        out.snapshot_complete("js-workspace");
    }

    /// `workflow` records for files matching `workflows`, and `action-ref` records derived from them.
    fn emit_workflows(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.workflows.is_empty() {
            return;
        }
        let records: Vec<Value> = paths
            .iter()
            .filter(|p| Self::matches(&self.workflows, p))
            .filter_map(|rel| {
                let text = std::fs::read_to_string(self.root.join(rel)).ok()?;
                Some(workflows::record(rel, &text))
            })
            .collect();
        if kinds.contains(&"workflow") {
            for r in &records {
                let path = r["path"].as_str().unwrap_or_default();
                out.record("workflow", &format!("workflow:{path}"), r.clone());
            }
            out.snapshot_complete("workflow");
        }
        if kinds.contains(&"action-ref") {
            for (name, data) in workflows::action_refs(&records) {
                out.record("action-ref", &format!("action-ref:{name}"), data);
            }
            out.snapshot_complete("action-ref");
        }
    }

    /// One action ref: its usage spans files, so it is re-derived from every workflow.
    fn refresh_action_ref(&self, name: &str, id: &str, out: &mut Out) {
        let records: Vec<Value> = self
            .walk()
            .iter()
            .filter(|p| Self::matches(&self.workflows, p))
            .filter_map(|rel| {
                Some(workflows::record(
                    rel,
                    &std::fs::read_to_string(self.root.join(rel)).ok()?,
                ))
            })
            .collect();
        match workflows::action_refs(&records)
            .into_iter()
            .find(|(n, _)| n == name)
        {
            Some((_, data)) => out.record("action-ref", id, data),
            None => out.not_found("action-ref", id),
        }
    }

    /// One declared record: re-read the source's files and emit the entry with this id.
    fn refresh_data(&self, src: &data::Source, id: &str, out: &mut Out) {
        let found = self
            .walk()
            .iter()
            .filter(|p| Self::matches(&src.globs, p))
            .filter_map(|rel| data::records(&self.root, rel, src).ok())
            .flatten()
            .find(|(eid, _)| eid == id);
        match found {
            Some((_, rec)) => out.record(&src.kind, id, rec),
            None => out.not_found(&src.kind, id),
        }
    }

    fn refresh_repo(&self, id: &str, out: &mut Out) {
        let (name, data) = facts::repo::record(&self.root, &self.walk());
        if id == format!("repo:{name}") {
            out.record("repo", id, data);
        } else {
            out.not_found("repo", id);
        }
    }

    fn refresh_text(&self, id: &str, kind: &str, out: &mut Out) {
        let rel = id.split_once(':').map(|(_, r)| r).unwrap_or("");
        let rec = if kind == "doc" {
            self.doc_record(rel)
        } else {
            let units = self.unit_set(&self.walk());
            Self::with_unit(self.file_record(rel), rel, units.as_ref())
        };
        match rec {
            Some(r) => out.record(kind, id, r),
            None => out.not_found(kind, id),
        }
    }

    fn refresh_workflow(&self, id: &str, out: &mut Out) {
        let rel = id.strip_prefix("workflow:").unwrap_or("");
        match std::fs::read_to_string(self.root.join(rel)) {
            Ok(text) => out.record("workflow", id, workflows::record(rel, &text)),
            Err(_) => out.not_found("workflow", id),
        }
    }

    fn refresh_named_action(&self, id: &str, out: &mut Out) {
        let name = id.strip_prefix("action-ref:").unwrap_or("");
        self.refresh_action_ref(name, id, out);
    }

    fn refresh_expo_app(&self, id: &str, out: &mut Out) {
        let dir = id.strip_prefix("expo-app:").unwrap_or("");
        let paths = self.walk();
        let found = self.expo_app_paths(&paths).into_iter().find(|rel| {
            let rec = expo::analyse(&self.root, rel, &paths);
            rec["path"].as_str() == Some(dir)
        });
        match found {
            Some(rel) => out.record("expo-app", id, expo::analyse(&self.root, rel, &paths)),
            None => out.not_found("expo-app", id),
        }
    }

    fn refresh_storybook(&self, id: &str, out: &mut Out) {
        let dir = id.strip_prefix("storybook:").unwrap_or("");
        let paths = self.walk();
        let found = self.storybook_paths(&paths).into_iter().find(|rel| {
            let rec = storybook::analyse(&self.root, rel, &paths);
            rec["path"].as_str() == Some(dir)
        });
        match found {
            Some(rel) => out.record("storybook", id, storybook::analyse(&self.root, rel, &paths)),
            None => out.not_found("storybook", id),
        }
    }

    fn refresh_js_workspace(&self, id: &str, out: &mut Out) {
        if id != "js-workspace:." || !self.js_workspace {
            out.not_found("js-workspace", id);
            return;
        }
        let paths = self.walk();
        let has_expo = !self.expo_apps.is_empty() && !self.expo_app_paths(&paths).is_empty();
        out.record(
            "js-workspace",
            id,
            js_workspace::record(&self.root, &paths, has_expo),
        );
    }

    fn refresh_dependency(&self, id: &str, out: &mut Out) {
        let name = id.rsplit(':').next().unwrap_or("");
        let found = self.cargo_metadata().ok().and_then(|meta| {
            deps::records(&self.root, &meta)
                .into_iter()
                .find(|r| r["name"].as_str() == Some(name))
        });
        match found {
            Some(rec) => out.record("dependency", id, rec),
            None => out.not_found("dependency", id),
        }
    }
}

impl Source for Workspace {
    fn name(&self) -> &str {
        "workspace"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        // Only the kinds this configuration produces.
        let mut kinds: Vec<&str> = KINDS.iter().copied().filter(|k| self.produces(k)).collect();
        kinds.extend(self.data.iter().map(|d| d.kind.as_str()));
        let refresh: Map<String, Value> = kinds
            .iter()
            .filter(|k| **k != "betterer")
            .map(|k| (k.to_string(), json!(["external_ids"])))
            .collect();
        json!({"refresh": refresh, "resync": kinds, "max_concurrency": 1})
    }

    async fn handle(&mut self, cmd: &Value, out: &mut Out) -> Result<(), String> {
        match cmd["command"].as_str() {
            Some("resync") => self.resync(cmd, out),
            Some("refresh") => self.refresh(cmd, out),
            other => Err(format!("unsupported command {other:?}")),
        }
    }
}

#[tokio::main]
async fn main() {
    match Workspace::from_env() {
        Ok(src) => run_stdio(src).await,
        Err(e) => {
            eprintln!("seikika-connector-workspace: {e}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod scope {
    use super::{KINDS, MOVED, Workspace};
    use seikika_connect::sdk::Source;
    use serde_json::json;

    /// The freeze (docs/design/workspace-debundling.md §3.1): this connector reports the checkout
    /// and the jig bench. A new reusable fact belongs in a tool a package carries, not here.
    #[test]
    fn the_record_kinds_are_frozen() {
        assert_eq!(
            KINDS,
            [
                "repo",
                "crate",
                "doc",
                "file",
                "betterer",
                "workflow",
                "action-ref",
                "dependency",
                "package-json",
                "js-workspace",
                "expo-app",
                "storybook",
            ],
            "a new record kind needs a reason in docs/design/workspace-debundling.md"
        );
    }

    #[test]
    fn a_moved_key_names_the_connector_that_reads_it_now() {
        for (key, to) in MOVED {
            let err = Workspace::from_config(&json!({"crates": false, *key: []}))
                .err()
                .unwrap_or_else(|| panic!("{key} was accepted"));
            assert!(err.contains(key) && err.contains(to), "{err}");
        }
    }

    #[test]
    fn capabilities_name_only_configured_kinds() {
        let ws = Workspace::from_config(&json!({
            "crates": false, "repo": true, "docs": ["*.md"],
            "data": [{"kind": "stage", "globs": ["stages/*.yaml"]}]}))
        .unwrap();
        let caps = ws.capabilities();
        assert_eq!(caps["resync"], json!(["repo", "doc", "stage"]));
        assert!(caps["refresh"]["stage"].is_array());
    }
}
