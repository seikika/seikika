//! Queue commands and track connector state on the portal side of the control channel.
//!
//! The rules live in [`seikika_connect_core::hub::HubCore`], which does no I/O and reads no
//! clock. [`Hub`] shares one behind a lock, supplies the system clock, and lets Tokio tasks wait
//! for work and for completion. The hub keeps registrations, queues and command history in
//! memory. A portal that shares a database stores what [`seikika_connect_core::hub::shared`]
//! describes, so another instance can continue it; otherwise a restart clears that state.
//! Connector binaries implement [`crate::sdk::Source`].

use seikika_connect_core::check::Quarantined;
use seikika_connect_core::hub::{Event, HubCore};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Notify;

pub use seikika_connect_core::hub::{
    ACK_TIMEOUT_MS, Batch, Command, DEFAULT_TIMEOUT_MS, FEATURES, MAX_ATTEMPTS, Registration,
    Request, Snapshot, Status,
};
pub use seikika_connect_core::time::{parse_rfc3339, rfc3339};

/// Returns the current time in whole Unix seconds, or zero for a clock before the epoch.
pub fn now() -> u64 {
    now_ms() / 1000
}

/// Returns the current time in Unix milliseconds, or zero for a clock before the epoch.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// The portal's in-memory registry and dispatch queues for connector commands.
///
/// Create one per portal process and share it between command requesters and transports. Methods
/// that lock shared state can panic if another thread panicked while holding the lock.
#[derive(Default)]
pub struct Hub {
    inner: Mutex<HubCore>,
    notify: Notify,
}

impl Hub {
    /// Creates a hub with no registered connectors or queued commands.
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs `f` on the state, then wakes every task that waits for work or completion. For a host
    /// that stores the state or replaces it with a stored one
    /// ([`seikika_connect_core::hub::shared`]).
    ///
    /// # Panics
    ///
    /// Panics on a poisoned hub lock.
    pub fn update<T>(&self, f: impl FnOnce(&mut HubCore) -> T) -> T {
        let result = self.with(f);
        self.notify.notify_waiters();
        result
    }

    /// Completes when something changes the hub after this call. Create it before you look at the
    /// state, so that no change is missed.
    pub fn changed(&self) -> tokio::sync::futures::Notified<'_> {
        self.notify.notified()
    }

    /// Reads the state without waking anyone.
    ///
    /// # Panics
    ///
    /// Panics on a poisoned hub lock.
    pub fn read<T>(&self, f: impl FnOnce(&HubCore) -> T) -> T {
        self.with(|h| f(h))
    }

    fn with<T>(&self, f: impl FnOnce(&mut HubCore) -> T) -> T {
        f(&mut self.inner.lock().unwrap())
    }

    /// Queues a command and returns its ID for [`Self::get`] or [`Self::wait`].
    ///
    /// Returns the ID of a queued command that already covers the request; see
    /// [`HubCore::enqueue`].
    ///
    /// # Panics
    ///
    /// Panics on a poisoned hub lock.
    pub fn enqueue(&self, r: Request) -> String {
        let id = self.with(|h| h.enqueue(r, now_ms()));
        self.notify.notify_waiters();
        id
    }

    /// Delivers what `connector` may take now, waiting up to `wait` for work.
    ///
    /// Run this on a Tokio runtime with time enabled. Returns an empty list if nothing becomes
    /// deliverable before `wait`. Deadlines and acknowledgement timeouts are checked at least
    /// once a second while waiting, so a `cancel` for an expired command goes out promptly.
    ///
    /// # Panics
    ///
    /// Panics on a poisoned hub lock, or if it needs to wait and Tokio time is unavailable.
    pub async fn take(&self, connector: &str, wait: Duration) -> Vec<Value> {
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            let notified = self.notify.notified();
            let msgs = self.with(|h| h.dispatch(connector, now_ms()));
            if !msgs.is_empty() {
                self.notify.notify_waiters();
                return msgs;
            }
            if tokio::time::Instant::now() >= deadline {
                return vec![];
            }
            let tick = tokio::time::Instant::now() + Duration::from_secs(1);
            let _ = tokio::time::timeout_at(deadline.min(tick), notified).await;
        }
    }

    /// Stops command `id`; see [`HubCore::cancel`]. Returns whether a `cancel` will go out.
    ///
    /// # Panics
    ///
    /// Panics on a poisoned hub lock.
    pub fn cancel(&self, id: &str, reason: &str) -> bool {
        let sent = self.with(|h| h.cancel(id, reason, now_ms()));
        self.notify.notify_waiters();
        sent
    }

    /// Sends `connector` a cancel for `target`, a command this hub no longer holds, such as a
    /// tracked run from before a restart. Returns whether `connector` is registered to get it.
    ///
    /// # Panics
    ///
    /// Panics on a poisoned hub lock.
    pub fn cancel_unknown(&self, connector: &str, target: &str, reason: &str) -> bool {
        let sent = self.with(|h| h.cancel_unknown(connector, target, reason));
        self.notify.notify_waiters();
        sent
    }

    /// Track dispatched work for the lifetime of one supervised stdio process.
    pub fn begin_session(&self, connector: &str) {
        self.with(|h| h.begin_session(connector));
    }

    /// Whether a supervised process still owes a completion for a deadline older than `cutoff`
    /// (Unix seconds). Idle sessions and work waiting in the queue have no delivery deadline here.
    pub fn session_overdue(&self, connector: &str, cutoff: u64) -> bool {
        self.with(|h| h.session_overdue(connector, cutoff))
    }

    /// Whether a tagged stdout response belongs to this process and its dispatched scope.
    /// Unsolicited events omit the ID. The caller separately validates the message schema.
    pub fn accepts_session_response(&self, connector: &str, message: &Value) -> bool {
        self.with(|h| h.accepts_session_response(connector, message))
    }

    /// Ends a supervised process's session. Its delivered, unfinished work is delivered again to
    /// the next registration, up to [`MAX_ATTEMPTS`] deliveries; queued work stays queued.
    pub fn disconnect(&self, connector: &str) {
        self.with(|h| h.disconnect(connector, now_ms()));
        self.notify.notify_waiters();
    }

    /// The `welcome` for `connector`, naming this portal's version `seikika`; see
    /// [`HubCore::welcome`].
    pub fn welcome(&self, connector: &str, seikika: &str) -> Value {
        self.with(|h| h.welcome(connector, seikika))
    }

    /// Whether `connector` may open the command in `m`; see [`HubCore::check_open`].
    ///
    /// # Errors
    ///
    /// Why not, worded for the connector's author.
    pub fn check_open(&self, connector: &str, m: &Value) -> Result<(), String> {
        self.with(|h| h.check_open(connector, m, now_ms()))
    }

    /// Starts a command the connector opened; see [`HubCore::open`].
    ///
    /// # Errors
    ///
    /// See [`Self::check_open`].
    pub fn open(&self, connector: &str, m: &Value) -> Result<String, String> {
        let id = self.with(|h| h.open(connector, m, now_ms()));
        self.notify.notify_waiters();
        id
    }

    /// What to do with a numbered HTTP batch; see [`HubCore::batch`].
    pub fn batch(&self, connector: &str, instance: &str, seq: u64) -> Batch {
        self.with(|h| h.batch(connector, instance, seq))
    }

    /// Records a numbered HTTP batch as applied; see [`HubCore::commit_batch`].
    pub fn commit_batch(&self, connector: &str, instance: &str, seq: u64) {
        self.with(|h| h.commit_batch(connector, instance, seq));
    }

    /// Frees a reserved batch number without applying it; see [`HubCore::release_batch`].
    pub fn release_batch(&self, connector: &str, instance: &str, seq: u64) {
        self.with(|h| h.release_batch(connector, instance, seq));
    }

    /// Records invalid messages that answer a known command; see [`HubCore::quarantine`].
    pub fn quarantine(&self, connector: &str, q: &Quarantined) {
        self.with(|h| h.quarantine(connector, q));
    }

    /// See [`HubCore::hold_back_preview_results`].
    ///
    /// # Panics
    ///
    /// Panics on a poisoned hub lock.
    pub fn hold_back_preview_results(&self, connector: &str, msgs: Vec<Value>) -> Vec<Value> {
        self.with(|h| h.hold_back_preview_results(connector, msgs))
    }

    /// Checks remote data results before storage. See [`HubCore::check_remote_results`].
    ///
    /// # Errors
    ///
    /// Returns the index of the first result outside its command's scope.
    pub fn check_remote_results(&self, connector: &str, messages: &[Value]) -> Result<(), usize> {
        self.with(|h| h.check_remote_results(connector, messages, now_ms()))
    }

    /// Records a failed reconciliation. See [`HubCore::reconciliation_failed`].
    pub fn reconciliation_failed(&self, connector: &str, id: &str, kind: &str) {
        self.with(|h| h.reconciliation_failed(connector, id, kind));
    }

    /// Applies control messages from a connector batch committed as input `version`.
    ///
    /// Pass validated messages and the authenticated connector name. Returns the snapshots that
    /// closed in this batch; the caller reconciles each against the input store.
    ///
    /// # Panics
    ///
    /// Panics on a poisoned hub lock.
    pub fn on_messages(&self, connector: &str, msgs: &[Value], version: u64) -> Vec<Snapshot> {
        let closed = self.with(|h| h.on_messages(connector, msgs, version, now_ms()));
        self.notify.notify_waiters();
        closed
    }

    /// Returns a copy of the command, marking overdue work before reading its status.
    pub fn get(&self, id: &str) -> Option<Command> {
        self.with(|h| h.get(id, now_ms()))
    }

    /// Waits for a terminal state or returns the latest command when `wait` elapses.
    ///
    /// Returns `None` immediately for an unknown ID. Run this on a Tokio runtime with time
    /// enabled.
    pub async fn wait(&self, id: &str, wait: Duration) -> Option<Command> {
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            let notified = self.notify.notified();
            let c = self.get(id)?;
            if c.status.terminal() || tokio::time::Instant::now() >= deadline {
                return Some(c);
            }
            let _ = tokio::time::timeout_at(
                deadline.min(tokio::time::Instant::now() + Duration::from_millis(500)),
                notified,
            )
            .await;
        }
    }

    /// Returns the latest registration for `connector`, if it has registered in this process.
    pub fn registration(&self, connector: &str) -> Option<Registration> {
        self.with(|h| h.registration(connector).cloned())
    }

    /// Returns a copy of the latest registrations keyed by connector name.
    pub fn registrations(&self) -> HashMap<String, Registration> {
        self.with(|h| h.registrations().clone())
    }

    /// Returns the completion time of the last successful read, in whole Unix seconds.
    pub fn last_read(&self, connector: &str, kind: &str) -> Option<u64> {
        self.with(|h| h.last_read(connector, kind))
    }

    /// Returns the first input version where `connector` reported completion for `kind`.
    pub fn first_sync(&self, connector: &str, kind: &str) -> Option<u64> {
        self.with(|h| h.first_sync(connector, kind))
    }

    /// Returns queued and acknowledged commands, after marking overdue work as timed out.
    pub fn pending(&self) -> Vec<Command> {
        self.with(|h| h.pending(now_ms()))
    }

    /// Returns whether the connector's latest registration supports refreshing `kind` by `scope`.
    pub fn can_refresh(&self, connector: &str, kind: &str, scope: &str) -> bool {
        self.with(|h| h.can_refresh(connector, kind, scope))
    }

    /// Returns whether the connector's latest registration lists `kind` for a full resync.
    pub fn can_resync(&self, connector: &str, kind: &str) -> bool {
        self.with(|h| h.can_resync(connector, kind))
    }

    /// The request a freshness policy needs now; see [`HubCore::freshness_request`].
    pub fn freshness_request(
        &self,
        connector: &str,
        kind: &str,
        max_secs: u64,
        policy: &str,
    ) -> Option<Request> {
        self.with(|h| h.freshness_request(connector, kind, max_secs, policy, now_ms()))
    }

    /// The request that reads `kind` again after its first read failed. See
    /// [`HubCore::retry_request`].
    ///
    /// # Panics
    ///
    /// Panics on a poisoned hub lock.
    pub fn retry_request(&self, connector: &str, kind: &str) -> Option<Request> {
        self.with(|h| h.retry_request(connector, kind, now_ms()))
    }

    /// Hub events since the last call (redeliveries, timeouts, joins).
    pub fn drain_events(&self) -> Vec<Event> {
        self.with(HubCore::drain_events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn take_waits_for_work_and_wait_returns_the_finished_command() {
        let hub = Hub::new();
        let mut r = Request::new("github", "refresh", "interactive", 60_000);
        r.kind = Some("repository".into());
        r.external_ids = vec!["repository:a".into()];
        let id = hub.enqueue(r);
        let msgs = hub.take("github", Duration::from_millis(10)).await;
        assert_eq!(msgs[0]["command_id"], id.as_str());
        assert!(
            hub.take("github", Duration::from_millis(10))
                .await
                .is_empty(),
            "one in flight"
        );
        hub.on_messages(
            "github",
            &[
                json!({"type": "record", "command_id": id, "kind": "repository", "externalId": "repository:a"}),
                json!({"type": "complete", "command_id": id, "status": "succeeded"}),
            ],
            7,
        );
        let c = hub.wait(&id, Duration::from_secs(1)).await.unwrap();
        assert_eq!(
            (c.status, c.completed_version),
            (Status::Succeeded, Some(7))
        );
        assert!(rfc3339(1_763_632_800) == "2025-11-20T10:00:00Z");
    }
}
