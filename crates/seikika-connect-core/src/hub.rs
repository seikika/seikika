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

use crate::check::Quarantined;
use crate::session::DEADLINE_GRACE_SECS;
use crate::time::{parse_rfc3339, rfc3339};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

/// Deliveries of one command before a lost session fails it.
pub const MAX_ATTEMPTS: u32 = 3;
/// How long a delivered command may go unacknowledged before it is delivered again.
pub const ACK_TIMEOUT_MS: u64 = 30_000;
/// Errors kept on one command; later ones are counted, not stored.
const MAX_ERRORS: usize = 20;
/// Events kept for [`HubCore::drain_events`]; older ones are dropped if nobody drains them.
const MAX_EVENTS: usize = 1000;

/// The lifecycle state of a connector command.
#[derive(Debug, Clone, Serialize, PartialEq)]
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
#[derive(Debug, Clone, Serialize)]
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
    /// Input version of the batch that carried `complete`, if received.
    pub completed_version: Option<u64>,
    /// Protocol error objects from the completion message, then quarantined messages, if any.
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
    /// `not_found`. Only explicit results change existence (connector-control §4).
    pub unresolved: Vec<String>,
    /// When the command was created, in Unix milliseconds.
    pub requested_ms: u64,
    /// When the hub first delivered it.
    pub delivered_ms: Option<u64>,
    /// When it reached a terminal state.
    pub finished_ms: Option<u64>,
    /// Messages of this command held back as invalid.
    pub quarantined: u32,
    #[serde(skip)]
    late_errors: Vec<Value>,
    #[serde(skip)]
    resolved: BTreeSet<String>,
}

impl Command {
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
        let reported = match frame["status"].as_str() {
            Some("succeeded") => Status::Succeeded,
            Some("partial") => Status::Partial,
            // A connector that stopped at the deadline itself timed out, whoever noticed first.
            Some("cancelled")
                if frame["errors"]
                    .as_array()
                    .is_some_and(|e| e.iter().any(|e| e["code"] == "deadline_exceeded")) =>
            {
                Status::TimedOut
            }
            Some("cancelled") => Status::Cancelled,
            _ => Status::Failed,
        };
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
            self.unresolved = self
                .external_ids
                .iter()
                .filter(|id| !self.resolved.contains(*id))
                .cloned()
                .collect();
        }
        self.counts = frame.get("counts").cloned().unwrap_or(json!({}));
        self.completed_version = Some(version);
        self.finished_ms.get_or_insert(now_ms);
    }

    /// Builds the wire command sent to the connector.
    ///
    /// The message includes request context and a UTC deadline. A `refresh` carries `kind` and
    /// one of `external_ids`, `selector` or `since`; a `resync` carries `kinds`. A redelivery
    /// carries `attempt`.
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
        if self.attempts > 1 {
            m["attempt"] = json!(self.attempts);
        }
        m
    }
}

/// The most recent registration accepted for a connector name.
#[derive(Debug, Clone, Serialize)]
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
    /// The kind the snapshot covered.
    pub kind: String,
    /// External ids the snapshot reported, plus ids other commands wrote while it ran.
    pub seen: BTreeSet<String>,
    /// A quarantined message of this snapshot had no usable id.
    pub tainted: bool,
}

#[derive(Debug, Clone)]
struct Lease {
    deadline: u64,
    delivered_ms: u64,
    acked: bool,
}

#[derive(Debug, Clone)]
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
}

type ScanInventory = HashMap<(String, String), BTreeSet<String>>;

/// The portal's command registry and dispatch queues, without I/O.
#[derive(Debug, Default)]
pub struct HubCore {
    seq: u64,
    commands: BTreeMap<String, Command>,
    queues: HashMap<String, VecDeque<String>>,
    registrations: HashMap<String, Registration>,
    /// Delivered, unfinished work per connector.
    leases: HashMap<String, BTreeMap<String, Lease>>,
    /// Connectors with a supervised stdio session.
    sessions: BTreeSet<String>,
    /// Cancels waiting to go out, per connector.
    outbox: HashMap<String, Vec<Value>>,
    /// (command, kind) → external ids seen, for resync reconciliation.
    seen: ScanInventory,
    tainted: BTreeSet<(String, String)>,
    /// (connector, kind) → last successful read (Unix seconds).
    last_read: HashMap<(String, String), u64>,
    /// The input version that holds each (connector, kind)'s first finished sync.
    tried: HashMap<(String, String), u64>,
    cursors: HashMap<(String, String), String>,
    staged_cursors: HashMap<String, Vec<(String, String)>>,
    rates: HashMap<String, Rate>,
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
        let deadline = now_ms / 1000 + (r.timeout_ms / 1000).max(1);
        let ids: BTreeSet<&String> = r.external_ids.iter().collect();
        let delivered: BTreeSet<&String> = self
            .leases
            .get(&r.connector)
            .map(|l| l.keys().collect())
            .unwrap_or_default();
        let existing = self
            .commands
            .values()
            .find(|c| {
                !c.status.terminal()
                    && c.delivered_ms.is_none()
                    && !delivered.contains(&c.id)
                    && c.connector == r.connector
                    && c.command == r.command
                    && c.kind == r.kind
                    && c.kinds == r.kinds
                    && c.selector == r.selector
                    && c.since == r.since
                    && (r.command != "refresh" || ids.iter().all(|i| c.external_ids.contains(i)))
            })
            .map(|c| c.id.clone());
        if let Some(id) = existing {
            let c = self.commands.get_mut(&id).expect("found above");
            c.joined += 1;
            if priority_rank(r.priority) < priority_rank(&c.priority) {
                c.priority = r.priority.into();
                let q = self.queues.entry(r.connector.clone()).or_default();
                q.retain(|x| *x != id);
                self.insert_queued(&r.connector, id.clone(), false);
            }
            self.events.push(Event::Joined { id: id.clone() });
            self.trim_events();
            return id;
        }
        self.seq += 1;
        // The sequence, then a fixed-width time suffix: ids never collide, and ids of one width sort
        // in creation order.
        let id = format!("cmd_{:08}{:05}", self.seq, (now_ms / 1000) % 100_000);
        let cmd = Command {
            id: id.clone(),
            connector: r.connector.clone(),
            command: r.command.into(),
            kind: r.kind,
            kinds: r.kinds,
            external_ids: r.external_ids,
            selector: r.selector,
            since: r.since,
            reason: r.reason,
            priority: r.priority.into(),
            deadline,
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
            late_errors: vec![],
            resolved: BTreeSet::new(),
        };
        self.commands.insert(id.clone(), cmd);
        self.insert_queued(&r.connector, id.clone(), false);
        id
    }

    fn insert_queued(&mut self, connector: &str, id: String, front_of_rank: bool) {
        let rank = priority_rank(&self.commands[&id].priority);
        let commands = &self.commands;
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

    /// Marks overdue commands `timed_out` and queues a `cancel` for each one already delivered.
    pub fn expire(&mut self, now_ms: u64) {
        let t = now_ms / 1000;
        let mut cancels = Vec::new();
        for c in self.commands.values_mut() {
            if !c.status.terminal() && c.deadline < t {
                c.status = Status::TimedOut;
                c.finished_ms = Some(now_ms);
                let missing = unfinished(&mut self.seen, &mut self.tainted, c);
                if !missing.is_empty() {
                    c.errors = vec![incomplete_snapshot(&missing)];
                }
                let delivered = self
                    .leases
                    .get(&c.connector)
                    .is_some_and(|l| l.contains_key(&c.id));
                if delivered {
                    cancels.push((c.connector.clone(), c.id.clone()));
                }
                self.events.push(Event::TimedOut {
                    id: c.id.clone(),
                    cancelled: delivered,
                });
            }
        }
        for (connector, target) in cancels {
            self.outbox.entry(connector).or_default().push(json!({
                "type": "command", "command_id": format!("{target}x"), "command": "cancel",
                "target": target, "reason": "deadline passed"}));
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
        self.expire(now_ms);
        self.free_expired(connector, now_ms);
        self.reclaim_unacked(connector, now_ms);
        let mut messages = self.outbox.remove(connector).unwrap_or_default();
        let limit = self
            .registrations
            .get(connector)
            .map_or(1, Registration::max_concurrency);
        let busy = self.leases.get(connector).map_or(0, BTreeMap::len);
        let mut free = limit.saturating_sub(busy);
        let spent = self
            .rates
            .get(connector)
            .is_some_and(|r| r.remaining <= 0 && r.resets_at > now_ms / 1000);
        let queue = self.queues.remove(connector).unwrap_or_default();
        let mut kept = VecDeque::new();
        for id in queue {
            let Some(c) = self.commands.get_mut(&id) else {
                continue;
            };
            if c.status.terminal() {
                continue;
            }
            if free == 0 || (spent && c.priority != "interactive") {
                kept.push_back(id);
                continue;
            }
            free -= 1;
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
            self.release(connector, &id, "not acknowledged in time");
        }
    }

    /// Takes a delivered command back: queue it again, or fail it once it has used every
    /// delivery.
    fn release(&mut self, connector: &str, id: &str, reason: &str) {
        if let Some(l) = self.leases.get_mut(connector) {
            l.remove(id);
        }
        let Some(c) = self.commands.get_mut(id) else {
            return;
        };
        let give_up = !c.status.terminal() && c.attempts >= MAX_ATTEMPTS;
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
            c.errors = vec![json!({"code": "disconnected",
                "message": format!("{reason}; gave up after {} deliveries", c.attempts)})];
            if !missing.is_empty() {
                c.errors.push(incomplete_snapshot(&missing));
            }
            self.events.push(Event::GaveUp { id: id.to_owned() });
            self.trim_events();
            return;
        }
        c.status = Status::Pending;
        c.resolved.clear();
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
        if !self.sessions.contains(connector)
            || !self
                .leases
                .get(connector)
                .is_some_and(|l| l.contains_key(id))
        {
            return false;
        }
        let c = &self.commands[id];
        // A result missing the fields the gate reads is malformed, not out of scope: validation
        // quarantines it and reports it on its command.
        if matches!(
            message["type"].as_str(),
            Some("record" | "delete" | "not_found")
        ) && (!message["kind"].is_string() || !message["externalId"].is_string())
        {
            return true;
        }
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
            Some("record" | "delete" | "snapshot_complete") => {
                self.seen.contains_key(&(id.to_owned(), kind.to_owned()))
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
        self.expire(now_ms);
        let ids: Vec<String> = self
            .leases
            .get(connector)
            .map(|l| l.keys().cloned().collect())
            .unwrap_or_default();
        // Each release goes to the front of its priority band, so releasing in reverse id order
        // leaves the oldest command first.
        for id in ids.iter().rev() {
            self.release(connector, id, "connector session ended");
        }
        self.leases.remove(connector);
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
            let s = |k: &str| {
                m.get(k)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            let cid = s("command_id");
            if !cid.is_empty()
                && !self
                    .commands
                    .get(&cid)
                    .is_some_and(|c| c.connector == connector)
            {
                continue;
            }
            match s("type").as_str() {
                "register" => {
                    // A remote connector that registers as a new instance has restarted: the
                    // work the old instance held is delivered again.
                    let restarted = !self.sessions.contains(connector)
                        && self
                            .registrations
                            .get(connector)
                            .is_some_and(|r| r.instance != s("instance"));
                    if restarted {
                        let ids: Vec<String> = self
                            .leases
                            .get(connector)
                            .map(|l| l.keys().cloned().collect())
                            .unwrap_or_default();
                        for id in ids.iter().rev() {
                            self.release(connector, id, "connector restarted");
                        }
                    }
                    if let Some(rate) = rate_from(&m["capabilities"]["rate_limit"]) {
                        self.rates.insert(connector.to_owned(), rate);
                    }
                    self.registrations.insert(
                        connector.to_owned(),
                        Registration {
                            instance: s("instance"),
                            version: s("version"),
                            capabilities: m["capabilities"].clone(),
                            at: now_ms / 1000,
                        },
                    );
                }
                "ack" => {
                    // A late ack for a command taken back and queued again leaves it queued.
                    if let Some(l) = self.leases.get_mut(connector).and_then(|l| l.get_mut(&cid)) {
                        l.acked = true;
                        if let Some(c) = self.commands.get_mut(&cid)
                            && c.status == Status::Pending
                        {
                            c.status = Status::Acked;
                        }
                    }
                }
                ty @ ("record" | "delete" | "not_found") => {
                    let (kind, ext) = (s("kind"), s("externalId"));
                    // A result shows the command arrived, whether or not its ack came first.
                    if let Some(l) = self.leases.get_mut(connector).and_then(|l| l.get_mut(&cid)) {
                        l.acked = true;
                    }
                    if !cid.is_empty() {
                        if let Some(seen) = self.seen.get_mut(&(cid.clone(), kind.clone())) {
                            seen.insert(ext.clone());
                        }
                        if let Some(c) = self.commands.get_mut(&cid) {
                            c.resolved.insert(ext.clone());
                        }
                    }
                    // A write by another command while a full read runs is newer than that read:
                    // the snapshot must not delete it.
                    if ty != "not_found" {
                        for ((scan, k), seen) in self.seen.iter_mut() {
                            if *k == kind
                                && *scan != cid
                                && self
                                    .commands
                                    .get(scan)
                                    .is_some_and(|c| c.connector == connector)
                            {
                                seen.insert(ext.clone());
                            }
                        }
                    }
                }
                "state" => {
                    let entry = (s("kind"), s("cursor"));
                    if cid.is_empty() {
                        self.cursors
                            .insert((connector.to_owned(), entry.0), entry.1);
                    } else {
                        self.staged_cursors.entry(cid).or_default().push(entry);
                    }
                }
                "snapshot_complete" => {
                    let key = (cid.clone(), s("kind"));
                    if let Some(seen) = self.seen.remove(&key) {
                        closed.push(Snapshot {
                            kind: key.1.clone(),
                            seen,
                            tainted: self.tainted.remove(&key),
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
        let Some(c) = self.commands.get_mut(cid) else {
            return;
        };
        // A late result still settles a command that timed out, or that ran out of deliveries
        // while the connector was in fact working on it.
        if c.status.terminal() && !c.settleable() {
            return;
        }
        let missing = unfinished(&mut self.seen, &mut self.tainted, c);
        c.finish(m, version, &missing, now_ms);
        let ok = matches!(c.status, Status::Succeeded | Status::Partial);
        if let Some(staged) = self.staged_cursors.remove(cid)
            && ok
        {
            for (kind, cursor) in staged {
                self.cursors.insert((connector.to_owned(), kind), cursor);
            }
        }
        for kind in c.kind.iter().chain(&c.kinds) {
            let key = (connector.to_owned(), kind.clone());
            if c.status == Status::Succeeded {
                self.last_read.insert(key.clone(), now_ms / 1000);
            }
            self.tried.entry(key).or_insert(version);
        }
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

    /// The request a freshness policy of `max_secs` needs for `kind`, if its last read is older:
    /// `refresh … since` the connector's cursor when it offers that scope and has reported one,
    /// otherwise a resync. `None` before the first successful read: the initial sync covers it.
    pub fn freshness_request(
        &self,
        connector: &str,
        kind: &str,
        max_secs: u64,
        policy: &str,
        now_ms: u64,
    ) -> Option<Request> {
        let last = self.last_read(connector, kind)?;
        if (now_ms / 1000).saturating_sub(last) <= max_secs {
            return None;
        }
        let mut r = if self.can_refresh(connector, kind, "since")
            && let Some(cursor) = self.cursor(connector, kind)
        {
            let mut r = Request::new(connector, "refresh", "freshness", 600_000);
            r.kind = Some(kind.to_owned());
            r.since = Some(cursor.to_owned());
            r
        } else if self.can_resync(connector, kind) {
            let mut r = Request::new(connector, "resync", "freshness", 600_000);
            r.kinds = vec![kind.to_owned()];
            r
        } else {
            return None;
        };
        r.reason = format!("freshness policy {policy}");
        Some(r)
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
            (Status::Succeeded, Some(7))
        );
        assert_eq!(c.unresolved, vec!["2".to_owned()]);
        let _ = b;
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
        hub.on_messages("github", &[done], 3, T + 200_000);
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
}
