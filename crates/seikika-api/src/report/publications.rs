//! Child publications a parent reads (`federation.reportSources`), whatever each child stores
//! its inputs in: a staged file, a file at a git ref, a served portal or a command
//! (docs/design/federated-storage.md).
//!
//! A source keeps the last publication it accepted. A failed read, or one that would go back in
//! time, leaves that publication in place and records why; a parent shows how old each child's
//! data is rather than presenting stale results as current.

use super::remove_child_actions;
use seikika_model::Manifest;
use seikika_model::manifest::{ReportSource, parse_duration};
use seikika_model::sources::{Audience, Transport};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::RwLock;
use std::time::Duration;

mod fetch;

pub(crate) const MAX_BYTES: u64 = 16 * 1024 * 1024;
const DEFAULT_REFRESH: Duration = Duration::from_secs(60);
/// How many sources a server reads at once.
const CONCURRENCY: usize = 8;

/// The last publication a source accepted.
#[derive(Debug, Clone)]
struct Accepted {
    report: Value,
    digest: String,
    /// When these bytes were first accepted (Unix seconds).
    accepted_at: u64,
    /// When the source last confirmed them, by a read with the same bytes or a 304.
    confirmed_at: u64,
    etag: Option<String>,
    commit: Option<String>,
    epoch: Option<String>,
    version: Option<u64>,
    as_of: Option<String>,
}

#[derive(Debug, Clone)]
struct Source {
    key: String,
    config: ReportSource,
    transport: Option<Transport>,
    audience: Audience,
    max_staleness: Option<Duration>,
    refresh: Duration,
    accepted: Option<Accepted>,
    /// Why the last read failed or was refused; cleared by a read that's accepted.
    error: Option<String>,
    /// When the source was last read (Unix seconds; zero = never).
    attempted: u64,
    /// How many times the source's store started a new epoch while this parent watched.
    resets: u64,
}

/// Who is reading the parent's report, for each source's audience.
#[derive(Debug, Clone, Copy, Default)]
pub struct Viewer<'a> {
    pub guest: bool,
    pub admin: bool,
    pub signed_in: bool,
    pub groups: Option<&'a BTreeSet<String>>,
}

impl Viewer<'_> {
    fn sees(&self, audience: &Audience) -> bool {
        match audience {
            Audience::Public => true,
            Audience::Members => self.signed_in && !self.guest,
            Audience::Admins => self.admin && !self.guest,
            Audience::Group(id) => {
                !self.guest && (self.admin || self.groups.is_some_and(|g| g.contains(id)))
            }
        }
    }
}

/// Every child publication this portal reads, with what each last accepted.
#[derive(Debug, Default)]
pub struct ReportPublications {
    pub(super) root: Option<PathBuf>,
    sources: RwLock<Vec<Source>>,
}

pub(crate) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl ReportPublications {
    /// Declare the sources and read the staged files now, so a report written straight after
    /// loading still has them. Other transports wait for [`Self::refresh`].
    pub fn load(root: &Path, manifest: &Manifest) -> Self {
        let sources = manifest
            .federation
            .iter()
            .flat_map(|f| &f.report_sources)
            .map(|(key, config)| Source {
                key: key.clone(),
                transport: Transport::of(config),
                audience: Audience::of(config).unwrap_or(Audience::Admins),
                max_staleness: config.max_staleness.as_deref().and_then(parse_duration),
                refresh: config
                    .refresh
                    .as_deref()
                    .and_then(parse_duration)
                    .unwrap_or(DEFAULT_REFRESH),
                config: config.clone(),
                accepted: None,
                error: None,
                attempted: 0,
                resets: 0,
            })
            .collect();
        let publications = Self {
            root: Some(root.to_owned()),
            sources: RwLock::new(sources),
        };
        let now = now();
        for source in publications.sources.write().unwrap().iter_mut() {
            if source.transport == Some(Transport::Path) {
                let read = source
                    .config
                    .path
                    .as_deref()
                    .ok_or_else(|| "no path".to_owned())
                    .and_then(|p| read(root, Path::new(p)).map_err(str::to_owned));
                source.settle(
                    read.map(|bytes| fetch::Fetched::Body(bytes, None, None)),
                    now,
                );
            }
        }
        publications
    }

    /// The groups named by source audiences, which a server resolves for each caller.
    pub fn audience_groups(&self) -> Vec<String> {
        let sources = self.sources.read().unwrap();
        let groups: BTreeSet<String> = sources
            .iter()
            .filter_map(|s| match &s.audience {
                Audience::Group(id) => Some(id.clone()),
                _ => None,
            })
            .collect();
        groups.into_iter().collect()
    }

    /// Read every source that is due (all of them with `force`), at most [`CONCURRENCY`] at a
    /// time, and settle each read. Returns how many sources were read.
    pub async fn refresh(&self, force: bool, state_dir: &Path) -> usize {
        self.refresh_for(force, state_dir, None).await
    }

    /// [`Self::refresh`], reading only the sources `viewer` may see: an offline report, whose
    /// audience is the public, never fetches what it would not publish.
    pub async fn refresh_for(
        &self,
        force: bool,
        state_dir: &Path,
        viewer: Option<&Viewer<'_>>,
    ) -> usize {
        let Some(root) = self.root.clone() else {
            return 0;
        };
        let now = now();
        let due: Vec<(usize, Source)> = {
            let sources = self.sources.read().unwrap();
            sources
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    s.transport.is_some()
                        && viewer.is_none_or(|v| v.sees(&s.audience))
                        && (force || now.saturating_sub(s.attempted) >= s.refresh.as_secs())
                })
                .map(|(i, s)| (i, s.clone()))
                .collect()
        };
        let semaphore = std::sync::Arc::new(tokio::sync::Semaphore::new(CONCURRENCY));
        let mut reads = tokio::task::JoinSet::new();
        for (index, source) in due {
            let (root, dir, permit) = (root.clone(), state_dir.to_owned(), semaphore.clone());
            reads.spawn(async move {
                let _permit = permit.acquire_owned().await;
                let fetched = fetch::fetch(&source, &root, &dir).await;
                (index, fetched)
            });
        }
        let mut count = 0;
        while let Some(joined) = reads.join_next().await {
            let Ok((index, fetched)) = joined else {
                continue;
            };
            count += 1;
            if let Some(source) = self.sources.write().unwrap().get_mut(index) {
                source.settle(fetched, now);
            }
        }
        count
    }

    /// Add the publications this viewer may see to a report's children. An explicit source owns
    /// its key even while it is unavailable.
    pub(super) fn append(&self, children: &mut Vec<Value>, viewer: &Viewer<'_>) {
        let now = now();
        for source in self.sources.read().unwrap().iter() {
            if viewer.sees(&source.audience) {
                children.retain(|child| child["key"] != source.key.as_str());
                children.push(source.entry(now));
            }
        }
    }
}

impl Source {
    /// Accept a read, or record why not, keeping the last accepted publication either way.
    fn settle(&mut self, fetched: Result<fetch::Fetched, String>, now: u64) {
        self.attempted = now;
        let outcome = fetched.and_then(|f| self.accept(f, now));
        match outcome {
            Ok(()) => self.error = None,
            Err(error) => {
                tracing::warn!(source = self.key, error, "report publication not accepted");
                // The child refused this reader: it no longer lets the parent see what it once
                // published, so the parent stops showing it. Other failures keep the last copy.
                if error.starts_with("HTTP 401") || error.starts_with("HTTP 403") {
                    self.accepted = None;
                }
                self.error = Some(error);
            }
        }
    }

    fn accept(&mut self, fetched: fetch::Fetched, now: u64) -> Result<(), String> {
        let (bytes, etag, commit) = match fetched {
            fetch::Fetched::NotModified => {
                let accepted = self
                    .accepted
                    .as_mut()
                    .ok_or("the source answered 304 to a first read")?;
                accepted.confirmed_at = now;
                return Ok(());
            }
            fetch::Fetched::Body(bytes, etag, commit) => (bytes, etag, commit),
        };
        let (digest, report) = parse(&bytes)?;
        if let Some(pin) = &self.config.digest
            && !pin
                .strip_prefix("sha256:")
                .is_some_and(|hex| hex.eq_ignore_ascii_case(&digest))
        {
            return Err(format!("digest sha256:{digest} is not the pinned {pin}"));
        }
        let publication = &report["publication"];
        let epoch = publication["epoch"].as_str().map(str::to_owned);
        let version = publication["inputVersion"].as_u64();
        if let Some(previous) = &self.accepted {
            if previous.digest == digest && previous.commit == commit {
                let accepted = self.accepted.as_mut().expect("checked");
                accepted.confirmed_at = now;
                accepted.etag = etag;
                return Ok(());
            }
            match (&previous.epoch, &epoch, previous.version, version) {
                (Some(a), Some(b), Some(old), Some(new)) if a == b && new < old => {
                    return Err(format!(
                        "rewound: input version {new} is older than the accepted {old} of epoch {a}"
                    ));
                }
                (Some(a), Some(b), ..) if a != b => self.resets += 1,
                _ => {}
            }
        }
        self.accepted = Some(Accepted {
            as_of: publication["asOf"].as_str().map(str::to_owned),
            report,
            digest,
            accepted_at: now,
            confirmed_at: now,
            etag,
            commit,
            epoch,
            version,
        });
        Ok(())
    }

    /// `fresh`, `stale` (older than `maxStaleness`, by its data or by its last confirmation) or
    /// `unavailable` (nothing accepted yet).
    fn status(&self, now: u64) -> &'static str {
        let Some(accepted) = &self.accepted else {
            return "unavailable";
        };
        let Some(max) = self.max_staleness.map(|d| d.as_secs()) else {
            return "fresh";
        };
        let data = accepted
            .as_of
            .as_deref()
            .and_then(seikika_connect::hub::parse_rfc3339);
        let old = |t: u64| now.saturating_sub(t) > max;
        if data.is_some_and(old) || old(accepted.confirmed_at) {
            "stale"
        } else {
            "fresh"
        }
    }

    /// The child entry a report carries. Only values that change with the data are included,
    /// so the report (and its ETag) stays the same between reads that confirm it.
    fn entry(&self, now: u64) -> Value {
        let mut entry = json!({"key": self.key, "title": self.config.title});
        let mut source = json!({
            "transport": self.transport.map(Transport::name),
            "status": self.status(now),
        });
        if let Some(max) = &self.config.max_staleness {
            source["maxStaleness"] = json!(max);
        }
        if let Some(error) = &self.error {
            source["error"] = json!(error);
        }
        if self.resets > 0 {
            source["resets"] = json!(self.resets);
        }
        match &self.accepted {
            Some(a) => {
                source["acceptedAt"] = json!(seikika_connect::hub::rfc3339(a.accepted_at));
                for (field, value) in [
                    ("asOf", a.as_of.as_ref().map(|v| json!(v))),
                    ("commit", a.commit.as_ref().map(|v| json!(v))),
                    ("epoch", a.epoch.as_ref().map(|v| json!(v))),
                    ("inputVersion", a.version.map(|v| json!(v))),
                    ("snapshot", a.report.get("snapshot").cloned()),
                ] {
                    if let Some(value) = value.filter(|v| !v.is_null()) {
                        source[field] = value;
                    }
                }
                entry["digest"] = json!(a.digest);
                entry["report"] = a.report.clone();
            }
            None => {
                entry["error"] = json!(self.error.as_deref().unwrap_or("not read yet"));
            }
        }
        entry["source"] = source;
        entry
    }
}

/// Size, shape and digest checks every transport shares. Child actions are removed here: a
/// parent offers a child's actions only through the federated-actions path.
pub(crate) fn parse(bytes: &[u8]) -> Result<(String, Value), String> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err("The report publication exceeds 16 MiB.".into());
    }
    let mut report: Value = serde_json::from_slice(bytes)
        .map_err(|_| "The report publication is invalid JSON.".to_owned())?;
    if report["portal"].as_str().is_none()
        || ["catalog", "scorecards", "scores"]
            .iter()
            .any(|field| !report[*field].is_object())
    {
        return Err("The publication is missing required Seikika report fields.".into());
    }
    remove_child_actions(&mut report);
    let digest = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok((digest, report))
}

/// A staged file inside the portal directory: no `..`, no symbolic links, at most 16 MiB.
pub(crate) fn read(root: &Path, relative: &Path) -> Result<Vec<u8>, &'static str> {
    if !relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err("The report publication path must stay inside the portal.");
    }
    let root = root
        .canonicalize()
        .map_err(|_| "The portal directory could not be read.")?;
    let mut path = root;
    for part in relative {
        path.push(part);
        let metadata = path
            .symlink_metadata()
            .map_err(|_| "The report publication is missing.")?;
        if metadata.is_symlink() {
            return Err("The report publication path cannot contain a symbolic link.");
        }
    }
    let metadata = path
        .metadata()
        .map_err(|_| "The report publication is missing.")?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err("The report publication must be a regular file of at most 16 MiB.");
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| "The report publication could not be read.")?;
    Ok(bytes)
}

#[cfg(test)]
mod tests;
