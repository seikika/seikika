//! Child publications a parent reads (`federation.reportSources`), whatever each child stores
//! its inputs in: a staged file, a file at a git ref, a served portal or a command
//! (docs/design/federated-storage.md).
//!
//! A source keeps the last publication it accepted. A failed read, or one that would go back in
//! time, leaves that publication in place and records why; a parent shows how old each child's
//! data is rather than presenting stale results as current.

use super::remove_child_actions;
use seikika_identity::{CommandProvider, Pin, Provider};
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
mod freeze;
mod memory;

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
    /// Who published it, once its pin matched: `{id, via, verified}`.
    publisher: Option<Value>,
}

/// A publication parsed and checked against its source's pins ([`Source::check`]).
#[derive(Debug)]
struct Checked {
    digest: String,
    report: Value,
    publisher: Option<Value>,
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
    /// When the child says the parent's read token expires (RFC 3339), if it does.
    token_expires: Option<String>,
    /// Where a served portal keeps what this source accepted ([`ReportPublications::remember`]).
    memory: Option<PathBuf>,
    /// The publisher this source pins, and the provider here that verifies its evidence.
    pin: Option<Result<(Pin, Option<CommandProvider>), String>>,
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
    /// Replayed publications retain a root for local decisions but never reread sources.
    pub(super) frozen: bool,
    /// Held while a remembered publication is written, so writes land in the order accepted.
    writing: tokio::sync::Mutex<()>,
    /// Decision rollups already worked out, by what they were worked out from (`etag::prepare`).
    rollups: std::sync::Mutex<Vec<(String, Option<Value>)>>,
}

/// How many rollups are kept: one per combination of visible sources (an audience) read within a
/// minute. A portal with more audiences than this walks its children again for the rest.
const ROLLUPS: usize = 64;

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
            .map(|(key, config)| {
                let mut source = Source::declared(key, config);
                source.pin = config
                    .publisher
                    .as_ref()
                    .map(|p| crate::identity::pin(p, manifest, root));
                source
            })
            .collect();
        let publications = Self {
            root: Some(root.to_owned()),
            sources: RwLock::new(sources),
            ..Default::default()
        };
        let now = now();
        for source in publications.sources.write().unwrap().iter_mut() {
            if source.transport == Some(Transport::Path) {
                source.settle(staged(root, source), now);
            }
        }
        publications
    }

    /// Keep what each source accepts under `<state_dir>/publications`, and take back what was
    /// kept before a restart: the rewind check and the last good copy outlive the process. A
    /// staged file is read again against what was remembered. A served portal calls this once,
    /// before its first refresh.
    ///
    /// What was remembered, and a staged file, is checked against the source's pins before the
    /// sources' lock is taken, as [`Self::refresh`] does: a verifier runs a program for up to a
    /// minute, and the server already answers reads.
    pub async fn remember(&self, state_dir: &Path) {
        if self.frozen {
            return;
        }
        let dir = state_dir.join("publications");
        let now = now();
        let root = self.root.clone();
        let sources = self.sources.read().unwrap().clone();
        let read = tokio::task::spawn_blocking(move || {
            sources
                .into_iter()
                .map(|mut source| {
                    let file = dir.join(fetch::hex(&source.key));
                    source.memory = Some(file.clone());
                    let restored = memory::restore(&source, &file);
                    let staged = match (&root, source.transport) {
                        (Some(root), Some(Transport::Path)) => {
                            Some(precheck(&source, staged(root, &source)))
                        }
                        _ => None,
                    };
                    (source.key, file, restored, staged)
                })
                .collect::<Vec<_>>()
        })
        .await
        .unwrap_or_default();
        let mut changes = Vec::new();
        {
            let mut sources = self.sources.write().unwrap();
            for (key, file, restored, staged) in read {
                let Some(source) = sources.iter_mut().find(|s| s.key == key) else {
                    continue;
                };
                source.memory = Some(file.clone());
                source.accepted = None;
                source.error = None;
                match restored {
                    Ok(Some((accepted, resets))) => {
                        source.accepted = Some(accepted);
                        source.resets = resets;
                    }
                    Ok(None) => {}
                    Err(why) => {
                        tracing::warn!(source = source.key, why, "remembered publication dropped");
                        changes.push(memory::Change::Remove {
                            file,
                            key: source.key.clone(),
                        });
                    }
                }
                if let Some(read) = staged {
                    changes.extend(source.settle(read, now));
                }
            }
        }
        for change in changes {
            self.persist(change).await;
        }
    }

    /// Write or remove a remembered publication, unless a newer accept has already overtaken it.
    async fn persist(&self, change: memory::Change) {
        let _writing = self.writing.lock().await;
        let current = self
            .sources
            .read()
            .unwrap()
            .iter()
            .find(|s| s.key == change.key())
            .is_some_and(|s| change.current(s));
        if !current {
            return;
        }
        let key = change.key().to_owned();
        match tokio::task::spawn_blocking(move || change.apply()).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                tracing::warn!(source = key, error = %e, "could not remember a publication")
            }
            Err(e) => tracing::warn!(source = key, error = %e, "could not remember a publication"),
        }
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
        if self.frozen {
            return 0;
        }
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
                let (fetched, expires) = fetch::fetch(&source, &root, &dir).await;
                // Checked here, before the sources' lock is taken: an identity provider's verify
                // runs a program for up to a minute, and every read of the portal waits on the lock.
                let fetched = match fetched {
                    Ok(body @ fetch::Fetched::Body(..)) => {
                        tokio::task::spawn_blocking(move || precheck(&source, Ok(body)))
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()))
                    }
                    other => other,
                };
                (index, fetched, expires)
            });
        }
        let mut count = 0;
        while let Some(joined) = reads.join_next().await {
            let Ok((index, fetched, expires)) = joined else {
                continue;
            };
            count += 1;
            let change = self
                .sources
                .write()
                .unwrap()
                .get_mut(index)
                .and_then(|source| {
                    if fetched.is_ok() {
                        source.token_expires = expires;
                    }
                    source.settle(fetched, now)
                });
            if let Some(change) = change {
                self.persist(change).await;
            }
        }
        count
    }

    /// Add the publications this viewer may see to a report's children, as of `now`. An
    /// explicit source owns its key even while it is unavailable.
    pub(super) fn append(&self, children: &mut Vec<Value>, viewer: &Viewer<'_>, now: u64) {
        for source in self.sources.read().unwrap().iter() {
            if viewer.sees(&source.audience) {
                children.retain(|child| child["key"] != source.key.as_str());
                children.push(source.entry(now));
            }
        }
    }

    /// The decision rollup worked out from `key`'s inputs, computing it with `work` only when no
    /// read has yet. A child's publication can hold up to 16 MiB of decisions, and every read
    /// of the parent, conditional ones included, needs the rollup for its ETag: without this,
    /// one large child made each read walk it again (threat model F1).
    pub(super) fn rollup(
        &self,
        key: String,
        work: impl FnOnce() -> Option<Value>,
    ) -> Option<Value> {
        if let Some((_, value)) = self.rollups.lock().unwrap().iter().find(|(k, _)| *k == key) {
            return value.clone();
        }
        let value = work();
        let mut rollups = self.rollups.lock().unwrap();
        if rollups.len() >= ROLLUPS {
            rollups.remove(0);
        }
        rollups.push((key, value.clone()));
        value
    }

    /// The entry of the source with this key, with its report, if this viewer may see it.
    pub(super) fn visible_entry(&self, key: &str, viewer: &Viewer<'_>, now: u64) -> Option<Value> {
        let sources = self.sources.read().unwrap();
        let source = sources.iter().find(|s| s.key == key)?;
        viewer.sees(&source.audience).then(|| source.entry(now))
    }

    /// Call `f` with each source this viewer may see, as its entry without the report (the
    /// digest stands for it) and the report itself, borrowed rather than copied.
    pub(super) fn with_visible<R>(
        &self,
        viewer: &Viewer<'_>,
        now: u64,
        f: impl FnOnce(&[(Value, Option<&Value>)]) -> R,
    ) -> R {
        let sources = self.sources.read().unwrap();
        let visible: Vec<_> = sources
            .iter()
            .filter(|s| viewer.sees(&s.audience))
            .map(|s| (s.entry_meta(now), s.accepted.as_ref().map(|a| &a.report)))
            .collect();
        f(&visible)
    }
}

impl Source {
    fn declared(key: &str, config: &ReportSource) -> Self {
        Self {
            key: key.to_owned(),
            transport: Transport::of(config),
            audience: Audience::of(config).unwrap_or(Audience::Admins),
            max_staleness: config.max_staleness.as_deref().and_then(parse_duration),
            refresh: config
                .refresh
                .as_deref()
                .and_then(parse_duration)
                .unwrap_or(DEFAULT_REFRESH),
            pin: None,
            config: config.clone(),
            accepted: None,
            error: None,
            attempted: 0,
            resets: 0,
            token_expires: None,
            memory: None,
        }
    }

    /// Accept a read, or record why not, keeping the last accepted publication either way.
    /// Returns the change to what this source remembers, if it remembers and anything changed.
    fn settle(
        &mut self,
        fetched: Result<fetch::Fetched, String>,
        now: u64,
    ) -> Option<memory::Change> {
        self.attempted = now;
        let outcome = fetched.and_then(|f| self.accept(f, now));
        match outcome {
            Ok(accepted) => {
                self.error = None;
                accepted.and_then(|bytes| memory::record(self, &bytes))
            }
            Err(error) => {
                tracing::warn!(source = self.key, error, "report publication not accepted");
                self.error = Some(error);
                // The child refused this reader: it no longer lets the parent see what it once
                // published, so the parent stops showing it, and forgets it. Other failures keep
                // the last copy.
                let error = self.error.as_deref().unwrap_or_default();
                if error.starts_with("HTTP 401") || error.starts_with("HTTP 403") {
                    self.accepted = None;
                    return self.memory.clone().map(|file| memory::Change::Remove {
                        file,
                        key: self.key.clone(),
                    });
                }
                None
            }
        }
    }

    /// Check a publication against the publisher this source pins (docs/design/portal-identity.md):
    /// `{id, via, verified}` when it matches, `None` when the source pins none.
    fn publisher(&self, report: &Value, bytes: &[u8]) -> Result<Option<Value>, String> {
        let (pin, verifier) = match &self.pin {
            None => return Ok(None),
            Some(Err(e)) => return Err(e.clone()),
            Some(Ok(p)) => p,
        };
        let checked = seikika_identity::check(
            pin,
            report["publication"].get("publisher"),
            bytes,
            verifier.as_ref().map(|v| v as &dyn Provider),
        )?;
        Ok(Some(json!({
            "id": checked.claim.id.to_string(),
            "via": checked.claim.via,
            "verified": checked.verified,
        })))
    }

    /// Parse a publication and check it against this source's pins: its digest and its
    /// publisher. It only reads the source, so a server runs it before taking the sources' lock.
    fn check(&self, bytes: &[u8]) -> Result<Checked, String> {
        let (digest, report) = parse(bytes)?;
        if let Some(pin) = &self.config.digest
            && !pin
                .strip_prefix("sha256:")
                .is_some_and(|hex| hex.eq_ignore_ascii_case(&digest))
        {
            return Err(format!("digest sha256:{digest} is not the pinned {pin}"));
        }
        let publisher = self.publisher(&report, bytes)?;
        Ok(Checked {
            digest,
            report,
            publisher,
        })
    }

    /// Take a read in place of the last publication, unless it is unchanged or goes back in
    /// time. Returns the bytes of a newly accepted publication.
    fn accept(&mut self, fetched: fetch::Fetched, now: u64) -> Result<Option<Vec<u8>>, String> {
        let (checked, bytes, etag, commit) = match fetched {
            fetch::Fetched::NotModified => {
                let accepted = self
                    .accepted
                    .as_mut()
                    .ok_or("the source answered 304 to a first read")?;
                accepted.confirmed_at = now;
                return Ok(None);
            }
            fetch::Fetched::Body(bytes, etag, commit) => (self.check(&bytes)?, bytes, etag, commit),
            fetch::Fetched::Checked(checked, bytes, etag, commit) => {
                (*checked, bytes, etag, commit)
            }
        };
        let Checked {
            digest,
            report,
            publisher,
        } = checked;
        let publication = &report["publication"];
        let epoch = publication["epoch"].as_str().map(str::to_owned);
        let version = publication["inputVersion"].as_u64();
        if let Some(previous) = &self.accepted {
            if previous.digest == digest && previous.commit == commit {
                let accepted = self.accepted.as_mut().expect("checked");
                accepted.confirmed_at = now;
                accepted.etag = etag;
                return Ok(None);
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
            publisher,
        });
        Ok(Some(bytes))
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
        let mut entry = self.entry_meta(now);
        if let Some(a) = &self.accepted {
            entry["report"] = a.report.clone();
        }
        entry
    }

    /// [`Self::entry`] without the report: everything else about the source, with the digest
    /// that identifies the report.
    fn entry_meta(&self, now: u64) -> Value {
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
        if let Some(at) = &self.token_expires {
            source["tokenExpires"] = json!(at);
            if seikika_authz::authn::unix_seconds(at).is_some_and(|at| at <= now + TOKEN_WARNING) {
                source["warning"] = json!(format!(
                    "the read token for this source expires at {at}; issue a new one"
                ));
            }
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
                    ("publisher", a.publisher.clone()),
                ] {
                    if let Some(value) = value.filter(|v| !v.is_null()) {
                        source[field] = value;
                    }
                }
                entry["digest"] = json!(a.digest);
            }
            None => {
                entry["error"] = json!(self.error.as_deref().unwrap_or("not read yet"));
            }
        }
        entry["source"] = source;
        entry
    }
}

/// A staged file's read, as the transports' reads are settled.
fn staged(root: &Path, source: &Source) -> Result<fetch::Fetched, String> {
    source
        .config
        .path
        .as_deref()
        .ok_or_else(|| "no path".to_owned())
        .and_then(|p| read(root, Path::new(p)).map_err(str::to_owned))
        .map(|bytes| fetch::Fetched::Body(bytes, None, None))
}

/// A read's body checked against the source's pins ([`Source::check`]), so that settling it
/// under the sources' lock runs no verifier. It only reads the source.
fn precheck(
    source: &Source,
    fetched: Result<fetch::Fetched, String>,
) -> Result<fetch::Fetched, String> {
    match fetched? {
        fetch::Fetched::Body(bytes, etag, commit) => {
            let checked = source.check(&bytes)?;
            Ok(fetch::Fetched::Checked(
                Box::new(checked),
                bytes,
                etag,
                commit,
            ))
        }
        other => Ok(other),
    }
}

/// How long before a read token expires its source warns (seven days).
const TOKEN_WARNING: u64 = 7 * 86_400;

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
