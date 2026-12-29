//! The portal side of the control channel as a state machine: queues, coalescing, delivery,
//! deadlines, redelivery and completion, driven by an injected clock.
//!
//! [`HubCore`] does no I/O and reads no clock. Every method that depends on time takes `now_ms`,
//! milliseconds since the Unix epoch. `seikika serve` drives it from Tokio; the browser sandbox
//! and [`crate::sim`] drive it from a virtual clock, so both run the same rules.
//!
//! Delivery rules, in the order a command meets them:
//!
//! 1. **Coalescing.** A request covered by a command that is still queued joins it, raising its
//!    priority. It keeps its deadline, so no requester waits longer
//!    than it asked. A command already delivered may have read the source
//!    before the request, so it never absorbs a new one (read-your-writes).
//! 2. **Backpressure.** At most `max_concurrency` (default 1) commands are delivered and not
//!    finished. While the declared rate limit is spent, only `interactive` commands go out.
//! 3. **Leases.** A delivered command whose session ends before it completes is delivered again
//!    with the same id, up to [`MAX_ATTEMPTS`] deliveries. So is a remote connector's command
//!    that is not acknowledged within [`ACK_TIMEOUT_MS`], or whose connector registers as a new
//!    instance. Delivery is at least once; connectors handle a repeated id idempotently.
//! 4. **Deadlines.** Past its deadline a command is `timed_out`, and if it was delivered the
//!    connector gets a `cancel`. A `cancelled` reply does not overwrite `timed_out`, and one
//!    with code `deadline_exceeded` is `timed_out` even if it arrives first; a late
//!    result can still make it `succeeded`, `partial` or `failed`.
//! 5. **Retries.** A `failed` completion whose error is `retryable` is delivered again after its
//!    `retry_after`, while deliveries and the deadline allow.
//!
//! Action commands (`preview` and `run`, the `actions` feature) follow the same rules with three
//! exceptions: they never coalesce, a `run` is delivered once unless its action is idempotent
//! ([`Request::idempotent`]), so a lost session or a retry cannot repeat its effect, and the hub
//! keeps what the connector answered ([`Command::result`], [`Command::external`],
//! [`Command::records`]) for the run that waits on it.
//!
//! Beyond the v1 baseline, a host sends [`HubCore::welcome`] once it accepts `register`, naming
//! [`FEATURES`]. A connector may then [`HubCore::open`] commands itself, keep one connector-wide
//! cursor, report `progress`, and (over HTTP) number its batches ([`HubCore::batch`]).

use crate::check::Quarantined;
use crate::session::DEADLINE_GRACE_SECS;
use crate::time::{parse_rfc3339, rfc3339};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

pub mod reads;
pub mod shared;

/// Deliveries of one command before a lost session fails it.
pub const MAX_ATTEMPTS: u32 = 3;
/// How long a delivered command may go unacknowledged before it is delivered again.
pub const ACK_TIMEOUT_MS: u64 = 30_000;
/// Errors kept on one command; later ones are counted, not stored.
const MAX_ERRORS: usize = 20;
/// Events kept for [`HubCore::drain_events`]; older ones are dropped if nobody drains them.
const MAX_EVENTS: usize = 1000;
/// What this hub accepts beyond the v1 baseline, as `welcome` names it.
pub const FEATURES: &[&str] = &[
    "open",
    "connector_state",
    "retry",
    "progress",
    "batch_sequence",
    "actions",
];
/// Records an action command or a kept refresh holds for its requester; later ones are counted.
pub const MAX_KEPT_RECORDS: usize = 100;
/// The deadline of work Seikika schedules itself, when the connector declares no `durations`.
pub const DEFAULT_TIMEOUT_MS: u64 = 600_000;
/// The furthest ahead a connector may set the deadline of a command it opens.
pub const MAX_OPEN_SECS: u64 = 86_400;

/// The lifecycle state of a connector command.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Queued or delivered without a matching acknowledgement yet.
    Pending,
    /// Acknowledged by the connector and awaiting completion.
    Acked,
    /// Completed successfully.
    Succeeded,
    /// Completed with partial results.
    Partial,
    /// Completed with a failure reported by the connector.
    Failed,
    /// Completed with cancellation reported by the connector.
    Cancelled,
    /// The hub observed that the deadline had passed. A late result can still update the state.
    TimedOut,
}

impl Status {
    /// Returns whether this state is beyond queueing and acknowledgement.
    ///
    /// A terminal state can represent success, failure, cancellation, or timeout.
    pub fn terminal(&self) -> bool {
        !matches!(self, Status::Pending | Status::Acked)
    }

    /// The wire name, such as `timed_out`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Pending => "pending",
            Status::Acked => "acked",
            Status::Succeeded => "succeeded",
            Status::Partial => "partial",
            Status::Failed => "failed",
            Status::Cancelled => "cancelled",
            Status::TimedOut => "timed_out",
        }
    }
}

/// A queued or completed connector command and its observed result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Command {
    /// Command ID assigned by the hub.
    pub id: String,
    /// Portal manifest name of the connector that receives this command.
    pub connector: String,
    /// Wire command name, such as `refresh` or `resync`.
    pub command: String,
    /// Record kind selected for a `refresh`.
    pub kind: Option<String>,
    /// Record kinds selected for a `resync`.
    pub kinds: Vec<String>,
    /// External IDs requested by a scoped refresh.
    pub external_ids: Vec<String>,
    /// Field equality selector of a scoped refresh.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selector: Option<Value>,
    /// Cursor of a `refresh … since`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// Reason passed to the connector with the command.
    pub reason: String,
    /// Dispatch priority, with `interactive` served first.
    pub priority: String,
    /// Deadline in whole Unix seconds.
    pub deadline: u64,
    /// Principal that requested the command.
    pub requested_by: String,
    /// Latest lifecycle state observed by the hub.
    pub status: Status,
    /// Input version covering the command's applied results, including reconciliation.
    pub completed_version: Option<u64>,
    /// Errors reported by the connector and the host.
    pub errors: Vec<Value>,
    /// Counters reported in the completion message. Starts as an empty object.
    pub counts: Value,
    /// Other command IDs recorded as merged into this one. New commands start with an empty list.
    pub merged: Vec<String>,
    /// Requests that joined this command while it was queued.
    pub joined: u32,
    /// Deliveries so far.
    pub attempts: u32,
    /// Requested external ids the connector answered with neither a record, a delete nor
    /// `not_found`.
    pub unresolved: Vec<String>,
    /// When the command was created, in Unix milliseconds.
    pub requested_ms: u64,
    /// When the hub first delivered it.
    pub delivered_ms: Option<u64>,
    /// When it reached a terminal state.
    pub finished_ms: Option<u64>,
    /// Messages of this command held back as invalid.
    pub quarantined: u32,
    /// The connector opened this command itself (`open`); Seikika never delivers it.
    pub opened: bool,
    /// For a `resync`: the records of each kind that it left out and that are kept.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub held_removals: BTreeMap<String, reads::HeldRemoval>,
    /// The latest `progress` the connector reported.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<Value>,
    /// After a retryable failure, the earliest time to deliver it again (Unix milliseconds).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_at_ms: Option<u64>,
    /// Not serialized, like the other action fields below: `GET /v1/commands/{id}` shows a
    /// command's status to any caller, and a run's inputs, plan, outputs and records are the
    /// run's to show.
    /// For `preview` and `run`: the action fields Seikika sends (`action`, `entity`, `inputs`,
    /// `identity` and the rest), merged into the wire command.
    #[serde(skip)]
    pub body: Option<Value>,
    /// A `run` of an idempotent action: delivered again after a lost session or a retryable
    /// failure, like a read. Otherwise a `run` is delivered once.
    pub idempotent: bool,
    /// For an action command: the action fields of its `complete` (`effects`, `warnings`,
    /// `blockers`, `plan`, `outputs`, `tracks`).
    #[serde(skip)]
    pub result: Option<Value>,
    /// For a `run`: where the connector said the run carries on (`ack.external`).
    #[serde(skip)]
    pub external: Option<Value>,
    /// For an action command or a refresh requested with [`Request::keep_records`]: the records
    /// it answered with, up to [`MAX_KEPT_RECORDS`]. Others are applied but not kept here.
    #[serde(skip)]
    pub records: Vec<Value>,
    #[serde(skip)]
    keep_records: bool,
    /// What its requester accepted ([`Request::accept_removals`]).
    #[serde(skip)]
    accept_removals: Option<usize>,
    #[serde(skip)]
    late_errors: Vec<Value>,
    #[serde(skip)]
    reconciliation_error: Option<String>,
    #[serde(skip)]
    resolved: BTreeSet<String>,
    /// The input version before a scan was first delivered (`shared::ScanBase`).
    #[serde(skip)]
    scan_base: Option<u64>,
}

/// The status a `complete` reports. A connector that stopped at the deadline itself timed out,
/// whoever noticed first.
fn reported_status(frame: &Value) -> Status {
    let at_deadline = || {
        frame["errors"]
            .as_array()
            .is_some_and(|e| e.iter().any(|e| e["code"] == "deadline_exceeded"))
    };
    match frame["status"].as_str() {
        Some("succeeded") => Status::Succeeded,
        Some("partial") => Status::Partial,
        Some("cancelled") if at_deadline() => Status::TimedOut,
        Some("cancelled") => Status::Cancelled,
        _ => Status::Failed,
    }
}

/// The action fields of a `complete`: everything but the fields every command's completion has.
fn action_result(frame: &Value) -> Value {
    let mut result = frame.clone();
    if let Some(o) = result.as_object_mut() {
        for k in [
            "type",
            "command_id",
            "status",
            "counts",
            "errors",
            "rate_limit",
        ] {
            o.remove(k);
        }
    }
    result
}

impl Command {
    /// A pending command for `r`, requested at `now_ms`.
    fn queued(id: String, r: Request, now_ms: u64) -> Self {
        Command {
            id,
            deadline: now_ms / 1000 + (r.timeout_ms / 1000).max(1),
            connector: r.connector,
            command: r.command.into(),
            kind: r.kind,
            kinds: r.kinds,
            external_ids: r.external_ids,
            selector: r.selector,
            since: r.since,
            reason: r.reason,
            priority: r.priority.into(),
            requested_by: r.requested_by,
            status: Status::Pending,
            completed_version: None,
            errors: vec![],
            counts: json!({}),
            merged: vec![],
            joined: 0,
            attempts: 0,
            unresolved: vec![],
            requested_ms: now_ms,
            delivered_ms: None,
            finished_ms: None,
            quarantined: 0,
            opened: false,
            held_removals: BTreeMap::new(),
            progress: None,
            retry_at_ms: None,
            keep_records: r.keep_records || r.body.is_some(),
            accept_removals: r.accept_removals,
            body: r.body,
            idempotent: r.idempotent,
            result: None,
            external: None,
            records: vec![],
            late_errors: vec![],
            reconciliation_error: None,
            resolved: BTreeSet::new(),
            scan_base: None,
        }
    }

    /// A terminal command a late result may still settle: it timed out, or ran out of deliveries
    /// while the connector was in fact working on it.
    fn settleable(&self) -> bool {
        self.status == Status::TimedOut
            || (self.status == Status::Failed
                && self
                    .errors
                    .first()
                    .is_some_and(|e| e["code"] == "disconnected"))
    }

    fn finish(&mut self, frame: &Value, version: u64, missing: &[String], now_ms: u64) {
        let reported = reported_status(frame);
        let gap = if missing.is_empty() {
            self.errors
                .iter()
                .find(|e| e["code"] == "incomplete_snapshot")
                .cloned()
        } else {
            Some(incomplete_snapshot(missing))
        };
        if !(self.status == Status::TimedOut && reported == Status::Cancelled) {
            self.status = reported;
        }
        self.errors = frame["errors"].as_array().cloned().unwrap_or_default();
        if let Some(kind) = &self.reconciliation_error {
            self.status = Status::Failed;
            self.errors.insert(
                0,
                json!({
                    "code": "reconciliation_failed",
                    "message": format!("could not reconcile the completed {kind} scan"),
                }),
            );
        }
        self.errors.extend(self.late_errors.iter().cloned());
        self.errors.truncate(MAX_ERRORS);
        if let Some(error) = gap
            && matches!(self.status, Status::Succeeded | Status::Partial)
        {
            self.status = Status::Failed;
            self.errors.push(error);
        }
        if self.quarantined > 0 && self.status == Status::Succeeded {
            self.status = Status::Partial;
        }
        if self.command == "refresh" && self.selector.is_none() && self.since.is_none() {
            self.note_unresolved();
        }
        self.counts = frame.get("counts").cloned().unwrap_or(json!({}));
        if self.body.is_some() {
            self.result = Some(action_result(frame));
        }
        self.completed_version = Some(version);
        self.finished_ms.get_or_insert(now_ms);
    }

    /// Without an answer nobody knows whether a record changed or still exists. So a refresh that
    /// got none failed, and one that got only some is partial.
    fn note_unresolved(&mut self) {
        let answered = |id: &&String| self.resolved.contains(*id);
        let left = self.external_ids.iter().filter(|id| !answered(id));
        self.unresolved = left.cloned().collect();
        if self.unresolved.is_empty() || !matches!(self.status, Status::Succeeded | Status::Partial)
        {
            return;
        }
        if self.status == Status::Succeeded {
            self.status = if self.unresolved.len() == self.external_ids.len() {
                Status::Failed
            } else {
                Status::Partial
            };
        }
        let explained = |id: &&String| self.errors.iter().any(|e| e["externalId"] == **id);
        let unexplained = self.unresolved.iter().filter(|id| !explained(id));
        let unexplained: Vec<&String> = unexplained.collect();
        let Some(first) = unexplained.first() else {
            return;
        };
        let more = match unexplained.len() - 1 {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        let error = json!({"code": "unresolved", "externalId": first,
            "message": format!("the connector gave no answer for {first}{more}")});
        self.errors.push(error);
    }

    /// Builds the wire command sent to the connector.
    ///
    /// The message includes request context and a UTC deadline. A `refresh` carries `kind` and
    /// one of `external_ids`, `selector` or `since`; a `resync` carries `kinds`; a `preview` or
    /// `run` carries its [`Command::body`]. A redelivery carries `attempt`.
    pub fn message(&self) -> Value {
        let mut m = json!({"type": "command", "command_id": self.id, "command": self.command,
                           "reason": self.reason, "priority": self.priority,
                           "deadline": rfc3339(self.deadline)});
        match self.command.as_str() {
            "refresh" => {
                m["kind"] = json!(self.kind);
                if let Some(s) = &self.selector {
                    m["selector"] = s.clone();
                } else if let Some(s) = &self.since {
                    m["since"] = json!(s);
                } else {
                    m["external_ids"] = json!(self.external_ids);
                }
            }
            "resync" => m["kinds"] = json!(self.kinds),
            _ => {}
        }
        if let (Some(body), Some(o)) = (
            self.body.as_ref().and_then(Value::as_object),
            m.as_object_mut(),
        ) {
            for (k, v) in body {
                o.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        if self.attempts > 1 {
            m["attempt"] = json!(self.attempts);
        }
        m
    }
}

/// The most recent registration accepted for a connector name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Registration {
    /// Instance name reported by the connector process.
    pub instance: String,
    /// Connector package version reported by that instance.
    pub version: String,
    /// Wire capability object used to determine supported kinds and scopes.
    pub capabilities: Value,
    /// Time the hub received the registration, in whole Unix seconds.
    pub at: u64,
}

impl Registration {
    /// Commands the connector runs at once (`capabilities.max_concurrency`, default 1).
    pub fn max_concurrency(&self) -> usize {
        self.capabilities["max_concurrency"]
            .as_u64()
            .map_or(1, |n| n.max(1) as usize)
    }

    /// The deadline, in milliseconds, of a `command` (`resync` or `refresh`) Seikika schedules
    /// itself: the connector's declared `durations`, else [`DEFAULT_TIMEOUT_MS`].
    pub fn timeout_ms(&self, command: &str) -> u64 {
        self.capabilities["durations"][command]
            .as_u64()
            .map_or(DEFAULT_TIMEOUT_MS, |secs| {
                secs.clamp(1, MAX_OPEN_SECS) * 1000
            })
    }
}

/// What to do with a numbered HTTP batch (`batch_sequence`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "batch", rename_all = "snake_case")]
pub enum Batch {
    /// Apply it, then [`HubCore::commit_batch`].
    Apply,
    /// Already applied: answer as if it were, and change nothing.
    Duplicate,
    /// The same number is being applied by another request: try again shortly.
    Busy,
    /// A batch before it is missing: the connector resends from `expected`.
    Gap {
        /// The number Seikika expects next.
        expected: u64,
    },
}

/// Requests a scoped refresh or full resync from a named connector.
#[derive(Debug, Clone)]
pub struct Request {
    /// Connector name declared in the portal manifest.
    pub connector: String,
    /// Wire command name. Use `refresh` for a scope and `resync` for a full read.
    pub command: &'static str,
    /// Single record kind for `refresh`. Use `None` for `resync`.
    pub kind: Option<String>,
    /// Record kinds for `resync`. Leave empty for `refresh`.
    pub kinds: Vec<String>,
    /// External IDs for `refresh`. Leave empty for `resync`, a selector or a cursor.
    pub external_ids: Vec<String>,
    /// Field equality selector for `refresh`.
    pub selector: Option<Value>,
    /// Cursor for `refresh … since`.
    pub since: Option<String>,
    /// Reason included in the wire message.
    pub reason: String,
    /// Dispatch priority. In order, `interactive`, `verification`, `freshness`, and `background`.
    pub priority: &'static str,
    /// Time allowed for a new command in milliseconds, rounded down to whole seconds with a
    /// minimum of one.
    pub timeout_ms: u64,
    /// Principal that requested the command.
    pub requested_by: String,
    /// For `preview` and `run`: the action fields of the wire command. Such a command never
    /// coalesces with another.
    pub body: Option<Value>,
    /// For a `run`: its action is idempotent, so a lost session or a retryable failure may deliver
    /// it again. Without it a `run` is delivered once and a lost session fails it.
    pub idempotent: bool,
    /// Keep the records the command answers with in [`Command::records`], as an action command
    /// always does: for a refresh whose requester reads them, such as a run's tracked record.
    pub keep_records: bool,
    /// For a `resync`: the largest number of records of a kind it may remove, whatever share of the
    /// kind that is. `None` holds a removal of nearly all of them ([`crate::reconcile::plan`]).
    pub accept_removals: Option<usize>,
}

impl Request {
    /// A request with no scope, selector or cursor: fill in what you need.
    pub fn new(connector: &str, command: &'static str, priority: &str, timeout_ms: u64) -> Self {
        Self {
            connector: connector.to_owned(),
            command,
            kind: None,
            kinds: vec![],
            external_ids: vec![],
            selector: None,
            since: None,
            reason: String::new(),
            priority: priority_name(priority),
            timeout_ms,
            requested_by: "seikika".into(),
            body: None,
            idempotent: false,
            keep_records: false,
            accept_removals: None,
        }
    }

    /// An action command, `preview` or `run`, carrying `body` (`action`, `entity`, `inputs`,
    /// `identity` and, for a run, `run_id`, `confirmed_effects` and `plan`).
    pub fn action(connector: &str, command: &'static str, body: Value, timeout_ms: u64) -> Self {
        Self {
            body: Some(body),
            reason: format!("{command} an action"),
            ..Self::new(connector, command, "interactive", timeout_ms)
        }
    }
}

/// The static priority name for `p`, `background` when unknown.
pub fn priority_name(p: &str) -> &'static str {
    match p {
        "interactive" => "interactive",
        "verification" => "verification",
        "freshness" => "freshness",
        _ => "background",
    }
}

fn priority_rank(p: &str) -> u8 {
    match p {
        "interactive" => 0,
        "verification" => 1,
        "freshness" => 2,
        _ => 3,
    }
}

/// One finished snapshot to reconcile.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Snapshot {
    /// The command that read it.
    pub command: String,
    /// The kind the snapshot covered.
    pub kind: String,
    /// External ids the snapshot reported, plus ids other commands wrote while it ran.
    pub seen: BTreeSet<String>,
    /// A quarantined message of this snapshot had no usable id.
    pub tainted: bool,
    /// How many records it may remove whatever their share ([`Request::accept_removals`]).
    pub accept_removals: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Lease {
    deadline: u64,
    delivered_ms: u64,
    acked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Rate {
    remaining: i64,
    resets_at: u64,
}

/// Something the hub did that a host may want to show or log.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    /// A delivered command was put back in the queue.
    Redelivered {
        /// Command id.
        id: String,
        /// The delivery that will follow.
        attempt: u32,
        /// Why.
        reason: String,
    },
    /// A command ran out of deliveries.
    GaveUp {
        /// Command id.
        id: String,
    },
    /// A command passed its deadline.
    TimedOut {
        /// Command id.
        id: String,
        /// Whether a cancel was sent to the connector.
        cancelled: bool,
    },
    /// A request joined a queued command.
    Joined {
        /// Command id.
        id: String,
    },
    /// The connector opened a command itself.
    Opened {
        /// Command id.
        id: String,
    },
}

type ScanInventory = HashMap<(String, String), BTreeSet<String>>;

/// The portal's command registry and dispatch queues, without I/O.
#[derive(Debug, Default)]
pub struct HubCore {
    seq: u64,
    commands: shared::Commands,
    queues: HashMap<String, VecDeque<String>>,
    registrations: HashMap<String, Registration>,
    /// Delivered, unfinished work per connector.
    leases: HashMap<String, BTreeMap<String, Lease>>,
    /// Connectors with a supervised stdio session.
    sessions: BTreeSet<String>,
    /// Cancels waiting to go out, per connector.
    outbox: HashMap<String, Vec<Value>>,
    /// The ids of cancels sent on a supervised session and not yet completed, per connector: their
    /// `ack` and `complete` are in scope though no lease covers them.
    cancelling: HashMap<String, BTreeSet<String>>,
    /// (command, kind) → external ids seen, for resync reconciliation.
    seen: ScanInventory,
    tainted: BTreeSet<(String, String)>,
    /// (connector, kind) → last successful read (Unix seconds).
    last_read: HashMap<(String, String), u64>,
    /// The input version that holds each (connector, kind)'s first finished sync.
    tried: HashMap<(String, String), u64>,
    cursors: HashMap<(String, String), String>,
    /// Cursors a command reported, kept once it succeeds: (kind, or none for the connector-wide
    /// cursor, cursor).
    staged_cursors: HashMap<String, Vec<(Option<String>, String)>>,
    /// connector → its connector-wide cursor.
    connector_state: HashMap<String, String>,
    /// connector → the connector-wide cursor it had under its earlier definition, until it reports
    /// one under this one.
    previous_state: HashMap<String, String>,
    /// connector → commands it opened that have not finished.
    opened: HashMap<String, BTreeSet<String>>,
    /// (connector, instance) → the last batch number applied, and one being applied.
    batches: HashMap<(String, String), (u64, Option<u64>)>,
    rates: HashMap<String, Rate>,
    /// connector → the definition its reads were made under (`shared::HubCore::define`).
    definitions: HashMap<String, String>,
    /// connector → kinds due for a full read although they were read before.
    unread: HashMap<String, BTreeSet<String>>,
    /// (connector, kind) → how its reads failed since the last successful one.
    failed_reads: HashMap<(String, String), reads::FailedRead>,
    /// What the last full read of a kind left out and is kept.
    held_removals: HashMap<(String, String), reads::HeldRemoval>,
    events: Vec<Event>,
}

fn incomplete_snapshot(kinds: &[String]) -> Value {
    json!({"code": "incomplete_snapshot", "message": format!("missing snapshot_complete for {}", kinds.join(", "))})
}

fn unfinished(
    scans: &mut ScanInventory,
    tainted: &mut BTreeSet<(String, String)>,
    c: &Command,
) -> Vec<String> {
    c.kinds
        .iter()
        .filter(|kind| {
            let key = (c.id.clone(), (*kind).clone());
            tainted.remove(&key);
            scans.remove(&key).is_some()
        })
        .cloned()
        .collect()
}

/// The longest id of an opened command: a host indexes it.
const MAX_OPENED_ID: usize = 200;

/// Whether `id` may name a command a connector opens: `cmd_`, then letters or digits with at
/// least one letter, so it never matches an id the hub assigns.
fn opened_id(id: &str) -> bool {
    id.strip_prefix("cmd_").is_some_and(|rest| {
        rest.chars().all(|c| c.is_ascii_alphanumeric())
            && rest.chars().any(|c| c.is_ascii_alphabetic())
    })
}

/// The string field `k` of `m`, or an empty string.
fn text(m: &Value, k: &str) -> String {
    m.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// For a `failed` completion whose every error asks for a retry: the wait in seconds and the
/// first error's code.
fn retry_after(m: &Value) -> Option<(u64, String)> {
    if m["status"] != "failed" {
        return None;
    }
    // One final error makes the failure final.
    let errors = m["errors"].as_array()?;
    if !errors.iter().all(|e| e["retryable"] == true) {
        return None;
    }
    let e = errors.first()?;
    Some((
        e["retry_after"].as_u64().unwrap_or(0).min(MAX_OPEN_SECS),
        e["code"].as_str().unwrap_or("retryable").to_owned(),
    ))
}

fn rate_from(v: &Value) -> Option<Rate> {
    let remaining = v.get("remaining")?.as_i64()?;
    let resets_at = v
        .get("resets_at")
        .and_then(Value::as_str)
        .and_then(parse_rfc3339)
        .unwrap_or(0);
    Some(Rate {
        remaining,
        resets_at,
    })
}

impl HubCore {
    /// An empty hub.
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues a command and returns its ID.
    ///
    /// Returns the ID of a queued, undelivered command that already covers the request: same
    /// connector, command, kinds, selector and cursor, and for a refresh by ids, all the requested
    /// ids. That command takes the higher of the two priorities and keeps its deadline.
    pub fn enqueue(&mut self, r: Request, now_ms: u64) -> String {
        if let Some(id) = self.joinable(&r) {
            self.join(&id, &r);
            return id;
        }
        self.seq += 1;
        // The sequence, then a fixed-width time suffix: ids never collide, and ids of one width sort
        // in creation order.
        let id = format!("cmd_{:08}{:05}", self.seq, (now_ms / 1000) % 100_000);
        let connector = r.connector.clone();
        self.commands
            .insert(id.clone(), Command::queued(id.clone(), r, now_ms));
        self.insert_queued(&connector, id.clone(), false);
        id
    }

    /// A queued, undelivered command that already covers `r`.
    fn joinable(&self, r: &Request) -> Option<String> {
        let ids: BTreeSet<&String> = r.external_ids.iter().collect();
        let delivered: BTreeSet<&String> = self
            .leases
            .get(&r.connector)
            .map(|l| l.keys().collect())
            .unwrap_or_default();
        let same = |c: &Command| {
            c.connector == r.connector
                && c.command == r.command
                && c.kind == r.kind
                && c.kinds == r.kinds
                && c.selector == r.selector
                && c.since == r.since
                && c.keep_records == r.keep_records
                && c.accept_removals == r.accept_removals
        };
        // An action command carries a body and is never joined.
        let joins = |c: &Command| c.body.is_none() && r.body.is_none();
        let covers =
            |c: &Command| r.command != "refresh" || ids.iter().all(|i| c.external_ids.contains(i));
        self.commands
            .values()
            .filter(|c| !c.status.terminal() && c.delivered_ms.is_none())
            .find(|c| !delivered.contains(&c.id) && same(c) && joins(c) && covers(c))
            .map(|c| c.id.clone())
    }

    /// Join `r` to the queued command `id`, which takes the higher of the two priorities.
    fn join(&mut self, id: &str, r: &Request) {
        let c = self.commands.get_mut(id).expect("joinable");
        c.joined += 1;
        if priority_rank(r.priority) < priority_rank(&c.priority) {
            c.priority = r.priority.into();
            let q = self.queues.entry(r.connector.clone()).or_default();
            q.retain(|x| x != id);
            self.insert_queued(&r.connector, id.to_owned(), false);
        }
        self.events.push(Event::Joined { id: id.to_owned() });
        self.trim_events();
    }

    /// The `welcome` to send once `connector`'s registration is accepted: the protocol, `seikika`
    /// (the portal's version), [`FEATURES`], and the connector-wide cursor if one was kept. After a
    /// change of the connector's definition that is `previous_state`, which is no place to resume.
    pub fn welcome(&self, connector: &str, seikika: &str) -> Value {
        let mut w = json!({"type": "welcome", "protocol": crate::session::PROTOCOL,
                           "seikika": seikika, "features": FEATURES});
        if let Some(state) = self.connector_state.get(connector) {
            w["state"] = json!(state);
        } else if let Some(previous) = self.previous_state.get(connector) {
            w["previous_state"] = json!(previous);
        }
        w
    }

    /// Whether `connector` may `open` the command in message `m` now. A command it already has
    /// open passes, so a host may apply an `open` before batching it.
    ///
    /// # Errors
    ///
    /// Why not, worded for the connector's author.
    pub fn check_open(&self, connector: &str, m: &Value, now_ms: u64) -> Result<(), String> {
        let id = m["command_id"].as_str().unwrap_or_default();
        if self.opened.get(connector).is_some_and(|o| o.contains(id)) {
            return Ok(());
        }
        if self.registration(connector).is_none() {
            return Err(format!("`open` of {id} before `register`: register first"));
        }
        if id.len() > MAX_OPENED_ID {
            return Err(format!(
                "`open` id has {} bytes, more than {MAX_OPENED_ID}",
                id.len()
            ));
        }
        if !opened_id(id) {
            return Err(format!(
                "`open` id {id:?} is not `cmd_` and letters or digits with at least one letter, so it could match an id Seikika assigns"
            ));
        }
        if self.commands.contains_key(id) {
            return Err(format!(
                "command id {id} is already in use: open each command with a new id, such as one with a random suffix"
            ));
        }
        match m["command"].as_str() {
            Some("resync") => {
                for kind in m["kinds"].as_array().into_iter().flatten() {
                    let kind = kind.as_str().unwrap_or_default();
                    if !self.can_resync(connector, kind) {
                        return Err(format!(
                            "`open` of a resync of `{kind}`, which `capabilities.resync` does not list: declare it, or open a refresh"
                        ));
                    }
                }
            }
            Some("refresh") => {
                let kind = m["kind"].as_str().unwrap_or_default();
                let scope = ["external_ids", "selector", "since"]
                    .into_iter()
                    .find(|k| m.get(*k).is_some())
                    .unwrap_or("external_ids");
                if !self.can_refresh(connector, kind, scope) {
                    return Err(format!(
                        "`open` of a refresh of `{kind}` by {scope}, which `capabilities.refresh` does not list for that kind"
                    ));
                }
            }
            _ => return Err("`open` takes the command `refresh` or `resync`".into()),
        }
        if let Some(d) = m.get("deadline") {
            let at = d
                .as_str()
                .and_then(parse_rfc3339)
                .ok_or("`deadline` is not an RFC 3339 time")?;
            if at <= now_ms / 1000 {
                return Err(format!(
                    "`deadline` {} has passed: give the opened command time to run",
                    rfc3339(at)
                ));
            }
            if at > now_ms / 1000 + MAX_OPEN_SECS {
                return Err(format!(
                    "`deadline` {} is more than 24 hours ahead: split the work, or report `progress` and open another command",
                    rfc3339(at)
                ));
            }
        }
        Ok(())
    }

    /// Starts a command `connector` opened itself (`open`). It is tracked like one Seikika
    /// delivered (acknowledged, in scope for results, reconciled when its snapshot closes) but it
    /// takes no delivery slot and is never delivered again: if the session ends first, it fails.
    /// Opening a command that is already open does nothing.
    ///
    /// # Errors
    ///
    /// See [`Self::check_open`].
    pub fn open(&mut self, connector: &str, m: &Value, now_ms: u64) -> Result<String, String> {
        self.check_open(connector, m, now_ms)?;
        let id = m["command_id"].as_str().unwrap_or_default().to_owned();
        if self.opened.get(connector).is_some_and(|o| o.contains(&id)) {
            return Ok(id);
        }
        let c = self.opened_command(connector, m, now_ms);
        for kind in &c.kinds {
            self.seen.entry((id.clone(), kind.clone())).or_default();
        }
        self.commands.insert(id.clone(), c);
        self.opened
            .entry(connector.to_owned())
            .or_default()
            .insert(id.clone());
        self.events.push(Event::Opened { id: id.clone() });
        self.trim_events();
        Ok(id)
    }

    fn opened_command(&self, connector: &str, m: &Value, now_ms: u64) -> Command {
        let id = text(m, "command_id");
        let command = m["command"].as_str().unwrap_or("refresh").to_owned();
        let strings = |k: &str| -> Vec<String> {
            m[k].as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        };
        let deadline = m["deadline"]
            .as_str()
            .and_then(parse_rfc3339)
            .unwrap_or_else(|| {
                let ms = self
                    .registration(connector)
                    .map_or(DEFAULT_TIMEOUT_MS, |r| r.timeout_ms(&command));
                (now_ms + ms) / 1000
            });
        let kinds = if command == "resync" {
            strings("kinds")
        } else {
            vec![]
        };
        let mut c = Command::queued(
            id,
            Request {
                kind: m["kind"].as_str().map(str::to_owned),
                kinds,
                external_ids: strings("external_ids"),
                selector: m.get("selector").cloned(),
                since: m["since"].as_str().map(str::to_owned),
                reason: m["reason"]
                    .as_str()
                    .unwrap_or("opened by the connector")
                    .to_owned(),
                requested_by: format!("connector:{connector}"),
                ..Request::new(connector, "refresh", "background", 0)
            },
            now_ms,
        );
        c.command = command;
        c.deadline = deadline;
        c.status = Status::Acked;
        c.attempts = 1;
        c.delivered_ms = Some(now_ms);
        c.opened = true;
        c
    }

    /// Fails the commands `connector` opened and has not finished: nobody can finish them now.
    fn fail_opened(&mut self, connector: &str, reason: &str, now_ms: u64) {
        for id in self.opened.remove(connector).unwrap_or_default() {
            let Some(c) = self.commands.get_mut(&id) else {
                continue;
            };
            if c.status.terminal() {
                continue;
            }
            let missing = unfinished(&mut self.seen, &mut self.tainted, c);
            c.status = Status::Failed;
            c.finished_ms = Some(now_ms);
            c.errors = vec![json!({"code": "disconnected", "message": reason})];
            if !missing.is_empty() {
                c.errors.push(incomplete_snapshot(&missing));
            }
            self.events.push(Event::GaveUp { id });
        }
        self.trim_events();
    }

    /// What to do with HTTP batch number `seq` from `instance` of `connector`. Numbers start at 1
    /// for each instance. [`Batch::Apply`] reserves the number until [`Self::commit_batch`] or
    /// [`Self::release_batch`], so two requests carrying it cannot both apply it.
    ///
    /// The hub expects 1 from an instance it has not seen while the connector is registered: a
    /// restarted connector's first batches are applied in order too. An unseen instance of a
    /// connector with no registration applies whatever its number, because after a portal
    /// restart the hub cannot know what came before.
    pub fn batch(&mut self, connector: &str, instance: &str, seq: u64) -> Batch {
        let key = (connector.to_owned(), instance.to_owned());
        let (last, applying) = match self.batches.get(&key) {
            Some(&state) => state,
            None if self.registrations.contains_key(connector) => (0, None),
            None => (seq.saturating_sub(1), None),
        };
        let verdict = if seq <= last {
            Batch::Duplicate
        } else if applying.is_some() {
            Batch::Busy
        } else if seq == last + 1 {
            Batch::Apply
        } else {
            Batch::Gap { expected: last + 1 }
        };
        if verdict == Batch::Apply {
            self.batches.insert(key, (last, Some(seq)));
        }
        verdict
    }

    /// Records that batch `seq` of `instance` was applied, or rejected as invalid: either way the
    /// connector must not send it again. After a storage error call [`Self::release_batch`]
    /// instead, so a resend applies.
    pub fn commit_batch(&mut self, connector: &str, instance: &str, seq: u64) {
        let state = self
            .batches
            .entry((connector.to_owned(), instance.to_owned()))
            .or_insert((0, None));
        *state = (state.0.max(seq), None);
    }

    /// Frees the number [`Self::batch`] reserved, without applying it.
    pub fn release_batch(&mut self, connector: &str, instance: &str, seq: u64) {
        let key = (connector.to_owned(), instance.to_owned());
        if let Some(state) = self.batches.get_mut(&key)
            && state.1 == Some(seq)
        {
            state.1 = None;
        }
    }

    fn insert_queued(&mut self, connector: &str, id: String, front_of_rank: bool) {
        let commands = &self.commands;
        let rank = commands
            .get(&id)
            .map_or(u8::MAX, |c| priority_rank(&c.priority));
        let q = self.queues.entry(connector.to_owned()).or_default();
        let pos = q
            .iter()
            .position(|other| {
                commands.get(other).is_some_and(|c| {
                    let r = priority_rank(&c.priority);
                    r > rank || (front_of_rank && r == rank)
                })
            })
            .unwrap_or(q.len());
        q.insert(pos, id);
    }

    /// Stops command `id` on request: a queued one is `cancelled` here; a delivered one, or a
    /// `run` that finished but said where its effect carries on (`complete.tracks`), gets a
    /// `cancel` for its connector. Returns whether a `cancel` will go out.
    pub fn cancel(&mut self, id: &str, reason: &str, now_ms: u64) -> bool {
        let Some(c) = self.commands.get_mut(id) else {
            return false;
        };
        let delivered = self
            .leases
            .get(&c.connector)
            .is_some_and(|l| l.contains_key(id));
        let tracked =
            c.command == "run" && c.result.as_ref().is_some_and(|r| r.get("tracks").is_some());
        if !c.status.terminal() && !delivered && !c.opened {
            c.status = Status::Cancelled;
            c.finished_ms = Some(now_ms);
            c.errors = vec![json!({"code": "cancelled", "message": reason})];
            let connector = c.connector.clone();
            if let Some(q) = self.queues.get_mut(&connector) {
                q.retain(|x| x != id);
            }
            return false;
        }
        if !(delivered || tracked) {
            return false;
        }
        let connector = c.connector.clone();
        self.send_cancel(&connector, id, reason);
        true
    }

    /// Sends `connector` a cancel for `target`, a command this hub no longer holds, such as a
    /// tracked run from before a restart. Returns whether `connector` is registered to get it.
    pub fn cancel_unknown(&mut self, connector: &str, target: &str, reason: &str) -> bool {
        if self.registrations.contains_key(connector) {
            self.send_cancel(connector, target, reason);
            true
        } else {
            false
        }
    }

    fn send_cancel(&mut self, connector: &str, target: &str, reason: &str) {
        let id = format!("{target}x");
        // Only a supervised session checks replies against it, and its end clears them.
        if self.sessions.contains(connector) {
            self.cancelling
                .entry(connector.to_owned())
                .or_default()
                .insert(id.clone());
        }
        self.outbox
            .entry(connector.to_owned())
            .or_default()
            .push(json!({
            "type": "command", "command_id": id, "command": "cancel",
            "target": target, "reason": reason}));
    }

    /// Marks overdue commands `timed_out` and queues a `cancel` for each one already delivered.
    pub fn expire(&mut self, now_ms: u64) {
        let t = now_ms / 1000;
        let mut cancels = Vec::new();
        let overdue: Vec<String> = self
            .commands
            .values()
            .filter(|c| c.overdue(t))
            .map(|c| c.id.clone())
            .collect();
        for id in overdue {
            if let Some(c) = self.commands.get_mut(&id) {
                c.status = Status::TimedOut;
                c.finished_ms = Some(now_ms);
                let missing = unfinished(&mut self.seen, &mut self.tainted, c);
                if !missing.is_empty() {
                    c.errors = vec![incomplete_snapshot(&missing)];
                }
                let delivered = self
                    .leases
                    .get(&c.connector)
                    .is_some_and(|l| l.contains_key(&c.id))
                    || (c.opened
                        && self
                            .opened
                            .get(&c.connector)
                            .is_some_and(|o| o.contains(&c.id)));
                if delivered {
                    cancels.push((c.connector.clone(), c.id.clone()));
                }
                self.events.push(Event::TimedOut {
                    id: c.id.clone(),
                    cancelled: delivered,
                });
                self.note_read(&id, now_ms);
            }
        }
        for (connector, target) in cancels {
            self.send_cancel(&connector, &target, "deadline passed");
        }
        // An opened command that timed out stays in scope for a late result through the grace
        // period, as a delivered one keeps its lease.
        // A supervised process keeps them for its session, as it keeps its leases: a late
        // result must not end the session.
        let cutoff = t.saturating_sub(DEADLINE_GRACE_SECS);
        let (commands, sessions) = (&self.commands, &self.sessions);
        for (connector, open) in &mut self.opened {
            if sessions.contains(connector) {
                continue;
            }
            open.retain(|id| {
                commands
                    .get(id)
                    .is_some_and(|c| !c.status.terminal() || c.deadline >= cutoff)
            });
        }
        self.trim_events();
    }

    fn trim_events(&mut self) {
        if self.events.len() > MAX_EVENTS {
            self.events.drain(..self.events.len() - MAX_EVENTS);
        }
    }

    /// Frees the slots of timed-out commands once their grace period has passed. A supervised
    /// process keeps its slot instead: the watchdog ends a session that overruns, and
    /// [`Self::disconnect`] frees everything. Without this, a remote connector that never
    /// answers a cancel would hold its slot forever.
    fn free_expired(&mut self, connector: &str, now_ms: u64) {
        if self.sessions.contains(connector) {
            return;
        }
        let cutoff = (now_ms / 1000).saturating_sub(DEADLINE_GRACE_SECS);
        let commands = &self.commands;
        if let Some(l) = self.leases.get_mut(connector) {
            l.retain(|id, lease| {
                lease.deadline >= cutoff || !commands.get(id).is_some_and(|c| c.status.terminal())
            });
        }
    }

    /// Delivers what `connector` may take now: pending cancels, then queued commands in priority
    /// order up to its free concurrency, skipping non-interactive work while its rate limit is
    /// spent. Unacknowledged leases older than [`ACK_TIMEOUT_MS`] are delivered again first.
    pub fn dispatch(&mut self, connector: &str, now_ms: u64) -> Vec<Value> {
        self.maintain(connector, now_ms);
        let mut messages = self.outbox.remove(connector).unwrap_or_default();
        let (mut free, spent) = self.capacity(connector, now_ms);
        let queue = self.queues.remove(connector).unwrap_or_default();
        let mut kept = VecDeque::new();
        for id in queue {
            let Some(c) = self.commands.get(&id).filter(|c| !c.status.terminal()) else {
                continue;
            };
            if free == 0 || c.waits(spent, now_ms) {
                kept.push_back(id);
                continue;
            }
            let Some(c) = self.commands.get_mut(&id) else {
                continue;
            };
            free -= 1;
            c.retry_at_ms = None;
            c.attempts += 1;
            c.delivered_ms.get_or_insert(now_ms);
            self.leases.entry(connector.to_owned()).or_default().insert(
                id.clone(),
                Lease {
                    deadline: c.deadline,
                    delivered_ms: now_ms,
                    acked: false,
                },
            );
            // A redelivery keeps what earlier deliveries reported: forgetting it would delete
            // records the scan already saw.
            for kind in &c.kinds {
                self.seen.entry((id.clone(), kind.clone())).or_default();
            }
            messages.push(c.message());
        }
        if !kept.is_empty() {
            self.queues.insert(connector.to_owned(), kept);
        }
        messages
    }

    /// How many more commands `connector` may take, and whether its rate limit is spent.
    fn capacity(&self, connector: &str, now_ms: u64) -> (usize, bool) {
        let limit = self
            .registrations
            .get(connector)
            .map_or(1, Registration::max_concurrency);
        let busy = self.leases.get(connector).map_or(0, BTreeMap::len);
        let spent = self
            .rates
            .get(connector)
            .is_some_and(|r| r.remaining <= 0 && r.resets_at > now_ms / 1000);
        (limit.saturating_sub(busy), spent)
    }

    /// Delivers again what a remote connector has not acknowledged in time, as a lost poll
    /// response would leave it. A supervised process reads its pipe in order, so it is never
    /// reclaimed this way: an older SDK that acknowledges late is waited for, and the deadline
    /// watchdog ends a session that hangs.
    fn reclaim_unacked(&mut self, connector: &str, now_ms: u64) {
        if self.sessions.contains(connector) {
            return;
        }
        let stale: Vec<String> = self
            .leases
            .get(connector)
            .into_iter()
            .flatten()
            .filter(|(_, l)| !l.acked && l.delivered_ms + ACK_TIMEOUT_MS < now_ms)
            .map(|(id, _)| id.clone())
            .collect();
        for id in stale {
            self.release(connector, &id, "not acknowledged in time", now_ms);
        }
    }

    /// Takes a delivered command back: queue it again, or fail it once it has used every
    /// delivery.
    fn release(&mut self, connector: &str, id: &str, reason: &str, now_ms: u64) {
        if let Some(l) = self.leases.get_mut(connector) {
            l.remove(id);
        }
        let Some(c) = self.commands.get_mut(id) else {
            return;
        };
        // A run may have had its effect before the session ended: deliver it again only when its
        // action is idempotent.
        let once = c.command == "run" && !c.idempotent;
        let give_up = !c.status.terminal() && (c.attempts >= MAX_ATTEMPTS || once);
        // A scan that gives up loses what it saw; record its open kinds as incomplete, as a
        // timeout does, so a late success cannot certify a snapshot that was never reconciled.
        let missing = if c.status.terminal() || give_up {
            unfinished(&mut self.seen, &mut self.tainted, c)
        } else {
            Vec::new()
        };
        if c.status.terminal() {
            return;
        }
        if give_up {
            c.status = Status::Failed;
            c.finished_ms = Some(now_ms);
            let message = if once {
                format!(
                    "{reason}; a run is delivered once unless its action is idempotent, so its effect is unknown"
                )
            } else {
                format!("{reason}; gave up after {} deliveries", c.attempts)
            };
            c.errors = vec![json!({"code": "disconnected", "message": message})];
            if !missing.is_empty() {
                c.errors.push(incomplete_snapshot(&missing));
            }
            self.events.push(Event::GaveUp { id: id.to_owned() });
            self.trim_events();
            self.note_read(id, now_ms);
            return;
        }
        c.status = Status::Pending;
        c.resolved.clear();
        c.records.clear();
        c.external = None;
        self.events.push(Event::Redelivered {
            id: id.to_owned(),
            attempt: c.attempts + 1,
            reason: reason.to_owned(),
        });
        self.insert_queued(connector, id.to_owned(), true);
        self.trim_events();
    }

    /// Starts tracking a supervised stdio process for `connector`.
    pub fn begin_session(&mut self, connector: &str) {
        self.sessions.insert(connector.to_owned());
    }

    /// Whether a supervised process still owes a completion for a deadline older than `cutoff`
    /// (Unix seconds). Idle sessions and work waiting in the queue have no delivery deadline here.
    pub fn session_overdue(&self, connector: &str, cutoff: u64) -> bool {
        self.sessions.contains(connector)
            && self
                .leases
                .get(connector)
                .is_some_and(|l| l.values().any(|lease| lease.deadline < cutoff))
    }

    /// Whether a tagged response belongs to this process and its dispatched scope. Unsolicited
    /// events omit the ID. The caller separately validates the message schema.
    pub fn accepts_session_response(&self, connector: &str, message: &Value) -> bool {
        let Some(id) = message.get("command_id").and_then(Value::as_str) else {
            return true;
        };
        // The host applies an `open` (Self::open) before it asks about the results that follow.
        if message["type"] == "open" {
            return true;
        }
        // A cancel's own reply carries no results.
        if self
            .cancelling
            .get(connector)
            .is_some_and(|c| c.contains(id))
        {
            return matches!(
                message["type"].as_str(),
                Some("ack" | "progress" | "log" | "complete")
            );
        }
        let ours = self
            .leases
            .get(connector)
            .is_some_and(|l| l.contains_key(id))
            || self.opened.get(connector).is_some_and(|o| o.contains(id));
        if !self.sessions.contains(connector) || !ours {
            return false;
        }
        let Some(c) = self.commands.get(id) else {
            return false;
        };
        // A result missing the fields the gate reads is malformed, not out of scope: validation
        // quarantines it and reports it on its command.
        if matches!(
            message["type"].as_str(),
            Some("record" | "delete" | "not_found")
        ) && (!message["kind"].is_string() || !message["externalId"].is_string())
        {
            return true;
        }
        self.in_scope(c, message, false)
    }

    /// Checks each tagged data result before a remote batch reaches storage.
    ///
    /// The caller validates the message schema and any `open` frames first. Unsolicited
    /// observations and late terminal replies remain valid. Preview results are handled by
    /// [`Self::hold_back_preview_results`].
    ///
    /// # Errors
    ///
    /// Returns the index of the first result outside a delivered or opened command's scope.
    pub fn check_remote_results(
        &self,
        connector: &str,
        messages: &[Value],
        now_ms: u64,
    ) -> Result<(), usize> {
        let mut opened = HashMap::new();
        let mut completed = BTreeSet::new();
        let mut closed = BTreeSet::new();
        for (index, message) in messages.iter().enumerate() {
            let Some(id) = message["command_id"].as_str() else {
                continue;
            };
            let kind = message["kind"].as_str().unwrap_or_default();
            let scope = match message["type"].as_str() {
                Some("open") => {
                    opened
                        .entry(id)
                        .or_insert_with(|| self.opened_command(connector, message, now_ms));
                    continue;
                }
                Some("complete") => {
                    completed.insert(id);
                    continue;
                }
                Some("record" | "delete" | "not_found" | "snapshot_complete") => (id, kind),
                _ => continue,
            };
            if completed.contains(id) || closed.contains(&scope) {
                return Err(index);
            }
            if !self.remote_result_in_scope(connector, id, message, opened.get(id)) {
                return Err(index);
            }
            if message["type"] == "snapshot_complete" {
                closed.insert(scope);
            }
        }
        Ok(())
    }

    fn remote_result_in_scope(
        &self,
        connector: &str,
        id: &str,
        message: &Value,
        newly_opened: Option<&Command>,
    ) -> bool {
        if let Some(c) = newly_opened.filter(|_| !self.commands.contains_key(id)) {
            return self.in_scope(c, message, true);
        }
        self.commands.get(id).is_some_and(|c| {
            c.connector == connector
                && (c.command == "preview"
                    || (!c.status.terminal()
                        && (self
                            .leases
                            .get(connector)
                            .is_some_and(|l| l.contains_key(id))
                            || self.opened.get(connector).is_some_and(|o| o.contains(id)))
                        && self.in_scope(c, message, false)))
        })
    }

    /// Whether a well-formed result is in its command's scope.
    fn in_scope(&self, c: &Command, message: &Value, newly_opened: bool) -> bool {
        let id = c.id.as_str();
        let kind = message["kind"].as_str().unwrap_or_default();
        match message["type"].as_str() {
            Some("record" | "delete" | "not_found") if c.command == "refresh" => {
                c.kind.as_deref() == Some(kind)
                    && (c.selector.is_some()
                        || c.since.is_some()
                        || c.external_ids
                            .iter()
                            .any(|ext| message["externalId"] == *ext))
            }
            // A run reports what it wrote; a preview changes nothing, so it has nothing to report.
            Some("record" | "delete") if c.command == "run" => true,
            Some("record" | "delete" | "not_found" | "snapshot_complete")
                if c.command == "preview" =>
            {
                false
            }
            Some("record" | "delete" | "snapshot_complete") => {
                if newly_opened {
                    c.kinds.iter().any(|requested| requested == kind)
                } else {
                    self.seen.contains_key(&(id.to_owned(), kind.to_owned()))
                }
            }
            Some("not_found") => false,
            _ => true,
        }
    }

    /// Forgets a process: its registration ends, its delivered unfinished work goes back to the
    /// queue (or fails after [`MAX_ATTEMPTS`]), and queued work waits for the next registration.
    pub fn disconnect(&mut self, connector: &str, now_ms: u64) {
        self.registrations.remove(connector);
        self.sessions.remove(connector);
        self.outbox.remove(connector);
        self.cancelling.remove(connector);
        self.expire(now_ms);
        let ids: Vec<String> = self
            .leases
            .get(connector)
            .map(|l| l.keys().cloned().collect())
            .unwrap_or_default();
        // Each release goes to the front of its priority band, so releasing in reverse id order
        // leaves the oldest command first.
        for id in ids.iter().rev() {
            self.release(connector, id, "connector session ended", now_ms);
        }
        self.leases.remove(connector);
        self.fail_opened(
            connector,
            "the connector's session ended before it completed",
            now_ms,
        );
    }

    /// Holds back the results in `msgs` that answer one of `connector`'s previews, quarantining
    /// each on its preview, and returns the rest. A preview changes nothing, so it has nothing to
    /// report; a supervised session ends instead (Self::accepts_session_response).
    pub fn hold_back_preview_results(&mut self, connector: &str, msgs: Vec<Value>) -> Vec<Value> {
        let mut kept = Vec::with_capacity(msgs.len());
        for m in msgs {
            let cid = text(&m, "command_id");
            let preview = self
                .commands
                .get(&cid)
                .is_some_and(|c| c.connector == connector && c.command == "preview");
            let result = matches!(
                m["type"].as_str(),
                Some("record" | "delete" | "not_found" | "snapshot_complete")
            );
            if !(preview && result) {
                kept.push(m);
                continue;
            }
            self.quarantine(
                connector,
                &Quarantined {
                    index: 0,
                    command_id: cid,
                    kind: None,
                    external_id: m["externalId"].as_str().map(str::to_owned),
                    problems: vec![crate::check::Problem {
                        pointer: String::new(),
                        message: "a preview reports no records".into(),
                        hint: Some("report effects, not records".into()),
                    }],
                },
            );
        }
        kept
    }

    /// Records messages that failed validation but answer a known command of `connector`: the
    /// command reports them, finishes `partial` at best, and a resync that lost an id it cannot
    /// name holds its deletes.
    pub fn quarantine(&mut self, connector: &str, q: &Quarantined) {
        let Some(c) = self.commands.get_mut(&q.command_id) else {
            return;
        };
        if c.connector != connector || (c.status.terminal() && !c.settleable()) {
            return;
        }
        c.quarantined += 1;
        if c.late_errors.len() < MAX_ERRORS {
            let mut e = json!({"code": "invalid_message",
                "message": q.problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")});
            if let Some(ext) = &q.external_id {
                e["externalId"] = json!(ext);
            }
            c.late_errors.push(e);
        }
        let Some(kind) = &q.kind else {
            for k in c.kinds.clone() {
                self.tainted.insert((q.command_id.clone(), k));
            }
            return;
        };
        let key = (q.command_id.clone(), kind.clone());
        match (&q.external_id, self.seen.get_mut(&key)) {
            (Some(ext), Some(seen)) => {
                seen.insert(ext.clone());
            }
            (None, Some(_)) => {
                self.tainted.insert(key);
            }
            // A kind this scan is not reading, such as `Service` for `service`: the message
            // may have been meant for any of them.
            _ => {
                for k in c.kinds.clone() {
                    self.tainted.insert((q.command_id.clone(), k));
                }
            }
        }
    }

    /// Records an input-store failure while reconciling a completed kind.
    ///
    /// The eventual command completion reports failure and keeps no staged cursor.
    pub fn reconciliation_failed(&mut self, connector: &str, id: &str, kind: &str) {
        if let Some(command) = self
            .commands
            .get_mut(id)
            .filter(|c| c.connector == connector)
        {
            command
                .reconciliation_error
                .get_or_insert_with(|| kind.to_owned());
        }
    }

    /// Applies validated control messages from a connector batch committed as input `version`,
    /// and returns the snapshots that closed in it.
    pub fn on_messages(
        &mut self,
        connector: &str,
        msgs: &[Value],
        version: u64,
        now_ms: u64,
    ) -> Vec<Snapshot> {
        let mut closed = Vec::new();
        for m in msgs {
            let cid = text(m, "command_id");
            let ty = text(m, "type");
            if ty == "open" {
                // A host checks `open` before it stores the batch (Self::check_open); one that
                // fails here was not checked, and its results find no command.
                let _ = self.open(connector, m, now_ms);
                continue;
            }
            if !self.answers_a_command(connector, &cid, &ty) {
                continue;
            }
            match ty.as_str() {
                "register" => self.on_register(connector, m, now_ms),
                "ack" => self.on_ack(connector, &cid, m),
                "record" | "delete" | "not_found" => self.on_result(connector, &cid, m),
                "state" => {
                    let kind = Some(text(m, "kind")).filter(|k| !k.is_empty());
                    if cid.is_empty() {
                        self.keep_cursor(connector, kind, text(m, "cursor"));
                    } else {
                        self.staged_cursors
                            .entry(cid)
                            .or_default()
                            .push((kind, text(m, "cursor")));
                    }
                }
                "progress" => self.on_progress(connector, &cid, m),
                "snapshot_complete" => {
                    let accept_removals = self.commands.get(&cid).and_then(|c| c.accept_removals);
                    let key = (cid, text(m, "kind"));
                    if let Some(seen) = self.seen.remove(&key) {
                        closed.push(Snapshot {
                            command: key.0.clone(),
                            kind: key.1.clone(),
                            seen,
                            tainted: self.tainted.remove(&key),
                            accept_removals,
                        });
                    }
                }
                "complete" => {
                    if let Some(rate) = rate_from(&m["rate_limit"]) {
                        self.rates.insert(connector.to_owned(), rate);
                    }
                    self.complete(connector, &cid, m, version, now_ms);
                }
                _ => {}
            }
        }
        closed
    }

    fn on_register(&mut self, connector: &str, m: &Value, now_ms: u64) {
        let instance = text(m, "instance");
        // A remote connector that registers as a new instance has restarted: the work the old
        // instance held is delivered again.
        let restarted = !self.sessions.contains(connector)
            && self
                .registrations
                .get(connector)
                .is_some_and(|r| r.instance != instance);
        if restarted {
            for id in self.in_flight(connector).iter().rev() {
                self.release(connector, id, "connector restarted", now_ms);
            }
            self.fail_opened(
                connector,
                "the connector restarted before it completed",
                now_ms,
            );
        }
        if let Some(rate) = rate_from(&m["capabilities"]["rate_limit"]) {
            self.rates.insert(connector.to_owned(), rate);
        }
        // An earlier instance's numbers are not needed: its late batches now meet a registered
        // connector and must start at 1.
        self.batches
            .retain(|(c, i), _| c != connector || *i == instance);
        self.registrations.insert(
            connector.to_owned(),
            Registration {
                instance,
                version: text(m, "version"),
                capabilities: m["capabilities"].clone(),
                at: now_ms / 1000,
            },
        );
    }

    /// Marks the delivery of `cid` acknowledged; returns whether it was out on a lease.
    fn lease_acked(&mut self, connector: &str, cid: &str) -> bool {
        let lease = self.leases.get_mut(connector).and_then(|l| l.get_mut(cid));
        lease.map(|l| l.acked = true).is_some()
    }

    /// Whether a message tagged `cid` answers one of `connector`'s commands. The `complete` of a
    /// cancel ends its scope (Self::accepts_session_response).
    fn answers_a_command(&mut self, connector: &str, cid: &str, ty: &str) -> bool {
        if ty == "complete"
            && let Some(c) = self.cancelling.get_mut(connector)
        {
            c.remove(cid);
        }
        cid.is_empty()
            || self
                .commands
                .get(cid)
                .is_some_and(|c| c.connector == connector)
    }

    fn on_ack(&mut self, connector: &str, cid: &str, m: &Value) {
        let leased = self.lease_acked(connector, cid);
        let Some(c) = self.commands.get_mut(cid) else {
            return;
        };
        if c.command == "run" && m.get("external").is_some() {
            c.external = m.get("external").cloned();
        }
        // A late ack for a command taken back and queued again leaves it queued.
        if leased && c.status == Status::Pending {
            c.status = Status::Acked;
        }
    }

    fn on_result(&mut self, connector: &str, cid: &str, m: &Value) {
        let (kind, ext) = (text(m, "kind"), text(m, "externalId"));
        // A result shows the command arrived, whether or not its ack came first.
        self.lease_acked(connector, cid);
        if !cid.is_empty() {
            if let Some(seen) = self.seen.get_mut(&(cid.to_owned(), kind.clone())) {
                seen.insert(ext.clone());
            }
            if let Some(c) = self.commands.get_mut(cid) {
                c.resolved.insert(ext.clone());
                if c.keep_records && m["type"] == "record" && c.records.len() < MAX_KEPT_RECORDS {
                    let mut r = m.clone();
                    if let Some(o) = r.as_object_mut() {
                        o.remove("command_id");
                    }
                    c.records.push(r);
                }
            }
        }
        if m["type"] == "not_found" {
            return;
        }
        // A write by another command while a full read runs is newer than that read: the
        // snapshot must not delete it.
        for ((scan, k), seen) in self.seen.iter_mut() {
            let same_connector = || {
                self.commands
                    .get(scan)
                    .is_some_and(|c| c.connector == connector)
            };
            if *k == kind && scan != cid && same_connector() {
                seen.insert(ext.clone());
            }
        }
    }

    fn on_progress(&mut self, connector: &str, cid: &str, m: &Value) {
        let leased = self.lease_acked(connector, cid);
        let Some(c) = self.commands.get_mut(cid).filter(|c| !c.status.terminal()) else {
            return;
        };
        // Like a late ack, late progress leaves a command queued for redelivery queued.
        if c.status == Status::Pending && (leased || c.opened) {
            c.status = Status::Acked;
        }
        let mut p = m.clone();
        if let Some(o) = p.as_object_mut() {
            o.remove("type");
            o.remove("command_id");
        }
        c.progress = Some(p);
    }

    fn complete(&mut self, connector: &str, cid: &str, m: &Value, version: u64, now_ms: u64) {
        if self
            .queues
            .get(connector)
            .is_some_and(|q| q.iter().any(|id| id == cid))
        {
            return;
        }
        if let Some(l) = self.leases.get_mut(connector) {
            l.remove(cid);
        }
        let Some(c) = self.commands.get(cid) else {
            return;
        };
        // A late result still settles a command that timed out, or that ran out of deliveries
        // while the connector was in fact working on it.
        if c.status.terminal() && !c.settleable() {
            return;
        }
        if self.retry(connector, cid, m, now_ms) {
            return;
        }
        let Some(c) = self.commands.get_mut(cid) else {
            return;
        };
        let missing = unfinished(&mut self.seen, &mut self.tainted, c);
        c.finish(m, version, &missing, now_ms);
        let ok = matches!(c.status, Status::Succeeded | Status::Partial);
        let succeeded = c.status == Status::Succeeded;
        let kinds: Vec<String> = c.kind.iter().chain(&c.kinds).cloned().collect();
        if let Some(o) = self.opened.get_mut(connector) {
            o.remove(cid);
        }
        if let Some(staged) = self.staged_cursors.remove(cid)
            && ok
        {
            for (kind, cursor) in staged {
                self.keep_cursor(connector, kind, cursor);
            }
        }
        for kind in kinds {
            let key = (connector.to_owned(), kind);
            if succeeded {
                self.last_read.insert(key.clone(), now_ms / 1000);
                if let Some(due) = self.unread.get_mut(connector) {
                    due.remove(&key.1);
                }
            }
            self.tried.entry(key).or_insert(version);
        }
        self.note_read(cid, now_ms);
    }

    /// Queues `cid` again when its failed completion asked for a retry that its attempts and
    /// deadline allow; returns whether it did.
    fn retry(&mut self, connector: &str, cid: &str, m: &Value, now_ms: u64) -> bool {
        let Some((after, code)) = retry_after(m) else {
            return false;
        };
        let retry_at = now_ms + after * 1000;
        let Some(c) = self.commands.get_mut(cid).filter(|c| {
            !c.opened
                && !c.status.terminal()
                && c.reconciliation_error.is_none()
                && (c.command != "run" || c.idempotent)
                && c.attempts < MAX_ATTEMPTS
                && retry_at / 1000 < c.deadline
        }) else {
            return false;
        };
        // The scan keeps what it saw, as a redelivery does; its cursors were not earned.
        c.status = Status::Pending;
        c.retry_at_ms = Some(retry_at);
        c.resolved.clear();
        c.records.clear();
        c.external = None;
        c.progress = None;
        let attempt = c.attempts + 1;
        self.staged_cursors.remove(cid);
        self.events.push(Event::Redelivered {
            id: cid.to_owned(),
            attempt,
            reason: format!("the connector asked to retry after {after} s ({code})"),
        });
        self.trim_events();
        self.insert_queued(connector, cid.to_owned(), true);
        true
    }

    /// The command, after marking overdue work.
    pub fn get(&mut self, id: &str, now_ms: u64) -> Option<Command> {
        self.expire(now_ms);
        self.commands.get(id).cloned()
    }

    /// The command as last updated, without checking deadlines.
    pub fn command(&self, id: &str) -> Option<&Command> {
        self.commands.get(id)
    }

    /// Mutable access to a command, for hosts and tests that adjust deadlines.
    pub fn command_mut(&mut self, id: &str) -> Option<&mut Command> {
        self.commands.get_mut(id)
    }

    /// Every command, in id order.
    pub fn commands(&self) -> impl Iterator<Item = &Command> {
        self.commands.values()
    }

    /// Queued and acknowledged commands, after marking overdue work.
    pub fn pending(&mut self, now_ms: u64) -> Vec<Command> {
        self.expire(now_ms);
        self.commands
            .values()
            .filter(|c| !c.status.terminal())
            .cloned()
            .collect()
    }

    /// Delivered, unfinished command ids of `connector`.
    pub fn in_flight(&self, connector: &str) -> Vec<String> {
        self.leases
            .get(connector)
            .map(|l| l.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// Events since the last call.
    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// The latest registration for `connector`.
    pub fn registration(&self, connector: &str) -> Option<&Registration> {
        self.registrations.get(connector)
    }

    /// Every latest registration, keyed by connector name.
    pub fn registrations(&self) -> &HashMap<String, Registration> {
        &self.registrations
    }

    /// The completion time of the last successful read of `kind`, in Unix seconds.
    pub fn last_read(&self, connector: &str, kind: &str) -> Option<u64> {
        self.last_read
            .get(&(connector.to_owned(), kind.to_owned()))
            .copied()
    }

    /// The first input version where `connector` reported completion for `kind`, whatever the
    /// status.
    pub fn first_sync(&self, connector: &str, kind: &str) -> Option<u64> {
        self.tried
            .get(&(connector.to_owned(), kind.to_owned()))
            .copied()
    }

    fn keep_cursor(&mut self, connector: &str, kind: Option<String>, cursor: String) {
        match kind {
            Some(kind) => {
                self.cursors.insert((connector.to_owned(), kind), cursor);
            }
            None => {
                self.previous_state.remove(connector);
                self.connector_state.insert(connector.to_owned(), cursor);
            }
        }
    }

    /// The connector-wide cursor `connector` last reported (`state` without `kind`).
    pub fn connector_state(&self, connector: &str) -> Option<&str> {
        self.connector_state.get(connector).map(String::as_str)
    }

    /// The resume cursor `connector` last reported for `kind`.
    pub fn cursor(&self, connector: &str, kind: &str) -> Option<&str> {
        self.cursors
            .get(&(connector.to_owned(), kind.to_owned()))
            .map(String::as_str)
    }

    /// Whether the latest registration supports refreshing `kind` by `scope`.
    pub fn can_refresh(&self, connector: &str, kind: &str, scope: &str) -> bool {
        self.registration(connector).is_some_and(|r| {
            r.capabilities["refresh"][kind]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x == scope))
        })
    }

    /// Whether the latest registration lists `kind` for a full resync.
    pub fn can_resync(&self, connector: &str, kind: &str) -> bool {
        self.registration(connector).is_some_and(|r| {
            r.capabilities["resync"]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x == kind))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: u64 = 1_800_000_000_000;

    fn req(ids: &[&str], priority: &str) -> Request {
        let mut r = Request::new("github", "refresh", priority, 60_000);
        r.kind = Some("repository".into());
        r.external_ids = ids.iter().map(|s| s.to_string()).collect();
        r.reason = "test".into();
        r
    }

    fn resync(kinds: &[&str]) -> Request {
        let mut r = Request::new("github", "resync", "background", 60_000);
        r.kinds = kinds.iter().map(|s| s.to_string()).collect();
        r
    }

    fn register(max: u64) -> Value {
        json!({"type":"register","connector":"github","version":"1","instance":"i",
               "capabilities":{"resync":["repository"],"max_concurrency":max}})
    }

    fn act(command: &'static str, idempotent: bool) -> Request {
        let body = json!({"action": "install-app", "action_version": "sha256:1",
            "entity": {"id": "repository:web"}, "inputs": {"app": "renovate"},
            "identity": {"mode": "user", "principal": "user:bob"}, "run_id": "run_1",
            "confirmed_effects": []});
        let mut r = Request::action("github", command, body, 60_000);
        r.idempotent = idempotent;
        r
    }

    #[test]
    fn action_commands_carry_their_body_and_never_coalesce() {
        let mut hub = HubCore::new();
        hub.on_messages("github", &[register(4)], 1, T);
        let a = hub.enqueue(act("preview", false), T);
        let b = hub.enqueue(act("preview", false), T);
        assert_ne!(a, b);
        let out = hub.dispatch("github", T);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0]["command"], "preview");
        assert_eq!(out[0]["action"], "install-app");
        assert_eq!(out[0]["identity"]["principal"], "user:bob");
        assert_eq!(out[0]["priority"], "interactive");
        let done = json!({"type":"complete","command_id":a,"status":"succeeded",
            "effects":[{"resource":"github:installation/1","operation":"grant"}],
            "plan":{"installation":1},"counts":{}});
        hub.on_messages("github", &[done], 1, T);
        let c = hub.get(&a, T).unwrap();
        assert_eq!(c.status, Status::Succeeded);
        let result = c.result.unwrap();
        assert_eq!(result["plan"]["installation"], 1);
        assert!(result.get("status").is_none() && result.get("counts").is_none());
    }

    #[test]
    fn a_run_is_delivered_once_unless_its_action_is_idempotent() {
        for (idempotent, redelivered) in [(false, false), (true, true)] {
            let mut hub = HubCore::new();
            hub.begin_session("github");
            hub.on_messages("github", &[register(1)], 1, T);
            let id = hub.enqueue(act("run", idempotent), T);
            hub.dispatch("github", T);
            hub.disconnect("github", T);
            let c = hub.get(&id, T).unwrap();
            assert_eq!(
                c.status == Status::Pending,
                redelivered,
                "idempotent {idempotent}"
            );
            if !redelivered {
                assert_eq!(c.status, Status::Failed);
                assert!(
                    c.errors[0]["message"]
                        .as_str()
                        .unwrap()
                        .contains("effect is unknown")
                );
            }
        }
    }

    #[test]
    fn a_failed_run_is_retried_only_when_idempotent() {
        for (idempotent, retried) in [(false, false), (true, true)] {
            let mut hub = HubCore::new();
            hub.on_messages("github", &[register(1)], 1, T);
            let id = hub.enqueue(act("run", idempotent), T);
            hub.dispatch("github", T);
            let failed = json!({"type":"complete","command_id":id,"status":"failed",
                "errors":[{"code":"rate","message":"later","retryable":true,"retry_after":1}]});
            hub.on_messages("github", &[failed], 1, T);
            assert_eq!(hub.get(&id, T).unwrap().status == Status::Pending, retried);
        }
    }

    #[test]
    fn a_run_keeps_its_records_and_where_it_carries_on() {
        let mut hub = HubCore::new();
        hub.begin_session("github");
        hub.on_messages("github", &[register(1)], 1, T);
        let id = hub.enqueue(act("run", false), T);
        hub.dispatch("github", T);
        let record = json!({"type":"record","command_id":id,"kind":"installation",
            "externalId":"installation:1","data":{"repositories":["web"]}});
        assert!(hub.accepts_session_response("github", &record));
        let ack = json!({"type":"ack","command_id":id,"external":{"id":"wf-9","url":"https://ci.example/9"}});
        let done = json!({"type":"complete","command_id":id,"status":"succeeded",
            "outputs":{"n":1},"tracks":{"kind":"workflow-run","externalId":"workflow-run:9"}});
        hub.on_messages("github", &[ack, record, done], 1, T);
        let c = hub.get(&id, T).unwrap();
        assert_eq!(c.external.unwrap()["id"], "wf-9");
        assert_eq!(c.records.len(), 1);
        assert!(c.records[0].get("command_id").is_none());
        assert_eq!(c.result.unwrap()["tracks"]["externalId"], "workflow-run:9");
        // A tracked run can still be stopped: the connector gets a cancel for it.
        assert!(hub.cancel(&id, "requested", T));
        let out = hub.dispatch("github", T);
        assert_eq!(
            (out[0]["command"].as_str(), out[0]["target"].as_str()),
            (Some("cancel"), Some(id.as_str()))
        );
    }

    #[test]
    fn a_preview_reports_no_records_and_a_queued_command_cancels_in_place() {
        let mut hub = HubCore::new();
        hub.begin_session("github");
        hub.on_messages("github", &[register(1)], 1, T);
        let p = hub.enqueue(act("preview", false), T);
        let queued = hub.enqueue(act("preview", false), T);
        hub.dispatch("github", T);
        let record = json!({"type":"record","command_id":p,"kind":"installation",
            "externalId":"installation:1","data":{}});
        assert!(!hub.accepts_session_response("github", &record));
        assert!(!hub.cancel(&queued, "requested", T));
        assert_eq!(hub.get(&queued, T).unwrap().status, Status::Cancelled);
        assert!(hub.dispatch("github", T).is_empty());
    }

    #[test]
    fn only_one_marker_per_dispatched_kind_can_reconcile_a_snapshot() {
        let mut hub = HubCore::new();
        let id = hub.enqueue(resync(&["repo", "team"]), T);
        let marker = |kind| json!({"type":"snapshot_complete","command_id":id,"kind":kind});
        assert!(
            hub.on_messages("github", &[marker("repo")], 1, T)
                .is_empty()
        );
        hub.dispatch("github", T);
        assert!(hub.on_messages("other", &[marker("repo")], 1, T).is_empty());
        assert!(
            hub.on_messages("github", &[marker("branch")], 1, T)
                .is_empty()
        );
        let record = json!({"type":"record","command_id":id,"kind":"repo","externalId":"r1"});
        hub.on_messages("github", &[record], 1, T);
        let snaps = hub.on_messages("github", &[marker("repo")], 1, T);
        assert_eq!(snaps[0].seen, BTreeSet::from(["r1".into()]));
        assert!(
            hub.on_messages("github", &[marker("repo")], 1, T)
                .is_empty()
        );
        let done = json!({"type":"complete","command_id":id,"status":"succeeded"});
        hub.on_messages("other", std::slice::from_ref(&done), 1, T);
        assert_eq!(hub.get(&id, T).unwrap().status, Status::Pending);
        hub.on_messages("github", std::slice::from_ref(&done), 1, T);
        assert_eq!(
            hub.get(&id, T).unwrap().errors[0]["code"],
            "incomplete_snapshot"
        );
        assert_eq!(hub.last_read("github", "team"), None);
        hub.on_messages("github", &[done], 1, T);
        assert_eq!(hub.get(&id, T).unwrap().status, Status::Failed);
    }

    #[test]
    fn scoped_observations_require_the_dispatched_id_and_requested_external_id() {
        let mut hub = HubCore::new();
        hub.begin_session("github");
        let id = hub.enqueue(req(&["left"], "interactive"), T);
        let record =
            |ext| json!({"type":"record","command_id":id,"kind":"repository","externalId":ext});
        assert!(!hub.accepts_session_response("github", &record("left")));
        hub.dispatch("github", T);
        assert!(hub.accepts_session_response("github", &record("left")));
        assert!(!hub.accepts_session_response("github", &record("right")));
        assert!(!hub.accepts_session_response("another", &record("left")));
        let done = json!({"type":"complete","command_id":id,"status":"succeeded"});
        hub.on_messages("github", &[done], 1, T);
        assert!(!hub.session_overdue("github", u64::MAX));
        assert!(!hub.accepts_session_response("github", &record("left")));
    }

    #[test]
    fn late_success_cannot_certify_an_expired_incomplete_scan() {
        let mut hub = HubCore::new();
        let id = hub.enqueue(resync(&["repository"]), T);
        hub.dispatch("github", T);
        hub.command_mut(&id).unwrap().deadline = 0;
        assert_eq!(hub.get(&id, T).unwrap().status, Status::TimedOut);
        let late = [
            json!({"type": "snapshot_complete", "command_id": id, "kind": "repository"}),
            json!({"type": "complete", "command_id": id, "status": "succeeded"}),
        ];
        assert!(hub.on_messages("github", &late, 3, T).is_empty());
        let result = hub.get(&id, T).unwrap();
        assert_eq!(result.status, Status::Failed);
        assert_eq!(result.errors[0]["code"], "incomplete_snapshot");
        assert_eq!(hub.last_read("github", "repository"), None);
    }

    #[test]
    fn a_lost_session_redelivers_its_work_and_gives_up_after_three_deliveries() {
        let mut hub = HubCore::new();
        hub.begin_session("github");
        let id = hub.enqueue(req(&["1"], "interactive"), T);
        assert!(!hub.session_overdue("github", u64::MAX));
        hub.dispatch("github", T);
        assert!(hub.session_overdue("github", u64::MAX));
        let queued = hub.enqueue(req(&["2"], "interactive"), T);
        for attempt in 2..=MAX_ATTEMPTS {
            hub.disconnect("github", T);
            assert_eq!(hub.get(&id, T).unwrap().status, Status::Pending);
            let next = hub.dispatch("github", T);
            assert_eq!(next[0]["command_id"], id.as_str(), "redelivered first");
            assert_eq!(next[0]["attempt"], attempt);
        }
        hub.disconnect("github", T);
        assert_eq!(hub.get(&id, T).unwrap().errors[0]["code"], "disconnected");
        assert_eq!(hub.dispatch("github", T)[0]["command_id"], queued.as_str());
    }

    #[test]
    fn concurrency_and_rate_limits_hold_work_back() {
        let mut hub = HubCore::new();
        hub.on_messages("github", &[register(2)], 0, T);
        let ids: Vec<String> = (0..3)
            .map(|i| hub.enqueue(req(&[&i.to_string()], "background"), T))
            .collect();
        assert_eq!(hub.dispatch("github", T).len(), 2);
        assert!(hub.dispatch("github", T).is_empty(), "two in flight");
        let done = json!({"type":"complete","command_id":ids[0],"status":"succeeded",
                          "rate_limit":{"remaining":0,"resets_at":rfc3339(T / 1000 + 60)}});
        hub.on_messages("github", &[done], 1, T);
        assert!(hub.dispatch("github", T).is_empty(), "budget spent");
        let urgent = hub.enqueue(req(&["9"], "interactive"), T);
        assert_eq!(hub.dispatch("github", T)[0]["command_id"], urgent.as_str());
        let later = hub.dispatch("github", T + 61_000);
        assert!(
            later.iter().all(|m| m["command"] == "cancel"),
            "only cancels of the expired work"
        );
    }

    #[test]
    fn coalescing_joins_only_queued_work_and_raises_its_priority() {
        let mut hub = HubCore::new();
        let a = hub.enqueue(req(&["1", "2"], "background"), T);
        let b = hub.enqueue(req(&["3"], "freshness"), T);
        assert_eq!(
            hub.enqueue(req(&["2"], "interactive"), T),
            a,
            "covered by a queued command"
        );
        let msgs = hub.dispatch("github", T);
        assert_eq!(msgs[0]["command_id"], a.as_str(), "raised to interactive");
        assert_eq!(hub.command(&a).unwrap().joined, 1);
        assert_ne!(
            hub.enqueue(req(&["2"], "interactive"), T),
            a,
            "delivered work never absorbs"
        );
        hub.on_messages("github", &[json!({"type": "ack", "command_id": a})], 1, T);
        assert_eq!(hub.get(&a, T).unwrap().status, Status::Acked);
        let done = json!({"type": "complete", "command_id": a, "status": "succeeded"});
        hub.on_messages(
            "github",
            &[
                json!({"type":"record","command_id":a,"kind":"repository","externalId":"1"}),
                done,
            ],
            7,
            T,
        );
        let c = hub.get(&a, T).unwrap();
        assert_eq!(
            (c.status, c.completed_version),
            (Status::Partial, Some(7)),
            "it said succeeded, and nothing about 2"
        );
        assert_eq!(c.unresolved, vec!["2".to_owned()]);
        assert_eq!(c.errors[0]["message"], "the connector gave no answer for 2");
        let _ = b;
    }

    #[test]
    fn a_refresh_without_an_answer_did_not_succeed() {
        let ids = ["1", "2", "3"];
        let named = json!([{"code": "source", "message": "gone", "externalId": "2"}]);
        for (answered, said, errors, status, reason) in [
            (&ids[..], "succeeded", json!([]), Status::Succeeded, None),
            (
                &[],
                "succeeded",
                json!([]),
                Status::Failed,
                Some("1 and 2 more"),
            ),
            (
                &ids[..2],
                "succeeded",
                json!([]),
                Status::Partial,
                Some("3"),
            ),
            // The connector's own reason is enough for the record that it names.
            (
                &ids[..1],
                "partial",
                named.clone(),
                Status::Partial,
                Some("3"),
            ),
            (&["1", "3"], "partial", named, Status::Partial, None),
            (&[], "failed", json!([]), Status::Failed, None),
        ] {
            let mut hub = HubCore::new();
            let id = hub.enqueue(req(&ids, "interactive"), T);
            hub.dispatch("github", T);
            let mut frames: Vec<Value> = answered
                .iter()
                .map(|ext| json!({"type": "not_found", "command_id": id, "kind": "repository", "externalId": ext}))
                .collect();
            frames.push(
                json!({"type": "complete", "command_id": id, "status": said, "errors": errors}),
            );
            hub.on_messages("github", &frames, 1, T);
            let c = hub.command(&id).unwrap();
            assert_eq!(c.status, status, "{answered:?} {said}");
            let found = c.errors.iter().find(|e| e["code"] == "unresolved");
            let expected =
                reason.map(|ids| json!(format!("the connector gave no answer for {ids}")));
            assert_eq!(
                found.map(|e| e["message"].clone()),
                expected,
                "{answered:?} {said}"
            );
        }
    }

    #[test]
    fn a_timeout_cancels_delivered_work_and_a_cancelled_reply_keeps_timed_out() {
        let mut hub = HubCore::new();
        let id = hub.enqueue(req(&["1"], "interactive"), T);
        hub.dispatch("github", T);
        let later = T + 120_000;
        let msgs = hub.dispatch("github", later);
        assert_eq!(msgs[0]["command"], "cancel");
        assert_eq!(msgs[0]["target"], id.as_str());
        let done = json!({"type":"complete","command_id":id,"status":"cancelled"});
        hub.on_messages("github", &[done], 1, later);
        assert_eq!(hub.get(&id, later).unwrap().status, Status::TimedOut);
        assert!(hub.in_flight("github").is_empty(), "the lease is released");
    }

    #[test]
    fn writes_during_a_full_read_are_protected_and_quarantine_taints() {
        let mut hub = HubCore::new();
        hub.on_messages("github", &[register(2)], 0, T);
        let scan = hub.enqueue(resync(&["repository"]), T);
        let refresh = hub.enqueue(req(&["repository:new"], "interactive"), T);
        hub.dispatch("github", T);
        hub.on_messages("github", &[json!({"type":"record","command_id":refresh,"kind":"repository","externalId":"repository:new"})], 1, T);
        hub.quarantine(
            "github",
            &Quarantined {
                index: 0,
                command_id: scan.clone(),
                kind: Some("repository".into()),
                external_id: None,
                problems: vec![],
            },
        );
        let snaps = hub.on_messages(
            "github",
            &[json!({"type":"snapshot_complete","command_id":scan,"kind":"repository"})],
            2,
            T,
        );
        assert!(snaps[0].seen.contains("repository:new"));
        assert!(snaps[0].tainted);
        hub.on_messages(
            "github",
            &[json!({"type":"complete","command_id":scan,"status":"succeeded"})],
            2,
            T,
        );
        let c = hub.get(&scan, T).unwrap();
        assert_eq!(c.status, Status::Partial);
        assert_eq!(c.errors[0]["code"], "invalid_message");
    }

    #[test]
    fn cursors_commit_with_their_command_and_drive_freshness() {
        let mut hub = HubCore::new();
        hub.on_messages(
            "github",
            &[
                json!({"type":"register","connector":"github","version":"1","instance":"i",
            "capabilities":{"resync":["repository"],"refresh":{"repository":["since"]}}}),
            ],
            0,
            T,
        );
        let id = hub.enqueue(resync(&["repository"]), T);
        hub.dispatch("github", T);
        hub.on_messages(
            "github",
            &[
                json!({"type":"state","command_id":id,"kind":"repository","cursor":"c1"}),
                json!({"type":"snapshot_complete","command_id":id,"kind":"repository"}),
            ],
            1,
            T,
        );
        assert_eq!(
            hub.cursor("github", "repository"),
            None,
            "staged until complete"
        );
        hub.on_messages(
            "github",
            &[json!({"type":"complete","command_id":id,"status":"succeeded"})],
            1,
            T,
        );
        assert_eq!(hub.cursor("github", "repository"), Some("c1"));
        assert!(
            hub.freshness_request("github", "repository", 60, "1m", T + 30_000)
                .is_none()
        );
        let r = hub
            .freshness_request("github", "repository", 60, "1m", T + 61_000)
            .unwrap();
        assert_eq!((r.command, r.since.as_deref()), ("refresh", Some("c1")));
    }

    #[test]
    fn an_expired_command_is_not_dispatched() {
        let mut hub = HubCore::new();
        let id = hub.enqueue(req(&["one"], "interactive"), T);
        hub.command_mut(&id).unwrap().deadline = 0;
        assert!(hub.dispatch("github", T).is_empty());
        assert_eq!(hub.get(&id, T).unwrap().status, Status::TimedOut);
    }

    #[test]
    fn an_unacknowledged_delivery_is_redelivered() {
        let mut hub = HubCore::new();
        let id = hub.enqueue(req(&["one"], "interactive"), T);
        hub.dispatch("github", T);
        assert!(hub.dispatch("github", T + 1_000).is_empty());
        let again = hub.dispatch("github", T + ACK_TIMEOUT_MS + 1);
        assert_eq!(again[0]["command_id"], id.as_str());
        assert_eq!(again[0]["attempt"], 2);
    }

    #[test]
    fn a_supervised_process_is_not_redelivered_to_while_it_lives() {
        // An SDK that acknowledges only when its handler finishes must not get the same id twice.
        let mut hub = HubCore::new();
        hub.begin_session("github");
        let id = hub.enqueue(req(&["one"], "interactive"), T);
        hub.dispatch("github", T);
        assert!(hub.dispatch("github", T + ACK_TIMEOUT_MS + 1).is_empty());
        let late = json!({"type":"record","command_id":id,"kind":"repository","externalId":"one"});
        assert!(hub.accepts_session_response("github", &late));
    }

    #[test]
    fn a_remote_command_past_its_deadline_frees_its_slot_without_a_reply() {
        let mut hub = HubCore::new();
        let a = hub.enqueue(req(&["a"], "interactive"), T);
        hub.dispatch("github", T);
        hub.on_messages("github", &[json!({"type":"ack","command_id":a})], 1, T);
        let b = hub.enqueue(req(&["b"], "interactive"), T);
        let past = T + 61_000;
        let cancel = hub.dispatch("github", past);
        assert_eq!((cancel.len(), &cancel[0]["command"]), (1, &json!("cancel")));
        let freed = hub.dispatch("github", past + (DEADLINE_GRACE_SECS + 1) * 1000);
        assert!(freed.is_empty(), "b timed out too: {freed:?}");
        assert_eq!(hub.in_flight("github").len(), 0);
        assert_eq!(hub.get(&b, past).unwrap().status, Status::TimedOut);
        let c = hub.enqueue(req(&["c"], "interactive"), past + 7_000);
        assert_eq!(
            hub.dispatch("github", past + 7_000)[0]["command_id"],
            c.as_str()
        );
    }

    #[test]
    fn a_remote_connector_that_restarts_gets_its_work_again() {
        let mut hub = HubCore::new();
        hub.on_messages("github", &[register(1)], 1, T);
        let id = hub.enqueue(req(&["a"], "interactive"), T);
        hub.dispatch("github", T);
        hub.on_messages("github", &[json!({"type":"ack","command_id":id})], 1, T);
        let mut again = register(1);
        again["instance"] = json!("i2");
        hub.on_messages("github", &[again], 2, T + 1_000);
        let out = hub.dispatch("github", T + 1_000);
        assert_eq!(
            (&out[0]["command_id"], &out[0]["attempt"]),
            (&json!(id), &json!(2))
        );
    }

    #[test]
    fn a_redelivered_scan_keeps_what_it_saw_and_a_wrong_kind_holds_its_deletes() {
        let mut hub = HubCore::new();
        let id = hub.enqueue(resync(&["repository"]), T);
        hub.dispatch("github", T);
        let rec = |ext: &str| json!({"type":"record","command_id":id,"kind":"repository","externalId":ext});
        hub.on_messages("github", &[rec("repository:a")], 1, T);
        hub.dispatch("github", T + ACK_TIMEOUT_MS + 1);
        hub.quarantine(
            "github",
            &Quarantined {
                index: 0,
                command_id: id.clone(),
                kind: Some("Repository".into()),
                external_id: Some("repository:b".into()),
                problems: vec![],
            },
        );
        let marker = json!({"type":"snapshot_complete","command_id":id,"kind":"repository"});
        let snap = hub.on_messages("github", &[marker], 2, T + ACK_TIMEOUT_MS + 2);
        assert!(snap[0].seen.contains("repository:a"));
        assert!(snap[0].tainted);
    }

    #[test]
    fn a_late_complete_settles_a_command_that_ran_out_of_deliveries() {
        // An older SDK acknowledges only when its handler finishes.
        let mut hub = HubCore::new();
        let mut r = req(&["a"], "interactive");
        r.timeout_ms = 600_000;
        let id = hub.enqueue(r, T);
        for i in 0..=MAX_ATTEMPTS as u64 {
            hub.dispatch("github", T + i * (ACK_TIMEOUT_MS + 1));
        }
        assert_eq!(hub.get(&id, T + 200_000).unwrap().status, Status::Failed);
        let done = json!({"type":"complete","command_id":id,"status":"succeeded"});
        let gone = json!({"type":"not_found","command_id":id,"kind":"repository","externalId":"a"});
        hub.on_messages("github", &[gone, done], 3, T + 200_000);
        assert_eq!(hub.get(&id, T + 200_000).unwrap().status, Status::Succeeded);
    }

    #[test]
    fn a_late_success_cannot_certify_a_scan_that_ran_out_of_deliveries() {
        let mut hub = HubCore::new();
        let mut r = resync(&["repository"]);
        r.timeout_ms = 600_000;
        let id = hub.enqueue(r, T);
        for i in 0..=MAX_ATTEMPTS as u64 {
            hub.dispatch("github", T + i * (ACK_TIMEOUT_MS + 1));
        }
        let marker = json!({"type":"snapshot_complete","command_id":id,"kind":"repository"});
        assert!(
            hub.on_messages("github", &[marker], 3, T + 200_000)
                .is_empty()
        );
        let done = json!({"type":"complete","command_id":id,"status":"succeeded"});
        hub.on_messages("github", &[done], 3, T + 200_000);
        assert_eq!(hub.get(&id, T + 200_000).unwrap().status, Status::Failed);
        assert_eq!(hub.last_read("github", "repository"), None);
    }

    #[test]
    fn a_connector_that_stops_at_its_deadline_timed_out() {
        let mut hub = HubCore::new();
        let id = hub.enqueue(req(&["a"], "interactive"), T);
        hub.dispatch("github", T);
        let done = json!({"type":"complete","command_id":id,"status":"cancelled",
            "errors":[{"code":"deadline_exceeded","message":"the command passed its deadline"}]});
        hub.on_messages("github", &[done], 1, T + 1_000);
        assert_eq!(hub.get(&id, T + 1_000).unwrap().status, Status::TimedOut);
    }

    #[test]
    fn command_ids_do_not_collide() {
        let mut hub = HubCore::new();
        let mut ids = BTreeSet::new();
        for i in 0..2_000 {
            let mut r = req(&[], "interactive");
            r.external_ids = vec![format!("x{i}")];
            ids.insert(hub.enqueue(r, T + i * 997));
        }
        assert_eq!(ids.len(), 2_000);
    }

    fn welcomed(hub: &mut HubCore, capabilities: Value) {
        let reg = json!({"type":"register","connector":"github","version":"1","instance":"i",
                         "capabilities":capabilities});
        hub.on_messages("github", &[reg], 1, T);
    }

    #[test]
    fn welcome_names_the_features_and_returns_the_connector_cursor() {
        let mut hub = HubCore::new();
        welcomed(&mut hub, json!({"resync":["repository"]}));
        let w = hub.welcome("github", "1.2.3");
        assert_eq!(w["features"], json!(FEATURES));
        assert_eq!(w["seikika"], "1.2.3");
        assert!(w.get("state").is_none());
        assert!(crate::check::problems(&w, None).is_empty());
        let state = json!({"type":"state","cursor":"lsn:42"});
        hub.on_messages("github", &[state], 1, T);
        assert_eq!(hub.connector_state("github"), Some("lsn:42"));
        assert_eq!(hub.welcome("github", "1.2.3")["state"], "lsn:42");
    }

    #[test]
    fn a_connector_wide_cursor_from_a_command_is_kept_only_when_it_succeeds() {
        let mut hub = HubCore::new();
        welcomed(
            &mut hub,
            json!({"resync":["repository"],"max_concurrency":2}),
        );
        // Each is delivered before the next is asked for, so they do not coalesce.
        let a = hub.enqueue(resync(&["repository"]), T);
        hub.dispatch("github", T);
        let b = hub.enqueue(resync(&["repository"]), T);
        hub.dispatch("github", T);
        assert_ne!(a, b);
        for (id, cursor, status) in [(&a, "lsn:1", "failed"), (&b, "lsn:2", "succeeded")] {
            let msgs = [
                json!({"type":"state","command_id":id,"cursor":cursor}),
                json!({"type":"snapshot_complete","command_id":id,"kind":"repository"}),
                json!({"type":"complete","command_id":id,"status":status}),
            ];
            hub.on_messages("github", &msgs, 2, T);
        }
        assert_eq!(hub.connector_state("github"), Some("lsn:2"));
    }

    #[test]
    fn an_opened_resync_reconciles_takes_no_slot_and_fails_with_its_session() {
        let mut hub = HubCore::new();
        hub.begin_session("github");
        welcomed(&mut hub, json!({"resync":["repository"]}));
        let open = json!({"type":"open","command_id":"cmd_nightly1","command":"resync","kinds":["repository"]});
        assert!(hub.accepts_session_response("github", &open));
        assert_eq!(hub.open("github", &open, T).unwrap(), "cmd_nightly1");
        // Opening it again, as a host that applied it before batching does, changes nothing.
        hub.on_messages("github", std::slice::from_ref(&open), 1, T);
        let c = hub.command("cmd_nightly1").unwrap();
        assert!(c.opened && c.status == Status::Acked && c.attempts == 1);
        assert_eq!(c.deadline, (T + DEFAULT_TIMEOUT_MS) / 1000);
        // It is not delivered, and it does not hold the only slot.
        let queued = hub.enqueue(resync(&["repository"]), T);
        let out = hub.dispatch("github", T);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0]["command_id"], queued.as_str());
        let rec = json!({"type":"record","command_id":"cmd_nightly1","kind":"repository","externalId":"repo:a","data":{}});
        assert!(hub.accepts_session_response("github", &rec));
        hub.on_messages("github", &[rec], 2, T);
        let close =
            json!({"type":"snapshot_complete","command_id":"cmd_nightly1","kind":"repository"});
        let snaps = hub.on_messages("github", &[close], 2, T);
        assert_eq!(snaps[0].seen, BTreeSet::from(["repo:a".into()]));
        let done = json!({"type":"complete","command_id":"cmd_nightly1","status":"succeeded"});
        hub.on_messages("github", &[done], 2, T);
        assert_eq!(
            hub.command("cmd_nightly1").unwrap().status,
            Status::Succeeded
        );
        assert_eq!(hub.last_read("github", "repository"), Some(T / 1000));
        // A finished id cannot be opened again; an unfinished one fails when the session ends.
        assert!(
            hub.open("github", &open, T)
                .unwrap_err()
                .contains("already in use")
        );
        let again = json!({"type":"open","command_id":"cmd_nightly2","command":"resync","kinds":["repository"]});
        hub.open("github", &again, T).unwrap();
        hub.disconnect("github", T + 1000);
        let c = hub.command("cmd_nightly2").unwrap();
        assert_eq!(c.status, Status::Failed);
        assert_eq!(c.errors[0]["code"], "disconnected");
        assert_eq!(c.errors[1]["code"], "incomplete_snapshot");
        // The hub's own command is delivered again; the opened one is not.
        assert_eq!(hub.command(&queued).unwrap().status, Status::Pending);
    }

    #[test]
    fn open_is_refused_with_a_reason() {
        let mut hub = HubCore::new();
        let open = |extra: Value| {
            let mut m = json!({"type":"open","command_id":"cmd_mine","command":"resync","kinds":["repository"]});
            for (k, v) in extra.as_object().unwrap() {
                m[k] = v.clone();
            }
            m
        };
        assert!(
            hub.check_open("github", &open(json!({})), T)
                .unwrap_err()
                .contains("register first")
        );
        welcomed(
            &mut hub,
            json!({"resync":["repository"],"refresh":{"repository":["external_ids"]}}),
        );
        assert!(
            hub.check_open("github", &open(json!({"kinds":["team"]})), T)
                .unwrap_err()
                .contains("capabilities.resync")
        );
        let by_cursor = open(json!({"command":"refresh","kind":"repository","since":"c"}));
        assert!(
            hub.check_open("github", &by_cursor, T)
                .unwrap_err()
                .contains("by since")
        );
        let far = rfc3339(T / 1000 + MAX_OPEN_SECS + 60);
        assert!(
            hub.check_open("github", &open(json!({"deadline":far})), T)
                .unwrap_err()
                .contains("24 hours")
        );
        // A finished opened command's id stays taken.
        let used = open(json!({"command_id":"cmd_used"}));
        hub.open("github", &used, T).unwrap();
        let done = json!({"type":"complete","command_id":"cmd_used","status":"failed"});
        hub.on_messages("github", &[done], 1, T);
        assert!(
            hub.check_open("github", &used, T)
                .unwrap_err()
                .contains("in use")
        );
        let hub_like = open(json!({"command_id":"cmd_0001"}));
        assert!(
            hub.check_open("github", &hub_like, T)
                .unwrap_err()
                .contains("letter")
        );
        let long = open(json!({"command_id": format!("cmd_{}", "a".repeat(MAX_OPENED_ID))}));
        assert!(
            hub.check_open("github", &long, T)
                .unwrap_err()
                .contains("204 bytes")
        );
        let past = rfc3339(T / 1000 - 1);
        assert!(
            hub.check_open("github", &open(json!({"deadline":past})), T)
                .unwrap_err()
                .contains("has passed")
        );
        let soon = rfc3339(T / 1000 + 60);
        hub.open("github", &open(json!({"deadline":soon})), T)
            .unwrap();
        assert_eq!(hub.command("cmd_mine").unwrap().deadline, T / 1000 + 60);
    }

    #[test]
    fn an_opened_command_past_its_deadline_is_cancelled() {
        let mut hub = HubCore::new();
        hub.begin_session("github");
        welcomed(
            &mut hub,
            json!({"resync":["repository"],"durations":{"resync":30}}),
        );
        let open = json!({"type":"open","command_id":"cmd_mine","command":"resync","kinds":["repository"]});
        hub.open("github", &open, T).unwrap();
        assert_eq!(hub.command("cmd_mine").unwrap().deadline, T / 1000 + 30);
        let out = hub.dispatch("github", T + 31_000);
        assert_eq!(out[0]["command"], "cancel");
        assert_eq!(out[0]["target"], "cmd_mine");
        // Its late result, even past the grace period, still settles it and does not end the
        // session, as a delivered command's does.
        hub.expire(T + 60_000);
        let done = json!({"type":"complete","command_id":"cmd_mine","status":"failed"});
        assert!(hub.accepts_session_response("github", &done));
        hub.on_messages("github", &[done], 1, T + 60_000);
        assert_eq!(hub.command("cmd_mine").unwrap().status, Status::Failed);
    }

    #[test]
    fn remote_results_match_dispatched_and_opened_work() {
        let mut hub = HubCore::new();
        welcomed(&mut hub, json!({"resync":["repository"]}));
        let id = hub.enqueue(resync(&["repository"]), T);
        let result = json!({"type":"record","command_id":id,"kind":"repository","externalId":"repo:a","data":{}});
        assert_eq!(
            hub.check_remote_results("github", std::slice::from_ref(&result), T),
            Err(0)
        );
        assert_eq!(hub.dispatch("github", T)[0]["command_id"], id);
        assert_eq!(
            hub.check_remote_results("github", std::slice::from_ref(&result), T),
            Ok(())
        );

        let observation =
            json!({"type":"record","kind":"repository","externalId":"repo:b","data":{}});
        let ack = json!({"type":"ack","command_id":id});
        let marker = json!({"type":"snapshot_complete","command_id":id,"kind":"repository"});
        let complete = json!({"type":"complete","command_id":id,"status":"succeeded"});
        assert_eq!(
            hub.check_remote_results(
                "github",
                &[
                    observation,
                    ack,
                    result.clone(),
                    marker.clone(),
                    complete.clone()
                ],
                T
            ),
            Ok(())
        );
        assert_eq!(
            hub.check_remote_results("github", &[marker, result.clone()], T),
            Err(1)
        );
        assert_eq!(
            hub.check_remote_results("github", &[complete, result.clone()], T),
            Err(1)
        );

        let open = json!({"type":"open","command_id":"cmd_local","command":"resync","kinds":["repository"]});
        let mut opened_result = result;
        opened_result["command_id"] = json!("cmd_local");
        assert_eq!(
            hub.check_remote_results("github", &[open, opened_result], T),
            Ok(())
        );
    }

    #[test]
    fn a_store_error_fails_reconciliation_without_advancing_the_cursor() {
        let mut hub = HubCore::new();
        welcomed(&mut hub, json!({"resync":["repository"]}));
        let id = hub.enqueue(resync(&["repository"]), T);
        assert_eq!(hub.dispatch("github", T)[0]["command_id"], id);
        let marker = json!({"type":"snapshot_complete","command_id":id,"kind":"repository"});
        assert_eq!(hub.on_messages("github", &[marker], 2, T).len(), 1);
        hub.reconciliation_failed("other", &id, "branch");
        hub.reconciliation_failed("github", &id, "repository");
        let state = json!({"type":"state","command_id":id,"kind":"repository","cursor":"later"});
        let done = json!({"type":"complete","command_id":id,"status":"succeeded"});
        hub.on_messages("github", &[state, done], 2, T);
        let command = hub.command(&id).unwrap();
        assert_eq!(command.status, Status::Failed);
        assert_eq!(command.errors[0]["code"], "reconciliation_failed");
        assert_eq!(
            command.errors[0]["message"],
            "could not reconcile the completed repository scan"
        );
        assert_eq!(hub.cursor("github", "repository"), None);
    }

    #[test]
    fn a_retryable_failure_is_delivered_again_after_its_wait() {
        let mut hub = HubCore::new();
        welcomed(&mut hub, json!({"resync":["repository"]}));
        let id = hub.enqueue(resync(&["repository"]), T);
        assert_eq!(hub.dispatch("github", T).len(), 1);
        let rec = json!({"type":"record","command_id":id,"kind":"repository","externalId":"repo:a","data":{}});
        hub.on_messages("github", &[rec], 1, T);
        let busy = json!({"type":"complete","command_id":id,"status":"failed","errors":[
            {"code":"upstream_unavailable","message":"503","retryable":true,"retry_after":5}]});
        hub.on_messages("github", std::slice::from_ref(&busy), 1, T + 1000);
        let c = hub.command(&id).unwrap();
        assert_eq!(c.status, Status::Pending);
        assert_eq!(c.retry_at_ms, Some(T + 6000));
        assert!(hub.dispatch("github", T + 5000).is_empty());
        let again = hub.dispatch("github", T + 6000);
        assert_eq!(again[0]["attempt"], 2);
        // The retry continues the same read: what attempt 1 saw is not deleted.
        let close = json!({"type":"snapshot_complete","command_id":id,"kind":"repository"});
        let snaps = hub.on_messages("github", &[close], 2, T + 7000);
        assert!(snaps[0].seen.contains("repo:a"));
        // The third delivery is the last one, so its retryable failure is final.
        hub.on_messages("github", std::slice::from_ref(&busy), 2, T + 8000);
        hub.dispatch("github", T + 13_000);
        hub.on_messages("github", &[busy], 3, T + 14_000);
        let c = hub.command(&id).unwrap();
        assert_eq!((c.status.clone(), c.attempts), (Status::Failed, 3));
        assert_eq!(c.errors[0]["code"], "upstream_unavailable");
    }

    #[test]
    fn a_failure_that_is_not_retryable_or_would_pass_the_deadline_is_final() {
        let mut hub = HubCore::new();
        welcomed(
            &mut hub,
            json!({"resync":["repository"],"max_concurrency":2}),
        );
        let a = hub.enqueue(resync(&["repository"]), T);
        hub.dispatch("github", T);
        let b = hub.enqueue(resync(&["repository"]), T);
        hub.dispatch("github", T);
        assert_ne!(a, b);
        let fail = |id: &str, e: Value| json!({"type":"complete","command_id":id,"status":"failed","errors":[e]});
        hub.on_messages(
            "github",
            &[fail(
                &a,
                json!({"code":"config","message":"bad token","retryable":false}),
            )],
            1,
            T,
        );
        hub.on_messages(
            "github",
            &[fail(
                &b,
                json!({"code":"busy","message":"later","retryable":true,"retry_after":3600}),
            )],
            1,
            T,
        );
        assert_eq!(hub.command(&a).unwrap().status, Status::Failed);
        assert_eq!(hub.command(&b).unwrap().status, Status::Failed);
    }

    #[test]
    fn numbered_batches_apply_once_and_in_order() {
        let mut hub = HubCore::new();
        // With no registration (as after a portal restart) an instance's number is taken as is.
        assert_eq!(hub.batch("github", "i", 9), Batch::Apply);
        assert_eq!(
            hub.batch("github", "i", 9),
            Batch::Busy,
            "reserved while it applies"
        );
        hub.commit_batch("github", "i", 9);
        // A client that hangs up after the store took the batch releases nothing.
        hub.release_batch("github", "i", 9);
        assert_eq!(hub.batch("github", "i", 9), Batch::Duplicate);
        assert_eq!(hub.batch("github", "i", 11), Batch::Gap { expected: 10 });
        // A storage error frees the number, so the resend applies.
        assert_eq!(hub.batch("github", "i", 10), Batch::Apply);
        hub.release_batch("github", "i", 10);
        assert_eq!(hub.batch("github", "i", 10), Batch::Apply);
        hub.commit_batch("github", "i", 10);
        // Once registered, a new instance starts at 1, even when its batch 2 arrives first.
        welcomed(&mut hub, json!({"resync":["repository"]}));
        assert_eq!(hub.batch("github", "i-2", 2), Batch::Gap { expected: 1 });
        assert_eq!(hub.batch("github", "i-2", 1), Batch::Apply);
        hub.commit_batch("github", "i-2", 1);
        let reg = json!({"type":"register","connector":"github","version":"1","instance":"i-2",
                         "capabilities":{"resync":["repository"]}});
        hub.on_messages("github", &[reg], 1, T);
        // The old instance's late resend is not taken for new data.
        assert_eq!(hub.batch("github", "i", 11), Batch::Gap { expected: 1 });
    }

    #[test]
    fn late_progress_leaves_a_queued_command_queued() {
        let mut hub = HubCore::new();
        welcomed(&mut hub, json!({"resync":["repository"]}));
        let id = hub.enqueue(resync(&["repository"]), T);
        let p = json!({"type":"progress","command_id":id,"done":1});
        hub.on_messages("github", &[p], 1, T);
        assert_eq!(hub.command(&id).unwrap().status, Status::Pending);
    }

    #[test]
    fn one_final_error_makes_a_failure_final() {
        let mut hub = HubCore::new();
        welcomed(&mut hub, json!({"resync":["repository"]}));
        let id = hub.enqueue(resync(&["repository"]), T);
        hub.dispatch("github", T);
        let mixed = json!({"type":"complete","command_id":id,"status":"failed","errors":[
            {"code":"rate_limited","message":"429","retryable":true,"retry_after":1},
            {"code":"forbidden","message":"403"}]});
        hub.on_messages("github", &[mixed], 1, T);
        assert_eq!(hub.command(&id).unwrap().status, Status::Failed);
    }

    #[test]
    fn progress_is_kept_on_the_command_and_counts_as_an_ack() {
        let mut hub = HubCore::new();
        welcomed(&mut hub, json!({"resync":["repository"]}));
        let id = hub.enqueue(resync(&["repository"]), T);
        hub.dispatch("github", T);
        let p = json!({"type":"progress","command_id":id,"done":40,"total":100,"unit":"records"});
        assert!(crate::check::problems(&p, None).is_empty());
        hub.on_messages("github", &[p], 1, T);
        let c = hub.command(&id).unwrap();
        assert_eq!(c.status, Status::Acked);
        assert_eq!(
            c.progress,
            Some(json!({"done":40,"total":100,"unit":"records"}))
        );
    }

    #[test]
    fn declared_durations_set_the_deadlines_seikika_chooses() {
        let mut hub = HubCore::new();
        welcomed(
            &mut hub,
            json!({"resync":["repository"],"durations":{"resync":7200}}),
        );
        let reg = hub.registration("github").unwrap();
        assert_eq!(reg.timeout_ms("resync"), 7_200_000);
        assert_eq!(reg.timeout_ms("refresh"), DEFAULT_TIMEOUT_MS);
        let id = hub.enqueue(resync(&["repository"]), T);
        hub.dispatch("github", T);
        let done = json!({"type":"complete","command_id":id,"status":"succeeded"});
        let close = json!({"type":"snapshot_complete","command_id":id,"kind":"repository"});
        hub.on_messages("github", &[close, done], 1, T);
        let r = hub
            .freshness_request("github", "repository", 60, "hourly", T + 120_000)
            .unwrap();
        assert_eq!(r.timeout_ms, 7_200_000);
    }
}
