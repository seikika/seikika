//! Admit a complete, externally measured snapshot before exposing any connector rows.
//!
//! The consumer owns the source definition, producer permissions, expected roster and
//! digest pins. An untrusted payload cannot nominate itself for admission. Load from
//! a directory with [`Source::read`] or supply a transport with [`Source::admit`].

use crate::hub::{parse_rfc3339, rfc3339};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Component, Path};

const MAX_BYTES: usize = 32 * 1024 * 1024;

/// One connector's required snapshot, including the identities of every expected shard.
///
/// Deserialize from a trusted plan. A content pin proves integrity against that plan.
/// The caller is responsible for authenticating the plan and choosing an authorized scope.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    /// Component path in the local tree, with `.` for the root.
    pub component: String,
    /// Destination instance in the receiving portal.
    pub connector: String,
    /// Immutable subject or source window selected by the consumer.
    pub subject: String,
    task: String,
    max_age_seconds: u64,
    expected: BTreeMap<String, Vec<String>>,
    parts: Vec<Part>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Part {
    path: String,
    sha256: String,
    producer: String,
    attempt: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Receipt {
    format: String,
    subject: String,
    task: String,
    producer: String,
    attempt: String,
    observed_at: String,
    status: String,
    records: Option<Vec<Value>>,
    sarif: Option<Sarif>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sarif {
    kind: String,
    evaluated: Vec<String>,
    report: Value,
}

/// SHA-256 of the exact bytes, in the lower-case hexadecimal form used by evidence plans.
pub fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn fresh(at: &str, now: u64, max_age: u64) -> Result<(), String> {
    let time = parse_rfc3339(at)
        .filter(|s| rfc3339(*s) == at)
        .ok_or("invalid evidence observation time")?;
    if time > now || now - time > max_age {
        return Err("stale or future evidence".into());
    }
    Ok(())
}

impl Source {
    /// The record kinds for which the source must supply complete snapshots.
    pub fn kinds(&self) -> impl Iterator<Item = &str> {
        self.expected.keys().map(String::as_str)
    }

    /// Check a staged source against the receiving manifest before starting its reader.
    ///
    /// # Errors
    ///
    /// Returns an error for a different connector, incompatible kinds or an invalid roster.
    pub fn validate_binding(&self, connector: &str, kinds: &[String]) -> Result<(), String> {
        if self.connector != connector {
            return Err("evidence source targets a different connector".into());
        }
        self.roster(kinds).map(|_| ())
    }

    /// Read regular files directly inside a trusted staging directory. No links or traversal.
    /// Pass the receiving connector's declared kinds and the current Unix time in seconds.
    ///
    /// # Errors
    ///
    /// Fails on invalid filenames, unreadable files or any error from [`Self::admit`].
    pub fn read(&self, directory: &Path, kinds: &[String], now: u64) -> Result<Vec<Value>, String> {
        self.admit(kinds, now, |key| {
            let mut components = Path::new(key).components();
            if !matches!(components.next(), Some(Component::Normal(_)))
                || components.next().is_some()
                || key.contains(['/', '\\', ':'])
            {
                return Err("expected a single evidence filename".into());
            }
            let path = directory.join(key);
            let meta = path.symlink_metadata().map_err(|e| format!("{key}: {e}"))?;
            if !meta.is_file() || meta.len() > MAX_BYTES as u64 {
                return Err(format!("{key}: expected a bounded regular evidence file"));
            }
            let mut bytes = Vec::new();
            std::fs::File::open(path)
                .and_then(|f| f.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
                .map_err(|e| format!("{key}: {e}"))?;
            Ok(bytes)
        })
    }

    /// Validate all pinned artifacts as one snapshot, in any storage system.
    ///
    /// `fetch` receives only keys from the trusted plan. Enforce authorization and a
    /// response size limit there. The combined input limit is 32 MiB. Returns records
    /// sorted by kind and external ID, with their original observation times.
    ///
    /// # Errors
    ///
    /// Rejects incomplete, duplicate, stale, incorrectly scoped or malformed snapshots.
    /// Propagates storage errors without returning a partial result.
    pub fn admit(
        &self,
        kinds: &[String],
        now: u64,
        mut fetch: impl FnMut(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Vec<Value>, String> {
        let roster = self.roster(kinds)?;
        let mut rows = BTreeMap::new();
        let mut remaining = MAX_BYTES;
        let mut attempts = BTreeSet::new();
        for part in &self.parts {
            if part.producer.trim().is_empty()
                || part.attempt.trim().is_empty()
                || !attempts.insert((&part.producer, &part.attempt))
            {
                return Err("missing or duplicate producer attempt".into());
            }
            let bytes = fetch(&part.path)?;
            remaining = remaining
                .checked_sub(bytes.len())
                .ok_or("evidence exceeds 32 MiB")?;
            let receipt = self.decode(part, &bytes, now)?;
            let at = receipt.observed_at;
            let records = match (receipt.records, receipt.sarif) {
                (Some(records), None) => records,
                (None, Some(sarif)) => sarif.project()?,
                _ => return Err("expected exactly one evidence payload".into()),
            };
            for mut row in records {
                let key = checked_record(&mut row, &at, now, self.max_age_seconds)?;
                if !roster.contains(&key) || rows.insert(key, row).is_some() {
                    return Err("unexpected or duplicate subject in evidence roster".into());
                }
            }
        }
        if roster.len() != rows.len() {
            return Err(format!(
                "incomplete evidence roster: {} of {} subjects",
                rows.len(),
                roster.len()
            ));
        }
        Ok(rows.into_values().collect())
    }

    /// Prepare one connector-opened full resync for [`crate::sdk::push_numbered`].
    ///
    /// Pass the authenticated portal's welcome and the kinds authorized for this
    /// connector. Validate every shard before emitting any work. Persist this batch
    /// before delivery and retry the same command ID on an ambiguous response.
    ///
    /// # Errors
    ///
    /// Requires both `open` and `batch_sequence` in the welcome. Returns any admission
    /// error before constructing a deliverable batch.
    pub fn opened(
        &self,
        welcome: &Value,
        kinds: &[String],
        now: u64,
        fetch: impl FnMut(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Vec<Value>, String> {
        let names = kinds.iter().map(String::as_str).collect::<Vec<_>>();
        let identity = digest(&serde_json::to_vec(self).map_err(|e| e.to_string())?);
        let mut work = crate::sdk::Opened::resync(welcome, &names)
            .ok_or("portal did not negotiate connector-opened work")?
            .reason(&format!("evidence sha256:{identity}"));
        if !work.out().has("batch_sequence") {
            return Err("portal did not negotiate ordered batch delivery".into());
        }
        for row in self.admit(kinds, now, fetch)? {
            work.out().record_observed(
                row["kind"].as_str().ok_or("missing kind")?,
                row["externalId"].as_str().ok_or("missing ID")?,
                row["data"].clone(),
                row["observed_at"]
                    .as_str()
                    .and_then(parse_rfc3339)
                    .ok_or("missing time")?,
            );
        }
        for kind in names {
            work.out().snapshot_complete(kind);
        }
        Ok(work.finish(Ok(())))
    }

    fn roster(&self, kinds: &[String]) -> Result<BTreeSet<(String, String)>, String> {
        if self.parts.is_empty()
            || self.expected.is_empty()
            || self.max_age_seconds == 0
            || [&self.connector, &self.component, &self.task, &self.subject]
                .iter()
                .any(|s| s.trim().is_empty())
        {
            return Err("missing evidence scope, validity or parts".into());
        }
        if self.expected.len() != kinds.len()
            || self
                .expected
                .keys()
                .any(|k| k.trim().is_empty() || !kinds.contains(k))
        {
            return Err("evidence roster must cover exactly the declared kinds".into());
        }
        let mut roster = BTreeSet::new();
        for (kind, ids) in &self.expected {
            for id in ids {
                if !roster.insert((kind.clone(), id.clone())) {
                    return Err("duplicate expected subject in evidence roster".into());
                }
            }
        }
        Ok(roster)
    }

    fn decode(&self, part: &Part, bytes: &[u8], now: u64) -> Result<Receipt, String> {
        if digest(bytes) != part.sha256 {
            return Err("evidence digest mismatch".into());
        }
        let receipt: Receipt =
            serde_json::from_slice(bytes).map_err(|e| format!("invalid receipt: {e}"))?;
        if receipt.format != "seikika-evidence/v1" || receipt.status != "completed" {
            return Err("expected a completed seikika-evidence/v1 receipt".into());
        }
        if receipt.subject != self.subject
            || receipt.task != self.task
            || receipt.producer != part.producer
            || receipt.attempt != part.attempt
        {
            return Err("evidence subject, task, producer or attempt mismatch".into());
        }
        fresh(&receipt.observed_at, now, self.max_age_seconds)?;
        Ok(receipt)
    }
}

fn checked_record(
    row: &mut Value,
    at: &str,
    now: u64,
    max_age: u64,
) -> Result<(String, String), String> {
    if row["type"] != "record"
        || row.get("command_id").is_some()
        || !seikika_model::schema::connector_messages().is_valid(row)
    {
        return Err("invalid evidence record".into());
    }
    if let Some(observed) = row["observed_at"].as_str() {
        fresh(observed, now, max_age)?;
        if observed > at {
            return Err("record postdates its receipt".into());
        }
    } else {
        row["observed_at"] = json!(at);
    }
    Ok((
        row["kind"].as_str().unwrap_or_default().into(),
        row["externalId"].as_str().unwrap_or_default().into(),
    ))
}

impl Sarif {
    fn project(self) -> Result<Vec<Value>, String> {
        let mut findings = crate::sarif::staged(&self.report)?;
        let mut rows = Vec::new();
        for path in self.evaluated {
            if path.is_empty()
                || path.contains(['\\', ':'])
                || !Path::new(&path)
                    .components()
                    .all(|c| matches!(c, Component::Normal(_)))
            {
                return Err("invalid evaluated path".into());
            }
            let data = crate::sarif::record(
                &path,
                "",
                "sarif",
                findings.remove(&path).unwrap_or_default(),
            );
            rows.push(json!({"type":"record","kind":self.kind,"externalId":format!("{}:{path}",self.kind),"data":data}));
        }
        if findings.values().any(|v| !v.is_empty()) {
            return Err("SARIF findings outside evaluated roster".into());
        }
        Ok(rows)
    }
}
