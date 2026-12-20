//! Read-only upgrade of the retired checkout configuration to ordinary NDJSON jobs.
//! Only fixed tool names are eligible. No user field can supply a program or flags.
use super::{Runner, Source};
use serde_json::{Value, json};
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
        legacy_capabilities: None,
    };
    let mut caps = runner.capabilities();
    caps["resync"]
        .as_array_mut()
        .unwrap()
        .sort_by_key(|v| KINDS.iter().position(|k| v == k).unwrap_or(KINDS.len()));
    caps["refresh"].as_object_mut().unwrap().remove("betterer");
    runner.legacy_capabilities = Some(caps);
    Ok(runner)
}

fn jobs_for(cfg: &Value) -> Result<Value, String> {
    let mut jobs = Vec::new();
    let mut add = |tool: &str, kinds: Vec<&str>, options: Value| {
        if !kinds.is_empty() {
            let program = format!("seikika-{tool}");
            jobs.push(json!({"name":kinds[0],"kinds":kinds,"command":[program,"--json"],"jsonArg":options}));
        }
    };
    let has = |key: &str| cfg[key].as_array().is_some_and(|a| !a.is_empty());
    if cfg["crates"].as_bool().unwrap_or(true) {
        add(
            "cargo-facts",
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
    add("file-facts", files, cfg.clone());
    if has("workflows") {
        add(
            "workflow-facts",
            vec!["workflow", "action-ref"],
            cfg.clone(),
        );
    }
    if has("betterer") {
        add("betterer", vec!["betterer"], cfg.clone());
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
    add("data-facts", data, cfg.clone());
    if cfg["dependencies"] == true {
        add(
            "cargo-facts",
            vec!["dependency"],
            json!({"root":cfg["root"],"crates":false,"dependencies":true}),
        );
    }
    if has("packages") {
        add("npm-facts", vec!["package-json"], cfg.clone());
    }
    if has("expoApps") {
        add("pnpm-expo", vec!["expo-app"], cfg.clone());
    }
    if has("storybooks") {
        add("storybook", vec!["storybook"], cfg.clone());
    }
    if cfg["jsWorkspace"] == true {
        add("pnpm-expo", vec!["js-workspace"], cfg.clone());
    }
    Ok(json!({"jobs":jobs}))
}

pub(super) async fn export() -> Result<(), String> {
    let cfg: Value = serde_json::from_reader(std::io::stdin().lock()).map_err(|e| e.to_string())?;
    let runner = expand(&cfg)?;
    for job in &runner.jobs {
        let run = runner.run(&job.command).await;
        if !run.ok {
            return Err(run.stderr);
        }
        for r in super::ndjson_records(&run.stdout)? {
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
