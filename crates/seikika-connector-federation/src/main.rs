//! The `federation` connector (in-image, stdio): how a parent portal finds and reads the child
//! portals it federates (docs/design/federated-actions.md §5), in one of three ways:
//!
//! - `portals` globs, usually `*/.seikika/seikika.yaml`: one `portal` record per child portal found
//!   in a checkout, with the actions it declares and how to reach it;
//! - `git` (`[{key, url, branch}]`, written by `federation.children`): each repository is cloned
//!   into `<root>/<key>`, kept at its branch, and read as one `portal` record ([`clones`]);
//! - `githubOrg` (`{organization, publicOnly?, workflows?, reports?}`): `federated-repo` records,
//!   repository basics from each visible GitHub default branch through the API, without a
//!   checkout, and with `workflows`, `federated-workflow` records audited offline by zizmor.
//!
//! Only the `githubOrg` mode uses the network; `git` runs `git`. It was part of the workspace
//! connector until docs/design/workspace-debundling.md moved it here.
//!
//! `SEIKIKA_CONNECTOR_CONFIG`: `{"root"?: ".", "exclude"?: [glob], "portals"?: [glob],
//! "git"?: [{key, url, branch}], "githubOrg"?: {organization, publicOnly?, workflows?, reports?}}`.

mod clones;
mod github_org;
mod org_workflows;
mod portal_report;
mod portals;

use regex::Regex;
use seikika_connect::facts::config;
use seikika_connect::files;
use seikika_connect::sdk::{Out, Source, run_stdio};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// The record kind for a child portal.
const PORTAL: &str = "portal";

struct Federation {
    root: PathBuf,
    /// Paths never read, whatever globs match them.
    exclude: Vec<Regex>,
    /// Child portal manifests (`portal` records), e.g. `*/.seikika/seikika.yaml`.
    portals: Vec<Regex>,
    /// Child portals by git repository, cloned under `root` (`clones`).
    git: Vec<clones::Source>,
    github_org: Option<github_org::Config>,
}

impl Federation {
    fn from_env() -> Result<Self, String> {
        let cfg: Value = serde_json::from_str(
            &std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into()),
        )
        .map_err(|e| format!("SEIKIKA_CONNECTOR_CONFIG: {e}"))?;
        Self::from_config(&cfg)
    }

    fn from_config(cfg: &Value) -> Result<Self, String> {
        let root = PathBuf::from(cfg["root"].as_str().unwrap_or("."));
        let base = root.canonicalize().ok();
        let globs = |key: &str| config::globs(cfg, key, base.as_deref());
        Ok(Federation {
            root,
            exclude: globs("exclude")?,
            portals: globs("portals")?,
            git: clones::sources(cfg),
            github_org: github_org::Config::from_value(&cfg["githubOrg"])?,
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

    fn resync(&self, cmd: &Value, out: &mut Out) {
        let wanted = cmd["kinds"]
            .as_array()
            .is_none_or(|k| k.iter().any(|k| k == PORTAL));
        if wanted {
            let paths = if self.git.is_empty() {
                self.walk()
            } else {
                Vec::new()
            };
            self.emit_portals(&paths, &[PORTAL], out);
        }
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
            match requested_kind {
                Some(k) if k != kind => out.not_found(k, id),
                _ if kind == PORTAL => self.refresh_portal(id, out),
                _ => out.not_found(kind, id),
            }
        }
    }

    /// Whether the settings name children to read. A `git` list needs no `portals` globs.
    fn reads_portals(&self) -> bool {
        !self.portals.is_empty() || !self.git.is_empty()
    }

    fn emit_portals(&self, paths: &[String], kinds: &[&str], out: &mut Out) {
        if !self.reads_portals() || !kinds.contains(&"portal") {
            return;
        }
        if !self.git.is_empty() {
            let found: Vec<(String, Value)> = self
                .git
                .iter()
                .map(|s| (clones::manifest(s), self.cloned_portal(s)))
                .collect();
            for (rel, rec) in portals::flag_duplicates(found) {
                out.record("portal", &portals::id(&rel), rec);
            }
            out.snapshot_complete("portal");
            return;
        }
        let found: Vec<(&String, Value)> = paths
            .iter()
            .filter(|p| Self::matches(&self.portals, p))
            .map(|rel| (rel, self.local_portal(rel)))
            .collect();
        for (rel, rec) in portals::flag_duplicates(found) {
            out.record("portal", &portals::id(rel), rec);
        }
        out.snapshot_complete("portal");
    }

    /// A child by git repository, read at the tip of its branch.
    fn cloned_portal(&self, s: &clones::Source) -> Value {
        let rel = clones::manifest(s);
        match clones::sync(&self.root, s) {
            Err(e) => clones::broken(&self.root, s, e),
            Ok(_) if !self.root.join(&rel).is_file() => clones::broken(
                &self.root,
                s,
                format!("{} has no .seikika/seikika.yaml on {}", s.url, s.branch),
            ),
            Ok(commit) => {
                let mut rec = portals::analyse(&self.root, &rel);
                rec["git"] = clones::origin(s, &commit);
                portal_report::attach(
                    &mut rec,
                    portal_report::committed(&self.root.join(&s.key), &commit),
                );
                rec
            }
        }
    }

    fn local_portal(&self, rel: &str) -> Value {
        let mut record = portals::analyse(&self.root, rel);
        let manifest = self.root.join(rel);
        if let Some(directory) = manifest.parent() {
            portal_report::attach(&mut record, portal_report::local(&self.root, directory));
        }
        record
    }

    fn refresh_portal(&self, id: &str, out: &mut Out) {
        let rel = id.strip_prefix("portal:").unwrap_or("");
        if let Some(s) = self.git.iter().find(|s| clones::manifest(s) == rel) {
            out.record("portal", id, self.cloned_portal(s));
            return;
        }
        if Self::matches(&self.portals, rel) && self.root.join(rel).is_file() {
            out.record("portal", id, self.local_portal(rel));
        } else {
            out.not_found("portal", id);
        }
    }
}

impl Source for Federation {
    fn name(&self) -> &str {
        "federation"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        let mut kinds = Vec::new();
        if let Some(config) = &self.github_org {
            kinds.push(github_org::KIND);
            if config.workflows {
                kinds.push(github_org::WORKFLOW_KIND);
            }
        } else if self.reads_portals() {
            kinds.push(PORTAL);
        }
        let refresh: Map<String, Value> = kinds
            .iter()
            .map(|kind| (kind.to_string(), json!(["external_ids"])))
            .collect();
        json!({"refresh": refresh, "resync": kinds, "max_concurrency": 1})
    }

    async fn handle(&mut self, cmd: &Value, out: &mut Out) -> Result<(), String> {
        if let Some(config) = &self.github_org {
            return federated_repositories(config, cmd, out).await;
        }
        match cmd["command"].as_str() {
            Some("resync") => self.resync(cmd, out),
            Some("refresh") => self.refresh(cmd, out),
            other => return Err(format!("unsupported command {other:?}")),
        }
        Ok(())
    }
}

async fn federated_repositories(
    config: &github_org::Config,
    cmd: &Value,
    out: &mut Out,
) -> Result<(), String> {
    let kind = github_org::KIND;
    let workflow = github_org::WORKFLOW_KIND;
    let requested = |kind: &str| {
        cmd["kinds"]
            .as_array()
            .is_none_or(|kinds| kinds.iter().any(|k| k == kind))
    };
    match cmd["command"].as_str() {
        Some("resync") => {
            let kinds: Vec<_> = [kind, workflow]
                .into_iter()
                .filter(|kind| requested(kind) && (*kind != workflow || config.workflows))
                .collect();
            if kinds.is_empty() {
                return Ok(());
            }
            for (id, (kind, record)) in organization_rows(config.scan().await?) {
                if kinds.contains(&kind) {
                    out.record(kind, &id, record);
                }
            }
            for kind in kinds {
                out.snapshot_complete(kind);
            }
        }
        Some("refresh") => return refresh_federated_repositories(config, cmd, out).await,
        other => return Err(format!("unsupported command {other:?}")),
    }
    Ok(())
}

async fn refresh_federated_repositories(
    config: &github_org::Config,
    cmd: &Value,
    out: &mut Out,
) -> Result<(), String> {
    let kind = github_org::KIND;
    let workflow = github_org::WORKFLOW_KIND;
    let requested_kind = cmd["kind"].as_str();
    let ids: BTreeSet<_> = cmd["external_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut records = if ids.iter().any(|id| {
        id.split_once(':').is_some_and(|(prefix, _)| {
            requested_kind.is_none_or(|k| k == prefix)
                && (prefix == kind || config.workflows && prefix == workflow)
        })
    }) {
        organization_rows(config.scan().await?)
    } else {
        BTreeMap::new()
    };
    for id in ids {
        match records.remove(id) {
            Some((k, record)) if requested_kind.is_none_or(|requested| requested == k) => {
                out.record(k, id, record);
            }
            _ => {
                let fallback = if id.starts_with("federated-workflow:") {
                    workflow
                } else {
                    kind
                };
                out.not_found(requested_kind.unwrap_or(fallback), id);
            }
        }
    }
    Ok(())
}

fn organization_rows(
    repositories: BTreeMap<String, Value>,
) -> BTreeMap<String, (&'static str, Value)> {
    let kind = github_org::KIND;
    let workflow = github_org::WORKFLOW_KIND;
    let mut rows = BTreeMap::new();
    for (name, mut record) in repositories {
        if let Some(Value::Array(workflows)) =
            record.as_object_mut().and_then(|o| o.remove("workflows"))
        {
            for entry in workflows {
                if let Some(id) = entry["id"]
                    .as_str()
                    .and_then(|id| id.strip_prefix("workflow:"))
                {
                    rows.insert(format!("{workflow}:{id}"), (workflow, entry));
                }
            }
        }
        rows.insert(format!("{kind}:{name}"), (kind, record));
    }
    rows
}

#[tokio::main]
async fn main() {
    match Federation::from_env() {
        Ok(src) => run_stdio(src).await,
        Err(e) => {
            eprintln!("seikika-connector-federation: {e}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Federation;
    use seikika_connect::sdk::Source;
    use serde_json::json;

    #[test]
    fn capabilities_follow_the_mode() {
        let local =
            Federation::from_config(&json!({"portals": ["*/.seikika/seikika.yaml"]})).unwrap();
        assert_eq!(local.capabilities()["resync"], json!(["portal"]));
        let git = json!({"git": [{"key": "alpha", "url": "https://git.example/alpha"}]});
        let git = Federation::from_config(&git).unwrap();
        assert_eq!(git.capabilities()["resync"], json!(["portal"]));
        let none = Federation::from_config(&json!({})).unwrap();
        assert_eq!(none.capabilities()["resync"], json!([]));
        let org = Federation::from_config(
            &json!({"githubOrg": {"organization": "acme", "workflows": true}}),
        )
        .unwrap();
        assert_eq!(
            org.capabilities()["resync"],
            json!(["federated-repo", "federated-workflow"])
        );
    }

    #[test]
    fn local_children_are_found_by_glob() {
        let dir = tempfile::tempdir().unwrap();
        let child = dir.path().join("alpha/.seikika");
        std::fs::create_dir_all(&child).unwrap();
        std::fs::write(
            child.join("seikika.yaml"),
            "apiVersion: seikika.com/v1alpha1\nportal: {name: alpha, owner: group:a, seikika: \"0.1\"}\n",
        )
        .unwrap();
        let fed = Federation::from_config(&json!({
            "root": dir.path(), "portals": ["*/.seikika/seikika.yaml"]}))
        .unwrap();
        let paths = fed.walk();
        assert_eq!(paths, ["alpha/.seikika/seikika.yaml"]);
        let record = fed.local_portal(&paths[0]);
        assert_eq!(record["name"], "alpha");
    }
}
