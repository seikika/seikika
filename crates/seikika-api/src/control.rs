//! Connector control on several instances (docs/design/connector-control.md §9).
//!
//! Instances that share a Postgres database elect one leader for connector control. The leader
//! runs the in-image connectors, owns the live [`seikika_connect::Hub`] and stores its state in
//! the transaction that makes each change count. The others keep a copy of that state for reads,
//! and pass the leader whatever changes it: commands to queue or cancel, and what remote
//! connectors send or poll for. When the leader stops, another instance rebuilds the hub from the
//! stored state and carries on.
//!
//! A command is stored as delivered before the connector gets it, so a `run` that a dead leader
//! may have delivered is known to its successor, which fails it instead of running it again.
//!
//! Without Postgres a server is alone: every function here acts on the hub directly.

use crate::state::AppState;
use seikika_connect::Request;
use seikika_connect::core::check::replace_nul;
use seikika_connect::core::hub::HubCore;
use seikika_connect::core::hub::shared::{CommandState, STATE_FORMAT};
use seikika_connect::hub::now_ms;
use seikika_store::control::{Candidate, ControlChanges, ControlState, ControlTx};
use seikika_store::{PgStore, StoreError};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{Notify, RwLock, RwLockReadGuard};
use tokio::task::JoinSet;

/// How long a leader that stops answering keeps the lease.
const LEASE: Duration = Duration::from_secs(10);
const RENEW_EVERY: Duration = Duration::from_secs(3);
/// A leader that could not renew stops this long before its lease runs out, so its connector
/// processes are gone when the next leader starts its own.
const RENEW_MARGIN: Duration = Duration::from_secs(2);
/// How often a standby looks at the lease and the stored state.
const FOLLOW_EVERY: Duration = Duration::from_millis(200);
/// How often a leader looks for calls from the others, and they for its reply.
const CALLS_EVERY: Duration = Duration::from_millis(100);
/// How long a call waits, long enough for a new leader to take over and answer it.
const CALL_TIMEOUT: Duration = Duration::from_secs(20);
/// How long the database has to confirm that an unanswered call is taken back.
const WITHDRAW_TIMEOUT: Duration = Duration::from_secs(5);
const UNCONFIRMED: &str =
    "the database does not confirm changes right now; a synchronous standby may be away";
/// How long a finished command's status can still be read.
const KEEP_FINISHED_MS: u64 = 24 * 3600 * 1000;

/// What this instance may do with connector commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tenure {
    /// No other instance can exist: there is no shared database.
    Alone,
    Standby,
    Leader(i64),
}

/// This instance's part in connector control.
pub struct Control {
    tenure: RwLock<Tenure>,
    /// Each connector's document as last stored. Holding it orders the leader's changes.
    stored: tokio::sync::Mutex<BTreeMap<String, String>>,
    /// Another instance may lead, or the hub may be ahead of what is stored: stop leading.
    lost: Notify,
    /// The hub holds a change that was not stored, so what it holds must not be stored later.
    diverged: AtomicBool,
    holder: String,
    /// The instance the lease names, for operators.
    leader: Mutex<Option<String>>,
    draining: AtomicBool,
    executing: AtomicUsize,
    /// The runs this process is executing. It still is when the database lost their leases.
    pub(crate) runs: Mutex<BTreeSet<String>>,
}

impl Default for Control {
    fn default() -> Self {
        Self {
            tenure: RwLock::new(Tenure::Alone),
            stored: Default::default(),
            lost: Notify::new(),
            diverged: AtomicBool::new(false),
            holder: format!("{}/{}", keeper_prefix(), seikika_store::process_epoch()),
            leader: Mutex::new(None),
            draining: AtomicBool::new(false),
            executing: AtomicUsize::new(0),
            runs: Default::default(),
        }
    }
}

/// Names the keeper that starts this server again when it ends (`seikika serve --detach`), in a
/// word that no other keeper has.
pub const KEEPER: &str = "SEIKIKA_KEEPER";

/// What the names of all servers of this one's keeper start with, or of this host without one.
fn keeper_prefix() -> String {
    let host = std::env::var("HOSTNAME").unwrap_or_else(|_| "instance".into());
    match std::env::var(KEEPER) {
        Ok(keeper) => format!("{host}/{keeper}"),
        Err(_) => host,
    }
}

/// Whether `holder` was an earlier server of the keeper that started `own`. A keeper starts a
/// server only once the one before has ended, so its lease protects nobody.
fn is_predecessor(holder: &str, own: &str, kept: bool) -> bool {
    let keeper = |name: &str| name.rsplit_once('/').map(|(keeper, _)| keeper.to_owned());
    kept && holder != own && keeper(holder).is_some_and(|k| Some(k) == keeper(own))
}

/// Counts one action this instance is carrying out, so a shutdown waits for it.
pub struct Executing(Arc<AppState>);

impl Executing {
    /// Count an action until the returned guard is dropped.
    pub fn start(s: &Arc<AppState>) -> Self {
        s.control.executing.fetch_add(1, Ordering::SeqCst);
        Self(s.clone())
    }
}

impl Drop for Executing {
    fn drop(&mut self) {
        self.0.control.executing.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Permission to change the hub. While one is held, this instance does not stop leading.
pub struct Lead<'a> {
    _tenure: RwLockReadGuard<'a, Tenure>,
    /// `None` when this instance is alone.
    term: Option<i64>,
}

impl Control {
    /// Whether this instance was told to stop and takes no new work.
    pub fn draining(&self) -> bool {
        self.draining.load(Ordering::SeqCst)
    }

    /// Permission to change the hub, or `None` on a standby. Never ask for a second one while
    /// holding one: a leader that is stopping waits for the first.
    pub async fn lead(&self) -> Option<Lead<'_>> {
        let tenure = self.tenure.read().await;
        let term = match *tenure {
            Tenure::Alone => None,
            Tenure::Leader(term) => Some(term),
            Tenure::Standby => return None,
        };
        Some(Lead {
            _tenure: tenure,
            term,
        })
    }

    /// This instance's role and the leader's name, for `/v1/connectors`.
    pub async fn describe(&self) -> Value {
        let role = match *self.tenure.read().await {
            Tenure::Alone => "alone",
            Tenure::Standby => "standby",
            Tenure::Leader(_) => "leader",
        };
        json!({"role": role, "instance": self.holder, "leader": *self.leader.lock().unwrap()})
    }

    /// Refuse while the hub holds a change that was not stored. Ask with `stored` held: until this
    /// instance has stopped leading, a later change would store the lost one along with its own,
    /// after whoever asked for it was told that it failed.
    fn trusted(&self) -> Result<(), String> {
        if self.diverged.load(Ordering::SeqCst) {
            return Err("this instance is giving up connector control".into());
        }
        Ok(())
    }

    fn see_leader(&self, leader: Option<String>) {
        *self.leader.lock().unwrap() = leader;
    }
}

fn candidate(s: &AppState) -> Candidate<'_> {
    Candidate {
        portal: &s.manifest.portal.name,
        holder: &s.control.holder,
        policy: &s.manifest_hash,
        format: STATE_FORMAT,
        ttl: LEASE,
    }
}

fn shared(s: &AppState) -> Result<&PgStore, String> {
    s.pg.as_ref().ok_or_else(|| "no shared database".to_owned())
}

/// Store a batch of `connector`'s records, unless another instance leads by now.
pub async fn store_batch(
    s: &AppState,
    lead: &Lead<'_>,
    connector: &str,
    batch: &[Value],
) -> Result<u64, StoreError> {
    match (lead.term, &s.pg) {
        (Some(term), Some(pg)) => {
            let storing = pg.ingest_as_leader(&s.manifest.portal.name, term, connector, batch);
            let stored = pg.in_reach(storing).await;
            if matches!(stored, Err(StoreError::Conflict(_))) {
                s.control.lost.notify_one();
            }
            stored
        }
        _ => s.store.ingest(connector, batch).await,
    }
}

/// Store a connector's notifications, unless another instance leads by now.
pub async fn store_notifications(
    s: &AppState,
    lead: &Lead<'_>,
    changes: Vec<seikika_store::notifications::Change>,
) -> Result<(), StoreError> {
    let stored = crate::notifications::send(s, lead.term, changes).await;
    if matches!(stored, Err(StoreError::Conflict(_))) {
        s.control.lost.notify_one();
    }
    stored
}

/// Which connectors' documents to compare with the stored ones, besides those whose commands
/// changed.
#[derive(Clone, Copy)]
enum Touched<'a> {
    One(&'a str),
    All,
}

/// `state` as Postgres can store it. One document that it refuses would keep everything else from
/// being stored too, so this does not rely on what checked the document's parts before.
fn document(state: impl serde::Serialize) -> Result<Value, serde_json::Error> {
    let mut state = serde_json::to_value(state)?;
    replace_nul(&mut state);
    Ok(state)
}

/// What the hub holds that `stored` does not, and the connector documents to remember once it is
/// stored.
fn unsaved(
    s: &AppState,
    stored: &BTreeMap<String, String>,
    touched: Touched<'_>,
) -> Result<(ControlChanges, BTreeMap<String, String>), String> {
    let confinement = s.confinement.lock().unwrap().clone();
    s.hub.update(|h| {
        let ids = h.take_changed();
        let commands: Vec<CommandState> =
            ids.iter().filter_map(|id| h.command_document(id)).collect();
        let mut names: BTreeSet<String> = ids
            .iter()
            .filter_map(|id| Some(h.command(id)?.connector.clone()))
            .collect();
        match touched {
            Touched::One(name) => {
                names.insert(name.to_owned());
            }
            Touched::All => names.extend(s.manifest.connectors.iter().map(|c| c.name.clone())),
        }
        let encoded = (|| {
            let mut changes = ControlChanges {
                seq: i64::try_from(h.sequence()).unwrap_or(i64::MAX),
                ..Default::default()
            };
            let mut documents = BTreeMap::new();
            for name in names {
                let state = document(h.connector_document(&name))?;
                let started = confinement.get(&name).map(|c| c.as_str().to_owned());
                let text = format!("{started:?}{state}");
                if stored.get(&name) != Some(&text) {
                    changes.connectors.push((name.clone(), state, started));
                    documents.insert(name, text);
                }
            }
            for c in &commands {
                let state = document(c)?;
                changes.commands.push((c.id().to_owned(), state));
            }
            Ok((changes, documents))
        })();
        encoded.map_err(|e: serde_json::Error| {
            h.mark_changed(ids);
            e.to_string()
        })
    })
}

async fn save(
    mut tx: ControlTx<'_>,
    changes: &ControlChanges,
    reply: Option<(&str, &Value)>,
) -> Result<(), StoreError> {
    tx.save(changes).await?;
    if let Some((call, reply)) = reply {
        tx.reply(call, reply).await?;
    }
    tx.commit().await
}

/// Commands taken out of the hub's list of changes. Dropped before they are stored, for example
/// because the task storing them was stopped, they go back on it.
struct Taken<'a> {
    s: &'a AppState,
    ids: BTreeSet<String>,
}

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        let ids = std::mem::take(&mut self.ids);
        if !ids.is_empty() {
            self.s.hub.update(|h| h.mark_changed(ids));
        }
    }
}

/// Store what changed in the hub. After an error the changes are still marked, so the next call
/// stores them.
async fn flush(
    s: &AppState,
    lead: &Lead<'_>,
    touched: Touched<'_>,
    forgotten: Vec<String>,
    reply: Option<(&str, &Value)>,
) -> Result<(), String> {
    let Some(term) = lead.term else {
        return Ok(());
    };
    let mut stored = s.control.stored.lock().await;
    s.control.trusted()?;
    let (mut changes, documents) = unsaved(s, &stored, touched)?;
    let mut taken = Taken {
        s,
        ids: changes.commands.iter().map(|(id, _)| id.clone()).collect(),
    };
    changes.forgotten = forgotten;
    if changes.connectors.is_empty()
        && changes.commands.is_empty()
        && changes.forgotten.is_empty()
        && reply.is_none()
    {
        return Ok(());
    }
    let storing = async { save(begin(s, term).await?, &changes, reply).await };
    if let Err(e) = s.in_reach(storing).await {
        if matches!(e, StoreError::Io(_)) {
            // Trying again would fail the same way, for every connector. Go on from what is stored.
            tracing::error!(error = %e, "the database refuses the connector state; starting again from what it holds");
            drop(Unstored(Some(&s.control)));
        }
        return Err(e.to_string());
    }
    taken.ids.clear();
    stored.extend(documents);
    Ok(())
}

async fn begin(s: &AppState, term: i64) -> Result<ControlTx<'_>, StoreError> {
    let pg = shared(s).map_err(StoreError::Io)?;
    let tx = pg.begin_control(&s.manifest.portal.name, term).await;
    if matches!(tx, Err(StoreError::Conflict(_))) {
        s.control.lost.notify_one();
    }
    tx
}

/// Store what `connector`'s last messages changed, before anyone is told they were applied.
pub async fn flush_connector(s: &AppState, lead: &Lead<'_>, connector: &str) -> Result<(), String> {
    flush(s, lead, Touched::One(connector), vec![], None).await
}

/// A change made to the hub and not stored yet. Dropped before it is, this instance stops
/// leading: its hub holds something no other instance knows, and the stored state counts.
struct Unstored<'a>(Option<&'a Control>);

impl Drop for Unstored<'_> {
    fn drop(&mut self) {
        if let Some(control) = self.0 {
            control.diverged.store(true, Ordering::SeqCst);
            control.lost.notify_one();
        }
    }
}

/// What the database says when a change is made, and stays true until the change is stored.
#[derive(Default)]
struct Facts {
    /// Those of the action runs asked about that have ended.
    ended: Vec<String>,
    input_version: u64,
}

/// Change the hub and store the change, answering `call` in the same transaction. `runs` are the
/// action runs the change depends on.
async fn change<T>(
    s: &AppState,
    lead: &Lead<'_>,
    (connector, call, runs): (&str, Option<&str>, Option<&[String]>),
    apply: impl FnOnce(&mut HubCore, &Facts) -> T,
    reply: impl FnOnce(&T) -> Value,
) -> Result<T, String> {
    let term = lead.term.ok_or("this instance does not share its hub")?;
    let mut stored = s.control.stored.lock().await;
    s.control.trusted()?;
    let asking = async {
        let mut tx = begin(s, term).await?;
        let waits = match call {
            Some(call) => tx.waits(call).await?,
            None => true,
        };
        let facts = match runs {
            Some(runs) if waits => Facts {
                ended: tx.ended_runs(runs).await?,
                input_version: tx.input_version().await?,
            },
            _ => Facts::default(),
        };
        Ok((tx, waits, facts))
    };
    let (tx, waits, facts) = s.in_reach(asking).await.map_err(|e| e.to_string())?;
    if !waits {
        return Err("the caller stopped waiting".into());
    }
    let mut unstored = Unstored(Some(&s.control));
    let out = s.hub.update(|h| apply(h, &facts));
    let answer = call.map(|c| {
        let mut reply = reply(&out);
        replace_nul(&mut reply);
        (c, reply)
    });
    let (changes, documents) = unsaved(s, &stored, Touched::One(connector))?;
    let saving = save(tx, &changes, answer.as_ref().map(|(c, v)| (*c, v)));
    s.in_reach(saving).await.map_err(|e| e.to_string())?;
    unstored.0 = None;
    stored.extend(documents);
    Ok(out)
}

/// Run `work` to its end even if the request that asked for it goes away: stopping between a
/// change and its storage would cost this instance the lead.
async fn finish<T: Send + 'static>(
    work: impl Future<Output = Result<T, String>> + Send + 'static,
) -> Result<T, String> {
    tokio::spawn(work).await.map_err(|e| e.to_string())?
}

/// A queued command, as the instance that asked for it needs it.
fn queued(h: &HubCore, id: &str) -> Value {
    json!({"id": id, "command": h.command_document(id)})
}

async fn enqueue_leading(
    s: &AppState,
    lead: &Lead<'_>,
    r: Request,
    call: Option<&str>,
) -> Result<String, String> {
    if lead.term.is_none() {
        return Ok(s.hub.enqueue(r));
    }
    let connector = r.connector.clone();
    let (id, _) = change(
        s,
        lead,
        (&connector, call, None),
        |h, _| {
            let id = h.enqueue(r, now_ms());
            let doc = queued(h, &id);
            (id, doc)
        },
        |(_, doc)| doc.clone(),
    )
    .await?;
    Ok(id)
}

/// Queue a command, here or on the leader, and return its id. The hub here knows the id when this
/// returns.
///
/// # Errors
///
/// No instance leads, or the leader did not answer: the command was not queued.
pub async fn enqueue(s: &Arc<AppState>, r: Request) -> Result<String, String> {
    let request = json!({"op": "enqueue", "request": request_document(&r)});
    let here = s.clone();
    let queued = finish(async move {
        match here.control.lead().await {
            Some(lead) => enqueue_leading(&here, &lead, r, None).await.map(Some),
            None => Ok(None),
        }
    });
    if let Some(id) = queued.await? {
        return Ok(id);
    }
    let reply = relay(s, request).await?;
    let id = reply["id"]
        .as_str()
        .ok_or_else(|| refusal(&reply))?
        .to_owned();
    if let Ok(c) = serde_json::from_value::<CommandState>(reply["command"].clone()) {
        s.hub.update(|h| {
            // The copy may already be ahead of this answer.
            if h.command(&id).is_none() {
                h.load_command(c);
            }
        });
    }
    Ok(id)
}

/// What to cancel, and why.
#[derive(Clone, Debug)]
pub struct Cancel {
    pub id: String,
    pub reason: String,
    /// The connector to tell about a command the hub no longer holds.
    pub unknown_to: Option<String>,
}

async fn cancel_leading(
    s: &AppState,
    lead: &Lead<'_>,
    c: &Cancel,
    call: Option<&str>,
) -> Result<bool, String> {
    let apply = |h: &mut HubCore| match &c.unknown_to {
        None => h.cancel(&c.id, &c.reason, now_ms()),
        Some(connector) => h.cancel_unknown(connector, &c.id, &c.reason),
    };
    if lead.term.is_none() {
        return Ok(s.hub.update(apply));
    }
    let known = || s.hub.read(|h| Some(h.command(&c.id)?.connector.clone()));
    let connector = c.unknown_to.clone().or_else(known).unwrap_or_default();
    change(
        s,
        lead,
        (&connector, call, None),
        |h, _| apply(h),
        |sent| json!({"sent": sent}),
    )
    .await
}

/// Stop a command, here or on the leader. Returns whether a `cancel` goes to its connector.
pub async fn cancel(s: &Arc<AppState>, c: Cancel) -> Result<bool, String> {
    let request =
        json!({"op": "cancel", "id": c.id, "reason": c.reason, "unknown_to": c.unknown_to});
    let here = s.clone();
    let cancelled = finish(async move {
        match here.control.lead().await {
            Some(lead) => cancel_leading(&here, &lead, &c, None).await.map(Some),
            None => Ok(None),
        }
    });
    if let Some(sent) = cancelled.await? {
        return Ok(sent);
    }
    let reply = relay(s, request).await?;
    reply["sent"].as_bool().ok_or_else(|| refusal(&reply))
}

/// Deliver what `connector` may take now. It is stored as delivered first.
async fn deliver(
    s: &AppState,
    lead: &Lead<'_>,
    connector: &str,
    call: Option<&str>,
) -> Result<Vec<Value>, String> {
    if s.control.draining() {
        return Err("this instance is stopping".into());
    }
    let runs = s.hub.read(|h| h.queued_runs(connector));
    let ids: Vec<String> = runs.iter().map(|(_, run)| run.clone()).collect();
    change(
        s,
        lead,
        (connector, call, Some(&ids)),
        |h, facts| {
            // The instance that asked for it died, and its run was failed with its effect
            // unknown: starting it now would surprise whoever runs the action again.
            for (id, _) in runs.iter().filter(|(_, run)| facts.ended.contains(run)) {
                h.cancel(id, "its action run has ended", now_ms());
            }
            // A run queued since `runs` was read waits for the next delivery's check.
            let late = h.queued_runs(connector).iter().any(|r| !runs.contains(r));
            if late {
                return vec![];
            }
            let messages = h.dispatch(connector, now_ms());
            h.set_scan_bases(&messages, facts.input_version);
            messages
        },
        |messages| json!({"commands": messages}),
    )
    .await
}

/// Deliver what `connector` may take, waiting up to `wait` for work.
pub async fn take(s: &Arc<AppState>, connector: &str, wait: Duration) -> Vec<Value> {
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        let changed = s.hub.changed();
        let ready = s.hub.read(|h| h.deliverable(connector, now_ms()));
        let taken = match s.control.lead().await.map(|lead| lead.term) {
            Some(None) => {
                let left = deadline.saturating_duration_since(tokio::time::Instant::now());
                return s.hub.take(connector, left).await;
            }
            _ if !ready => Ok(vec![]),
            Some(Some(_)) => {
                let (here, connector) = (s.clone(), connector.to_owned());
                finish(async move {
                    match here.control.lead().await {
                        Some(lead) => deliver(&here, &lead, &connector, None).await,
                        None => Ok(vec![]),
                    }
                })
                .await
            }
            None => relay(s, json!({"op": "take", "connector": connector}))
                .await
                .map(|r| r["commands"].as_array().cloned().unwrap_or_default()),
        };
        match taken {
            Ok(messages) if !messages.is_empty() => return messages,
            Ok(_) => {}
            Err(e) => {
                tracing::debug!(connector, error = %e, "could not deliver connector commands");
                tokio::time::sleep(CALLS_EVERY).await;
            }
        }
        if tokio::time::Instant::now() >= deadline {
            return vec![];
        }
        let tick = tokio::time::Instant::now() + Duration::from_secs(1);
        let _ = tokio::time::timeout_at(deadline.min(tick), changed).await;
    }
}

/// A batch a remote connector sent to this instance, applied by the leader. Returns the status,
/// headers and body to answer with.
pub async fn relay_ingest(
    s: &AppState,
    connector: &str,
    numbered: (Option<&str>, Option<&str>),
    messages: &[Value],
) -> Result<Value, String> {
    let (instance, batch) = numbered;
    relay(
        s,
        json!({"op": "ingest", "connector": connector, "instance": instance, "batch": batch,
               "messages": messages}),
    )
    .await
}

fn refusal(reply: &Value) -> String {
    reply["error"]
        .as_str()
        .unwrap_or("the instance that leads connector control sent no answer")
        .to_owned()
}

/// Pass a request to the leader through the database and wait for its answer. A request the
/// leader has not answered when this gives up is taken back, so it cannot take effect later.
async fn relay(s: &AppState, mut request: Value) -> Result<Value, String> {
    replace_nul(&mut request);
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let pg = shared(s)?;
    let n = CALLS.fetch_add(1, Ordering::Relaxed);
    let id = format!("{}/{n}", s.control.holder);
    // A request expires before this gives up, also when it first waited for a connection. One that
    // the database confirms later has no effect.
    let ttl = CALL_TIMEOUT - seikika_store::pg::ACQUIRE_TIMEOUT;
    let deadline = tokio::time::Instant::now() + CALL_TIMEOUT;
    let asking = pg.in_reach(pg.put_call(&id, &s.manifest.portal.name, &request, ttl));
    tokio::time::timeout_at(deadline, asking)
        .await
        .map_err(|_| UNCONFIRMED.to_owned())?
        .map_err(|e| e.to_string())?;
    let replying = async {
        loop {
            tokio::time::sleep(CALLS_EVERY).await;
            if let Ok(Some(reply)) = pg.in_reach(pg.take_reply(&id)).await {
                return reply;
            }
        }
    };
    if let Ok(reply) = tokio::time::timeout_at(deadline, replying).await {
        return Ok(reply);
    }
    let withdrawing = async {
        if pg.in_reach(pg.withdraw_call(&id)).await? {
            return Ok(Err("no instance leads connector control right now".into()));
        }
        let reply = pg.in_reach(pg.take_reply(&id)).await?;
        Ok(reply.ok_or_else(|| "the answer to a connector request was lost".into()))
    };
    tokio::time::timeout(WITHDRAW_TIMEOUT, withdrawing)
        .await
        .map_err(|_| UNCONFIRMED.to_owned())?
        .map_err(|e: StoreError| e.to_string())?
}

fn request_document(r: &Request) -> Value {
    json!({"connector": r.connector, "command": r.command, "kind": r.kind, "kinds": r.kinds,
           "external_ids": r.external_ids, "selector": r.selector, "since": r.since,
           "reason": r.reason, "priority": r.priority, "timeout_ms": r.timeout_ms,
           "requested_by": r.requested_by, "body": r.body, "idempotent": r.idempotent,
           "keep_records": r.keep_records, "accept_removals": r.accept_removals})
}

fn request_from(v: &Value) -> Result<Request, String> {
    let command = ["refresh", "resync", "preview", "run"]
        .into_iter()
        .find(|c| v["command"] == *c)
        .ok_or("unknown connector command")?;
    let text = |k: &str| v[k].as_str().map(str::to_owned);
    let list = |k: &str| -> Vec<String> {
        let items = v[k].as_array().into_iter().flatten();
        items.filter_map(Value::as_str).map(str::to_owned).collect()
    };
    let object = |k: &str| Some(v[k].clone()).filter(|v| !v.is_null());
    Ok(Request {
        kind: text("kind"),
        kinds: list("kinds"),
        external_ids: list("external_ids"),
        selector: object("selector"),
        since: text("since"),
        reason: text("reason").unwrap_or_default(),
        requested_by: text("requested_by").unwrap_or_default(),
        body: object("body"),
        idempotent: v["idempotent"] == true,
        keep_records: v["keep_records"] == true,
        accept_removals: v["accept_removals"]
            .as_u64()
            .and_then(|n| n.try_into().ok()),
        ..Request::new(
            v["connector"].as_str().ok_or("no connector named")?,
            command,
            v["priority"].as_str().unwrap_or_default(),
            v["timeout_ms"].as_u64().unwrap_or_default(),
        )
    })
}

/// Carry out one call from another instance. The functions that change the hub answer it
/// themselves; what is returned here is an answer still to be stored.
async fn answer(
    s: &Arc<AppState>,
    lead: &Lead<'_>,
    call: &str,
    request: &Value,
) -> Result<Option<Value>, String> {
    let text = |k: &str| request[k].as_str().unwrap_or_default();
    match text("op") {
        "enqueue" => {
            let r = request_from(&request["request"])?;
            enqueue_leading(s, lead, r, Some(call)).await?;
        }
        "cancel" => {
            let c = Cancel {
                id: text("id").to_owned(),
                reason: text("reason").to_owned(),
                unknown_to: request["unknown_to"].as_str().map(str::to_owned),
            };
            cancel_leading(s, lead, &c, Some(call)).await?;
        }
        "take" => {
            deliver(s, lead, text("connector"), Some(call)).await?;
        }
        "ingest" => {
            let numbered = (request["instance"].as_str(), request["batch"].as_str());
            let messages = request["messages"].as_array().cloned().unwrap_or_default();
            let connector = text("connector");
            let r = crate::routes::apply_ingest(s, lead, connector, numbered, messages).await;
            return crate::routes::response_document(r).await.map(Some);
        }
        other => return Err(format!("unknown connector call {other:?}")),
    }
    Ok(None)
}

async fn serve_call(s: Arc<AppState>, call: String, request: Value) {
    let Some(lead) = s.control.lead().await else {
        return;
    };
    let reply = match answer(&s, &lead, &call, &request).await {
        Ok(None) => return,
        Ok(Some(reply)) => reply,
        Err(e) => {
            tracing::warn!(op = %request["op"], error = %e, "could not carry out another instance's connector request");
            // Leave it open for the next leader when this one is stopping.
            if s.control.draining() {
                return;
            }
            json!({"error": e})
        }
    };
    let stored = flush(&s, &lead, Touched::All, vec![], Some((&call, &reply))).await;
    if let Err(e) = stored {
        tracing::warn!(error = %e, "could not answer another instance's connector request");
    }
}

/// Carry out what other instances ask for, until dropped.
async fn serve_calls(s: &Arc<AppState>, pg: &PgStore) {
    let mut serving = JoinSet::new();
    let mut ids = BTreeMap::new();
    loop {
        while let Some(done) = serving.try_join_next_with_id() {
            let task = done.map_or_else(|e| e.id(), |(id, ())| id);
            ids.remove(&task.to_string());
        }
        let busy: Vec<String> = ids.values().cloned().collect();
        match pg
            .in_reach(pg.open_calls(&s.manifest.portal.name, &busy))
            .await
        {
            Ok(calls) => {
                for (id, request) in calls {
                    let task = serving.spawn(serve_call(s.clone(), id.clone(), request));
                    ids.insert(task.id().to_string(), id);
                }
            }
            Err(e) => tracing::debug!(error = %e, "could not read connector calls"),
        }
        tokio::time::sleep(CALLS_EVERY).await;
    }
}

/// Renew the lease until it is lost or cannot be renewed in time.
async fn keep_lease(s: &AppState, pg: &PgStore, term: i64) {
    let mut held = Instant::now();
    loop {
        tokio::time::sleep(RENEW_EVERY).await;
        // Renew again and again until the margin, however long the database takes to answer.
        loop {
            let asked = Instant::now();
            let left = (LEASE - RENEW_MARGIN).saturating_sub(held.elapsed());
            if left.is_zero() {
                tracing::warn!("could not renew the connector control lease in time");
                return;
            }
            match tokio::time::timeout(left, pg.renew_control(candidate(s), term)).await {
                Ok(Ok(true)) => {
                    held = asked;
                    break;
                }
                Ok(Ok(false)) => {
                    tracing::warn!("another instance or policy took over connector control");
                    return;
                }
                Ok(Err(e)) => {
                    tracing::warn!(error = %e, "could not renew the connector control lease");
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
                Err(_) => {}
            }
        }
    }
}

/// Mark what only time changes, store what is not stored yet and forget old commands, until
/// dropped.
async fn housekeeping(s: &AppState, pg: &PgStore) {
    let mut tick = 0u32;
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        tick = tick.wrapping_add(1);
        let Some(lead) = s.control.lead().await else {
            continue;
        };
        let forgotten = s.hub.update(|h| {
            for c in &s.manifest.connectors {
                h.maintain(&c.name, now_ms());
            }
            if tick.is_multiple_of(60) {
                h.forget_finished(now_ms().saturating_sub(KEEP_FINISHED_MS))
            } else {
                vec![]
            }
        });
        if let Err(e) = flush(s, &lead, Touched::All, forgotten, None).await {
            tracing::warn!(error = %e, "could not store connector state");
        }
        if tick.is_multiple_of(60)
            && let Err(e) = pg
                .in_reach(pg.drop_stale_calls(&s.manifest.portal.name))
                .await
        {
            tracing::debug!(error = %e, "could not drop old connector calls");
        }
    }
}

/// Read stored documents into `h`.
fn load(h: &mut HubCore, state: &ControlState) {
    h.resume_sequence(u64::try_from(state.seq).unwrap_or_default());
    for (name, doc, _) in &state.connectors {
        match serde_json::from_value(doc.clone()) {
            Ok(doc) => h.load_connector(name, doc),
            Err(e) => tracing::error!(connector = %name, error = %e, "cannot read stored state"),
        }
    }
    for doc in &state.commands {
        match serde_json::from_value(doc.clone()) {
            Ok(doc) => h.load_command(doc),
            Err(e) => tracing::error!(error = %e, "cannot read a stored connector command"),
        }
    }
}

/// What a connector's reads and cursors depend on: its declaration and, for a program that ships
/// with Seikika, the version.
fn definition(c: &seikika_model::manifest::Connector) -> String {
    let version = match c.package.starts_with("builtin:") {
        true => crate::connectors::SEIKIKA_VERSION,
        false => "",
    };
    crate::state::manifest_hash(&json!([c.package, c.runtime, c.config, c.records, version]))
}

/// Rebuild the hub from the stored state as the leader of `term`.
async fn take_over(s: &Arc<AppState>, pg: &PgStore, term: i64) -> Result<(), StoreError> {
    let state = pg
        .in_reach(pg.control_state(&s.manifest.portal.name, 0))
        .await?;
    let mut hub = HubCore::new();
    load(&mut hub, &state);
    hub.take_over(now_ms());
    for c in &s.manifest.connectors {
        // Something may have changed at the source while no instance was reading it.
        let rescan = crate::connectors::unscheduled(c);
        hub.define(&c.name, &definition(c), &c.records, &rescan);
    }
    for (id, connector, kind, base) in hub.scan_bases() {
        match base {
            Some(base) => {
                let seen = pg
                    .in_reach(pg.records_since(&connector, &kind, base))
                    .await?;
                hub.restore_scan(&id, &kind, seen);
            }
            None => hub.taint_scan(&id, &kind),
        }
    }
    let mut tenure = s.control.tenure.write().await;
    s.control.stored.lock().await.clear();
    s.hub.update(|h| *h = hub);
    s.confinement.lock().unwrap().clear();
    s.control.diverged.store(false, Ordering::SeqCst);
    *tenure = Tenure::Leader(term);
    Ok(())
}

/// Release the lease of the server that this one's keeper ran before it, if that is `holder`.
async fn end_predecessor(s: &AppState, pg: &PgStore, holder: Option<&str>, term: i64) -> bool {
    let kept = std::env::var_os(KEEPER).is_some();
    let Some(holder) = holder.filter(|h| is_predecessor(h, &s.control.holder, kept)) else {
        return false;
    };
    let portal = &s.manifest.portal.name;
    let released = pg.in_reach(pg.release_control(portal, term)).await.is_ok();
    if released {
        tracing::info!(instance = %holder, "the server before this one ended; taking connector control over");
    }
    released
}

/// Follow the leader's state until this instance takes over. Returns its term.
async fn follow(s: &Arc<AppState>, pg: &PgStore) -> i64 {
    let portal = &s.manifest.portal.name;
    // The hub may hold what a former leadership here never stored: start from nothing.
    let mut seen: Option<i64> = None;
    let mut tried: Option<Instant> = None;
    let mut forgot = Instant::now();
    loop {
        let view = match pg.in_reach(pg.control_view(portal)).await {
            Ok(view) => view,
            Err(e) => {
                tracing::debug!(error = %e, "could not read the connector control lease");
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
        };
        if end_predecessor(s, pg, view.holder.as_deref(), view.term).await {
            continue;
        }
        s.control.see_leader(view.holder.clone());
        if seen.is_none_or(|rev| rev < view.rev)
            && let Ok(state) = pg
                .in_reach(pg.control_state(portal, seen.unwrap_or(0)))
                .await
        {
            s.hub.update(|h| {
                if seen.is_none() {
                    *h = HubCore::new();
                }
                load(h, &state);
            });
            let mut started = s.confinement.lock().unwrap();
            for (name, _, how) in &state.connectors {
                match how.as_deref().and_then(crate::confine::Started::parse) {
                    Some(how) => started.insert(name.clone(), how),
                    None => started.remove(name),
                };
            }
            seen = Some(state.rev);
        }
        if forgot.elapsed() > Duration::from_secs(60) {
            forgot = Instant::now();
            s.hub
                .update(|h| h.forget_finished(now_ms().saturating_sub(KEEP_FINISHED_MS)));
        }
        if view.holder.is_none()
            && !s.control.draining()
            && tried.is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
        {
            tried = Some(Instant::now());
            match pg.in_reach(pg.claim_control(candidate(s))).await {
                Ok(Some(term)) => return term,
                Ok(None) => {}
                Err(e) => tracing::debug!(error = %e, "could not claim connector control"),
            }
        }
        tokio::time::sleep(FOLLOW_EVERY).await;
    }
}

/// Completes once this instance is stopping and no connector process it supervises is carrying
/// out an action.
async fn drained(s: &AppState) {
    while !(s.control.draining() && s.hub.read(HubCore::supervised_runs) == 0) {
        tokio::time::sleep(CALLS_EVERY).await;
    }
}

/// Lead connector control until the lease is lost or this instance stops.
async fn serve_term(s: &Arc<AppState>, pg: &PgStore, term: i64) {
    if let Err(e) = take_over(s, pg, term).await {
        tracing::error!(error = %e, "could not take over connector control");
        return;
    }
    s.control.see_leader(Some(s.control.holder.clone()));
    tracing::info!(term, instance = %s.control.holder, "leading connector control");
    let mut connectors = JoinSet::new();
    crate::connectors::spawn_in_image(s, &mut connectors);
    connectors.spawn(crate::connectors::freshness_loop(s.clone()));
    tokio::select! {
        () = keep_lease(s, pg, term) => {}
        () = serve_calls(s, pg) => {}
        () = housekeeping(s, pg) => {}
        () = s.control.lost.notified() => {
            tracing::warn!("connector control state could not be stored, or another instance leads");
        }
        () = drained(s) => tracing::info!("handing connector control over"),
    }
    // Stops every connector process before another instance starts its own.
    connectors.shutdown().await;
    if !s.control.diverged.load(Ordering::SeqCst)
        && let Some(lead) = s.control.lead().await
    {
        let last = flush(s, &lead, Touched::All, vec![], None);
        let _ = tokio::time::timeout(Duration::from_secs(2), last).await;
    }
}

/// Take part in connector control until the process exits: follow the leader, and lead when the
/// lease is free. Without a shared database this instance leads alone.
pub async fn start(s: &Arc<AppState>) {
    let s = s.clone();
    let Some(pg) = s.pg.clone() else {
        tokio::spawn(async move {
            let mut connectors = JoinSet::new();
            crate::connectors::spawn_in_image(&s, &mut connectors);
            connectors.spawn(crate::connectors::freshness_loop(s.clone()));
            while connectors.join_next().await.is_some() {}
        });
        return;
    };
    // Before the first request, so that none changes the hub of an instance that may not lead.
    *s.control.tenure.write().await = Tenure::Standby;
    tokio::spawn(async move {
        loop {
            let term = follow(&s, &pg).await;
            serve_term(&s, &pg, term).await;
            let mut tenure = s.control.tenure.write().await;
            let released = pg.release_control(&s.manifest.portal.name, term);
            match tokio::time::timeout(Duration::from_secs(2), released).await {
                Ok(Ok(())) => {}
                _ => tracing::warn!("could not release connector control; its lease will expire"),
            }
            *tenure = Tenure::Standby;
        }
    });
}

/// Stop taking work: `/readyz` fails, no action starts, and connector control moves to another
/// instance once no action depends on a connector process here. Returns when the actions this
/// instance carries out have ended, or after `grace`.
pub async fn drain(s: &AppState, grace: Duration) {
    s.control.draining.store(true, Ordering::SeqCst);
    let deadline = Instant::now() + grace;
    let leads = async || matches!(*s.control.tenure.read().await, Tenure::Leader(_));
    while Instant::now() < deadline {
        if s.control.executing.load(Ordering::SeqCst) == 0 && !leads().await {
            return;
        }
        tokio::time::sleep(CALLS_EVERY).await;
    }
    tracing::warn!("stopping with work in progress: its effect will be recorded as unknown");
    if leads().await {
        s.control.lost.notify_one();
        let handed_over = async {
            while leads().await {
                tokio::time::sleep(CALLS_EVERY).await;
            }
        };
        let _ = tokio::time::timeout(Duration::from_secs(1), handed_over).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_server_of_the_same_keeper_is_a_predecessor() {
        let own = "host/k1/b";
        assert!(is_predecessor("host/k1/a", own, true));
        for other in ["host/k2/a", "other/k1/a", "host/a", "a", own] {
            assert!(!is_predecessor(other, own, true), "{other}");
        }
        // Without a keeper, another instance on the same host may still be running.
        assert!(!is_predecessor("host/a", "host/b", false));
    }

    async fn sql(pg: &PgStore, statement: &'static str) {
        sqlx::raw_sql(statement).execute(&pg.pool).await.unwrap();
    }

    fn refresh(id: &str) -> Request {
        Request {
            kind: Some("thing".into()),
            external_ids: vec![id.into()],
            ..Request::new("things", "refresh", "interactive", 60_000)
        }
    }

    /// A portal of this name, whose connector control this instance leads.
    async fn leading(portal: &str) -> (Arc<AppState>, PgStore, i64) {
        let url =
            std::env::var("SEIKIKA_TEST_DATABASE_URL").expect("M2 supplies its PostgreSQL URL");
        let pg = PgStore::connect(&url).await.unwrap();
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": portal, "title": "Leading", "owner": "group:maintainers",
                "seikika": "0.1"},
            "connectors": [{"name": "things", "package": "builtin:git-files", "runtime": "remote",
                "records": ["thing"]}],
            "kinds": [{"name": "Thing", "identityFrom": ["connector:things"],
                "fields": {},
                "sources": {"default": ["connector:things"]},
                "map": [{"from": "things/thing", "id": "'thing:' + record.name",
                    "set": "{}"}]}],
        });
        let (manifest, errors) = seikika_model::validate_manifest(&document, "seikika.yaml");
        assert!(errors.is_empty(), "{errors:?}");
        let s = crate::app_state(
            manifest.unwrap(),
            &document,
            Arc::new(pg.clone()),
            Some(pg.clone()),
            crate::Config::default(),
        );
        for statement in [
            "INSERT INTO seikika.snapshots (snapshot_id, input_version, manifest_hash, summary)
             VALUES ('1.' || $1, 1, $1, '{}') ON CONFLICT DO NOTHING",
            "INSERT INTO seikika.publication_head (singleton, snapshot_id)
             VALUES (true, '1.' || $1)
             ON CONFLICT (singleton) DO UPDATE SET snapshot_id = EXCLUDED.snapshot_id",
        ] {
            let insert = sqlx::query(statement).bind(s.manifest_hash.as_str());
            insert.execute(&pg.pool).await.unwrap();
        }
        let term = pg.claim_control(candidate(&s)).await.unwrap().unwrap();
        take_over(&s, &pg, term).await.unwrap();
        (s, pg, term)
    }

    #[tokio::test]
    #[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
    async fn a_change_that_was_not_stored_is_not_stored_by_a_later_one() {
        let (s, pg, term) = leading("unstored").await;
        let kept = enqueue(&s, refresh("kept")).await.unwrap();

        sql(
            &pg,
            "CREATE FUNCTION seikika.refuse() RETURNS trigger LANGUAGE plpgsql AS
             $$ BEGIN RAISE EXCEPTION 'no space left'; END $$;
             CREATE TRIGGER refuse BEFORE INSERT ON seikika.connector_commands
             FOR EACH ROW EXECUTE FUNCTION seikika.refuse()",
        )
        .await;
        enqueue(&s, refresh("lost")).await.unwrap_err();
        sql(&pg, "DROP FUNCTION seikika.refuse() CASCADE").await;

        // The database works again before this instance has stopped leading.
        assert!(take(&s, "things", Duration::ZERO).await.is_empty());
        enqueue(&s, refresh("later")).await.unwrap_err();
        let lead = s.control.lead().await.unwrap();
        flush_connector(&s, &lead, "things").await.unwrap_err();
        drop(lead);

        // The next leader has what was stored, and only that.
        take_over(&s, &pg, term).await.unwrap();
        let delivered = take(&s, "things", Duration::ZERO).await;
        let ids: Vec<&Value> = delivered.iter().map(|m| &m["command_id"]).collect();
        assert_eq!(ids, [&json!(kept)]);
    }

    /// Postgres can store neither NUL nor a very long id. One connector that sends them must not keep
    /// the state of the others from being stored.
    #[tokio::test]
    #[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
    async fn what_postgres_refuses_from_one_sender_stops_no_other() {
        let (s, pg, _) = leading("refused").await;
        let app = crate::routes::router(s.clone());
        let send = async |messages: Vec<Value>| {
            let request = axum::http::Request::post("/v1/ingest")
                .header("x-seikika-connector", "things")
                .body(axum::body::Body::from(json!(messages).to_string()))
                .unwrap();
            let answer = tower::ServiceExt::oneshot(app.clone(), request).await;
            answer.unwrap().status().as_u16()
        };
        let register = |instance: &str| {
            json!({"type": "register", "connector": "things", "version": "1\0", "instance": instance,
                "capabilities": {"resync": ["thing"], "x_\0": "\0"}})
        };
        let open = |id: &str| {
            json!({"type": "open", "command_id": id, "command": "resync", "kinds": ["thing"],
                "reason": "a\0b", "deadline": seikika_connect::hub::rfc3339(now_ms() / 1000 + 60)})
        };
        assert_eq!(send(vec![register("a\0b")]).await, 202);
        assert_eq!(send(vec![open("cmd_one1")]).await, 202);
        let long: String = (0..3000)
            .map(|n| char::from(b'a' + (n * n % 23) as u8))
            .collect();
        assert_eq!(send(vec![open(&format!("cmd_{long}"))]).await, 422);
        let record = |id: &str| {
            json!({"type": "record", "kind": "thing", "externalId": id, "command_id": "cmd_one1",
                "data": {"name": "a\0b"}})
        };
        let failed = json!({"type": "complete", "command_id": "cmd_one1", "status": "failed",
            "errors": [{"code": "source", "message": "a\0b"}]});
        let results = vec![
            record("thing:a\0"),
            record(&format!("thing:{long}")),
            failed,
        ];
        assert_eq!(send(results).await, 202);
        // What a reader asks for goes through no such check.
        enqueue(&s, refresh("thing:\0")).await.unwrap();

        let lead = s.control.lead().await.unwrap();
        flush(&s, &lead, Touched::All, vec![], None).await.unwrap();
        assert!(!s.control.diverged.load(Ordering::SeqCst));
        let names: Vec<String> = sqlx::query_scalar(
            "SELECT external_id FROM seikika.raw_records WHERE connector = 'things'",
        )
        .fetch_all(&pg.pool)
        .await
        .unwrap();
        assert!(names.contains(&"thing:a\u{fffd}".to_owned()), "{names:?}");
    }

    /// While Postgres holds back the renewal of the lease, batches wait for one another here.
    #[tokio::test]
    #[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
    async fn every_sender_hears_in_time_while_the_lease_is_held() {
        let (s, pg, _) = leading("held").await;
        let mut held = pg.pool.begin().await.unwrap();
        // As if this transaction were busy: the database ends one that does nothing.
        sqlx::query("SET LOCAL idle_in_transaction_session_timeout = 0")
            .execute(&mut *held)
            .await
            .unwrap();
        sqlx::query(
            "SELECT 1 FROM seikika.connector_control WHERE portal = 'held' FOR NO KEY UPDATE",
        )
        .execute(&mut *held)
        .await
        .unwrap();
        let app = crate::routes::router(s);
        let send = |n: usize| {
            let record = json!({"type": "record", "kind": "thing", "externalId": format!("thing:{n}"),
                "data": {"name": n.to_string()}});
            let request = axum::http::Request::post("/v1/ingest")
                .header("x-seikika-connector", "things")
                .body(axum::body::Body::from(record.to_string()))
                .unwrap();
            let answer = tower::ServiceExt::oneshot(app.clone(), request);
            async move {
                let answer = tokio::time::timeout(Duration::from_secs(29), answer).await;
                answer.map_or(0, |r| r.unwrap().status().as_u16())
            }
        };
        let heard = futures_util::future::join_all((0..6).map(&send)).await;
        held.rollback().await.unwrap();
        assert_eq!(heard, [503; 6], "0 is no answer");
    }
}
