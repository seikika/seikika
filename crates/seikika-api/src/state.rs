//! Server state and the snapshot loop (docs/v1-spec.md §6.1, §8): wait for input changes,
//! debounce, take a consistent snapshot, recompute, swap the result in atomically, and (on the
//! publishing instance) record the snapshot and the tuple delta in Postgres.

use crate::capability::Parts;
use seikika_derive::incremental::Incremental;
use seikika_derive::{Derived, DerivedState, FullRecompute};
use seikika_model::Manifest;
use seikika_store::{PgStore, PublicationHead, Store};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::{Notify, watch};

// Read the operator's selection once per snapshot loop. Each loop owns its cache.
fn incremental_engine(manifest: &Arc<Manifest>, mode: Option<&str>) -> Option<Arc<Incremental>> {
    match mode {
        Some("incremental") => Some(Arc::new(Incremental::new(manifest.clone()))),
        Some("verify") => Some(Arc::new(Incremental::verifying(manifest.clone()))),
        None | Some("full") => None,
        Some(_) => {
            tracing::warn!("unknown SEIKIKA_DERIVATION setting, using full recomputation");
            None
        }
    }
}

/// Say in the log that a rule under `authz.tuples` fails, when it starts to or fails for more. It
/// grants nothing then, so entities can be hidden from everyone, administrators included.
fn warn_of_failed_rules(derived: &Derived, before: Option<&Published>) {
    let failed = |d: &Derived| -> (usize, Option<String>) {
        let mut all = d.diagnostics.iter().filter(|d| d.code == "tuples.error");
        let first = all.next().map(|d| format!("{}: {}", d.location, d.message));
        (all.count() + usize::from(first.is_some()), first)
    };
    let (entities, example) = failed(derived);
    if let Some(example) = example
        && before.is_none_or(|before| failed(&before.derived).0 < entities)
    {
        tracing::warn!(
            entities,
            example,
            "a permission rule fails and grants nothing for them"
        );
    }
}

/// What the database keeps about a recompute beside the snapshot.
fn summary_of(derived: &Derived, elapsed: Duration) -> Value {
    json!({
        "entities": derived.entities.len(),
        "tuples": derived.tuples.len(),
        "orphans": derived.orphans.len(),
        "diagnostics": derived.diagnostics.len(),
        "recompute_ms": elapsed.as_millis() as u64,
    })
}

/// Say in the log what a new snapshot could not map, once for each problem.
fn log_new_problems(before: Option<&Published>, derived: &Derived) {
    const SHOWN: usize = 10;
    let problem =
        |d: &'_ seikika_derive::Diagnostic| (d.code, d.location.clone(), d.message.clone());
    let known: std::collections::HashSet<_> = (before.iter())
        .flat_map(|p| p.derived.diagnostics.iter().map(problem))
        .collect();
    let new: Vec<_> = (derived.diagnostics.iter())
        .filter(|d| d.code.starts_with("map.") && !known.contains(&problem(d)))
        .collect();
    for d in new.iter().take(SHOWN) {
        tracing::warn!(code = d.code, at = %d.location, "{}", d.message);
    }
    if new.len() > SHOWN {
        tracing::warn!(
            more = new.len() - SHOWN,
            "more problems of this kind; `GET /v1/views/ops` lists them all"
        );
    }
}

fn derive_snapshot(
    manifest: &Manifest,
    inputs: &seikika_store::InputSnapshot,
    engine: Option<&Incremental>,
) -> Derived {
    let Some(engine) = engine else {
        return FullRecompute.recompute(manifest, inputs);
    };
    let (derived, report) = engine.evaluate(manifest, inputs);
    if report.mismatch {
        tracing::error!("incremental verification failed, using full recomputation until restart");
    }
    tracing::info!(version = inputs.version, ?report, "incremental derivation");
    derived
}

/// One published snapshot.
#[derive(Debug)]
pub struct Published {
    pub snapshot_id: String,
    /// PostgreSQL permission installation, or zero for the in-memory store.
    pub permission_generation: i64,
    pub input_version: u64,
    pub derived: Arc<Derived>,
    /// Entities that nobody sees, since their ids disagree with the permission model's type for
    /// their kind.
    pub(crate) misfiled: BTreeSet<String>,
    pub recompute: Duration,
    pub published_at: std::time::SystemTime,
    /// The store's epoch: input versions compare only within one (see `Store::epoch`).
    pub epoch: String,
    /// `postgres`, `memory` or `exec`: where this portal keeps its inputs.
    pub store: &'static str,
    /// The oldest observation in effect among the inputs (RFC 3339), if any record has one.
    pub as_of: Option<String>,
    /// Without Postgres, `Some` only on the instance that wrote this snapshot's tuples. With
    /// Postgres, `Some` on every instance, but used only by reads fenced to this snapshot
    /// ([`crate::access::FENCE`]): a fenced read proves the published permissions were this
    /// snapshot's while it ran, which an unfenced one, or a follower that has not caught up, does not.
    pub decisions: Option<Decisions>,
    pub by_field: FieldIndex,
    /// What the portal's capabilities serve from this snapshot. See [`Published::part`].
    pub parts: Parts,
}

impl Published {
    /// What a capability made of this snapshot in [`crate::capability::Capability::project`].
    pub fn part<T: std::any::Any>(&self) -> Option<&T> {
        self.parts.get()
    }
}

/// What [`AppState::compute`] makes of the store's inputs.
struct Computed {
    derived: Derived,
    misfiled: BTreeSet<String>,
    parts: Parts,
    /// The tuples indexed for checks, if the authorizer's answers follow from them.
    graph: Option<seikika_authz::graph::TupleGraph>,
    /// The tuples as Postgres holds them, for a shared portal.
    tuples: Option<BTreeSet<(String, String, String)>>,
}

/// How an attempt to publish the current inputs ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Attempt {
    Published,
    /// Something newer is there to publish or to serve.
    Superseded,
    /// It may work later.
    Failed,
}

/// How long an instance may be behind the published catalog without publishing anything itself, and
/// still count as catching up.
const CATCH_UP: Duration = Duration::from_secs(30);
/// The longest time between two looks for changes by an instance that shares its database.
const NOTICE: Duration = Duration::from_millis(100);
/// Input versions and snapshots to keep, newest first, for an operator who asks what happened.
const KEEP_HISTORY: u32 = 500;
/// How many input versions pass between two removals of old history.
const PRUNE_EVERY: u64 = 250;

/// Lookups over one snapshot's entities, each built the first time a read needs it.
#[derive(Debug, Default)]
pub struct FieldIndex {
    /// Entity ids by the string value of one declared field of one kind.
    by_value: Mutex<HashMap<(String, String), Arc<IdsByValue>>>,
    /// The relations that entities hold on each other, in the direction they are not stored in.
    pub(crate) relations: crate::reads::RelationIndex,
    /// See [`FieldIndex::owned_by`].
    owned: OnceLock<IdsByValue>,
}

/// Entity ids, in id order, by a field's string value.
pub type IdsByValue = HashMap<String, Vec<String>>;

impl FieldIndex {
    /// The ids that `owner` owns, in id order, for a page to list. Permissions follow `ownership`
    /// alone. A catalog imported from Backstage has the owner in `owner`, which counts here when
    /// it is the id of a group or user: in other catalogs it can name anything.
    pub fn owned_by(&self, derived: &Derived, owner: &str) -> &[String] {
        let owned = self.owned.get_or_init(|| {
            let principal = |id: &&str| {
                let entity = derived.entities.get(*id);
                entity.is_some_and(|e| matches!(e.kind.as_str(), "Group" | "User"))
            };
            let mut owned = IdsByValue::new();
            for (id, e) in &derived.entities {
                let named = e.fields.get("owner").and_then(Value::as_str);
                let owner = match e.fields.get("ownership") {
                    Some(ownership) => ownership["owner"].as_str(),
                    None => named.filter(principal),
                };
                if let Some(owner) = owner {
                    owned.entry(owner.to_owned()).or_default().push(id.clone());
                }
            }
            owned
        });
        owned.get(owner).map_or(&[], Vec::as_slice)
    }

    /// Ids in id order for each value of `field` across entities of `kind`.
    pub fn get(
        &self,
        derived: &Derived,
        kind: &str,
        field: &str,
    ) -> Arc<HashMap<String, Vec<String>>> {
        let key = (kind.to_owned(), field.to_owned());
        if let Some(ix) = self.by_value.lock().unwrap().get(&key) {
            return ix.clone();
        }
        let mut ix = IdsByValue::new();
        for (id, e) in derived.entities.iter().filter(|(_, e)| e.kind == kind) {
            if let Some(v) = e.fields.get(field).and_then(Value::as_str) {
                ix.entry(v.to_owned()).or_default().push(id.clone());
            }
        }
        let ix = Arc::new(ix);
        self.by_value.lock().unwrap().insert(key, ix.clone());
        ix
    }
}

pub use crate::decisions::Decisions;

/// What every request handler shares: the manifest, the store, authorization and the published snapshot.
pub struct AppState {
    pub hub: seikika_connect::Hub,
    /// Whether this instance may change the hub, or passes changes to the one that may.
    pub control: crate::control::Control,
    /// Serializes raw writes, reconciliation and completion per declared connector.
    pub(crate) connector_ingest: HashMap<String, tokio::sync::Mutex<()>>,
    pub authn: seikika_authz::authn::Authenticator,
    /// `None` = no authorization (in-memory development without OpenFGA): everything is visible.
    pub authz: Option<Arc<dyn seikika_authz::Authorizer>>,
    pub manifest: Arc<Manifest>,
    pub manifest_hash: String,
    pub store: Arc<dyn Store>,
    pub pg: Option<PgStore>,
    pub current: watch::Sender<Option<Arc<Published>>>,
    pub changed: Notify,
    pub(crate) publication: Arc<tokio::sync::RwLock<()>>,
    /// Since when an input waits to be published, or the database cannot say whether one does.
    pub(crate) behind_since: Mutex<Option<Instant>>,
    /// Whose filter runs next.
    pub turns: crate::turns::Turns,
    /// Whether this instance has served a snapshot.
    pub(crate) served: std::sync::atomic::AtomicBool,
    /// Whether the database serves a policy that this deployment may not replace.
    pub(crate) policy_refused: std::sync::atomic::AtomicBool,
    /// The input version at which this instance last removed old history, or the highest number while
    /// it does.
    pub(crate) pruned: std::sync::atomic::AtomicU64,
    /// Reads asking Postgres for the installed publication, `None` if it could not say.
    pub(crate) heads: crate::rounds::Rounds<Option<Option<PublicationHead>>>,
    pub config: Config,
    pub(crate) report_publications: crate::report::ReportPublications,
    /// In-image connector → how its last start went (Landlock, unconfined or refused).
    pub confinement: std::sync::Mutex<std::collections::BTreeMap<String, crate::confine::Started>>,
    /// What each running connector and surface may not use, with its own directory.
    pub(crate) connector_files:
        std::sync::Mutex<std::collections::BTreeMap<String, crate::confine::files::Files>>,
    /// In-image connector → what it warned about lately, for Operations.
    pub(crate) warnings: std::sync::Mutex<std::collections::BTreeMap<String, Vec<(String, u64)>>>,
    /// Why a connector of this instance ended before it registered, and when. Gone once it registers.
    pub(crate) not_started: std::sync::Mutex<std::collections::BTreeMap<String, (String, u64)>>,
    /// Where notifications go outside the portal, once first asked for.
    pub(crate) outside: std::sync::OnceLock<crate::notifications::Outside>,
    /// Bounds how many connector processes live reads start at once (crate::live).
    pub live: crate::live::Turns,
    /// Held while a plan is computed (crate::plans).
    pub(crate) planning: Arc<tokio::sync::Mutex<()>>,
    /// The surfaces that are listening (crate::surfaces).
    pub surfaces: crate::surfaces::Surfaces,
    /// Who did what (crate::audit).
    pub(crate) audit: Arc<crate::audit::Log>,
    /// The operator's own components and pages (crate::bundles).
    pub(crate) bundles: crate::bundles::Bundles,
}

pub(crate) type LocalPublicationGuard = Arc<tokio::sync::OwnedRwLockReadGuard<()>>;

pub(crate) struct PermissionGuard {
    pub(crate) local: LocalPublicationGuard,
    pub(crate) database: Option<seikika_store::pg::PublicationGuard>,
}

/// Server settings from the command line and the environment.
#[derive(Debug, Clone)]
pub struct Config {
    /// `dev` trusts `X-Seikika-User` / `X-Seikika-Connector`; production modes arrive in M3.
    pub auth_mode: String,
    pub allow_unrestricted: bool,
    /// Current policy digest explicitly approved for replacement at deployment.
    pub replaces_policy: Option<String>,
    /// Whether a changed policy may take over a database by itself.
    pub policy_changes: PolicyChanges,
    /// Digests that earlier releases gave this same policy: replacing one of them needs no approval.
    pub earlier_digests: Vec<String>,
    /// Explicitly published GitHub repositories, keyed by their public catalog id.
    pub public_repositories: std::collections::BTreeMap<String, String>,
    /// Portal directory for parent-staged report artifacts.
    pub report_root: Option<std::path::PathBuf>,
    /// connector name → bearer token
    pub connector_tokens: Vec<(String, String)>,
    pub debounce: Duration,
    pub max_lag: Duration,
    pub poll: Duration,
    /// How long one page of a list may spend on the caller's filter.
    pub filter_page: Duration,
    /// The portal's own address, for links in notifications sent outside it.
    pub public_url: Option<String>,
    /// Internal hosts and ports that notification webhooks may reach.
    pub notify_internal: crate::notifications::Internal,
    /// Whether an in-image connector may start without Landlock.
    pub connector_confinement: crate::confine::Confinement,
    /// Whether an in-image connector is kept from the server's files.
    pub connector_files: crate::confine::files::FileAccess,
    /// Who answers a permission check that the snapshot's tuples settle.
    pub authz_checks: crate::decisions::Checks,
    /// What the portal shows and answers beside its catalog, in the order they take their turns.
    pub capabilities: Vec<Arc<dyn crate::capability::Capability>>,
}

/// Which policies may replace the one that a database serves without `SEIKIKA_REPLACES_POLICY`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PolicyChanges {
    /// Those that the database never served. An old instance that restarts cannot take it back.
    #[default]
    New,
    /// None.
    Approved,
}

impl PolicyChanges {
    pub const VAR: &str = "SEIKIKA_POLICY_CHANGES";

    /// A value of the variable; empty is `new`.
    pub fn parse(v: &str) -> Result<Self, String> {
        match v.trim() {
            "" | "new" => Ok(Self::New),
            "approved" => Ok(Self::Approved),
            other => Err(format!(
                "{}={other}: expected `new` or `approved`",
                Self::VAR
            )),
        }
    }

    /// The setting from the environment, or why its value is not one.
    pub fn from_env() -> Result<Self, String> {
        std::env::var(Self::VAR).map_or(Ok(Self::default()), |v| Self::parse(&v))
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            auth_mode: "dev".into(),
            allow_unrestricted: false,
            replaces_policy: None,
            policy_changes: PolicyChanges::default(),
            earlier_digests: Vec::new(),
            public_repositories: Default::default(),
            report_root: None,
            connector_tokens: Vec::new(),
            debounce: Duration::from_millis(500),
            max_lag: Duration::from_secs(5),
            poll: Duration::from_secs(1),
            filter_page: Duration::from_secs(2),
            public_url: None,
            notify_internal: Vec::new(),
            connector_confinement: Default::default(),
            connector_files: Default::default(),
            authz_checks: Default::default(),
            capabilities: Vec::new(),
        }
    }
}

/// sha256 of the canonical (key-sorted) manifest JSON, first 12 hex digits (D53).
pub fn manifest_hash(doc: &Value) -> String {
    let digest = Sha256::digest(seikika_derive::pyjson::compact(doc).as_bytes());
    digest.iter().take(6).map(|b| format!("{b:02x}")).collect()
}

/// The manifest names the FGA model by path. Include the parsed model contents in
/// protected snapshots so changing that file alone changes the permission revision.
pub fn policy_hash(manifest: &Value, model: Option<&Value>) -> String {
    match model {
        None => manifest_hash(manifest),
        Some(model) => manifest_hash(&json!([manifest, model])),
    }
}

/// Parse `min_snapshot`: an input version, or a full snapshot id `<version>.<hash>`.
pub fn parse_min_snapshot(s: &str) -> Option<u64> {
    s.split('.').next()?.parse().ok()
}

/// Where a snapshot stands against the published permissions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Revision {
    /// Still the one published: a read made against it may be served.
    Current,
    /// A newer publication replaced it: read again against that one.
    Moved,
    /// Postgres could not say: fail now rather than wait for it.
    Unreachable,
}

/// The named parts of every derived tuple, in the order asked for.
fn tuple_parts(derived: &Derived, parts: [&str; 3]) -> BTreeSet<(String, String, String)> {
    let part = |tuple: &Value, name: &str| tuple[name].as_str().unwrap_or_default().to_owned();
    let [a, b, c] = parts;
    let tuples = derived.tuples.iter();
    tuples
        .map(|t| (part(t, a), part(t, b), part(t, c)))
        .collect()
}

/// Whether the tuples another instance installed for `head` are `tuples`. That instance may run
/// another release, which derives others. If they differ, OpenFGA has to answer every check.
async fn installed_the_same(
    pg: &PgStore,
    head: &PublicationHead,
    tuples: &BTreeSet<(String, String, String)>,
) -> bool {
    let installed = pg.in_reach(pg.installed_tuples(head.generation)).await;
    let same = installed.ok().as_ref() == Some(tuples);
    if !same {
        tracing::warn!(
            snapshot = %head.snapshot_id,
            "the installed permissions are not this instance's; OpenFGA answers every check"
        );
    }
    same
}

impl Config {
    /// `active`, the digest of the policy a database serves, if this deployment may replace it.
    fn may_replace<'a>(&self, active: Option<&'a str>) -> Option<&'a str> {
        active.filter(|active| {
            self.replaces_policy.as_deref() == Some(active)
                || self.earlier_digests.iter().any(|digest| digest == active)
        })
    }
}

impl AppState {
    /// Keeps what an in-image connector warned about: a tool it could not run and skipped leaves
    /// a read that otherwise looks complete. The newest few, each once.
    pub(crate) fn keep_warning(&self, connector: &str, log: &serde_json::Value) {
        if log["level"] != "warn" && log["level"] != "error" {
            return;
        }
        let message: String = log["message"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(500)
            .collect();
        let mut all = self.warnings.lock().unwrap();
        let kept = all.entry(connector.to_owned()).or_default();
        kept.retain(|(said, _)| *said != message);
        kept.push((message, seikika_connect::hub::now()));
        let extra = kept.len().saturating_sub(5);
        kept.drain(..extra);
    }

    /// The warnings of the last day, newest first. A job that still has the problem says so again.
    pub(crate) fn warnings_of(&self, connector: &str) -> serde_json::Value {
        let since = seikika_connect::hub::now().saturating_sub(24 * 60 * 60);
        let all = self.warnings.lock().unwrap();
        let kept = all
            .get(connector)
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .rev();
        kept.filter(|(_, at)| *at >= since)
            .map(|(message, at)| {
                serde_json::json!({"message": message, "at": seikika_connect::hub::rfc3339(*at)})
            })
            .collect()
    }

    /// The snapshot published last, if any.
    pub fn snapshot(&self) -> Option<Arc<Published>> {
        self.current.borrow().clone()
    }

    /// Whether `snapshot` is still the published one, here and, in a shared portal, in Postgres.
    pub(crate) async fn permission_revision(&self, snapshot: &Arc<Published>) -> Revision {
        if !self.snapshot().is_some_and(|p| Arc::ptr_eq(snapshot, &p)) {
            return Revision::Moved;
        }
        match &self.pg {
            None => Revision::Current,
            Some(pg) => match self
                .heads
                .ask(
                    || async { pg.published_snapshot().await.ok() },
                    Option::is_none,
                )
                .await
            {
                Some(Some(head))
                    if head.generation == snapshot.permission_generation
                        && head.snapshot_id == snapshot.snapshot_id =>
                {
                    Revision::Current
                }
                Some(_) => Revision::Moved,
                None => Revision::Unreachable,
            },
        }
    }

    /// Keep authorization, identity mapping and the admitted effect on one publication.
    pub(crate) async fn guard_permissions(
        &self,
        snapshot: &Arc<Published>,
    ) -> Result<PermissionGuard, axum::http::StatusCode> {
        let unavailable = axum::http::StatusCode::SERVICE_UNAVAILABLE;
        let local = self
            .publication
            .clone()
            .try_read_owned()
            .map_err(|_| unavailable)?;
        if !self.snapshot().is_some_and(|p| Arc::ptr_eq(snapshot, &p)) {
            return Err(unavailable);
        }
        let database = match &self.pg {
            Some(pg) => Some(
                pg.in_reach(
                    pg.lock_publication(&snapshot.snapshot_id, snapshot.permission_generation),
                )
                .await
                .map_err(|_| unavailable)?
                .ok_or(unavailable)?,
            ),
            None => None,
        };
        Ok(PermissionGuard {
            local: Arc::new(local),
            database,
        })
    }

    /// What `work` in the shared database gives, or an error soon after the database falls silent.
    pub(crate) async fn in_reach<T>(
        &self,
        work: impl Future<Output = Result<T, seikika_store::StoreError>>,
    ) -> Result<T, seikika_store::StoreError> {
        match &self.pg {
            Some(pg) => pg.in_reach(work).await,
            None => work.await,
        }
    }

    /// Whether the database serves a policy that this deployment may not replace.
    pub(crate) fn refused(&self) -> bool {
        self.policy_refused.load(Ordering::Relaxed)
    }

    /// Whether this instance, which has served before, will have the published snapshot in moments.
    pub(crate) fn catching_up(&self) -> bool {
        let since = *self.behind_since.lock().unwrap();
        self.served.load(Ordering::Relaxed)
            && !self.refused()
            && since.is_none_or(|since| since.elapsed() < CATCH_UP)
    }

    /// Whether a snapshot is likely in moments: the first one, or the next.
    pub(crate) fn preparing(&self) -> bool {
        self.catching_up() || !(self.served.load(Ordering::Relaxed) || self.refused())
    }

    /// Whether the published snapshot is behind the inputs, as far as this instance knows.
    fn set_behind(&self, behind: bool) {
        let mut since = self.behind_since.lock().unwrap();
        *since = behind.then(|| since.unwrap_or_else(Instant::now));
    }

    /// Bring the gauges of `/metrics` up to date.
    pub(crate) fn measure(&self) {
        use seikika_telemetry::catalog;
        let since = *self.behind_since.lock().unwrap();
        catalog::set_snapshot_lag(since.map_or(0.0, |since| since.elapsed().as_secs_f64()));
        if let Some(published) = self.snapshot() {
            let age = published.published_at.elapsed().unwrap_or_default();
            catalog::set_snapshot_age(age.as_secs_f64());
            for capability in &self.config.capabilities {
                capability.measure(&published, age);
            }
        }
        let now = seikika_exec::run::now_secs();
        for connector in &self.manifest.connectors {
            for kind in &connector.records {
                if let Some(read) = self.hub.last_read(&connector.name, kind) {
                    catalog::set_connector_lag(&connector.name, kind, now.saturating_sub(read));
                }
                if let Some(policy) = crate::connectors::freshness(connector, kind) {
                    let seconds = policy.as_secs();
                    catalog::set_connector_freshness(&connector.name, kind, seconds);
                }
                let ((failed, incomplete), held) = self.hub.read(|h| {
                    let failed = h.failed_read(&connector.name, kind);
                    let held = h.held_removal(&connector.name, kind);
                    (
                        failed.map_or((0, false), |f| (f.failures, f.incomplete())),
                        held.map_or(0, |held| held.missing),
                    )
                });
                catalog::set_connector_failed_reads(&connector.name, kind, failed);
                catalog::set_connector_incomplete_read(&connector.name, kind, incomplete);
                catalog::set_connector_held_removals(&connector.name, kind, held);
                let never = crate::connectors::never_read(self, connector, kind);
                catalog::set_connector_never_read(&connector.name, kind, never);
            }
        }
        if let Some(pg) = &self.pg {
            let (open, idle) = (pg.pool.size(), pg.pool.num_idle() as u32);
            let limit = pg.pool.options().get_max_connections();
            catalog::set_postgres_connections(open.saturating_sub(idle), idle, limit);
        }
    }

    /// Keep the gauges current for an exporter that pushes, which no scrape brings up to date.
    pub(crate) async fn measure_loop(self: Arc<Self>) {
        loop {
            self.measure();
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }

    /// Start to remove history nothing reads any more, once enough has been added since the last
    /// time. Publication does not wait for it, and a failure is not tried again before the next time.
    fn prune(self: &Arc<Self>, version: u64) {
        let Some(pg) = self.pg.clone() else { return };
        let due = self.pruned.load(Ordering::Relaxed);
        if version < due.saturating_add(PRUNE_EVERY) {
            return;
        }
        self.pruned.store(u64::MAX, Ordering::Relaxed);
        let state = self.clone();
        tokio::spawn(async move {
            if let Err(error) = pg.in_reach(pg.prune_history(KEEP_HISTORY)).await {
                tracing::warn!(%error, "could not remove old history");
            }
            state.pruned.store(version, Ordering::Relaxed);
        });
    }

    /// Wait until the published snapshot covers `version` (or `timeout` passes).
    pub async fn wait_for(&self, version: u64, timeout: Duration) -> Option<Arc<Published>> {
        let mut rx = self.current.subscribe();
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            if let Some(p) = rx.borrow().clone()
                && p.input_version >= version
            {
                return Some(p);
            }
            if tokio::time::timeout_at(deadline, rx.changed())
                .await
                .is_err()
            {
                return None;
            }
        }
    }

    /// The store's inputs and the epoch their version counts in; `None` (logged) if either read
    /// fails, so the publication stays as it was.
    pub(crate) async fn read_inputs(&self) -> Option<(seikika_store::InputSnapshot, String)> {
        let read = async { futures_util::try_join!(self.store.snapshot(), self.store.epoch()) };
        self.in_reach(read)
            .await
            .map_err(|e| tracing::error!(error = %e, "reading the store failed"))
            .ok()
    }

    /// Everything a snapshot serves, computed from `inputs` off the async threads; `None` (logged)
    /// if that panicked, so the last snapshot stays.
    async fn compute(
        &self,
        engine: Option<Arc<Incremental>>,
        inputs: seikika_store::InputSnapshot,
    ) -> Option<Computed> {
        let manifest = self.manifest.clone();
        let previous = self.snapshot();
        let capabilities = self.config.capabilities.clone();
        let shared = self.pg.is_some();
        let guard = self.authz.clone();
        let authz = self
            .authz
            .clone()
            .filter(|_| self.config.authz_checks != crate::decisions::Checks::OpenFga);
        tokio::task::spawn_blocking(move || {
            let mut derived = derive_snapshot(&manifest, &inputs, engine.as_deref());
            let previous = previous.as_deref();
            let parts = Parts::project(&capabilities, &manifest, inputs, &mut derived, previous);
            let misfiled = guard.map_or_else(BTreeSet::new, |authz| {
                crate::access::misfiled(&manifest, authz.model(), &derived.entities)
            });
            (derived.diagnostics).extend(crate::access::wrong_prefix(&misfiled));
            // Indexed before anything is published, so readers don't wait for it.
            let (graph, tuples) = std::thread::scope(|scope| {
                let graph = scope.spawn(|| authz.and_then(|authz| authz.graph(&derived.tuples)));
                let tuples = shared.then(|| tuple_parts(&derived, ["object", "relation", "user"]));
                (graph.join().expect("tuple index"), tuples)
            });
            Computed {
                derived,
                misfiled,
                parts,
                graph,
                tuples,
            }
        })
        .await
        .map_err(|error| {
            tracing::error!(%error, "computing the snapshot failed; the last one is still served");
        })
        .ok()
    }

    /// Computes the snapshot that replaces the one served now. A token whose owner leaves with it
    /// must know them first.
    async fn compute_next(
        &self,
        engine: Option<Arc<Incremental>>,
        inputs: seikika_store::InputSnapshot,
    ) -> Option<Computed> {
        let computed = self.compute(engine, inputs).await?;
        self.hold_tokens().await.then_some(computed)
    }

    async fn recompute_and_publish(
        &self,
        engine: Option<Arc<Incremental>>,
        previous_snapshot: &mut Option<PublicationHead>,
        previous_tuples: &mut Option<BTreeSet<(String, String, String)>>,
        synced: &mut BTreeSet<seikika_authz::Tuple>,
    ) -> Attempt {
        let started = Instant::now();
        let Some((inputs, epoch)) = self.read_inputs().await else {
            return Attempt::Failed;
        };
        let as_of = seikika_store::oldest_observation(&inputs);
        let Some(Computed {
            derived,
            misfiled,
            parts,
            mut graph,
            tuples,
        }) = self.compute_next(engine, inputs).await
        else {
            return Attempt::Failed;
        };
        let input_version: u64 = derived.snapshot.parse().unwrap_or(0);
        let snapshot_id = format!("{input_version}.{}", self.manifest_hash);
        let elapsed = started.elapsed();
        seikika_telemetry::catalog::record_recompute(elapsed.as_secs_f64());
        warn_of_failed_rules(&derived, self.snapshot().as_deref());
        let derived = Arc::new(derived);
        let digests = self.new_policy();
        let _publishing = self.publication.write().await;
        let mut tuples_written = false;
        let mut permission_generation = 0;
        if let (Some(pg), Some(tuples)) = (&self.pg, tuples) {
            let (added, removed, full) = match previous_tuples {
                Some(prev) => (
                    tuples.difference(prev).cloned().collect(),
                    prev.difference(&tuples).cloned().collect(),
                    false,
                ),
                None => (tuples.iter().cloned().collect::<Vec<_>>(), Vec::new(), true),
            };
            let summary = summary_of(&derived, elapsed);
            let all = tuples.iter().cloned().collect::<Vec<_>>();
            let publication = seikika_store::Publication {
                snapshot_id: &snapshot_id,
                input_version,
                manifest_hash: &self.manifest_hash,
                replaces_policy: self.config.may_replace(
                    previous_snapshot
                        .as_ref()
                        .and_then(|head| head.policy_hash()),
                ),
                new_policy: digests.as_deref(),
                summary: &summary,
                added: &added,
                removed: &removed,
                full,
                all: &all,
                previous_snapshot: previous_snapshot.as_ref(),
                audit_days: crate::audit::days(self),
                audit_readers: self.manifest.audit.as_ref().map_or(&[], |a| &a.readers),
            };
            match pg.in_reach(pg.publish_installing(&publication)).await {
                Ok(Some(done)) => {
                    let (head, installed) = (done.head, done.installed);
                    done.audited.iter().for_each(crate::audit::print);
                    // The writer prints these, and stores them once the log can be written again.
                    done.unrecorded
                        .into_iter()
                        .for_each(|e| self.audit.record(e));
                    let ours = installed || installed_the_same(pg, &head, &tuples).await;
                    graph = graph.filter(|_| ours);
                    permission_generation = head.generation;
                    *previous_snapshot = Some(head);
                    // A delta from tuples that are not installed would leave the difference behind.
                    *previous_tuples = ours.then_some(tuples);
                    tuples_written = true;
                }
                Ok(None) => {
                    self.current.send_replace(None);
                    return Attempt::Superseded;
                }
                Err(e) => {
                    tracing::error!(error = %e, "publish failed");
                    return Attempt::Failed;
                }
            }
        }
        // In-memory OpenFGA holds tuples itself: apply the delta before publishing the snapshot,
        // so authorization never lags the data it guards. (With Postgres, OpenFGA reads the view.)
        if let Some(authz) = &self.authz
            && self.pg.is_none()
        {
            let now = tuple_parts(&derived, ["user", "relation", "object"]);
            let added: Vec<_> = now.difference(synced).cloned().collect();
            let removed: Vec<_> = synced.difference(&now).cloned().collect();
            if !removed.is_empty() || !added.is_empty() {
                self.current.send_replace(None);
                while let Err(e) = authz.sync_tuples(&added, &removed).await {
                    tracing::error!(error = %e, "permission publication failed");
                    loop {
                        tokio::time::sleep(self.config.poll).await;
                        match authz.stored_tuples().await {
                            // Recompute the newest input against the actual committed chunks.
                            Ok(Some(actual)) => {
                                *synced = actual;
                                return Attempt::Superseded;
                            }
                            // Older authorizers support only idempotent delta replay.
                            Ok(None) => break,
                            Err(e) => {
                                tracing::error!(error = %e, "cannot read installed permissions")
                            }
                        }
                    }
                }
            }
            *synced = now;
            tuples_written = true;
        }
        let published = Arc::new(Published {
            snapshot_id,
            permission_generation,
            input_version,
            derived,
            misfiled,
            recompute: elapsed,
            published_at: std::time::SystemTime::now(),
            epoch,
            store: self.store.kind(),
            as_of,
            decisions: (tuples_written || self.pg.is_some())
                .then(|| Decisions::new(graph, self.config.authz_checks)),
            by_field: FieldIndex::default(),
            parts,
        });
        let before = self.current.send_replace(Some(published.clone()));
        log_new_problems(before.as_deref(), &published.derived);
        self.hold_tokens().await;
        self.served.store(true, Ordering::Relaxed);
        // While changes keep coming, this instance is never up to date, but it does keep up.
        self.set_behind(false);
        self.prepare_reads(published);
        Attempt::Published
    }

    /// Let the capabilities prepare now, or the first read after a large change waits for it.
    fn prepare_reads(&self, published: Arc<Published>) {
        let capabilities = self.config.capabilities.clone();
        tokio::task::spawn_blocking(move || {
            for capability in &capabilities {
                capability.prepare(&published);
            }
        });
    }

    async fn initial_publication(&self) -> Option<PublicationHead> {
        let pg = self.pg.as_ref()?;
        loop {
            match pg.published_snapshot().await {
                Ok(head) => return head,
                Err(e) => {
                    tracing::error!(error = %e, "cannot read permission publication");
                    tokio::time::sleep(self.config.poll).await;
                }
            }
        }
    }

    async fn debounce_inputs(&self, latest: u64, has_snapshot: bool) {
        let first_seen = Instant::now();
        let mut seen = latest;
        loop {
            tokio::select! {
                _ = self.changed.notified() => {}
                _ = tokio::time::sleep(self.config.debounce) => {}
            }
            let now = self.store.input_version().await.unwrap_or(seen);
            if now == seen || first_seen.elapsed() >= self.config.max_lag || !has_snapshot {
                return;
            }
            seen = now;
        }
    }

    /// The permissions that an in-memory OpenFGA holds already. A loop that starts again after a
    /// failure has written tuples that it no longer knows of.
    async fn installed_tuples(&self) -> BTreeSet<seikika_authz::Tuple> {
        let Some(authz) = &self.authz else {
            return BTreeSet::new();
        };
        if self.snapshot().is_none() || self.pg.is_some() {
            return BTreeSet::new();
        }
        loop {
            match authz.stored_tuples().await {
                Ok(stored) => return stored.unwrap_or_default(),
                Err(error) => tracing::error!(error, "cannot read installed permissions"),
            }
            tokio::time::sleep(self.config.poll).await;
        }
    }

    /// Every digest of this policy, if it may take over from another one by itself.
    fn new_policy(&self) -> Option<Vec<String>> {
        let earlier = self.config.earlier_digests.iter().cloned();
        (self.config.policy_changes == PolicyChanges::New)
            .then(|| earlier.chain([self.manifest_hash.clone()]).collect())
    }

    /// Why this deployment may not replace the policy `active`, if it may not.
    async fn why_not_replace(
        &self,
        active: Option<&str>,
    ) -> Result<Option<&'static str>, seikika_store::StoreError> {
        if self.config.may_replace(active).is_some() {
            return Ok(None);
        }
        let (Some(pg), Some(digests)) = (&self.pg, self.new_policy()) else {
            return Ok(Some("SEIKIKA_POLICY_CHANGES=approved asks for an approval"));
        };
        let served = pg.in_reach(pg.served_before(&digests)).await?;
        Ok(served.then_some("the database served this one before, and the other replaced it"))
    }

    /// Whether the database serves another policy, `active`, that this deployment may not replace.
    /// Says so in the log once for each policy: `reported` is the last one.
    async fn waits_for_approval(
        &self,
        active: Option<&str>,
        reported: &mut Option<Option<String>>,
    ) -> Result<bool, seikika_store::StoreError> {
        if active == Some(&self.manifest_hash) {
            *reported = None;
            self.policy_refused.store(false, Ordering::Relaxed);
            return Ok(false);
        }
        let why = self.why_not_replace(active).await?;
        if reported.as_ref().map(|policy| policy.as_deref()) != Some(active) {
            let policy = active.unwrap_or("unknown");
            match why {
                Some(why) => tracing::warn!(
                    active_policy = policy,
                    candidate_policy = %self.manifest_hash,
                    "permission publication waiting for an authorized predecessor: the database serves another \
                     manifest or access model, and {why}. To replace it with this one, restart with \
                     SEIKIKA_REPLACES_POLICY={policy}"
                ),
                None => tracing::info!(
                    active_policy = policy,
                    candidate_policy = %self.manifest_hash,
                    "this manifest and access model replace the ones that the database serves"
                ),
            }
            *reported = Some(active.map(str::to_owned));
        }
        self.policy_refused.store(why.is_some(), Ordering::Relaxed);
        Ok(why.is_some())
    }

    /// The snapshot loop. Runs until the process exits.
    pub async fn run_snapshot_loop(self: Arc<Self>) {
        let mode = std::env::var("SEIKIKA_DERIVATION").ok();
        let engine = incremental_engine(&self.manifest, mode.as_deref());
        // Bind an authorized rollout to the lifetime of the policy first observed.
        let mut previous_snapshot = self.initial_publication().await;
        let mut previous_tuples = None;
        let mut synced = self.installed_tuples().await;
        let mut reported_policy: Option<Option<String>> = None;
        loop {
            let published = self.snapshot();
            let current = published.as_ref().map(|p| p.input_version);
            // A store that can't be read has not changed: treating it as version 0 recomputed and
            // republished the unchanged catalog as soon as it came back, which replaced the
            // snapshot under every read in flight and emptied the decision cache.
            let head = async { self.pg.as_ref()?.published_snapshot().await.ok()? };
            let (latest, head) = tokio::join!(self.store.input_version(), head);
            let waits = match &head {
                Some(head) => {
                    self.waits_for_approval(head.policy_hash(), &mut reported_policy)
                        .await
                }
                None => Ok(false),
            };
            let (Ok(latest), Ok(waits)) = (latest, waits) else {
                self.set_behind(true);
                tokio::time::sleep(self.config.poll).await;
                continue;
            };
            if waits {
                // This deployment cannot replace the active policy. Keep ingestion available
                // and poll for a rollout, without recomputing the entire catalog each time.
                if published.is_some() {
                    self.current.send_replace(None);
                }
                tokio::time::sleep(self.config.poll).await;
                continue;
            }
            let mut needs_publication = current != Some(latest);
            let mut published_elsewhere = false;
            if let Some(head) = head {
                published_elsewhere =
                    published.is_none_or(|p| p.permission_generation != head.generation);
                needs_publication |= published_elsewhere;
            }
            self.set_behind(needs_publication);
            if needs_publication {
                // Reads here wait for what another instance has published already.
                if !published_elsewhere {
                    self.debounce_inputs(latest, current.is_some()).await;
                }
                let attempt = self
                    .recompute_and_publish(
                        engine.clone(),
                        &mut previous_snapshot,
                        &mut previous_tuples,
                        &mut synced,
                    )
                    .await;
                match attempt {
                    Attempt::Published => self.prune(latest),
                    Attempt::Superseded => {}
                    Attempt::Failed => {
                        seikika_telemetry::catalog::record_publication_failure();
                        tokio::time::sleep(self.config.poll).await;
                    }
                }
                continue;
            }
            // Another instance may take the change. Those that start on it together are done together,
            // and reads wait for the time between the first and the last.
            let idle = match self.pg {
                Some(_) => self.config.poll.min(NOTICE),
                None => self.config.poll,
            };
            tokio::select! {
                _ = self.changed.notified() => {}
                _ = tokio::time::sleep(idle) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_instance_that_keeps_publishing_counts_as_catching_up() {
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "test", "owner": "group:cto", "seikika": "0.5"}
        });
        let state = crate::app_state_with(
            serde_json::from_value(document.clone()).unwrap(),
            &document,
            Arc::new(seikika_store::SharedMem(Default::default())),
            None,
            Default::default(),
            seikika_authz::authn::Authenticator::new(
                seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
                None,
            ),
            None,
        );
        let publish = async || {
            let (mut head, mut tuples, mut synced) = (None, None, BTreeSet::new());
            state
                .recompute_and_publish(None, &mut head, &mut tuples, &mut synced)
                .await
        };
        assert_eq!(publish().await, Attempt::Published);
        let long_ago = Instant::now().checked_sub(CATCH_UP).unwrap();
        *state.behind_since.lock().unwrap() = Some(long_ago);
        state.set_behind(true);
        assert!(!state.catching_up(), "behind for too long");
        // More changes have arrived by the time it is done, so it is behind at once again.
        assert_eq!(publish().await, Attempt::Published);
        state.set_behind(true);
        assert!(state.catching_up());
    }

    /// Nobody reads on the second instance, so nothing tells it of the change but its own look.
    #[tokio::test]
    #[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
    async fn another_instance_notices_a_change_without_being_read() {
        let url =
            std::env::var("SEIKIKA_TEST_DATABASE_URL").expect("M2 supplies its PostgreSQL URL");
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "noticed", "owner": "group:cto", "seikika": "0.5"}
        });
        let mut instances = Vec::new();
        for _ in 0..2 {
            let pg = PgStore::connect(&url).await.unwrap();
            let state = crate::app_state(
                serde_json::from_value(document.clone()).unwrap(),
                &document,
                Arc::new(pg.clone()),
                Some(pg),
                Config {
                    poll: Duration::from_secs(60),
                    ..Config::default()
                },
            );
            tokio::spawn(state.clone().run_snapshot_loop());
            let first = state.wait_for(0, Duration::from_secs(10)).await;
            first.expect("the first snapshot");
            instances.push(state);
        }
        let record = json!({"type":"record", "kind":"thing", "externalId":"one", "data":{}});
        let version = instances[0].store.ingest("things", &[record]).await;
        instances[0].changed.notify_one();
        let version = version.unwrap();
        for state in &instances {
            let seen = state.wait_for(version, Duration::from_secs(5)).await;
            seen.expect("the change");
        }
    }

    #[test]
    fn incremental_refresh_requires_explicit_opt_in() {
        let manifest = Arc::new(
            serde_json::from_value(json!({
                "apiVersion": "seikika.com/v1alpha1",
                "portal": {"name":"test", "owner":"group:cto", "seikika":"0.5"}
            }))
            .unwrap(),
        );
        let inputs = seikika_store::InputSnapshot {
            version: 7,
            ..Default::default()
        };
        for mode in [None, Some("full"), Some("unrecognized")] {
            assert!(incremental_engine(&manifest, mode).is_none());
        }
        for mode in ["verify", "incremental"] {
            let engine = incremental_engine(&manifest, Some(mode)).unwrap();
            let expected = derive_snapshot(&manifest, &inputs, None);
            assert_eq!(derive_snapshot(&manifest, &inputs, Some(&engine)), expected);
            assert_eq!(expected.snapshot, "7");
        }
    }

    #[test]
    fn a_deployment_replaces_only_what_was_approved_or_is_its_own_policy() {
        let config = Config {
            replaces_policy: Some("approved".into()),
            earlier_digests: vec!["ours before".into()],
            ..Config::default()
        };
        for digest in ["approved", "ours before"] {
            assert_eq!(config.may_replace(Some(digest)), Some(digest));
        }
        assert_eq!(config.may_replace(Some("another")), None);
        assert_eq!(config.may_replace(None), None);
        assert_eq!(Config::default().may_replace(Some("another")), None);
    }

    #[test]
    fn who_approves_policy_changes_is_one_of_two_words() {
        assert_eq!(PolicyChanges::parse(""), Ok(PolicyChanges::New));
        assert_eq!(PolicyChanges::parse(" new "), Ok(PolicyChanges::New));
        assert_eq!(
            PolicyChanges::parse("approved"),
            Ok(PolicyChanges::Approved)
        );
        assert!(
            PolicyChanges::parse("aproved")
                .unwrap_err()
                .contains("`approved`")
        );
    }

    #[test]
    fn policy_revision_includes_the_referenced_model() {
        let manifest = json!({"authz": {"model": "policy.fga"}});
        let view = json!({"schema_version":"1.1","type_definitions":[{"type":"service"}]});
        let changed = json!({"schema_version":"1.1","type_definitions":[{"type":"repository"}]});
        assert_ne!(
            policy_hash(&manifest, Some(&view)),
            policy_hash(&manifest, Some(&changed))
        );
        assert_eq!(policy_hash(&manifest, None), manifest_hash(&manifest));
    }
}
