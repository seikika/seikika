//! Read-only upgrade of the retired checkout configuration to ordinary NDJSON jobs.
//! Only fixed tool names are eligible. No user field can supply a program or flags.
use super::{Job, NdjsonRecord, Runner, Sink, Source};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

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

/// Diagnose roots that leave the checkout the connector was launched within.
fn outside_checkout(root: &Path) -> Option<String> {
    let cwd = std::env::current_dir().ok()?.canonicalize().ok()?;
    let resolved = root.canonicalize().ok()?;
    if resolved.starts_with(&cwd) {
        return None;
    }
    let git = std::process::Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(&cwd)
        .output()
        .ok()?;
    if !git.status.success() {
        return None;
    }
    let git_root = String::from_utf8(git.stdout).ok()?;
    let checkout = Path::new(git_root.trim_end_matches(['\n', '\r']))
        .canonicalize()
        .ok()?;
    (!resolved.starts_with(&checkout)).then(|| {
        format!(
            "workspace root {} resolves to {}, outside Git checkout {}. Relative roots use the working directory {}.",
            root.display(), resolved.display(), checkout.display(), cwd.display()
        )
    })
}

/// Preserve source identity, capability order and the historically advertised refresh set.
pub(super) fn expand(cfg: &Value) -> Result<Runner, String> {
    if cfg.get("jobs").is_some() {
        return Err("use separate runner declarations for legacy sources and command jobs".into());
    }
    moved_keys(cfg)?;
    if let Some(warning) = outside_checkout(Path::new(cfg["root"].as_str().unwrap_or("."))) {
        eprintln!("seikika-connector-runner: warning: {warning}");
    }
    let jobs = Runner::parse_jobs(&jobs_for(cfg)?)?;
    let mut runner = Runner {
        name: "workspace".into(),
        root: ".".into(),
        jobs,
        legacy: None,
    };
    let mut caps = runner.capabilities();
    caps["resync"]
        .as_array_mut()
        .unwrap()
        .sort_by_key(|v| KINDS.iter().position(|k| v == k).unwrap_or(KINDS.len()));
    caps["refresh"].as_object_mut().unwrap().remove("betterer");
    runner.legacy = Some(Checkout {
        capabilities: caps,
        combined_cargo: (cfg["dependencies"] == true).then(|| {
            vec![
                "seikika-facts".into(),
                "cargo".into(),
                "--json".into(),
                json!({"root":cfg["root"],"lastChange":cfg["lastChange"],"dependencies":true})
                    .to_string(),
            ]
        }),
    });
    Ok(runner)
}

fn jobs_for(cfg: &Value) -> Result<Value, String> {
    let mut jobs = Vec::new();
    let mut add = |tool: &str, kinds: Vec<&str>, options: Value| {
        if !kinds.is_empty() {
            jobs.push(json!({"name":kinds[0],"kinds":kinds,"command":["seikika-facts",tool,"--json"],"jsonArg":options}));
        }
    };
    let has = |key: &str| cfg[key].as_array().is_some_and(|a| !a.is_empty());
    if cfg["crates"].as_bool().unwrap_or(true) {
        add(
            "cargo",
            vec!["crate"],
            json!({"root":cfg["root"],"lastChange":cfg["lastChange"]}),
        );
    }
    let mut files = vec![];
    if cfg["repo"] == true {
        files.push("repo");
    }
    if has("docs") {
        files.push("doc");
    }
    if has("files") {
        files.push("file");
    }
    add("files", files, cfg.clone());
    if has("workflows") {
        add(
            "legacy-workflows",
            vec!["workflow", "action-ref"],
            cfg.clone(),
        );
    }
    if has("betterer") {
        add("legacy-betterer", vec!["betterer"], cfg.clone());
    }
    let data = cfg["data"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, d)| {
            d["kind"]
                .as_str()
                .ok_or_else(|| format!("data[{i}].kind must be a string"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    add("data", data, cfg.clone());
    if cfg["dependencies"] == true {
        add(
            "cargo",
            vec!["dependency"],
            json!({"root":cfg["root"],"crates":false,"dependencies":true}),
        );
    }
    if has("packages") {
        add("npm", vec!["package-json"], cfg.clone());
    }
    if has("expoApps") {
        add("legacy-expo", vec!["expo-app"], cfg.clone());
    }
    if has("storybooks") {
        add("legacy-storybook", vec!["storybook"], cfg.clone());
    }
    if cfg["jsWorkspace"] == true {
        add("legacy-expo", vec!["js-workspace"], cfg.clone());
    }
    Ok(json!({"jobs":jobs}))
}

pub(super) struct Checkout {
    pub(super) capabilities: Value,
    combined_cargo: Option<Vec<String>>,
}

/// Keep later projections in this command only. Key them by the fixed tool,
/// since an unrelated data job may use any of the same record kinds.
#[derive(Default)]
pub(super) struct Batch {
    pending: BTreeMap<String, Vec<NdjsonRecord>>,
}

impl Batch {
    async fn records(
        &mut self,
        runner: &Runner,
        job: &Job,
        out: Option<&mut Sink<'_>>,
    ) -> Result<Vec<NdjsonRecord>, String> {
        let tool = job.command[1].as_str();
        if let Some(records) = self.pending.remove(tool) {
            return Ok(records);
        }
        let combined = runner
            .legacy
            .as_ref()
            .and_then(|checkout| checkout.combined_cargo.as_deref());
        let (command, later) = match (tool, job.name.as_str(), combined) {
            ("cargo", "crate", Some(both))
                if out.as_ref().is_none_or(|s| s.wanted_kind("dependency")) =>
            {
                (both, "dependency")
            }
            ("legacy-expo", "expo-app", _) => (job.command.as_slice(), "js-workspace"),
            _ => return runner.read_records(job, &job.command, out).await,
        };
        let mut records = runner.read_records(job, command, out).await?;
        let deferred = records.extract_if(.., |r| r.kind == later).collect();
        self.pending.insert(tool.to_owned(), deferred);
        Ok(records)
    }

    pub(super) async fn emit(
        &mut self,
        runner: &Runner,
        job: &Job,
        out: &mut Sink<'_>,
    ) -> Result<(), String> {
        let records = self.records(runner, job, Some(out)).await?;
        let mut by_kind = BTreeMap::<String, Vec<NdjsonRecord>>::new();
        for record in records {
            by_kind.entry(record.kind.clone()).or_default().push(record);
        }
        for kind in &job.kinds {
            for record in by_kind.remove(kind).into_iter().flatten() {
                out.record_at(kind, &record.id, record.data, record.observed_at);
            }
            if out.ids.is_none() {
                out.snapshot_complete(kind);
            }
        }
        Ok(())
    }
}

pub(super) async fn export() -> Result<(), String> {
    let cfg: Value = serde_json::from_reader(std::io::stdin().lock()).map_err(|e| e.to_string())?;
    let runner = expand(&cfg)?;
    let mut batch = Batch::default();
    for job in &runner.jobs {
        for r in batch.records(&runner, job, None).await? {
            if job.kinds.contains(&r.kind) {
                println!(
                    "{}",
                    json!({"type":"record","kind":r.kind,"externalId":r.id,"data":r.data})
                );
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod scope {
    use super::{KINDS, MOVED, Source, expand};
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
            let err = expand(&json!({"crates": false, *key: []}))
                .err()
                .unwrap_or_else(|| panic!("{key} was accepted"));
            assert!(err.contains(key) && err.contains(to), "{err}");
        }
    }

    #[test]
    fn capabilities_name_only_configured_kinds() {
        let ws = expand(&json!({
            "crates": false, "repo": true, "docs": ["*.md"],
            "data": [{"kind": "stage", "globs": ["stages/*.yaml"]}]}))
        .unwrap();
        let caps = ws.capabilities();
        assert_eq!(caps["resync"], json!(["repo", "doc", "stage"]));
        assert!(caps["refresh"]["stage"].is_array());
    }
}
