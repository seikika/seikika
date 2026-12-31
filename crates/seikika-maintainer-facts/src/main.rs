//! The `maintainer` connector (in-image, stdio): facts about Seikika's own repository that no
//! operator reads, for Seikika for Seikika's standards (docs/design/workspace-debundling.md §3.5).
//! It is not released: the `seikika-maintainer-facts` crate has `publish = false` and no `dist`
//! metadata, and sits outside `crates/seikika-connector-*`, so it is not one of the connectors we
//! ship and score. `cargo build` makes its `seikika-connector-maintainer` binary, found next to
//! `seikika` like any `builtin:` connector.
//!
//! - `connector` (`connectors` globs, usually `crates/seikika-connector-*/Cargo.toml`): one per
//!   first-party connector crate, with the protocol facts `maintainer-connector` thresholds
//!   (docs/design/connector-standards.md);
//! - `standard-package` (`standardPackages` globs): one per Seikika package manifest, with its
//!   name, version and public guide route;
//! - `json-schema` (`schemas` globs): one per JSON Schema document, with its dialect, id and
//!   whether a file listed in `schemaSources` names it (docs/design/schema-standards.md);
//! - `site-page` (`pages` globs): one per Starlight content page, with its title, sidebar reach,
//!   links and secret shapes (docs/design/site-standards.md). `siteDir` sets the project directory
//!   used to locate connector and package guides (default `site`); `pageReview` selects the pages
//!   writing assessments cover;
//! - `example` (`examples` globs): one per example or experiment write-up, with its links and the
//!   command that checks it (docs/design/example-standards.md);
//! - `skill` (`skills` globs): one per Agent Skills directory (`SKILL.md`), with spec frontmatter
//!   checks and the counts `maintainer-skill` thresholds (docs/design/skill-standards.md);
//! - `agent-doc` (`agentDocs` globs): one per `AGENTS.md` and the aliases harnesses still read
//!   (`CLAUDE.md`, `GEMINI.md`, `.cursorrules`, Copilot instructions, Cursor and Claude rule
//!   files), with link, command and size facts; `workflows` globs name the CI files a check
//!   command must appear in (docs/design/agents-md-standards.md);
//! - `plugin` (`plugins` globs): one per Agent Plugins `plugin.json`, with the 1.0.0 manifest and
//!   `mcp.json` facts `maintainer-plugin` thresholds (docs/design/plugin-standards.md);
//! - `doc-conventions` (`docs` globs): one per Markdown file, with this repository's design-doc
//!   conventions: a status banner (`hasStatus`), a Sources section (`hasSources`) and decision
//!   citations with no file in `docs/decisions/` (`missingDecisions`).
//!
//! `skill`, `agent-doc` and `plugin` are reusable; each leaves for a standalone tool a package
//! carries once a repository outside Seikika needs it (docs/design/workspace-debundling.md §3.3).
//!
//! `SEIKIKA_CONNECTOR_CONFIG`: `{"root"?: ".", "exclude"?: [glob], "lastChange"?: true,
//! "docs"?: [glob], "connectors"?: [glob], "standardPackages"?: [glob], "schemas"?: [glob],
//! "schemaSources"?: [path], "pages"?: [glob], "pageReview"?: path, "siteDir"?: "site",
//! "examples"?: [glob], "skills"?: [glob], "agentDocs"?: [glob], "workflows"?: [glob],
//! "plugins"?: [glob]}`.

mod agentsmd;
mod connectors;
mod conventions;
mod examples;
mod mise;
mod plugins;
mod site;
mod site_text;
mod skills;
mod specs;

use regex::Regex;
use seikika_connect::facts::{config, history};
use seikika_connect::files;
use seikika_connect::sdk::{Out, Source, run_stdio};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// The record kinds this connector emits.
const KINDS: &[&str] = &[
    "connector",
    "standard-package",
    "json-schema",
    "site-page",
    "example",
    "skill",
    "agent-doc",
    "plugin",
    "doc-conventions",
];

struct Maintainer {
    root: PathBuf,
    /// Paths never read, whatever globs match them.
    exclude: Vec<Regex>,
    /// Markdown files (`doc-conventions` records).
    docs: Vec<Regex>,
    /// Connector crate manifests (`connector` records), usually `crates/seikika-connector-*/Cargo.toml`.
    connectors: Vec<Regex>,
    /// Seikika package manifests (`standard-package` records).
    standard_packages: Vec<Regex>,
    /// JSON Schema documents (`json-schema` records), usually `schema/*.json`.
    schemas: Vec<Regex>,
    schema_sources: Vec<String>,
    /// Starlight content pages (`site-page` records).
    pages: Vec<Regex>,
    page_review: Option<site::PageReview>,
    site_dir: String,
    /// Example and experiment write-ups (`example` records).
    examples: Vec<Regex>,
    /// Agent skill files (`skill` records), usually `**/SKILL.md`.
    skills: Vec<Regex>,
    /// Agent instruction files (`agent-doc` records): `AGENTS.md` and harness aliases.
    agent_docs: Vec<Regex>,
    /// CI files an agent instruction file's check commands should appear in.
    workflows: Vec<Regex>,
    /// Agent plugin manifests (`plugin` records), usually `plugins/*/plugin.json`.
    plugins: Vec<Regex>,
}

/// The text of every file in `paths` that `globs` match, joined.
fn workflow_text(root: &Path, paths: &[String], globs: &[Regex]) -> String {
    let text = paths
        .iter()
        .filter(|p| config::matches(globs, p))
        .filter_map(|p| std::fs::read_to_string(root.join(p)).ok())
        .collect::<Vec<_>>();
    // CI that runs `mise run <task>` runs the task's commands (D01M94XJB5Q7H95Y1S8HVWW5G2P).
    mise::expand(root, &text.join("\n"))
}

impl Maintainer {
    fn from_env() -> Result<Self, String> {
        let cfg: Value = serde_json::from_str(
            &std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into()),
        )
        .map_err(|e| format!("SEIKIKA_CONNECTOR_CONFIG: {e}"))?;
        Self::from_config(&cfg)
    }

    fn from_config(cfg: &Value) -> Result<Self, String> {
        history::set_enabled(cfg["lastChange"].as_bool().unwrap_or(true));
        let schema_sources = match cfg.get("schemaSources") {
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|e| format!("schemaSources must be a list of file paths: {e}"))?,
            None => vec!["crates/seikika-model/src/schema.rs".to_owned()],
        };
        let root = PathBuf::from(cfg["root"].as_str().unwrap_or("."));
        let base = root.canonicalize().ok();
        let globs = |key: &str| config::globs(cfg, key, base.as_deref());
        Ok(Maintainer {
            exclude: globs("exclude")?,
            docs: globs("docs")?,
            connectors: globs("connectors")?,
            standard_packages: globs("standardPackages")?,
            schemas: globs("schemas")?,
            schema_sources,
            pages: globs("pages")?,
            page_review: cfg
                .get("pageReview")
                .map(|file| {
                    let file = file
                        .as_str()
                        .ok_or("pageReview must name a configuration file")?;
                    site::PageReview::load(&root, file)
                })
                .transpose()?,
            site_dir: cfg["siteDir"].as_str().unwrap_or("site").to_owned(),
            examples: globs("examples")?,
            skills: globs("skills")?,
            agent_docs: globs("agentDocs")?,
            workflows: globs("workflows")?,
            plugins: globs("plugins")?,
            root,
        })
    }

    /// Relative paths of every file under the root, less `exclude`.
    fn walk(&self) -> Vec<String> {
        let mut paths = files::walk(&self.root);
        paths.retain(|p| !Self::matches(&self.exclude, p));
        paths
    }

    fn matches(set: &[Regex], path: &str) -> bool {
        config::matches(set, path)
    }

    /// Whether this configuration produces `kind`.
    fn produces(&self, kind: &str) -> bool {
        let set = match kind {
            "connector" => &self.connectors,
            "standard-package" => &self.standard_packages,
            "json-schema" => &self.schemas,
            "site-page" => &self.pages,
            "example" => &self.examples,
            "skill" => &self.skills,
            "agent-doc" => &self.agent_docs,
            "plugin" => &self.plugins,
            "doc-conventions" => &self.docs,
            _ => return false,
        };
        !set.is_empty()
    }

    fn resync(&self, cmd: &Value, out: &mut Out) {
        let kinds: Vec<&str> = cmd["kinds"]
            .as_array()
            .map(|k| k.iter().filter_map(Value::as_str).collect())
            .unwrap_or_else(|| KINDS.to_vec());
        let paths = self.walk();
        self.emit_skills(&paths, &kinds, out);
        self.emit_connectors(&paths, &kinds, out);
        self.emit_agent_docs(&paths, &kinds, out);
        self.emit_plugins(&paths, &kinds, out);
        self.emit_standard_packages(&paths, &kinds, out);
        self.emit_schemas(&paths, &kinds, out);
        self.emit_examples(&paths, &kinds, out);
        self.emit_pages(&paths, &kinds, out);
        self.emit_conventions(&paths, &kinds, out);
    }

    fn refresh(&self, cmd: &Value, out: &mut Out) {
        let requested_kind = cmd["kind"].as_str();
        for id in cmd["external_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let kind = id.split(':').next().unwrap_or("record");
            if requested_kind.is_some_and(|k| k != kind) {
                out.not_found(requested_kind.unwrap_or(kind), id);
                continue;
            }
            match kind {
                "skill" => self.refresh_skill(id, out),
                "connector" => self.refresh_connector(id, out),
                "agent-doc" => self.refresh_agent_doc(id, out),
                "plugin" => self.refresh_plugin(id, out),
                "standard-package" => self.refresh_standard_package(id, out),
                "json-schema" => self.refresh_schema(id, out),
                "example" => self.refresh_example(id, out),
                "site-page" => self.refresh_page(id, out),
                "doc-conventions" => self.refresh_conventions(id, out),
                _ => out.not_found(kind, id),
            }
        }
    }

    fn standard_package_record(&self, rel: &str) -> Value {
        let text = std::fs::read_to_string(self.root.join(rel)).unwrap_or_default();
        let manifest: Value = serde_norway::from_str(&text).unwrap_or(Value::Null);
        let slug = Path::new(rel)
            .parent()
            .and_then(Path::file_name)
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        json!({
            "path": rel,
            "name": manifest["name"].as_str().unwrap_or_default(),
            "version": manifest["version"].as_str().unwrap_or_default(),
            "publicGuide": site::public_guide(&self.root, &self.site_dir, "packages", slug),
            "guideGaps": site::guide_gaps(&self.root, &self.site_dir, slug),
        })
    }

    fn emit_standard_packages(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.standard_packages.is_empty() || !kinds.contains(&"standard-package") {
            return;
        }
        for rel in paths
            .iter()
            .filter(|p| Self::matches(&self.standard_packages, p))
        {
            out.record(
                "standard-package",
                &format!("standard-package:{rel}"),
                self.standard_package_record(rel),
            );
        }
        out.snapshot_complete("standard-package");
    }

    fn refresh_standard_package(&self, id: &str, out: &mut Out) {
        let rel = id.strip_prefix("standard-package:").unwrap_or("");
        if Self::matches(&self.standard_packages, rel) && self.root.join(rel).is_file() {
            out.record("standard-package", id, self.standard_package_record(rel));
        } else {
            out.not_found("standard-package", id);
        }
    }

    fn emit_conventions(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.docs.is_empty() || !kinds.contains(&"doc-conventions") {
            return;
        }
        let known = conventions::known_decisions(&self.root);
        for rel in paths.iter().filter(|p| Self::matches(&self.docs, p)) {
            if let Some(record) = conventions::record(&self.root, rel, &known) {
                out.record("doc-conventions", &format!("doc-conventions:{rel}"), record);
            }
        }
        out.snapshot_complete("doc-conventions");
    }

    fn refresh_conventions(&self, id: &str, out: &mut Out) {
        let rel = id.strip_prefix("doc-conventions:").unwrap_or("");
        let known = conventions::known_decisions(&self.root);
        match Self::matches(&self.docs, rel)
            .then(|| conventions::record(&self.root, rel, &known))
            .flatten()
        {
            Some(record) => out.record("doc-conventions", id, record),
            None => out.not_found("doc-conventions", id),
        }
    }

    fn skill_record(&self, rel: &str) -> Value {
        let mut rec = skills::analyse(&self.root, rel);
        if let Some(obj) = rec.as_object_mut() {
            obj.insert(
                "lastChange".into(),
                json!(history::last_change(&self.root, rel)),
            );
        }
        rec
    }

    fn connector_record(&self, rel: &str) -> Value {
        let mut rec = connectors::analyse(&self.root, rel, &self.site_dir);
        if let Some(obj) = rec.as_object_mut() {
            obj.insert(
                "lastChange".into(),
                json!(history::last_change(&self.root, rel)),
            );
        }
        rec
    }

    fn emit_connectors(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.connectors.is_empty() || !kinds.contains(&"connector") {
            return;
        }
        for rel in paths.iter().filter(|p| Self::matches(&self.connectors, p)) {
            let rec = self.connector_record(rel);
            let dir = rec["dir"].as_str().unwrap_or(rel).to_owned();
            out.record("connector", &format!("connector:{dir}"), rec);
        }
        out.snapshot_complete("connector");
    }

    fn emit_examples(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.examples.is_empty() || !kinds.contains(&"example") {
            return;
        }
        let decisions = conventions::known_decisions(&self.root);
        for rel in paths.iter().filter(|p| Self::matches(&self.examples, p)) {
            out.record(
                "example",
                &format!("example:{rel}"),
                examples::analyse(&self.root, rel, &decisions),
            );
        }
        out.snapshot_complete("example");
    }

    fn emit_pages(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.pages.is_empty() || !kinds.contains(&"site-page") {
            return;
        }
        for rel in paths.iter().filter(|p| Self::matches(&self.pages, p)) {
            out.record(
                "site-page",
                &format!("site-page:{rel}"),
                site::analyse(&self.root, rel, self.page_review.as_ref()),
            );
        }
        out.snapshot_complete("site-page");
    }

    fn emit_schemas(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.schemas.is_empty() || !kinds.contains(&"json-schema") {
            return;
        }
        for rel in paths.iter().filter(|p| Self::matches(&self.schemas, p)) {
            out.record(
                "json-schema",
                &format!("json-schema:{rel}"),
                specs::analyse(&self.root, rel, &self.schema_sources),
            );
        }
        out.snapshot_complete("json-schema");
    }

    fn emit_agent_docs(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.agent_docs.is_empty() || !kinds.contains(&"agent-doc") {
            return;
        }
        let workflows = workflow_text(&self.root, paths, &self.workflows);
        for rel in paths.iter().filter(|p| Self::matches(&self.agent_docs, p)) {
            out.record(
                "agent-doc",
                &format!("agent-doc:{rel}"),
                agentsmd::analyse(&self.root, rel, &workflows),
            );
        }
        out.snapshot_complete("agent-doc");
    }

    fn emit_plugins(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.plugins.is_empty() || !kinds.contains(&"plugin") {
            return;
        }
        for rel in paths.iter().filter(|p| Self::matches(&self.plugins, p)) {
            let rec = plugins::analyse(&self.root, rel);
            let dir = rec["dir"].as_str().unwrap_or(rel).to_owned();
            out.record("plugin", &format!("plugin:{dir}"), rec);
        }
        out.snapshot_complete("plugin");
    }

    fn emit_skills(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if self.skills.is_empty() || !kinds.contains(&"skill") {
            return;
        }
        for rel in paths.iter().filter(|p| Self::matches(&self.skills, p)) {
            let rec = self.skill_record(rel);
            let dir = rec["dir"].as_str().unwrap_or(rel).to_owned();
            out.record("skill", &format!("skill:{dir}"), rec);
        }
        out.snapshot_complete("skill");
    }

    fn refresh_page(&self, id: &str, out: &mut Out) {
        let rel = id.strip_prefix("site-page:").unwrap_or("");
        if Self::matches(&self.pages, rel) && self.root.join(rel).is_file() {
            out.record(
                "site-page",
                id,
                site::analyse(&self.root, rel, self.page_review.as_ref()),
            );
        } else {
            out.not_found("site-page", id);
        }
    }

    fn refresh_example(&self, id: &str, out: &mut Out) {
        let rel = id.strip_prefix("example:").unwrap_or("");
        if Self::matches(&self.examples, rel) && self.root.join(rel).is_file() {
            let decisions = conventions::known_decisions(&self.root);
            out.record(
                "example",
                id,
                examples::analyse(&self.root, rel, &decisions),
            );
        } else {
            out.not_found("example", id);
        }
    }

    fn refresh_schema(&self, id: &str, out: &mut Out) {
        let rel = id.strip_prefix("json-schema:").unwrap_or("");
        if Self::matches(&self.schemas, rel) && self.root.join(rel).is_file() {
            out.record(
                "json-schema",
                id,
                specs::analyse(&self.root, rel, &self.schema_sources),
            );
        } else {
            out.not_found("json-schema", id);
        }
    }

    fn refresh_agent_doc(&self, id: &str, out: &mut Out) {
        let rel = id.strip_prefix("agent-doc:").unwrap_or("");
        if Self::matches(&self.agent_docs, rel) && self.root.join(rel).is_file() {
            let paths = self.walk();
            let workflows = workflow_text(&self.root, &paths, &self.workflows);
            out.record(
                "agent-doc",
                id,
                agentsmd::analyse(&self.root, rel, &workflows),
            );
        } else {
            out.not_found("agent-doc", id);
        }
    }

    fn refresh_plugin(&self, id: &str, out: &mut Out) {
        let dir = id.strip_prefix("plugin:").unwrap_or("");
        let rel = format!("{dir}/plugin.json");
        if Self::matches(&self.plugins, &rel) && self.root.join(&rel).is_file() {
            out.record("plugin", id, plugins::analyse(&self.root, &rel));
        } else {
            out.not_found("plugin", id);
        }
    }

    fn refresh_connector(&self, id: &str, out: &mut Out) {
        let dir = id.strip_prefix("connector:").unwrap_or("");
        let rel = format!("{dir}/Cargo.toml");
        if Self::matches(&self.connectors, &rel) && self.root.join(&rel).is_file() {
            out.record("connector", id, self.connector_record(&rel));
        } else {
            out.not_found("connector", id);
        }
    }

    fn refresh_skill(&self, id: &str, out: &mut Out) {
        let dir = id.strip_prefix("skill:").unwrap_or("");
        let rel = format!("{dir}/SKILL.md");
        if Self::matches(&self.skills, &rel) && self.root.join(&rel).is_file() {
            out.record("skill", id, self.skill_record(&rel));
        } else {
            out.not_found("skill", id);
        }
    }
}

impl Source for Maintainer {
    fn name(&self) -> &str {
        "maintainer"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        let kinds: Vec<&str> = KINDS.iter().copied().filter(|k| self.produces(k)).collect();
        let refresh: Map<String, Value> = kinds
            .iter()
            .map(|k| (k.to_string(), json!(["external_ids"])))
            .collect();
        json!({"refresh": refresh, "resync": kinds, "max_concurrency": 1})
    }

    async fn handle(&mut self, cmd: &Value, out: &mut Out) -> Result<(), String> {
        match cmd["command"].as_str() {
            Some("resync") => self.resync(cmd, out),
            Some("refresh") => self.refresh(cmd, out),
            other => return Err(format!("unsupported command {other:?}")),
        }
        Ok(())
    }
}

#[tokio::main]
async fn main() {
    match Maintainer::from_env() {
        Ok(src) => run_stdio(src).await,
        Err(e) => {
            eprintln!("seikika-connector-maintainer: {e}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Maintainer;
    use seikika_connect::sdk::Source;
    use serde_json::json;

    #[test]
    fn capabilities_name_only_configured_kinds() {
        let src = Maintainer::from_config(&json!({
            "docs": ["docs/**/*.md"], "skills": ["**/SKILL.md"]}))
        .unwrap();
        assert_eq!(
            src.capabilities()["resync"],
            json!(["skill", "doc-conventions"])
        );
    }

    #[test]
    fn a_standard_package_reports_its_name_and_version() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("packages/files")).unwrap();
        std::fs::write(
            dir.path().join("packages/files/seikika-package.yaml"),
            "name: files\nversion: 0.2.0\n",
        )
        .unwrap();
        let src = Maintainer::from_config(&json!({
            "root": dir.path(), "standardPackages": ["packages/*/seikika-package.yaml"]}))
        .unwrap();
        let rec = src.standard_package_record("packages/files/seikika-package.yaml");
        assert_eq!(rec["name"], "files");
        assert_eq!(rec["version"], "0.2.0");
        assert!(rec["publicGuide"].is_null());
    }
}
