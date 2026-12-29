//! The hub's state as documents, so that several portal instances can share one.
//!
//! One instance leads connector control and drives [`HubCore`]. After each change it stores what
//! [`HubCore::take_changed`] names: a [`ConnectorState`] per connector and a [`CommandState`] per
//! command. The other instances read those documents into a hub of their own to answer reads, and
//! the next leader rebuilds the hub from them. This module does no I/O; the host stores the
//! documents and fences the writer (docs/design/connector-control.md).
//!
//! The external ids a running scan has seen are not stored, because a scan can see every record a
//! connector has. [`HubCore::scan_bases`] says how a new leader finds them again.

use super::reads::{FailedRead, HeldRemoval};
use super::{Command, HubCore, Lease, Rate, Registration, Status};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The version of the documents this module writes. Raise it when an instance that reads the
/// previous version could misread a new document: an older instance then never takes the lead.
/// Adding an optional field with a default needs no new version.
pub const STATE_FORMAT: i32 = 1;

/// What the hub keeps for one connector.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectorState {
    /// The connector's definition when its reads and cursors were made, as the host names it.
    definition: String,
    /// The connector runs as a child process of the leading instance and ends with it.
    supervised: bool,
    registration: Option<Registration>,
    queue: Vec<String>,
    leases: BTreeMap<String, Lease>,
    outbox: Vec<Value>,
    cancelling: BTreeSet<String>,
    opened: BTreeSet<String>,
    last_read: BTreeMap<String, u64>,
    tried: BTreeMap<String, u64>,
    unread: BTreeSet<String>,
    cursors: BTreeMap<String, String>,
    cursor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    previous_cursor: Option<String>,
    batches: BTreeMap<String, u64>,
    rate: Option<Rate>,
    failed_reads: BTreeMap<String, FailedRead>,
    held_removals: BTreeMap<String, HeldRemoval>,
}

/// What the hub keeps for one command, including the fields its public JSON leaves out.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandState {
    command: Command,
    #[serde(default)]
    body: Option<Value>,
    #[serde(default)]
    result: Option<Value>,
    #[serde(default)]
    external: Option<Value>,
    #[serde(default)]
    records: Vec<Value>,
    #[serde(default)]
    keep_records: bool,
    #[serde(default)]
    accept_removals: Option<usize>,
    #[serde(default)]
    late_errors: Vec<Value>,
    #[serde(default)]
    reconciliation_error: Option<String>,
    #[serde(default)]
    resolved: BTreeSet<String>,
    #[serde(default)]
    scan_base: Option<u64>,
    /// Kinds whose scan has not closed, and whether an id of it could not be read.
    #[serde(default)]
    scanning: BTreeMap<String, bool>,
    #[serde(default)]
    staged_cursors: Vec<(Option<String>, String)>,
}

impl CommandState {
    /// The command's id.
    pub fn id(&self) -> &str {
        &self.command.id
    }
}

/// A scan that was running when its leader stopped: `(command id, connector, kind, base)`. Every
/// record of that connector and kind stored after input version `base` was seen by the scan or is
/// newer than it.
pub type ScanBase = (String, String, String, Option<u64>);

/// The entries of `map` whose key names `connector`, by the rest of the key.
fn of<V: Clone>(
    map: &std::collections::HashMap<(String, String), V>,
    connector: &str,
) -> BTreeMap<String, V> {
    map.iter()
        .filter(|((c, _), _)| c == connector)
        .map(|((_, k), v)| (k.clone(), v.clone()))
        .collect()
}

/// Replace the entries of `map` whose key names `connector`.
fn replace<V>(
    map: &mut std::collections::HashMap<(String, String), V>,
    connector: &str,
    with: BTreeMap<String, V>,
) {
    map.retain(|(c, _), _| c != connector);
    map.extend(
        with.into_iter()
            .map(|(k, v)| ((connector.to_owned(), k), v)),
    );
}

/// Set `map[key]`, or remove it when there is nothing to keep.
fn put<V>(map: &mut std::collections::HashMap<String, V>, key: &str, value: Option<V>) {
    match value {
        Some(v) => {
            map.insert(key.to_owned(), v);
        }
        None => {
            map.remove(key);
        }
    }
}

impl HubCore {
    /// The number of the last command id assigned.
    pub fn sequence(&self) -> u64 {
        self.seq
    }

    /// Continue command ids after `seq`.
    pub fn resume_sequence(&mut self, seq: u64) {
        self.seq = self.seq.max(seq);
    }

    /// The ids of commands changed since the last call.
    pub fn take_changed(&mut self) -> BTreeSet<String> {
        self.commands.take_changed()
    }

    /// Give back ids from [`Self::take_changed`] that could not be stored.
    pub fn mark_changed(&mut self, ids: BTreeSet<String>) {
        self.commands.changed.extend(ids);
    }

    /// The document for `connector`.
    pub fn connector_document(&self, connector: &str) -> ConnectorState {
        ConnectorState {
            definition: self.definitions.get(connector).cloned().unwrap_or_default(),
            supervised: self.sessions.contains(connector),
            registration: self.registrations.get(connector).cloned(),
            queue: self
                .queues
                .get(connector)
                .into_iter()
                .flatten()
                .cloned()
                .collect(),
            leases: self.leases.get(connector).cloned().unwrap_or_default(),
            outbox: self.outbox.get(connector).cloned().unwrap_or_default(),
            cancelling: self.cancelling.get(connector).cloned().unwrap_or_default(),
            opened: self.opened.get(connector).cloned().unwrap_or_default(),
            last_read: of(&self.last_read, connector),
            tried: of(&self.tried, connector),
            unread: self.unread.get(connector).cloned().unwrap_or_default(),
            cursors: of(&self.cursors, connector),
            cursor: self.connector_state.get(connector).cloned(),
            previous_cursor: self.previous_state.get(connector).cloned(),
            batches: of(&self.batches, connector)
                .into_iter()
                .map(|(instance, (last, _))| (instance, last))
                .collect(),
            rate: self.rates.get(connector).cloned(),
            failed_reads: of(&self.failed_reads, connector),
            held_removals: of(&self.held_removals, connector),
        }
    }

    /// The document for command `id`.
    pub fn command_document(&self, id: &str) -> Option<CommandState> {
        let c = self.commands.get(id)?;
        let scanning = c
            .kinds
            .iter()
            .map(|k| (id.to_owned(), k.clone()))
            .filter(|key| self.seen.contains_key(key))
            .map(|key| {
                let tainted = self.tainted.contains(&key);
                (key.1, tainted)
            })
            .collect();
        Some(CommandState {
            body: c.body.clone(),
            result: c.result.clone(),
            external: c.external.clone(),
            records: c.records.clone(),
            keep_records: c.keep_records,
            accept_removals: c.accept_removals,
            late_errors: c.late_errors.clone(),
            reconciliation_error: c.reconciliation_error.clone(),
            // Only a scoped refresh compares what it resolved with what it was asked.
            resolved: if c.command == "refresh" && !c.external_ids.is_empty() {
                c.resolved.clone()
            } else {
                BTreeSet::new()
            },
            scan_base: c.scan_base,
            scanning,
            staged_cursors: self.staged_cursors.get(id).cloned().unwrap_or_default(),
            command: c.clone(),
        })
    }

    /// Read `connector`'s document in, replacing what this hub knew about it.
    pub fn load_connector(&mut self, connector: &str, s: ConnectorState) {
        let own = connector.to_owned();
        put(&mut self.definitions, connector, Some(s.definition));
        if s.supervised {
            self.sessions.insert(own);
        } else {
            self.sessions.remove(connector);
        }
        put(&mut self.registrations, connector, s.registration);
        put(
            &mut self.queues,
            connector,
            Some(s.queue.into()).filter(|q: &std::collections::VecDeque<_>| !q.is_empty()),
        );
        put(&mut self.leases, connector, Some(s.leases));
        put(
            &mut self.outbox,
            connector,
            Some(s.outbox).filter(|o| !o.is_empty()),
        );
        put(&mut self.cancelling, connector, Some(s.cancelling));
        put(&mut self.opened, connector, Some(s.opened));
        put(&mut self.unread, connector, Some(s.unread));
        put(&mut self.connector_state, connector, s.cursor);
        put(&mut self.previous_state, connector, s.previous_cursor);
        put(&mut self.rates, connector, s.rate);
        replace(&mut self.last_read, connector, s.last_read);
        replace(&mut self.tried, connector, s.tried);
        replace(&mut self.cursors, connector, s.cursors);
        replace(&mut self.failed_reads, connector, s.failed_reads);
        replace(&mut self.held_removals, connector, s.held_removals);
        let batches = s.batches.into_iter().map(|(i, n)| (i, (n, None))).collect();
        replace(&mut self.batches, connector, batches);
    }

    /// Read a command's document in, replacing what this hub knew about it.
    pub fn load_command(&mut self, s: CommandState) {
        let mut c = s.command;
        let id = c.id.clone();
        c.body = s.body;
        c.result = s.result;
        c.external = s.external;
        c.records = s.records;
        c.keep_records = s.keep_records;
        c.accept_removals = s.accept_removals;
        c.late_errors = s.late_errors;
        c.reconciliation_error = s.reconciliation_error;
        c.resolved = s.resolved;
        c.scan_base = s.scan_base;
        // What a quarantined message named is not stored either.
        let quarantined = c.quarantined > 0;
        for kind in &c.kinds {
            let key = (id.clone(), kind.clone());
            self.seen.remove(&key);
            self.tainted.remove(&key);
        }
        for (kind, tainted) in s.scanning {
            let key = (id.clone(), kind);
            if tainted || quarantined {
                self.tainted.insert(key.clone());
            }
            self.seen.insert(key, BTreeSet::new());
        }
        put(
            &mut self.staged_cursors,
            &id,
            Some(s.staged_cursors).filter(|s| !s.is_empty()),
        );
        self.commands.load(id, c);
    }

    /// The scans this hub read in without the ids they had seen. Give each its ids back with
    /// [`Self::restore_scan`]; one with no base must hold its deletes
    /// ([`Self::taint_scan`]).
    pub fn scan_bases(&self) -> Vec<ScanBase> {
        self.seen
            .keys()
            .filter_map(|(id, kind)| {
                let c = self.commands.get(id)?;
                Some((id.clone(), c.connector.clone(), kind.clone(), c.scan_base))
            })
            .collect()
    }

    /// Mark `ids` seen by the scan of `kind` that command `id` runs.
    pub fn restore_scan(&mut self, id: &str, kind: &str, ids: impl IntoIterator<Item = String>) {
        if let Some(seen) = self.seen.get_mut(&(id.to_owned(), kind.to_owned())) {
            seen.extend(ids);
        }
    }

    /// Hold the deletes of the scan of `kind` that command `id` runs: what it saw is unknown.
    pub fn taint_scan(&mut self, id: &str, kind: &str) {
        self.tainted.insert((id.to_owned(), kind.to_owned()));
    }

    /// Record `version` as the input version before the first delivery of each scan in `messages`.
    pub fn set_scan_bases(&mut self, messages: &[Value], version: u64) {
        for id in messages
            .iter()
            .filter(|m| m["command"] == "resync")
            .filter_map(|m| m["command_id"].as_str())
        {
            if let Some(c) = self.commands.get_mut(id) {
                c.scan_base.get_or_insert(version);
            }
        }
    }

    /// Take over from a leader that stopped. Its supervised processes ended with it, so their
    /// delivered work goes back to the queue, and a `run` that may have taken effect fails instead
    /// of running again. Remote connectors outlive the leader and keep their work.
    pub fn take_over(&mut self, now_ms: u64) {
        let ended: Vec<String> = self.sessions.iter().cloned().collect();
        for connector in ended {
            self.disconnect(&connector, now_ms);
        }
    }

    /// Name `connector`'s current definition. When it differs from the one its reads were made
    /// under, its cursors no longer apply and every kind is due for a full read. `rescan` lists
    /// kinds that are due whatever the definition.
    pub fn define(
        &mut self,
        connector: &str,
        definition: &str,
        kinds: &[String],
        rescan: &[String],
    ) {
        let changed = self
            .definitions
            .insert(connector.to_owned(), definition.to_owned())
            .is_some_and(|before| before != definition);
        let unread = self.unread.entry(connector.to_owned()).or_default();
        unread.retain(|k| kinds.contains(k));
        unread.extend(rescan.iter().cloned());
        if changed {
            unread.extend(kinds.iter().cloned());
            if let Some(state) = self.connector_state.remove(connector) {
                self.previous_state.insert(connector.to_owned(), state);
            }
            self.cursors.retain(|(c, _), _| c != connector);
            self.failed_reads.retain(|(c, _), _| c != connector);
            self.held_removals.retain(|(c, _), _| c != connector);
        }
    }

    /// Make `kinds` due for a full read again, as when the process that watched their source for
    /// changes has ended and nothing else would notice what changed since.
    pub fn read_again(&mut self, connector: &str, kinds: impl IntoIterator<Item = String>) {
        let unread = self.unread.entry(connector.to_owned()).or_default();
        unread.extend(kinds);
    }

    /// Whether `kind` needs a full read once `connector` registers: it was never read, or
    /// [`Self::define`] or [`Self::read_again`] made it due again.
    pub fn needs_read(&self, connector: &str, kind: &str) -> bool {
        self.last_read(connector, kind).is_none()
            || self.unread.get(connector).is_some_and(|u| u.contains(kind))
    }

    /// The queued `run` commands of `connector` that name the action run they belong to, as
    /// `(command id, run id)`.
    pub fn queued_runs(&self, connector: &str) -> Vec<(String, String)> {
        self.queues
            .get(connector)
            .into_iter()
            .flatten()
            .filter_map(|id| self.commands.get(id))
            .filter(|c| c.command == "run")
            .filter_map(|c| {
                Some((
                    c.id.clone(),
                    c.body.as_ref()?["run_id"].as_str()?.to_owned(),
                ))
            })
            .collect()
    }

    /// Delivered `run` commands of supervised connectors: stopping their process now would leave
    /// their effect unknown.
    pub fn supervised_runs(&self) -> usize {
        self.sessions
            .iter()
            .filter_map(|c| self.leases.get(c))
            .flat_map(BTreeMap::keys)
            .filter_map(|id| self.commands.get(id))
            .filter(|c| c.command == "run" && !c.status.terminal())
            .count()
    }

    /// Do what depends only on time for `connector`: mark overdue commands, free the slots of
    /// timed-out ones and take back what was never acknowledged. [`Self::dispatch`] does it too.
    pub fn maintain(&mut self, connector: &str, now_ms: u64) {
        self.expire(now_ms);
        self.free_expired(connector, now_ms);
        self.reclaim_unacked(connector, now_ms);
    }

    /// Whether [`Self::dispatch`] would deliver something to `connector` now, without changing
    /// anything.
    pub fn deliverable(&self, connector: &str, now_ms: u64) -> bool {
        if self.outbox.get(connector).is_some_and(|o| !o.is_empty()) {
            return true;
        }
        let (free, spent) = self.capacity(connector, now_ms);
        free > 0
            && self
                .queues
                .get(connector)
                .into_iter()
                .flatten()
                .filter_map(|id| self.commands.get(id))
                .any(|c| !c.status.terminal() && !c.waits(spent, now_ms))
    }

    /// Drop commands that finished before `before_ms`, and return their ids.
    pub fn forget_finished(&mut self, before_ms: u64) -> Vec<String> {
        let gone: Vec<String> = self
            .commands
            .values()
            .filter(|c| c.status.terminal() && c.finished_ms.is_some_and(|at| at < before_ms))
            .map(|c| c.id.clone())
            .collect();
        for id in &gone {
            self.commands.remove(id);
            self.staged_cursors.remove(id);
        }
        gone
    }
}

/// The commands by id, remembering which ones changed.
#[derive(Debug, Default)]
pub(super) struct Commands {
    by_id: BTreeMap<String, Command>,
    changed: BTreeSet<String>,
}

impl Commands {
    pub(super) fn get(&self, id: &str) -> Option<&Command> {
        self.by_id.get(id)
    }

    /// The command, counted as changed.
    pub(super) fn get_mut(&mut self, id: &str) -> Option<&mut Command> {
        let c = self.by_id.get_mut(id)?;
        if !self.changed.contains(id) {
            self.changed.insert(id.to_owned());
        }
        Some(c)
    }

    pub(super) fn contains_key(&self, id: &str) -> bool {
        self.by_id.contains_key(id)
    }

    pub(super) fn insert(&mut self, id: String, c: Command) {
        self.changed.insert(id.clone());
        self.by_id.insert(id, c);
    }

    pub(super) fn values(&self) -> impl Iterator<Item = &Command> {
        self.by_id.values()
    }

    /// Insert a stored command, which is not a change.
    fn load(&mut self, id: String, c: Command) {
        self.changed.remove(&id);
        self.by_id.insert(id, c);
    }

    fn remove(&mut self, id: &str) {
        self.changed.remove(id);
        self.by_id.remove(id);
    }

    fn take_changed(&mut self) -> BTreeSet<String> {
        std::mem::take(&mut self.changed)
    }
}

impl Command {
    /// Whether this queued command waits for its retry time or, when it is not interactive, for a
    /// spent rate limit.
    pub(super) fn waits(&self, spent: bool, now_ms: u64) -> bool {
        (spent && self.priority != "interactive") || self.retry_at_ms.is_some_and(|at| at > now_ms)
    }

    /// Whether the command is past its deadline and nobody has marked it.
    pub(super) fn overdue(&self, now_secs: u64) -> bool {
        !matches!(self.status, Status::TimedOut)
            && !self.status.terminal()
            && self.deadline < now_secs
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Request, Snapshot};
    use super::*;
    use serde_json::json;

    const T: u64 = 1_800_000_000_000;

    fn registered(connector: &str) -> HubCore {
        let mut hub = HubCore::new();
        let register = json!({"type": "register", "connector": connector, "version": "1",
            "instance": "i", "capabilities": {"resync": ["repository"], "max_concurrency": 4}});
        hub.on_messages(connector, &[register], 1, T);
        hub
    }

    fn resync(connector: &str) -> Request {
        let mut r = Request::new(connector, "resync", "background", 60_000);
        r.kinds = vec!["repository".into()];
        r
    }

    fn run(connector: &str, idempotent: bool) -> Request {
        let body = json!({"action": "restart", "action_version": "sha256:1",
            "entity": {"id": "repository:web"}, "inputs": {}, "run_id": "run_1",
            "identity": {"mode": "user", "principal": "user:bob"}, "confirmed_effects": []});
        let mut r = Request::action(connector, "run", body, 60_000);
        r.idempotent = idempotent;
        r
    }

    /// The hub another instance builds from what this one stored, through JSON as Postgres
    /// returns it.
    fn successor(hub: &mut HubCore, connector: &str) -> HubCore {
        let mut next = HubCore::new();
        next.resume_sequence(hub.sequence());
        let stored = serde_json::to_string(&hub.connector_document(connector)).unwrap();
        next.load_connector(connector, serde_json::from_str(&stored).unwrap());
        for id in hub.take_changed() {
            let stored = serde_json::to_string(&hub.command_document(&id).unwrap()).unwrap();
            next.load_command(serde_json::from_str(&stored).unwrap());
        }
        next
    }

    #[test]
    fn a_stored_hub_reads_back_the_same() {
        let mut hub = registered("github");
        let read = hub.enqueue(resync("github"), T);
        let mut kept = run("github", false);
        kept.keep_records = true;
        let act = hub.enqueue(kept, T);
        hub.dispatch("github", T);
        let progress = json!({"type": "progress", "command_id": act, "message": "half"});
        let done = json!({"type": "complete", "command_id": act, "status": "succeeded",
            "plan": {"n": 1}, "counts": {}});
        hub.on_messages("github", &[progress, done], 2, T);
        let mut next = successor(&mut hub, "github");
        assert_eq!(
            next.connector_document("github"),
            hub.connector_document("github")
        );
        for id in [&read, &act] {
            assert_eq!(
                serde_json::to_value(next.command_document(id)).unwrap(),
                serde_json::to_value(hub.command_document(id)).unwrap()
            );
        }
        // The body and result are absent from a command's public JSON, but not from its document.
        let c = next.command(&act).unwrap();
        assert_eq!(c.body.as_ref().unwrap()["run_id"], "run_1");
        assert_eq!(c.result.as_ref().unwrap()["plan"]["n"], 1);
        assert_ne!(next.enqueue(resync("github"), T), read);
    }

    #[test]
    fn only_changed_commands_are_named_and_a_failed_store_names_them_again() {
        let mut hub = registered("github");
        let id = hub.enqueue(resync("github"), T);
        let changed = hub.take_changed();
        assert_eq!(changed, BTreeSet::from([id.clone()]));
        assert!(hub.take_changed().is_empty());
        hub.command(&id);
        assert!(hub.take_changed().is_empty(), "a read is not a change");
        hub.mark_changed(changed.clone());
        assert_eq!(hub.take_changed(), changed);
        let document = hub.command_document(&id).unwrap();
        hub.load_command(document);
        assert!(
            hub.take_changed().is_empty(),
            "what was stored is not a change"
        );
    }

    #[test]
    fn a_takeover_never_repeats_a_supervised_run_that_may_have_happened() {
        for (idempotent, repeats) in [(false, false), (true, true)] {
            let mut hub = registered("github");
            hub.begin_session("github");
            hub.on_messages(
                "github",
                &[
                    json!({"type": "register", "connector": "github", "version": "1",
                    "instance": "i", "capabilities": {"max_concurrency": 4}}),
                ],
                1,
                T,
            );
            let id = hub.enqueue(run("github", idempotent), T);
            assert_eq!(hub.dispatch("github", T).len(), 1);
            assert_eq!(hub.supervised_runs(), 1);
            let mut next = successor(&mut hub, "github");
            next.take_over(T + 1_000);
            assert_eq!(next.supervised_runs(), 0);
            let status = &next.command(&id).unwrap().status;
            assert_eq!(status.terminal(), !repeats, "{status:?}");
        }
    }

    #[test]
    fn a_takeover_leaves_a_remote_connector_its_work() {
        let mut hub = registered("github");
        let id = hub.enqueue(run("github", false), T);
        hub.dispatch("github", T);
        let mut next = successor(&mut hub, "github");
        next.take_over(T + 1_000);
        assert!(!next.command(&id).unwrap().status.terminal());
        let done = json!({"type": "complete", "command_id": id, "status": "succeeded",
            "counts": {}});
        next.on_messages("github", &[done], 2, T + 2_000);
        assert_eq!(next.command(&id).unwrap().status, Status::Succeeded);
    }

    #[test]
    fn a_scan_survives_its_leader_and_holds_deletes_when_what_it_saw_is_unknown() {
        let mut hub = registered("github");
        let id = hub.enqueue(resync("github"), T);
        let sent = hub.dispatch("github", T);
        hub.set_scan_bases(&sent, 7);
        hub.set_scan_bases(&sent, 9);
        let done = json!({"type": "complete", "command_id": id, "status": "succeeded",
            "counts": {}});
        for (restored, held) in [(true, false), (false, true)] {
            let mut next = successor(&mut hub, "github");
            hub.mark_changed(BTreeSet::from([id.clone()]));
            assert_eq!(
                next.scan_bases(),
                vec![(id.clone(), "github".into(), "repository".into(), Some(7))],
                "the first delivery sets the base"
            );
            if restored {
                next.restore_scan(&id, "repository", ["web".to_owned()]);
            } else {
                next.taint_scan(&id, "repository");
            }
            let marker = json!({"type": "snapshot_complete", "command_id": id,
                "kind": "repository"});
            let out = next.on_messages("github", &[marker, done.clone()], 8, T + 1_000);
            assert_eq!(out[0].tainted, held);
            assert_eq!(out[0].seen.contains("web"), restored);
        }
    }

    #[test]
    fn a_changed_definition_makes_every_kind_due_and_drops_cursors() {
        let kinds = ["repository".to_owned(), "team".to_owned()];
        let mut hub = registered("github");
        hub.define("github", "v1", &kinds, &[]);
        hub.keep_cursor("github", Some("repository".into()), "c1".into());
        hub.last_read
            .insert(("github".into(), "repository".into()), T / 1_000);
        hub.define("github", "v1", &kinds, &[]);
        assert!(!hub.needs_read("github", "repository"));
        assert!(hub.needs_read("github", "team"), "never read");
        assert_eq!(hub.cursor("github", "repository"), Some("c1"));
        hub.define("github", "v1", &kinds, &kinds[..1]);
        assert!(hub.needs_read("github", "repository"), "asked for");
        hub.unread.clear();
        hub.read_again("github", ["repository".to_owned()]);
        assert!(hub.needs_read("github", "repository"), "its watcher ended");
        assert_eq!(hub.cursor("github", "repository"), Some("c1"));
        hub.define("github", "v2", &kinds, &[]);
        assert!(hub.needs_read("github", "repository"));
        assert_eq!(hub.cursor("github", "repository"), None);
    }

    #[test]
    fn a_changed_definition_hands_the_connector_its_earlier_cursor_until_it_has_a_new_one() {
        let mut hub = registered("github");
        hub.define("github", "v1", &[], &[]);
        hub.keep_cursor("github", None, "old".into());
        assert_eq!(hub.welcome("github", "1")["state"], "old");
        for version in ["v2", "v3"] {
            hub.define("github", version, &[], &[]);
            let welcome = hub.welcome("github", "1");
            assert_eq!(welcome["previous_state"], "old");
            assert!(welcome.get("state").is_none(), "not a place to resume");
        }
        hub.keep_cursor("github", None, "new".into());
        let welcome = hub.welcome("github", "1");
        assert_eq!(welcome["state"], "new");
        assert!(welcome.get("previous_state").is_none());
    }

    #[test]
    fn a_kept_removal_and_what_was_accepted_move_with_the_state() {
        let mut hub = registered("github");
        hub.define("github", "v1", &[], &[]);
        let mut request = resync("github");
        request.accept_removals = Some(3);
        let command = hub.enqueue(request, T);
        let snapshot = Snapshot {
            command: command.clone(),
            kind: "repository".into(),
            seen: BTreeSet::new(),
            tainted: false,
            accept_removals: Some(3),
        };
        let held = HeldRemoval {
            missing: 4,
            existing: 4,
            reason: "nearly all".into(),
            at_ms: T,
        };
        hub.note_held_removal("github", &snapshot, Some(held.clone()));
        let mut next = successor(&mut hub, "github");
        assert_eq!(next.held_removal("github", "repository"), Some(&held));
        let read = next.command(&command).unwrap();
        assert_eq!(read.held_removals["repository"], held);
        // Asking for more is another request, not the same one again.
        assert_ne!(next.enqueue(resync("github"), T), command);

        next.note_held_removal("github", &snapshot, None);
        assert_eq!(next.held_removal("github", "repository"), None);
        // What an earlier definition kept says nothing of the new one.
        hub.define("github", "v2", &[], &[]);
        assert_eq!(hub.held_removal("github", "repository"), None);
    }

    #[test]
    fn finished_commands_are_forgotten_after_a_while() {
        let mut hub = registered("github");
        let done = hub.enqueue(run("github", false), T);
        let open = hub.enqueue(resync("github"), T);
        hub.dispatch("github", T);
        let reply = json!({"type": "complete", "command_id": done, "status": "succeeded",
            "counts": {}});
        hub.on_messages("github", &[reply], 1, T);
        assert!(hub.forget_finished(T).is_empty());
        assert_eq!(hub.forget_finished(T + 1), vec![done]);
        assert!(hub.command(&open).is_some());
    }

    #[test]
    fn a_queued_run_is_named_until_it_is_delivered() {
        let mut hub = registered("github");
        assert!(!hub.deliverable("github", T));
        let read = hub.enqueue(resync("github"), T);
        let id = hub.enqueue(run("github", false), T);
        assert_eq!(hub.queued_runs("github"), [(id.clone(), "run_1".into())]);
        assert!(hub.deliverable("github", T));
        hub.dispatch("github", T);
        assert!(hub.queued_runs("github").is_empty());
        assert!(!hub.deliverable("github", T));
        hub.cancel(&read, "not needed", T);
        assert!(hub.deliverable("github", T), "the cancel waits to be sent");
        assert_eq!(hub.command_document(&id).unwrap().id(), id);
        assert!(hub.command_document("cmd_none").is_none());
    }

    #[test]
    fn a_spent_rate_limit_and_a_staged_cursor_move_with_the_state() {
        let mut hub = registered("github");
        let id = hub.enqueue(resync("github"), T);
        hub.dispatch("github", T);
        let staged = json!({"type": "state", "command_id": id, "kind": "repository",
            "cursor": "c1"});
        hub.on_messages("github", &[staged], 1, T);
        let mut next = successor(&mut hub, "github");
        let marker = json!({"type": "snapshot_complete", "command_id": id, "kind": "repository"});
        let done = json!({"type": "complete", "command_id": id, "status": "succeeded",
            "rate_limit": {"remaining": 0, "resets_at": crate::time::rfc3339(T / 1_000 + 60)}});
        next.on_messages("github", &[marker, done], 2, T);
        assert_eq!(next.cursor("github", "repository"), Some("c1"));
        let mut last = successor(&mut next, "github");
        last.enqueue(resync("github"), T);
        assert!(!last.deliverable("github", T));
        assert!(last.deliverable("github", T + 61_000));
    }

    #[test]
    fn what_operators_see_is_the_same_on_a_standby() {
        let mut hub = registered("github");
        let read = hub.enqueue(resync("github"), T);
        let act = hub.enqueue(run("github", false), T);
        hub.dispatch("github", T);
        let done = json!({"type": "complete", "command_id": act, "status": "failed"});
        hub.on_messages("github", &[done], 3, T);
        let mut standby = successor(&mut hub, "github");
        let ids = |commands: Vec<Command>| commands.into_iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(ids(standby.pending(T)), [read]);
        assert_eq!(standby.commands().count(), 2);
        assert_eq!(standby.registrations(), hub.registrations());
        assert_eq!(standby.first_sync("github", "repository"), None);
    }
}
