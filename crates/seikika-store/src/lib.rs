//! Seikika's storage layer (docs/v1-spec.md §6.1, §8). The [`Store`] trait exposes raw connector
//! records and native values through a consistent [`InputSnapshot`]. [`MemStore`] and the NDJSON
//! fixture loader support local development and tests. [`PgStore`] persists inputs, published
//! snapshots and authorization tuples, personal access tokens, action runs, spent confirmation
//! tokens, [`notifications`], the history of scorecard results and the [`audit`] log.

pub mod audit;
#[cfg(feature = "postgres")]
pub mod control;
#[cfg(feature = "exec")]
pub mod exec;
#[cfg(feature = "postgres")]
pub mod history;
pub mod notifications;
#[cfg(feature = "postgres")]
pub mod pg;
pub mod schema_contract;

#[cfg(feature = "exec")]
pub use exec::ExecStore;

#[cfg(feature = "postgres")]
pub use pg::{
    Installation, PgStore, Publication, PublicationHead, Revocation, StoredToken, TokenGrant,
    create_missing_database,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// The latest version of one raw record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub connector: String,
    pub kind: String,
    pub external_id: String,
    pub data: Value,
    /// When the connector observed `data`, from the message envelope's `observed_at` (RFC 3339).
    /// Kept out of `data` so that re-reading an unchanged source yields identical data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at: Option<String>,
}

/// The record kind that holds what a connector remembers at the portal between two starts. It is
/// the connector's alone: no manifest declares it, and [`Store::snapshot`] leaves it out.
pub const MEMORY_KIND: &str = "connector-memory";

/// What to read back of the records a connector stored.
#[derive(Debug, Clone, Copy)]
pub struct OwnRecords<'a> {
    pub connector: &'a str,
    pub kind: &'a str,
    /// Only records stored after this input version.
    pub since: u64,
    /// Only records whose external id sorts after this one: where the page before ended.
    pub after: &'a str,
}

/// One record as its connector stored it, and the input version that did.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnRecord {
    pub external_id: String,
    pub version: u64,
    pub data: Value,
}

/// How many records one page of [`Store::own_records`] holds.
pub const OWN_PAGE: usize = 1000;
/// About how many bytes of records one page of [`Store::own_records`] holds.
pub const OWN_PAGE_BYTES: usize = 8 << 20;

/// One native value revision (a field whose source of truth is Seikika, D13).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeValue {
    pub entity: String,
    pub field: String,
    pub value: Value,
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub at: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
}

/// A consistent read of every input. Records are ordered by (connector, kind, external id) and
/// native values by (entity, field), so the pipeline's output never depends on arrival order (P1).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputSnapshot {
    pub version: u64,
    pub records: Vec<Record>,
    pub native: Vec<NativeValue>,
}

/// A storage operation failed, conflicted with a revision, or found invalid input.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{0}")]
    Io(String),
    /// The database cannot take this now, and may later: it is unreachable, full, read-only or
    /// busy.
    #[error("{0}")]
    Unavailable(String),
    #[error("conflict: {0}")]
    Conflict(String),
    /// A record is no longer at the version its message names in `if_version`. Nothing of the batch
    /// was stored.
    #[error("{0}")]
    Changed(String),
    #[error("{file}:{line}: {message}")]
    Message {
        file: String,
        line: usize,
        message: String,
    },
}

/// The inputs contract (docs/v1-spec.md §7.1): MemStore for tests and `seikika dev`, PgStore in
/// production.
#[async_trait::async_trait]
pub trait Store: Send + Sync {
    /// Apply one batch of connector messages atomically; returns the new input version.
    async fn ingest(&self, connector: &str, batch: &[Value]) -> Result<u64, StoreError>;
    /// Write native values atomically. A revision of zero requests the next revision. A nonzero
    /// revision must match the next revision or the batch returns a conflict.
    async fn put_native(&self, values: Vec<NativeValue>) -> Result<u64, StoreError>;
    /// The latest committed input version.
    async fn input_version(&self) -> Result<u64, StoreError>;
    /// A consistent read of all inputs.
    async fn snapshot(&self) -> Result<InputSnapshot, StoreError>;
    /// A page of the records a connector stored itself, by external id. The next page starts after
    /// the last one, and an empty page is the end.
    async fn own_records(&self, _query: OwnRecords<'_>) -> Result<Vec<OwnRecord>, StoreError> {
        Err(StoreError::Io(
            "this store does not give a connector its records back".into(),
        ))
    }
    /// Whether [`Self::own_records`] works and [`Self::ingest`] honours `if_version`.
    fn keeps_memory(&self) -> bool {
        false
    }
    /// What this store's input versions count from. Versions compare only within one epoch: a
    /// store that starts again empty, or a database restored as a new one, has a new epoch, so a
    /// reader can tell a reset from a rollback.
    async fn epoch(&self) -> Result<String, StoreError> {
        Ok(process_epoch().to_owned())
    }
    /// Where the inputs live: `memory`, `postgres` or `exec`, shown in publications.
    fn kind(&self) -> &'static str {
        "memory"
    }
}

/// Refuses a message whose record is no longer at the version it names.
pub(crate) fn unchanged(id: &str, expected: u64, found: u64) -> Result<(), StoreError> {
    if expected == found {
        return Ok(());
    }
    Err(StoreError::Changed(format!(
        "{id} is at version {found}, not {expected}: read it again"
    )))
}

/// An epoch for stores that live as long as this process.
pub fn process_epoch() -> &'static str {
    static EPOCH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    EPOCH.get_or_init(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        format!("process-{:x}-{nanos:x}", std::process::id())
    })
}

/// The oldest observation still in effect: the earliest `observed_at` among current records, as
/// written (RFC 3339 in UTC). Data is at least as fresh as this. `None` when no record has one.
pub fn oldest_observation(inputs: &InputSnapshot) -> Option<String> {
    inputs
        .records
        .iter()
        .filter_map(|r| r.observed_at.as_deref())
        .filter(|t| t.ends_with('Z') && t.len() >= 20)
        .min()
        .map(str::to_owned)
}

/// `MemStore` behind a lock, as a [`Store`].
#[derive(Debug, Default)]
pub struct SharedMem(pub std::sync::Mutex<MemStore>);

#[async_trait::async_trait]
impl Store for SharedMem {
    async fn ingest(&self, connector: &str, batch: &[Value]) -> Result<u64, StoreError> {
        let mut store = self.0.lock().unwrap();
        for m in batch {
            let field = |k: &str| m[k].as_str().unwrap_or_default().to_owned();
            let Some(expected) = m["if_version"].as_u64() else {
                continue;
            };
            let key = (connector.to_owned(), field("kind"), field("externalId"));
            let found = store.records.get(&key).map_or(0, |r| r.version);
            unchanged(&key.2, expected, found)?;
        }
        Ok(store.ingest(connector, batch))
    }
    async fn own_records(&self, query: OwnRecords<'_>) -> Result<Vec<OwnRecord>, StoreError> {
        Ok(self.0.lock().unwrap().own_records(query))
    }
    fn keeps_memory(&self) -> bool {
        true
    }
    async fn put_native(&self, values: Vec<NativeValue>) -> Result<u64, StoreError> {
        self.0.lock().unwrap().write_native(values)
    }
    async fn input_version(&self) -> Result<u64, StoreError> {
        Ok(self.0.lock().unwrap().version)
    }
    async fn snapshot(&self) -> Result<InputSnapshot, StoreError> {
        Ok(self.0.lock().unwrap().snapshot())
    }
}

/// A record as [`MemStore`] holds it.
#[derive(Debug, Clone)]
struct Held {
    data: Value,
    observed_at: Option<String>,
    version: u64,
}

/// In-memory inputs: the test and `seikika dev` store.
#[derive(Debug, Clone, Default)]
pub struct MemStore {
    version: u64,
    records: BTreeMap<(String, String, String), Held>,
    native: BTreeMap<(String, String), NativeValue>,
}

impl MemStore {
    /// Create an empty in-memory input store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply connector messages from `connector` as one batch. `record` upserts, `delete` removes;
    /// other message types (register, ack, complete, …) carry no input data and are ignored here.
    pub fn ingest(&mut self, connector: &str, batch: &[Value]) -> u64 {
        self.version += 1;
        for msg in batch {
            let field = |k: &str| {
                msg.get(k)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            let key = (connector.to_owned(), field("kind"), field("externalId"));
            match msg.get("type").and_then(Value::as_str) {
                Some("record") => {
                    let observed_at = msg
                        .get("observed_at")
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                    let data = msg.get("data").cloned().unwrap_or(Value::Null);
                    let version = self.version;
                    self.records.insert(
                        key,
                        Held {
                            data,
                            observed_at,
                            version,
                        },
                    );
                }
                Some("delete") => {
                    self.records.remove(&key);
                }
                _ => {}
            }
        }
        self.version
    }

    fn own_records(&self, query: OwnRecords<'_>) -> Vec<OwnRecord> {
        let (connector, kind) = (query.connector.to_owned(), query.kind.to_owned());
        let after = (connector.clone(), kind.clone(), query.after.to_owned());
        let mut size = 0;
        self.records
            .range((std::ops::Bound::Excluded(after), std::ops::Bound::Unbounded))
            .take_while(|((c, k, _), _)| *c == connector && *k == kind)
            .filter(|(_, held)| held.version > query.since)
            .take(OWN_PAGE)
            .take_while(|(_, held)| {
                let room = size < OWN_PAGE_BYTES;
                size += held.data.to_string().len();
                room
            })
            .map(|((_, _, id), held)| OwnRecord {
                external_id: id.clone(),
                version: held.version,
                data: held.data.clone(),
            })
            .collect()
    }

    /// Write native values; for one (entity, field) the highest revision wins, ties go to the later write.
    pub fn put_native(&mut self, values: impl IntoIterator<Item = NativeValue>) -> u64 {
        for v in values {
            let key = (v.entity.clone(), v.field.clone());
            match self.native.get(&key) {
                Some(old) if old.revision > v.revision => {}
                _ => {
                    self.native.insert(key, v);
                }
            }
        }
        self.version += 1;
        self.version
    }

    /// Apply runtime writes according to the Store contract, using a staging map so a conflict
    /// leaves both the stored values and the input version intact.
    fn write_native(&mut self, values: Vec<NativeValue>) -> Result<u64, StoreError> {
        let mut pending = BTreeMap::<_, NativeValue>::new();
        for mut value in values {
            let key = (value.entity.clone(), value.field.clone());
            let current = pending.get(&key).or_else(|| self.native.get(&key));
            let next = current.map_or(0, |previous| previous.revision);
            let next = next.checked_add(1).ok_or_else(|| {
                StoreError::Conflict(format!("{}.{}: revision exhausted", key.0, key.1))
            })?;
            if value.revision != 0 && value.revision != next {
                return Err(StoreError::Conflict(format!(
                    "{}.{}: expected revision {next}, got {}",
                    key.0, key.1, value.revision
                )));
            }
            value.revision = next;
            pending.insert(key, value);
        }
        self.native.extend(pending);
        self.version += 1;
        Ok(self.version)
    }

    /// Read all current inputs at their committed watermark.
    pub fn snapshot(&self) -> InputSnapshot {
        InputSnapshot {
            version: self.version,
            records: self
                .records
                .iter()
                .filter(|((_, kind, _), _)| kind != MEMORY_KIND)
                .map(|((c, k, id), held)| Record {
                    connector: c.clone(),
                    kind: k.clone(),
                    external_id: id.clone(),
                    data: held.data.clone(),
                    observed_at: held.observed_at.clone(),
                })
                .collect(),
            native: self.native.values().cloned().collect(),
        }
    }
}

/// Message batches per connector, in file order.
pub type Batches = Vec<(String, Vec<Value>)>;

/// Read `fixtures/<connector>.ndjson` files (connector = file stem) and `fixtures/native.json`.
pub fn read_fixtures(root: &Path) -> Result<(Batches, Vec<NativeValue>), StoreError> {
    let dir = root.join("fixtures");
    let mut batches = Vec::new();
    let mut native = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok((batches, native));
    };
    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let text =
            std::fs::read_to_string(&path).map_err(|e| StoreError::Io(format!("{name}: {e}")))?;
        if name.ends_with(".ndjson") {
            let connector = name.trim_end_matches(".ndjson").to_owned();
            let mut batch = Vec::new();
            for (i, line) in text.lines().enumerate() {
                if line.trim().is_empty() {
                    continue;
                }
                batch.push(serde_json::from_str(line).map_err(|e| StoreError::Message {
                    file: format!("fixtures/{name}"),
                    line: i + 1,
                    message: e.to_string(),
                })?);
            }
            batches.push((connector, batch));
        } else if name == "native.json" {
            native = serde_json::from_str(&text).map_err(|e| StoreError::Message {
                file: "fixtures/native.json".into(),
                line: 0,
                message: e.to_string(),
            })?;
        }
    }
    Ok((batches, native))
}

/// A `MemStore` loaded with a portal's fixtures.
pub fn load_fixtures(root: &Path) -> Result<MemStore, StoreError> {
    let (batches, native) = read_fixtures(root)?;
    let mut store = MemStore::new();
    for (connector, batch) in batches {
        store.ingest(&connector, &batch);
    }
    if !native.is_empty() {
        store.put_native(native);
    }
    Ok(store)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn snapshot_is_ordered_and_deletes_apply() {
        let mut s = MemStore::new();
        s.ingest(
            "b",
            &[json!({"type": "record", "kind": "k", "externalId": "2", "data": {"v": 2}})],
        );
        s.ingest(
            "a",
            &[
                json!({"type": "record", "kind": "k", "externalId": "9", "data": {}}),
                json!({"type": "record", "kind": "k", "externalId": "1", "data": {}}),
                json!({"type": "delete", "kind": "k", "externalId": "9"}),
            ],
        );
        let snap = s.snapshot();
        let ids: Vec<_> = snap
            .records
            .iter()
            .map(|r| (r.connector.as_str(), r.external_id.as_str()))
            .collect();
        assert_eq!(ids, vec![("a", "1"), ("b", "2")]);
        assert_eq!(snap.version, 2);
    }

    fn native(field: &str, value: i64, revision: u64) -> NativeValue {
        serde_json::from_value(
            json!({"entity": "e", "field": field, "value": value, "revision": revision}),
        )
        .expect("a native value")
    }

    #[test]
    fn the_highest_native_revision_wins_and_ties_go_to_the_later_write() {
        let mut s = MemStore::new();
        s.put_native([native("a", 1, 2), native("b", 1, 1)]);
        s.put_native([native("a", 9, 1), native("b", 2, 1)]);
        let snap = s.snapshot();
        let got: Vec<_> = snap
            .native
            .iter()
            .map(|v| (v.field.as_str(), v.value.clone()))
            .collect();
        assert_eq!(got, vec![("a", json!(1)), ("b", json!(2))]);
    }

    #[test]
    fn runtime_native_writes_assign_revisions_and_reject_conflicts_atomically() {
        let mut store = MemStore::new();
        assert_eq!(
            store
                .write_native(vec![native("a", 10, 0), native("a", 20, 2)])
                .unwrap(),
            1
        );
        let snapshot = store.snapshot();
        assert_eq!(snapshot.native[0].revision, 2);
        assert_eq!(snapshot.native[0].value, json!(20));

        let conflict = store.write_native(vec![native("b", 30, 0), native("a", 40, 2)]);
        assert!(matches!(conflict, Err(StoreError::Conflict(_))));
        assert_eq!(store.snapshot(), snapshot);
    }

    #[test]
    fn fixtures_load_per_connector_and_bad_lines_name_their_place() {
        let root = std::env::temp_dir().join(format!("seikika-store-{}", std::process::id()));
        let dir = root.join("fixtures");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("git.ndjson"),
            "{\"type\": \"record\", \"kind\": \"k\", \"externalId\": \"1\", \"data\": {}}\n\n",
        )
        .unwrap();
        let store = load_fixtures(&root).unwrap();
        assert_eq!(store.snapshot().records[0].connector, "git");
        std::fs::write(dir.join("bad.ndjson"), "{}\nnot json\n").unwrap();
        let err = read_fixtures(&root).unwrap_err().to_string();
        assert!(err.starts_with("fixtures/bad.ndjson:2:"), "{err}");
        let _ = std::fs::remove_dir_all(&root);
        assert!(read_fixtures(&root).unwrap().0.is_empty());
    }
}
