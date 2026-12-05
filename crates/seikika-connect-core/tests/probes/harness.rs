//! A portal for probes: the hub plus a record store, applying batches as the server and the
//! browser sandbox do (validate, check `open`, quarantine, store, reconcile).

use seikika_connect_core::check;
use seikika_connect_core::hub::{HubCore, Request, Status};
use seikika_connect_core::reconcile::{self, Plan};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The probes' starting clock, in Unix milliseconds.
pub const T0: u64 = 1_800_000_000_000;

pub struct Portal {
    pub hub: HubCore,
    pub now: u64,
    pub connector: String,
    pub records: Vec<String>,
    pub store: BTreeMap<(String, String), Value>,
    pub version: u64,
    /// Deletes a reconcile held back, by kind.
    pub held: Vec<String>,
}

impl Portal {
    pub fn new(connector: &str, records: &[&str]) -> Self {
        Self {
            hub: HubCore::new(),
            now: T0,
            connector: connector.into(),
            records: records.iter().map(|r| (*r).to_owned()).collect(),
            store: BTreeMap::new(),
            version: 0,
            held: vec![],
        }
    }

    /// Applies one batch as an ingest endpoint does. Returns the `welcome` when the batch
    /// registered, or the 422 reason when it was rejected.
    pub fn send(&mut self, batch: Vec<Value>) -> Result<Option<Value>, String> {
        let parts = check::partition(batch, &self.records);
        if let Some(r) = parts.rejected.first() {
            let problems: Vec<String> = r.problems.iter().map(ToString::to_string).collect();
            return Err(format!("message {}: {}", r.index, problems.join("; ")));
        }
        for m in parts.accepted.iter().filter(|m| m["type"] == "open") {
            self.hub.check_open(&self.connector, m, self.now)?;
        }
        for q in &parts.quarantined {
            self.hub.quarantine(&self.connector, q);
        }
        let msgs = parts.accepted;
        if msgs
            .iter()
            .any(|m| matches!(m["type"].as_str(), Some("record" | "delete")))
        {
            self.version += 1;
            for m in &msgs {
                let key = (text(m, "kind"), text(m, "externalId"));
                match m["type"].as_str() {
                    Some("record") => {
                        self.store.insert(key, m["data"].clone());
                    }
                    Some("delete") => {
                        self.store.remove(&key);
                    }
                    _ => {}
                }
            }
        }
        let connector = self.connector.clone();
        for snap in self
            .hub
            .on_messages(&connector, &msgs, self.version, self.now)
        {
            let existing = self.ids(&snap.kind);
            match reconcile::plan(&existing, &snap.seen, snap.tainted) {
                Plan::Nothing => {}
                Plan::Delete { ids } => {
                    for id in ids {
                        self.store.remove(&(snap.kind.clone(), id));
                    }
                }
                Plan::Hold { .. } => self.held.push(snap.kind.clone()),
            }
        }
        let registered = msgs.iter().any(|m| m["type"] == "register");
        Ok(registered.then(|| self.hub.welcome(&connector, "probe")))
    }

    /// Sends `batch` and expects it to apply.
    pub fn ok(&mut self, batch: Vec<Value>) -> Option<Value> {
        self.send(batch).expect("the batch applies")
    }

    /// The commands the hub delivers now.
    pub fn deliver(&mut self) -> Vec<Value> {
        let connector = self.connector.clone();
        self.hub.dispatch(&connector, self.now)
    }

    pub fn enqueue(&mut self, r: Request) -> String {
        self.hub.enqueue(r, self.now)
    }

    /// Moves the clock on and lets the hub notice deadlines.
    pub fn advance(&mut self, ms: u64) {
        self.now += ms;
        self.hub.expire(self.now);
    }

    pub fn status(&self, id: &str) -> Status {
        self.hub
            .command(id)
            .expect("a known command")
            .status
            .clone()
    }

    /// The stored external ids of `kind`.
    pub fn ids(&self, kind: &str) -> Vec<String> {
        self.store
            .keys()
            .filter(|(k, _)| k == kind)
            .map(|(_, id)| id.clone())
            .collect()
    }

    /// A resync request for `kinds`.
    pub fn resync(&self, kinds: &[&str]) -> Request {
        let mut r = Request::new(&self.connector, "resync", "background", 600_000);
        r.kinds = kinds.iter().map(|k| (*k).to_owned()).collect();
        r
    }

    /// A refresh request for `ids` of `kind`.
    pub fn refresh(&self, kind: &str, ids: &[&str]) -> Request {
        let mut r = Request::new(&self.connector, "refresh", "interactive", 60_000);
        r.kind = Some(kind.into());
        r.external_ids = ids.iter().map(|i| (*i).to_owned()).collect();
        r
    }
}

pub fn text(m: &Value, k: &str) -> String {
    m[k].as_str().unwrap_or_default().to_owned()
}

/// A `register` for `connector` with these capabilities.
pub fn register(connector: &str, instance: &str, capabilities: Value) -> Value {
    json!({"type": "register", "connector": connector, "version": "0.1.0",
           "instance": instance, "capabilities": capabilities})
}

/// The `command_id` of a delivered command.
pub fn id(cmd: &Value) -> String {
    text(cmd, "command_id")
}

pub fn ack(id: &str) -> Value {
    json!({"type": "ack", "command_id": id})
}

pub fn record(id: &str, kind: &str, ext: &str, data: Value) -> Value {
    json!({"type": "record", "command_id": id, "kind": kind, "externalId": ext, "data": data})
}

pub fn done(id: &str, kind: &str) -> Value {
    json!({"type": "snapshot_complete", "command_id": id, "kind": kind})
}

pub fn complete(id: &str, status: &str) -> Value {
    json!({"type": "complete", "command_id": id, "status": status})
}

/// A `failed` completion that asks for a retry after `secs`.
pub fn retry(id: &str, code: &str, secs: u64) -> Value {
    json!({"type": "complete", "command_id": id, "status": "failed",
           "errors": [{"code": code, "message": "temporary", "retryable": true, "retry_after": secs}]})
}
