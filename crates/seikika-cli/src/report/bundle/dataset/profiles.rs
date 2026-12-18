//! Public dataset part formats. The manifest supplies the source and the
//! profile. Bind the resulting inputs to the local portal before any use.

use super::strict;
use seikika_store::{NativeValue, Record};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

const INVALID: &str = "invalid dataset part";

// A zero-byte stream carries zero rows. Malformed lines cannot silently
// turn a partial fetch into a successful read. Never log private payloads.
fn lines<T>(bytes: &[u8], parse: impl Fn(Value) -> Result<T, String>) -> Result<Vec<T>, String> {
    std::str::from_utf8(bytes)
        .map_err(|_| "dataset part must be UTF-8")?
        .lines()
        .enumerate()
        .map(|(index, line)| {
            strict(line.as_bytes())
                .and_then(&parse)
                .map_err(|_| format!("invalid dataset row {}", index + 1))
        })
        .collect()
}

fn stream<'a, T: PartialEq + 'a>(
    rows: impl Iterator<Item = &'a T>,
    encode: impl Fn(&T) -> Value,
    decode: impl Fn(&T, Value) -> Result<T, String>,
) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    for row in rows {
        let start = bytes.len();
        serde_json::to_writer(&mut bytes, &encode(row)).map_err(|_| INVALID)?;
        // A store can contain deeper or more precise inputs than this
        // profile supports. Never emit a part the reader cannot reproduce.
        if decode(row, strict(&bytes[start..])?)? != *row {
            return Err("lossy dataset row".into());
        }
        bytes.push(b'\n');
    }
    Ok(bytes)
}

/// Encodes one connector’s records as NDJSON in input order.
pub(super) fn records(rows: &[&Record]) -> Result<Vec<u8>, String> {
    stream(
        rows.iter().copied(),
        |row| {
            let mut entry = json!({"type":"record","kind":row.kind,"externalId":row.external_id,
            "data":row.data});
            if let Some(at) = &row.observed_at {
                entry["observed_at"] = json!(at);
            }
            entry
        },
        |row, value| record(&row.connector, value),
    )
}

/// Reads record messages for the single source named by the manifest.
pub(super) fn read_records(source: &str, bytes: &[u8]) -> Result<Vec<Record>, String> {
    lines(bytes, |row| record(source, row))
}

fn record(source: &str, mut row: Value) -> Result<Record, String> {
    // The live connector envelope also permits control and tracking
    // metadata. A dataset carries only the stored record fields.
    let at = row.get("observed_at");
    if row["type"] != "record"
        || row
            .as_object()
            .is_none_or(|obj| obj.len() != 4 + usize::from(at.is_some()))
        || at.is_some_and(|v| v.as_str().is_none_or(|s| !s.ends_with('Z')))
        || !seikika_model::schema::connector_messages().is_valid(&row)
    {
        return Err(INVALID.into());
    }
    Ok(Record {
        connector: source.into(),
        kind: row["kind"].as_str().ok_or(INVALID)?.into(),
        external_id: row["externalId"].as_str().ok_or(INVALID)?.into(),
        observed_at: at.and_then(Value::as_str).map(str::to_owned),
        data: row["data"].take(),
    })
}

/// Encodes native values with their original revisions and authorship.
pub(super) fn native(rows: &[NativeValue]) -> Result<Vec<u8>, String> {
    stream(
        rows.iter(),
        |row| {
            json!({"entity":row.entity,"field":row.field,"value":row.value,"revision":row.revision,
            "author":row.author,"at":row.at,"reason":row.reason})
        },
        |_, value| native_value(value),
    )
}

/// Reads native values without assigning new revisions.
pub(super) fn read_native(bytes: &[u8]) -> Result<Vec<NativeValue>, String> {
    lines(bytes, native_value)
}

fn native_value(mut row: Value) -> Result<NativeValue, String> {
    // Store deserialization can supply defaults for legacy values.
    // Requiring every key preserves the distinction between absent and null.
    const KEYS: [&str; 7] = [
        "entity", "field", "value", "revision", "author", "at", "reason",
    ];
    let object = row.as_object().ok_or(INVALID)?;
    if object.len() != KEYS.len() || !KEYS.iter().all(|key| object.contains_key(*key)) {
        return Err(INVALID.into());
    }
    // Keep arbitrary JSON literal even when a field name happens to
    // match a private marker understood by serde_json.
    let payload = row["value"].take();
    let mut native: NativeValue = serde_json::from_value(row).map_err(|_| INVALID)?;
    native.value = payload;
    Ok(native)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Reviews {
    documents: Vec<Document>,
    quote_problems: BTreeMap<String, Vec<String>>,
    qualified_assessors: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Document {
    path: String,
    document: Map<String, Value>,
}

/// Exports review documents, quote checks and calibration results.
pub(super) fn assessments(value: &Value) -> Result<Vec<u8>, String> {
    let files: Vec<(String, Map<String, Value>)> =
        Deserialize::deserialize(&value["files"]).map_err(|_| INVALID)?;
    let reviews = Reviews {
        documents: files
            .into_iter()
            .map(|(path, document)| Document { path, document })
            .collect(),
        quote_problems: Deserialize::deserialize(&value["quotes"]).map_err(|_| INVALID)?,
        qualified_assessors: Deserialize::deserialize(&value["qualified"]).map_err(|_| INVALID)?,
    };
    let bytes = serde_json::to_vec(&reviews).map_err(|_| INVALID)?;
    drop(reviews);
    if read_assessments(&bytes)? != *value {
        return Err("lossy dataset assessment conversion".into());
    }
    Ok(bytes)
}

// Serde accepts positional arrays for structs. Require named fields in
// portable JSON, even when an array would decode to the same values.
fn named_entries(raw: &Value, field: &str) -> Result<(), String> {
    if !raw[field]
        .as_array()
        .is_some_and(|rows| rows.iter().all(Value::is_object))
    {
        return Err(INVALID.into());
    }
    Ok(())
}

// Existing review and publication readers decode embedded values via
// serde_json. Refuse inputs that could turn a literal field into raw JSON.
fn check_embedded(value: &Value) -> Result<(), String> {
    match value {
        Value::Object(map) => {
            if map.contains_key("$serde_json::private::RawValue") {
                return Err("ambiguous embedded JSON field".into());
            }
            map.values().try_for_each(check_embedded)
        }
        Value::Array(items) => items.iter().try_for_each(check_embedded),
        _ => Ok(()),
    }
}

/// Reads reviews for later validation against the local portal.
pub(super) fn read_assessments(bytes: &[u8]) -> Result<Value, String> {
    let raw = strict(bytes)?;
    named_entries(&raw, "documents")?;
    check_embedded(&raw["documents"])?;
    let reviews: Reviews = serde_json::from_value(raw).map_err(|_| INVALID)?;
    let mut paths = BTreeSet::new();
    let mut files = Vec::with_capacity(reviews.documents.len());
    for entry in reviews.documents {
        // Package reviews share a definition path across rubrics. The
        // grant and (entity, rubric) checks run during portal binding.
        if entry.path.is_empty()
            || (!entry.path.starts_with("package:") && !paths.insert(entry.path.clone()))
        {
            return Err("empty or duplicate assessment path".into());
        }
        files.push((entry.path, entry.document));
    }
    for ids in reviews.qualified_assessors.values() {
        if ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
            return Err("duplicate qualified assessor".into());
        }
    }
    Ok(
        json!({"files":files,"quotes":reviews.quote_problems,"qualified":reviews.qualified_assessors}),
    )
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Publications {
    reports: Vec<Receipt>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Receipt {
    source: String,
    binding: String,
    transport_sha256: String,
    // Preserve the exact normalized JSON bytes covered by reportSha256.
    report: String,
    report_sha256: String,
    accepted_at: u64,
    confirmed_at: u64,
    commit: Option<String>,
    resets: u64,
    token_expires: Option<String>,
}

/// Exports public child receipts with exact embedded report bytes.
pub(super) fn publications(value: &Value) -> Result<Vec<u8>, String> {
    let mut reports = Vec::new();
    for (source, frozen) in value.as_object().ok_or(INVALID)? {
        let receipt = Receipt {
            source: source.clone(),
            binding: frozen["binding"].as_str().ok_or(INVALID)?.into(),
            transport_sha256: frozen["digest"].as_str().ok_or(INVALID)?.into(),
            report: frozen["report"].as_str().ok_or(INVALID)?.into(),
            report_sha256: frozen["reportSha256"].as_str().ok_or(INVALID)?.into(),
            accepted_at: frozen["acceptedAt"].as_u64().ok_or(INVALID)?,
            confirmed_at: frozen["confirmedAt"].as_u64().ok_or(INVALID)?,
            commit: Deserialize::deserialize(&frozen["commit"]).map_err(|_| INVALID)?,
            resets: frozen["resets"].as_u64().ok_or(INVALID)?,
            token_expires: Deserialize::deserialize(&frozen["tokenExpires"])
                .map_err(|_| INVALID)?,
        };
        reports.push(receipt);
    }
    let bytes = serde_json::to_vec(&Publications { reports }).map_err(|_| INVALID)?;
    if read_publications(&bytes)? != *value {
        return Err("lossy dataset publication conversion".into());
    }
    Ok(bytes)
}

fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

impl Receipt {
    fn frozen(&self) -> Result<Value, String> {
        if !digest(&self.binding)
            || !digest(&self.transport_sha256)
            || self.report.len() > 16 * 1024 * 1024
            || crate::install::hex(self.report.as_bytes()) != self.report_sha256
        {
            return Err("invalid dataset report receipt".into());
        }
        let report = strict(self.report.as_bytes())?;
        check_embedded(&report)?;
        if !report.is_object() {
            return Err("expected a report object".into());
        }
        Ok(
            json!({"binding":self.binding,"digest":self.transport_sha256,"report":self.report,
            "reportSha256":self.report_sha256,"acceptedAt":self.accepted_at,
            "confirmedAt":self.confirmed_at,"commit":self.commit,"resets":self.resets,
            "tokenExpires":self.token_expires}),
        )
    }
}

/// Checks receipt structure before local audience, binding and clock checks.
pub(super) fn read_publications(bytes: &[u8]) -> Result<Value, String> {
    let raw = strict(bytes)?;
    named_entries(&raw, "reports")?;
    for row in raw["reports"].as_array().ok_or(INVALID)? {
        if row.get("commit").is_none() || row.get("tokenExpires").is_none() {
            return Err("missing dataset report metadata".into());
        }
    }
    let publications: Publications = serde_json::from_value(raw).map_err(|_| INVALID)?;
    let mut frozen = Map::new();
    for row in publications.reports {
        let receipt = row.frozen()?;
        if row.source.is_empty() || frozen.insert(row.source, receipt).is_some() {
            return Err("empty or duplicate report source".into());
        }
    }
    Ok(Value::Object(frozen))
}
