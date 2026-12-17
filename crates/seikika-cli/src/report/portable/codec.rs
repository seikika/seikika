//! Structural decoder for version 1 portable observations. The caller must
//! bind the original bytes to a trusted source, roster and freshness policy.

use serde::de::{DeserializeSeed, Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const MAX_INTEGER: u64 = (1 << 53) - 1;
const MAX_DEPTH: u8 = 48;
const INVALID: &str = "invalid observation packet";

/// One immutable measurement. Forward its original bytes to preserve identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Packet {
    pub(super) format: String,
    pub(super) requires: Vec<String>,
    #[serde(deserialize_with = "extensions")]
    pub(super) extensions: BTreeMap<String, Value>,
    pub(super) scope: String,
    pub(super) portal: String,
    pub(super) connector: String,
    pub(super) issuer: String,
    pub(super) id: String,
    pub(super) attempt: String,
    pub(super) state: State,
    pub(super) task: String,
    pub(super) artifact: String,
    pub(super) procedure: String,
    pub(super) observed: u64,
    pub(super) records: Vec<Record>,
}

/// The source's snapshot, observation window or effective input digest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct State {
    pub(super) scheme: String,
    pub(super) value: String,
}

/// Measured connector facts for a single subject.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Record {
    pub(super) kind: String,
    pub(super) external_id: String,
    pub(super) observed: u64,
    #[serde(deserialize_with = "literal")]
    pub(super) data: Value,
}

/// Read a complete JSON document with the version 1 numeric and nesting limits.
/// Callers bound the size and validate the document shape independently.
pub(super) fn strict(bytes: &[u8]) -> Result<Value, String> {
    let mut source = serde_json::Deserializer::from_slice(bytes);
    let raw = literal(&mut source).map_err(|_| "invalid observation JSON")?;
    source.end().map_err(|_| "trailing observation JSON")?;
    Ok(raw)
}

/// Reject unsupported semantics separately from corrupt input. Keep untrusted
/// packet contents and field names out of diagnostics.
pub(super) fn decode(bytes: &[u8]) -> Result<Packet, String> {
    if bytes.len() > 32 * 1024 * 1024 {
        return Err("observation packet exceeds 32 MiB".into());
    }
    let raw = strict(bytes).map_err(|_| INVALID)?;
    if raw["format"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(INVALID)?
        != "seikika.observations/1"
    {
        return Err("unsupported observation format".into());
    }
    // Serde also accepts positional arrays for structs. Only object notation
    // preserves the contract across independent implementations.
    let rows = raw["records"].as_array().ok_or(INVALID)?;
    if !raw["state"].is_object() || rows.is_empty() || !rows.iter().all(Value::is_object) {
        return Err(INVALID.into());
    }
    let packet: Packet = serde_json::from_value(raw).map_err(|_| INVALID)?;
    if !valid_header(&packet) || !valid_records(&packet) {
        return Err(INVALID.into());
    }
    if !packet.requires.is_empty() {
        return Err("unsupported required observation extension".into());
    }
    scheme(&packet.state.scheme)?;
    Ok(packet)
}

pub(super) fn scheme(value: &str) -> Result<(), String> {
    match value {
        "git" | "tree" | "sql" | "image" | "window" | "publication" => Ok(()),
        _ => Err("unsupported observation state scheme".into()),
    }
}

fn valid_header(p: &Packet) -> bool {
    let mut names = BTreeSet::new();
    let fields = [
        &p.scope,
        &p.portal,
        &p.connector,
        &p.issuer,
        &p.id,
        &p.attempt,
        &p.procedure,
        &p.state.scheme,
    ];
    fields
        .into_iter()
        .chain(p.extensions.keys())
        .all(|s| token(s))
        && opaque(&p.state.value)
        && digest(&p.task)
        && digest(&p.artifact)
        && p.requires
            .iter()
            .all(|name| p.extensions.contains_key(name) && names.insert(name))
}

fn valid_records(p: &Packet) -> bool {
    let mut subjects = BTreeSet::new();
    p.records.iter().all(|row| {
        token(&row.kind)
            && opaque(&row.external_id)
            && row.data.is_object()
            && row.observed > 0
            && row.observed <= p.observed
            && subjects.insert((&row.kind, &row.external_id))
    })
}

/// Validate a case-sensitive portable identifier.
pub(super) fn token(s: &str) -> bool {
    s.len() <= 128
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.:-".contains(&b))
}

/// Validate the byte length and control-character restrictions on a subject.
pub(super) fn opaque(s: &str) -> bool {
    (1..=1024).contains(&s.len()) && !s.bytes().any(|b| b.is_ascii_control())
}

/// Validate a lowercase SHA-256 digest.
pub(super) fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

// Keep object keys literal, including serde_json's private raw-value marker.
// A normal Value deserialization can also merge duplicate members silently.
fn extensions<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, Value>, D::Error> {
    let Value::Object(map) = literal(d)? else {
        return Err(D::Error::custom(INVALID));
    };
    Ok(map.into_iter().collect())
}

/// Decode JSON without merging duplicate keys or interpreting private markers.
pub(super) fn literal<'de, D: Deserializer<'de>>(d: D) -> Result<Value, D::Error> {
    Json(MAX_DEPTH).deserialize(d)
}

#[derive(Copy, Clone)]
struct Json(u8);

impl<'de> DeserializeSeed<'de> for Json {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Json {
    type Value = Value;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("JSON containing only exact integers")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Value, M::Error> {
        let child = Json(
            self.0
                .checked_sub(1)
                .ok_or_else(|| M::Error::custom(INVALID))?,
        );
        let mut out = serde_json::Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if out.insert(key, map.next_value_seed(child)?).is_some() {
                return Err(M::Error::custom(INVALID));
            }
        }
        Ok(Value::Object(out))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let child = Json(
            self.0
                .checked_sub(1)
                .ok_or_else(|| A::Error::custom(INVALID))?,
        );
        let mut out = Vec::new();
        while let Some(value) = seq.next_element_seed(child)? {
            out.push(value);
        }
        Ok(Value::Array(out))
    }

    // serde_json delivers decimal, exponent, negative zero and overflowing
    // integer spellings as f64. Leaving visit_f64 unimplemented rejects all.
    fn visit_i64<E: Error>(self, value: i64) -> Result<Value, E> {
        if value.unsigned_abs() > MAX_INTEGER {
            return Err(E::custom(INVALID));
        }
        Ok(value.into())
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> {
        if value > MAX_INTEGER {
            return Err(E::custom(INVALID));
        }
        Ok(value.into())
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(value.into())
    }
}

#[cfg(test)]
mod tests;
