//! Short-lived handoff between scripts/self_evidence.py and this checkout's debug CLI.
//! No public format, remote delivery, publication metadata or persistent reconciliation.
use seikika_connect::hub::{parse_rfc3339, rfc3339};
use seikika_model::Manifest;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

const PILOT: [&str; 5] = [
    "rust-coverage",
    "py-coverage",
    "js-coverage",
    "maintainer-python",
    "maintainer-shell",
];
type Rows = BTreeMap<String, Vec<Value>>;

#[derive(Default)]
pub(crate) struct Plan {
    staged: Option<(Document, PathBuf)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    format: String,
    portal: String,
    checkout: String,
    root: PathBuf,
    job: [String; 3],
    sources: Vec<Source>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Source {
    connector: String,
    component: String,
    subject: String,
    task: String,
    max_age_seconds: u64,
    expected: BTreeMap<String, Vec<String>>,
    parts: [Part; 1],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    path: String,
    sha256: String,
    producer: String,
    attempt: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Receipt {
    format: String,
    subject: String,
    task: String,
    producer: String,
    attempt: String,
    observed_at: String,
    status: String,
    records: Vec<Value>,
}

fn pinned(path: &Path, limit: u64, pin: &str) -> Result<Vec<u8>, String> {
    if !path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= limit)
    {
        return Err(format!(
            "missing or invalid self-portal input {}: the step that writes it failed or did not run, \
             so look at that step first",
            path.display()
        ));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit || crate::install::hex(&bytes) != pin {
        return Err(format!("invalid self-portal digest for {}", path.display()));
    }
    Ok(bytes)
}

impl Plan {
    pub(crate) fn read(incompatible: bool) -> Result<Self, String> {
        let path = std::env::var_os("SEIKIKA_INTERNAL_SELF_PLAN");
        let pin = std::env::var_os("SEIKIKA_INTERNAL_SELF_SHA256");
        if path.is_none() && pin.is_none() {
            return Ok(Self::default());
        }
        if !cfg!(debug_assertions)
            || incompatible
            || std::env::var_os("SEIKIKA_CONNECTOR_CONFIG_OVERRIDES").is_some()
        {
            return Err("internal self-portal inputs require a read-only debug evaluation without overrides".into());
        }
        let path = PathBuf::from(path.ok_or("missing internal self-portal plan")?);
        let pin = pin
            .as_deref()
            .and_then(|p| p.to_str())
            .ok_or("missing internal self-portal pin")?;
        let doc: Document = serde_json::from_slice(&pinned(&path, 4 * 1024 * 1024, pin)?)
            .map_err(|e| e.to_string())?;
        let job = ["GITHUB_RUN_ID", "GITHUB_RUN_ATTEMPT", "GITHUB_JOB"]
            .map(|key| std::env::var(key).unwrap_or_default());
        if doc.format != "internal-self-plan" || doc.portal != "seikika" || doc.job != job {
            return Err("self-portal plan belongs to a different job or format".into());
        }
        let dir = path
            .parent()
            .ok_or("missing staging directory")?
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if dir.starts_with(&doc.root) {
            return Err("stage self-portal inputs outside the checkout".into());
        }
        Ok(Self {
            staged: Some((doc, dir)),
        })
    }

    pub(super) fn directory(&self, path: &Path) -> Result<Option<PathBuf>, String> {
        let Some((doc, _)) = &self.staged else {
            return Ok(None);
        };
        let (dir, file) = seikika_model::load::resolve(path).map_err(|e| e.to_string())?;
        let manifest = dir.join(&file).canonicalize().map_err(|e| e.to_string())?;
        if dir.canonicalize().map_err(|e| e.to_string())? != doc.root.join(".seikika")
            || file != "seikika.yaml"
            || manifest != doc.root.join(".seikika/seikika.yaml")
        {
            return Err("self-portal inputs belong to a different checkout".into());
        }
        check_revision(&doc.root, &doc.checkout)?;
        Ok(Some(doc.root.clone()))
    }

    // Only root in-image jobs can be substituted. Admit the whole selected set before
    // starting live work. Assessment listings, and queues without briefs or a campaign, can prune
    // unnecessary inputs.
    pub(super) fn prepare(
        &self,
        manifest: &Manifest,
        skip: &[String],
        pruned: &[String],
    ) -> Result<Rows, String> {
        let mut rows = Rows::new();
        let Some((doc, dir)) = &self.staged else {
            return Ok(rows);
        };
        let mut names = BTreeSet::new();
        let now = seikika_connect::hub::now();
        if manifest.portal.name != doc.portal || !matches!(doc.sources.len(), 1 | 5) {
            return Err("unexpected self-portal scope".into());
        }
        for source in &doc.sources {
            let name = &source.connector;
            if !PILOT.contains(&name.as_str())
                || !names.insert(name)
                || skip.contains(name)
                || (doc.sources.len() == 1 && name != "rust-coverage")
            {
                return Err(format!("unexpected or skipped self-portal input {name}"));
            }
            let c = manifest
                .connectors
                .iter()
                .find(|c| &c.name == name)
                .ok_or_else(|| format!("missing connector {name}"))?;
            if c.runtime != "in-image"
                || c.package != "builtin:runner"
                || c.is_local_measurement()
                || source.component != "."
                || source.subject != doc.checkout
            {
                return Err(format!("wrong self-portal binding for {name}"));
            }
            if pruned.contains(name) {
                continue;
            }
            let records = source
                .read(dir, &c.records, now)
                .map_err(|e| format!("self-portal input {name}: {e}"))?;
            eprintln!(
                "{}",
                json!({"event":"acquisition","outcome":"reused","connector":name,
                "records":records.len(),"attempt":source.parts[0].attempt,"sha256":source.parts[0].sha256})
            );
            rows.insert(name.clone(), records);
        }
        Ok(rows)
    }
}

impl Source {
    fn read(&self, dir: &Path, kinds: &[String], now: u64) -> Result<Vec<Value>, String> {
        let part = &self.parts[0];
        if part.path != format!("{}.json", self.connector)
            || part.producer != "seikika-self-portal"
            || part.attempt.trim().is_empty()
            || self.task.len() != 64
            || !self.task.bytes().all(|v| v.is_ascii_hexdigit())
            || !(1..=7200).contains(&self.max_age_seconds)
        {
            return Err("invalid self-portal producer or task".into());
        }
        let bytes = pinned(&dir.join(&part.path), 32 * 1024 * 1024, &part.sha256)?;
        let r: Receipt = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if r.format != "internal-self-receipt"
            || r.status != "completed"
            || r.producer != part.producer
            || r.attempt != part.attempt
            || r.subject != self.subject
            || r.task != self.task
        {
            return Err("wrong self-portal measurement".into());
        }
        fresh(&r.observed_at, now, self.max_age_seconds)?;
        self.check_roster(r, kinds, now)
    }

    fn check_roster(&self, r: Receipt, kinds: &[String], now: u64) -> Result<Vec<Value>, String> {
        let mut records = r.records;
        if kinds.len() != 1 || self.expected.len() != 1 {
            return Err("expected one record kind".into());
        }
        let ids = self.expected.get(&kinds[0]).ok_or("wrong record kind")?;
        let mut expected = ids.iter().collect::<BTreeSet<_>>();
        if ids.is_empty() || expected.len() != ids.len() {
            return Err("invalid self-portal roster".into());
        }
        for row in &mut records {
            let (kind, id) = checked_record(row, &r.observed_at, now, self.max_age_seconds)?;
            if kind != kinds[0] || !expected.remove(&id) {
                return Err("unexpected or duplicate subject".into());
            }
        }
        if !expected.is_empty() {
            return Err("incomplete self-portal roster".into());
        }
        Ok(records)
    }
}

fn fresh(at: &str, now: u64, max_age: u64) -> Result<(), String> {
    let time = parse_rfc3339(at)
        .filter(|s| rfc3339(*s) == at)
        .ok_or("invalid evidence observation time")?;
    if time > now || now - time > max_age {
        return Err("stale or future evidence".into());
    }
    Ok(())
}

fn checked_record(
    row: &mut Value,
    at: &str,
    now: u64,
    max_age: u64,
) -> Result<(String, String), String> {
    if row["type"] != "record"
        || row.get("command_id").is_some()
        || !seikika_model::schema::connector_messages().is_valid(row)
    {
        return Err("invalid evidence record".into());
    }
    if let Some(observed) = row["observed_at"].as_str() {
        fresh(observed, now, max_age)?;
        if observed > at {
            return Err("record postdates its receipt".into());
        }
    } else {
        row["observed_at"] = json!(at);
    }
    Ok((
        row["kind"].as_str().unwrap_or_default().into(),
        row["externalId"].as_str().unwrap_or_default().into(),
    ))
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
