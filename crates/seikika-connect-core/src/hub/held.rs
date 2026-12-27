//! Removals that a finished full read left waiting for an administrator
//! ([`crate::reconcile`]).

use super::HubCore;
use serde::{Deserialize, Serialize};

/// The records of one kind that its last full read did not report and that were kept all the same.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeldRemoval {
    /// Records the read did not report.
    pub missing: usize,
    /// Records that were stored, with the ones the read added.
    pub existing: usize,
    /// Why they were kept.
    pub reason: String,
    /// Whether an administrator can accept it. A read that hid an id proves nothing.
    pub acceptable: bool,
    /// When the read ended, in Unix milliseconds.
    pub at_ms: u64,
}

impl HubCore {
    /// The removal that the last full read of `kind` left waiting.
    pub fn held_removal(&self, connector: &str, kind: &str) -> Option<&HeldRemoval> {
        self.held.get(&(connector.to_owned(), kind.to_owned()))
    }

    /// Keep what a finished full read of `kind` held, or `None` when it held nothing.
    pub fn note_removal(&mut self, connector: &str, kind: &str, held: Option<HeldRemoval>) {
        let key = (connector.to_owned(), kind.to_owned());
        match held {
            Some(held) => self.held.insert(key, held),
            None => self.held.remove(&key),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::super::Request;
    use super::*;
    use serde_json::json;

    const T: u64 = 1_800_000_000_000;

    #[test]
    fn an_accepted_removal_belongs_to_one_read_and_moves_with_the_state() {
        let mut hub = HubCore::new();
        let register = json!({"type": "register", "connector": "files", "version": "1",
            "instance": "i", "capabilities": {"resync": ["service"]}});
        hub.on_messages("files", &[register], 1, T);
        let request = |accepted_removals| Request {
            kinds: vec!["service".into()],
            accepted_removals,
            ..Request::new("files", "resync", "interactive", 60_000)
        };
        let plain = hub.enqueue(request(0), T);
        let accepted = hub.enqueue(request(9), T);
        assert_ne!(
            plain, accepted,
            "a read already queued does not take it over"
        );

        // A leader that takes over reads the command and what was held from their documents.
        let held = HeldRemoval {
            missing: 9,
            existing: 10,
            reason: "too many".into(),
            acceptable: true,
            at_ms: T,
        };
        hub.note_removal("files", "service", Some(held.clone()));
        let mut next = HubCore::new();
        next.load_connector("files", hub.connector_document("files"));
        for id in [&plain, &accepted] {
            let stored = serde_json::to_string(&hub.command_document(id).unwrap()).unwrap();
            next.load_command(serde_json::from_str(&stored).unwrap());
        }
        assert_eq!(next.held_removal("files", "service"), Some(&held));
        let mut allowed = vec![];
        for _ in 0..2 {
            let sent = next.dispatch("files", T);
            let id = &sent[0]["command_id"];
            let frames = [
                json!({"type": "snapshot_complete", "command_id": id, "kind": "service"}),
                json!({"type": "complete", "command_id": id, "status": "succeeded"}),
            ];
            let closed = next.on_messages("files", &frames, 2, T);
            allowed.push(closed[0].accepted_removals);
        }
        allowed.sort_unstable();
        assert_eq!(allowed, [0, 9]);
        next.note_removal("files", "service", None);
        assert_eq!(next.held_removal("files", "service"), None);
    }
}
