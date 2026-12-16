//! Bind a consumer-owned plan to a portal before dispatch. Only explicitly selected
//! commands use this path. Action verification and unrelated live reads stay fresh.
use seikika_connect::evidence::{Source, digest};
use seikika_model::Manifest;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Mixed,
    Only,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    format: String,
    portal: String,
    mode: Mode,
    checkout: Option<String>,
    sources: Vec<Source>,
}

#[derive(Default)]
pub(crate) struct Plan {
    document: Option<Document>,
    directory: PathBuf,
    sha256: String,
}

type Rows = BTreeMap<String, Vec<Value>>;

impl Plan {
    pub(crate) fn read(path: Option<&Path>) -> Result<Self, String> {
        let pin = std::env::var_os("SEIKIKA_EVIDENCE_SHA256");
        let Some(path) = path else {
            if pin.is_some() {
                return Err("evidence digest requires an evidence plan".into());
            }
            return Ok(Self::default());
        };
        const LIMIT: u64 = 4 * 1024 * 1024;
        if !path.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
            return Err(format!(
                "evidence plan {} must be a regular file",
                path.display()
            ));
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|e| format!("evidence plan {}: {e}", path.display()))?;
        if bytes.len() as u64 > LIMIT {
            return Err("evidence plan exceeds 4 MiB".into());
        }
        let sha256 = digest(&bytes);
        if pin.is_some_and(|p| p.to_str() != Some(&sha256)) {
            return Err("evidence plan digest mismatch".into());
        }
        let document: Document =
            serde_json::from_slice(&bytes).map_err(|e| format!("invalid evidence plan: {e}"))?;
        if document.format != "seikika-evidence-plan/v1" {
            return Err("expected seikika-evidence-plan/v1".into());
        }
        Ok(Self {
            document: Some(document),
            directory: path.parent().unwrap_or(Path::new(".")).into(),
            sha256,
        })
    }

    pub(crate) fn only(&self) -> bool {
        self.document.as_ref().is_some_and(|d| d.mode == Mode::Only)
    }

    /// A checkout pin binds live collection to the same component directory as
    /// `report --tree`. Keep relative plan and part paths in the caller's context.
    pub(super) fn pinned_directory(&self, portal: &Path) -> Result<Option<PathBuf>, String> {
        if self.document.as_ref().is_none_or(|d| d.checkout.is_none()) {
            return Ok(None);
        }
        let mut directory = portal
            .canonicalize()
            .map_err(|e| format!("checkout {}: {e}", portal.display()))?;
        if directory.ends_with(".seikika") {
            directory.pop();
        }
        Ok(Some(directory))
    }

    pub(crate) fn annotate(&self, doc: &mut Value, manifest: &Manifest) {
        if self.document.is_some() {
            doc["evidence"] = json!({
                "mode":if self.only() {"only"} else {"mixed"},
                "planSha256": self.sha256,
                "manifestSha256": serde_json::to_vec(manifest).ok().map(|bytes|digest(&bytes))
            });
        }
    }

    pub(crate) fn contains(&self, component: &str, connector: &str) -> bool {
        self.document.as_ref().is_some_and(|d| {
            d.sources
                .iter()
                .any(|s| s.component == component && s.connector == connector)
        })
    }

    /// Check every scope before collecting even the first child. A typo must never
    /// turn a required import into an implicit live run.
    pub(super) fn prepare<'a>(
        &self,
        root: &Path,
        nodes: impl IntoIterator<Item = (&'a str, &'a Manifest)>,
        skip: &[String],
        pruned: &[String],
    ) -> Result<BTreeMap<String, Rows>, String> {
        let Some(d) = &self.document else {
            return Ok(BTreeMap::new());
        };
        let nodes = nodes.into_iter().collect::<BTreeMap<_, _>>();
        if nodes.get(".").is_none_or(|m| m.portal.name != d.portal) {
            return Err("evidence plan targets a different portal".into());
        }
        if let Some(rev) = &d.checkout {
            check_revision(root, rev)?;
        }
        if d.sources.is_empty() && !self.only() {
            return Err("mixed evidence plan requires a source".into());
        }
        let mut selected = BTreeSet::new();
        let mut batches = BTreeMap::<String, Rows>::new();
        let now = seikika_connect::hub::now();
        for source in &d.sources {
            let component = &source.component;
            let name = &source.connector;
            let m = nodes
                .get(component.as_str())
                .ok_or_else(|| format!("unknown evidence component {component}"))?;
            let c = m
                .connectors
                .iter()
                .find(|c| &c.name == name)
                .ok_or_else(|| format!("{component}: unknown evidence connector {name}"))?;
            if !selected.insert((component, name)) {
                return Err(format!("{component}: duplicate evidence connector {name}"));
            }
            if skip.contains(name) {
                return Err(format!(
                    "{component}: cannot skip required evidence connector {name}"
                ));
            }
            if pruned.contains(name) {
                continue;
            }
            let started = Instant::now();
            let records = source.read(&self.directory, &c.records, now).map_err(|e| {
                trace(name, "rejected", "required snapshot invalid", started, 0);
                format!("{component}: evidence for {name}: {e}")
            })?;
            super::timing(&format!("connector {name}"), started, " (reused)");
            trace(name, "reused", "pinned snapshot", started, records.len());
            batches
                .entry(component.clone())
                .or_default()
                .insert(name.clone(), records);
        }
        if self.only() {
            for (key, m) in nodes {
                self.check_only(key, m, skip, pruned)?;
            }
        }
        Ok(batches)
    }

    fn check_only(
        &self,
        key: &str,
        m: &Manifest,
        skip: &[String],
        pruned: &[String],
    ) -> Result<(), String> {
        let missing: Vec<_> = m
            .connectors
            .iter()
            .filter(|c| {
                !skip.contains(&c.name) && !pruned.contains(&c.name) && !self.contains(key, &c.name)
            })
            .map(|c| c.name.as_str())
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "{key}: missing required evidence for {}",
                missing.join(", ")
            ));
        }
        if m.federation
            .iter()
            .flat_map(|f| f.report_sources.values())
            .any(|s| {
                s.url.is_some()
                    || s.git.is_some()
                    || !s.command.is_empty()
                    || s.path.is_none()
                    || s.digest.is_none()
            })
        {
            return Err(format!(
                "{key}: evidence-only publication requires pinned local report sources"
            ));
        }
        Ok(())
    }
}

fn check_revision(root: &Path, revision: &str) -> Result<(), String> {
    // A redirected worktree or index could validate a different repository than
    // the files read by the connectors, including their own Git subprocesses.
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
    ] {
        if std::env::var_os(name).is_some() {
            return Err(format!("unset {name} to verify the pinned checkout"));
        }
    }
    let git = |args: &[&str]| {
        Command::new("git")
            .current_dir(root)
            .arg("--no-optional-locks")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| o.stdout)
    };
    if revision.is_empty()
        || git(&["rev-parse", "--verify", "HEAD"])
            .is_none_or(|v| String::from_utf8_lossy(&v).trim() != revision)
        || git(&["status", "--porcelain", "--untracked-files=all"]).is_none_or(|v| !v.is_empty())
    {
        return Err("evidence requires a clean checkout at the pinned revision".into());
    }
    Ok(())
}

pub(super) fn trace(name: &str, outcome: &str, reason: &str, started: Instant, count: usize) {
    if std::env::var("SEIKIKA_EVIDENCE_TRACE").as_deref() == Ok("1") {
        eprintln!(
            "{}",
            json!({"event":"acquisition","connector":name,"outcome":outcome,
            "reason":reason,"elapsedMs":started.elapsed().as_millis(),"records":count})
        );
    }
}
