//! When a kind is due for another full read: its freshness policy, and what happens after a read
//! that failed.

use super::{Command, DEFAULT_TIMEOUT_MS, HubCore, Request, Snapshot, Status};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The wait before reading again after one failure. It doubles with each further failure.
const FIRST_RETRY_MS: u64 = 10_000;
/// The longest wait after failures.
const LONGEST_RETRY_MS: u64 = 600_000;

/// The reads of one kind that failed since its last successful one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FailedRead {
    /// Failures in a row. An incomplete read, which reports `partial`, is not counted.
    pub failures: u32,
    /// When the latest one finished, in Unix milliseconds.
    pub at_ms: u64,
    /// The latest one's status.
    pub status: Status,
    /// The first error the latest one reported.
    pub error: Option<Value>,
    command: String,
}

impl FailedRead {
    /// The earliest time to read the kind again after a failure, in Unix milliseconds.
    pub fn retry_at_ms(&self) -> u64 {
        let doublings = self.failures.saturating_sub(1).min(16);
        self.at_ms + (FIRST_RETRY_MS << doublings).min(LONGEST_RETRY_MS)
    }

    /// Whether the read arrived in part, such as when one of its files has an error.
    pub fn incomplete(&self) -> bool {
        self.status == Status::Partial
    }
}

/// Records that a complete read of their kind did not report and that are kept, because they are
/// nearly all of the kind or the read was damaged ([`crate::reconcile::Plan::Hold`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeldRemoval {
    /// Records the read did not report.
    pub missing: usize,
    /// Records the kind had.
    pub existing: usize,
    /// Why they are kept.
    pub reason: String,
    /// When the read ended, in Unix milliseconds.
    pub at_ms: u64,
}

/// Whether `c` reads everything `kind` has, or everything new since a cursor.
fn reads(c: &Command, kind: &str) -> bool {
    match c.command.as_str() {
        "resync" => c.kinds.iter().any(|k| k == kind),
        "refresh" => c.since.is_some() && c.kind.as_deref() == Some(kind),
        _ => false,
    }
}

impl HubCore {
    /// The reads of `kind` that failed since the last successful one.
    pub fn failed_read(&self, connector: &str, kind: &str) -> Option<&FailedRead> {
        self.failed_reads
            .get(&(connector.to_owned(), kind.to_owned()))
    }

    /// The records of `kind` that its last complete read left out and that are kept.
    pub fn held_removal(&self, connector: &str, kind: &str) -> Option<&HeldRemoval> {
        self.held_removals
            .get(&(connector.to_owned(), kind.to_owned()))
    }

    /// Keep what the complete read `of` left out, or nothing when the stored records now match it.
    pub fn note_held_removal(&mut self, connector: &str, of: &Snapshot, held: Option<HeldRemoval>) {
        let key = (connector.to_owned(), of.kind.clone());
        let Some(held) = held else {
            self.held_removals.remove(&key);
            return;
        };
        if let Some(c) = self.commands.get_mut(&of.command) {
            c.held_removals.insert(of.kind.clone(), held.clone());
        }
        self.held_removals.insert(key, held);
    }

    /// Keep how command `id`, which just finished, went for the kinds it read.
    pub(super) fn note_read(&mut self, id: &str, now_ms: u64) {
        let Some(c) = self.commands.get(id) else {
            return;
        };
        for kind in c.kind.iter().chain(&c.kinds).filter(|k| reads(c, k)) {
            let key = (c.connector.clone(), kind.clone());
            if c.status == Status::Succeeded {
                self.failed_reads.remove(&key);
                continue;
            }
            // What a full read was to find out is still unknown, also when an earlier one succeeded.
            if c.command == "resync" && matches!(c.status, Status::Failed | Status::TimedOut) {
                let unread = self.unread.entry(c.connector.clone()).or_default();
                unread.insert(kind.clone());
            }
            let before = self.failed_reads.get(&key);
            let failures = match before {
                _ if c.status == Status::Partial => 0,
                // A late reply to a command that timed out is the same failure.
                Some(f) if f.command == id => f.failures.max(1),
                Some(f) => f.failures.saturating_add(1),
                None => 1,
            };
            let failed = FailedRead {
                failures,
                at_ms: now_ms,
                status: c.status.clone(),
                error: c.errors.first().cloned(),
                command: id.to_owned(),
            };
            self.failed_reads.insert(key, failed);
        }
    }

    /// Whether a read of all of `kind` is queued or running.
    fn being_read(&self, connector: &str, kind: &str) -> bool {
        let queued = self.queues.get(connector).into_iter().flatten();
        let delivered = self
            .leases
            .get(connector)
            .into_iter()
            .flat_map(|l| l.keys());
        let opened = self.opened.get(connector).into_iter().flatten();
        queued
            .chain(delivered)
            .chain(opened)
            .filter_map(|id| self.commands.get(id))
            .any(|c| !c.status.terminal() && reads(c, kind))
    }

    /// The request a freshness policy of `max_secs` needs for `kind`, if its last read is older
    /// or none has succeeded: `refresh … since` the connector's cursor when it offers that scope
    /// and has reported one, otherwise a resync. `None` while such a read is under way, and until
    /// [`FailedRead::retry_at_ms`] after one that failed.
    pub fn freshness_request(
        &self,
        connector: &str,
        kind: &str,
        max_secs: u64,
        policy: &str,
        now_ms: u64,
    ) -> Option<Request> {
        let failed = self.failed_read(connector, kind);
        let answered = failed.filter(|f| f.incomplete()).map(|f| f.at_ms / 1000);
        let last = self.last_read(connector, kind).max(answered);
        if last.is_some_and(|last| (now_ms / 1000).saturating_sub(last) <= max_secs) {
            return None;
        }
        self.read_request(
            connector,
            kind,
            format!("freshness policy {policy}"),
            now_ms,
        )
    }

    /// The request that reads `kind` again after a full read of it failed, until one succeeds. A
    /// kind with a freshness policy needs
    /// [`Self::freshness_request`] instead, which covers this.
    pub fn retry_request(&self, connector: &str, kind: &str, now_ms: u64) -> Option<Request> {
        let failed = self.failed_read(connector, kind)?;
        if failed.incomplete() || !self.needs_read(connector, kind) {
            return None;
        }
        self.read_request(connector, kind, "the last read failed".into(), now_ms)
    }

    fn read_request(
        &self,
        connector: &str,
        kind: &str,
        reason: String,
        now_ms: u64,
    ) -> Option<Request> {
        let waits = self
            .failed_read(connector, kind)
            .is_some_and(|f| !f.incomplete() && f.retry_at_ms() > now_ms);
        if waits || self.being_read(connector, kind) {
            return None;
        }
        let timeout = |command: &str| {
            self.registration(connector)
                .map_or(DEFAULT_TIMEOUT_MS, |r| r.timeout_ms(command))
        };
        let mut r = if self.can_refresh(connector, kind, "since")
            && let Some(cursor) = self.cursor(connector, kind)
        {
            let mut r = Request::new(connector, "refresh", "freshness", timeout("refresh"));
            r.kind = Some(kind.to_owned());
            r.since = Some(cursor.to_owned());
            r
        } else if self.can_resync(connector, kind) {
            let mut r = Request::new(connector, "resync", "freshness", timeout("resync"));
            r.kinds = vec![kind.to_owned()];
            r
        } else {
            return None;
        };
        r.reason = reason;
        Some(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const T: u64 = 1_800_000_000_000;

    fn registered() -> HubCore {
        let mut hub = HubCore::new();
        let register = json!({"type": "register", "connector": "github", "version": "1",
            "instance": "i", "capabilities": {"resync": ["repository"]}});
        hub.on_messages("github", &[register], 1, T);
        hub
    }

    /// Run `r` and finish it with `status`.
    fn read(hub: &mut HubCore, r: Request, status: &str, now: u64) {
        let id = hub.enqueue(r, now);
        assert_eq!(hub.dispatch("github", now).len(), 1);
        let mut frames = vec![];
        if status != "failed" {
            frames
                .push(json!({"type": "snapshot_complete", "command_id": id, "kind": "repository"}));
        }
        frames.push(
            json!({"type": "complete", "command_id": id, "status": status,
            "errors": [{"code": "source", "message": "down"}]}),
        );
        hub.on_messages("github", &frames, 2, now);
    }

    #[test]
    fn a_failed_first_read_is_tried_again_with_growing_waits() {
        for policy in [true, false] {
            let mut hub = registered();
            let due = |hub: &HubCore, now: u64| match policy {
                true => hub.freshness_request("github", "repository", 3_600, "1h", now),
                false => hub.retry_request("github", "repository", now),
            };
            let mut first = Request::new("github", "resync", "background", 60_000);
            first.kinds = vec!["repository".into()];
            read(&mut hub, first, "failed", T);
            let mut now = T;
            for wait in [
                10_000, 20_000, 40_000, 80_000, 160_000, 320_000, 600_000, 600_000,
            ] {
                assert!(due(&hub, now + wait - 1).is_none(), "{wait}");
                now += wait;
                let r = due(&hub, now).expect("due after its wait");
                assert_eq!((r.command, r.kinds.len()), ("resync", 1));
                read(&mut hub, r, "failed", now);
            }
            let failed = hub.failed_read("github", "repository").unwrap();
            assert_eq!(failed.failures, 9);
            assert_eq!(failed.error.as_ref().unwrap()["message"], "down");
            now += 600_000;
            let r = due(&hub, now).unwrap();
            read(&mut hub, r, "succeeded", now);
            assert_eq!(hub.failed_read("github", "repository"), None);
            assert!(due(&hub, now + 600_000).is_none());

            // A later full read that fails, as after the source changed, is tried again too.
            let mut later = Request::new("github", "resync", "background", 60_000);
            later.kinds = vec!["repository".into()];
            read(&mut hub, later, "failed", now);
            assert!(hub.needs_read("github", "repository"));
            if !policy {
                now += 10_000;
                let r = due(&hub, now).expect("due after its wait");
                read(&mut hub, r, "succeeded", now);
                assert!(!hub.needs_read("github", "repository"));
            }
        }
    }

    #[test]
    fn a_read_under_way_is_not_asked_for_twice() {
        let mut hub = registered();
        let fresh =
            |hub: &HubCore, now| hub.freshness_request("github", "repository", 60, "1m", now);
        let r = fresh(&hub, T).expect("never read");
        hub.enqueue(r, T);
        assert!(fresh(&hub, T).is_none(), "queued");
        hub.dispatch("github", T);
        assert!(fresh(&hub, T + 61_000).is_none(), "delivered");
    }

    #[test]
    fn an_unanswered_read_counts_once_even_when_its_reply_comes_late() {
        let mut hub = registered();
        let mut r = Request::new("github", "resync", "background", 60_000);
        r.kinds = vec!["repository".into()];
        let id = hub.enqueue(r, T);
        hub.dispatch("github", T);
        hub.expire(T + 61_000);
        let late = json!({"type": "complete", "command_id": id, "status": "failed"});
        hub.on_messages("github", &[late], 2, T + 62_000);
        let failed = hub.failed_read("github", "repository").unwrap();
        assert_eq!(failed.failures, 1);
    }

    #[test]
    fn an_incomplete_read_waits_for_the_policy() {
        let mut hub = registered();
        let r = hub.freshness_request("github", "repository", 60, "1m", T);
        read(&mut hub, r.unwrap(), "partial", T);
        let failed = hub.failed_read("github", "repository").unwrap();
        assert!(failed.incomplete() && failed.failures == 0);
        let fresh = |now| hub.freshness_request("github", "repository", 60, "1m", now);
        assert!(fresh(T + 60_000).is_none());
        assert!(fresh(T + 61_000).is_some());
        assert!(
            hub.retry_request("github", "repository", T + 900_000)
                .is_none()
        );
    }

    #[test]
    fn a_failed_read_since_a_cursor_counts_and_a_scoped_refresh_does_not() {
        let mut hub = HubCore::new();
        let register = json!({"type": "register", "connector": "github", "version": "1",
            "instance": "i", "capabilities": {"resync": ["repository"],
                "refresh": {"repository": ["since", "external_ids"]}}});
        hub.on_messages("github", &[register], 1, T);
        hub.keep_cursor("github", Some("repository".into()), "c1".into());
        let mut one = Request::new("github", "refresh", "interactive", 60_000);
        one.kind = Some("repository".into());
        one.external_ids = vec!["web".into()];
        read(&mut hub, one, "failed", T);
        assert_eq!(hub.failed_read("github", "repository"), None);
        let r = hub.freshness_request("github", "repository", 60, "1m", T);
        let r = r.unwrap();
        assert_eq!((r.command, r.since.as_deref()), ("refresh", Some("c1")));
        read(&mut hub, r, "failed", T);
        assert!(hub.failed_read("github", "repository").is_some());
        assert!(
            hub.freshness_request("github", "team", 60, "1m", T)
                .is_none()
        );
    }
}
