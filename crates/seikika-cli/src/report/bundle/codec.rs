//! Private storage of the inputs to one derivation. The caller authenticates the
//! enclosing bundle and checks the connector roster against the loaded manifest.
use seikika_store::{InputSnapshot, NativeValue, Record};
use serde_json::{Value, json};

fn key(row: &Record) -> (&str, &str, &str) {
    (&row.connector, &row.kind, &row.external_id)
}

fn native_key(row: &NativeValue) -> (&str, &str) {
    (&row.entity, &row.field)
}

fn valid_name(value: &str) -> bool {
    !value.trim().is_empty() && !value.chars().any(char::is_control)
}

fn check_record(row: &Record) -> bool {
    if !valid_name(&row.connector) || !row.data.is_object() {
        return false;
    }
    // The protocol constrains data only to be an object. Check the envelope
    // without copying a potentially large payload for each validation.
    let mut message = json!({
        "type": "record", "kind": row.kind, "externalId": row.external_id, "data": {}
    });
    if let Some(at) = &row.observed_at {
        message["observed_at"] = json!(at);
    }
    seikika_model::schema::connector_messages().is_valid(&message)
}

pub(super) fn check(inputs: &InputSnapshot) -> Result<(), String> {
    if !inputs.records.is_sorted_by(|a, b| key(a) < key(b))
        || !inputs
            .native
            .is_sorted_by(|a, b| native_key(a) < native_key(b))
    {
        return Err("duplicate or out-of-order input key".into());
    }
    if !inputs.records.iter().all(check_record) {
        return Err("invalid input record".into());
    }
    // A fixture can have revision zero. Replay reads the stored revision
    // directly, without asking a store to assign a new one.
    if !inputs
        .native
        .iter()
        .all(|v| valid_name(&v.entity) && valid_name(&v.field))
    {
        return Err("invalid native input key".into());
    }
    Ok(())
}

// Only private checkpoints pass through this representation. Public
// profiles decode directly to the same typed derivation inputs.
pub(super) fn serialize<S: serde::Serializer>(
    inputs: &InputSnapshot,
    s: S,
) -> Result<S::Ok, S::Error> {
    use serde::Serialize;
    encode(inputs)
        .map_err(serde::ser::Error::custom)?
        .serialize(s)
}

pub(super) fn deserialize<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<InputSnapshot, D::Error> {
    use serde::Deserialize;
    decode(&Value::deserialize(d)?).map_err(serde::de::Error::custom)
}

/// Keep raw records and all native metadata, including each original revision.
pub(super) fn encode(inputs: &InputSnapshot) -> Result<Value, String> {
    check(inputs)?;
    Ok(json!({"version":inputs.version,"records":inputs.records,"native":inputs.native}))
}

/// The store types also accept legacy representations with defaulted fields.
/// Require exactly what the current capture emits before accepting a row.
fn rows<T: serde::de::DeserializeOwned + serde::Serialize>(
    value: &Value,
) -> Result<Vec<T>, String> {
    let invalid = "invalid input row";
    value
        .as_array()
        .ok_or("invalid input collection")?
        .iter()
        .map(|raw| {
            let row = T::deserialize(raw).map_err(|_| invalid)?;
            if serde_json::to_value(&row).map_err(|_| invalid)? != *raw {
                return Err(invalid.into());
            }
            Ok(row)
        })
        .collect()
}

/// Restore an immutable, ordered snapshot without ingesting messages or issuing writes.
pub(super) fn decode(value: &Value) -> Result<InputSnapshot, String> {
    if !value.as_object().is_some_and(|obj| obj.len() == 3) {
        return Err("invalid input snapshot".into());
    }
    let inputs = InputSnapshot {
        version: value["version"].as_u64().ok_or("invalid input version")?,
        records: rows(&value["records"])?,
        native: rows(&value["native"])?,
    };
    check(&inputs)?;
    Ok(inputs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use seikika_store::{MemStore, NativeValue};

    fn sample() -> InputSnapshot {
        let mut store = MemStore::new();
        store.ingest(
            "seikika",
            &[json!({
                "type": "record", "kind": "kind", "externalId": "kind:org/Service",
                "data": {"name": "Service"}
            })],
        );
        store.ingest(
            "sql",
            &[json!({
                "type": "record", "kind": "service", "externalId": "service:a",
                "data": {"owner": "team:infra", "load": 0.25, "rows": u64::MAX, "deleted": null},
                "observed_at": "2026-11-02T09:14:00.125Z"
            })],
        );
        store.put_native(["owner", "tier"].map(|field| NativeValue {
            entity: "service:a".into(),
            field: field.into(),
            revision: 3,
            value: Value::Null,
            author: Some("user:amy".into()),
            reason: None,
            at: Some("2026-11-02T09:14:00Z".into()),
        }));
        store.snapshot()
    }

    #[test]
    fn preserves_empty_and_mixed_inputs_through_json() {
        for snapshot in [InputSnapshot::default(), sample()] {
            let bytes = serde_json::to_vec(&encode(&snapshot).unwrap()).unwrap();
            let restored = decode(&serde_json::from_slice(&bytes).unwrap()).unwrap();
            assert_eq!(restored, snapshot);
        }
    }

    #[test]
    fn zero_fixture_revision_is_never_promoted_to_a_write() {
        let mut snapshot = sample();
        snapshot.native[0].revision = 0;
        snapshot.native[0].value = json!({"team":["group:infra"]});
        let raw = encode(&snapshot).unwrap();
        assert_eq!(decode(&raw).unwrap(), snapshot);
    }

    #[test]
    fn malformed_sources_fail_at_capture() {
        let mut snapshot = sample();
        snapshot.records[0].data = Value::Null;
        assert!(encode(&snapshot).is_err());
        let mut snapshot = sample();
        snapshot.native.reverse();
        assert!(encode(&snapshot).is_err());
    }

    #[test]
    fn refuses_ambiguous_keys_instead_of_choosing_a_winner() {
        for field in ["records", "native"] {
            let mut raw = encode(&sample()).unwrap();
            raw[field].as_array_mut().unwrap().reverse();
            assert!(decode(&raw).is_err());
            raw[field][1] = raw[field][0].clone();
            assert!(decode(&raw).is_err());
        }
    }

    #[test]
    fn rejects_lossy_or_malformed_inputs() {
        for (path, bad) in [
            ("/version", json!(-1)),
            ("/records/1/data", json!([])),
            ("/records/1/observed_at", json!(null)),
            ("/records/1/observed_at", json!("yesterday")),
            ("/records/0/connector", json!("")),
            ("/records/0/kind", json!("?")),
            ("/records/0/external_id", json!("")),
            ("/native/0/entity", json!("")),
            ("/native/0/field", json!("")),
            ("/native/0/revision", json!(1.5)),
        ] {
            let mut raw = encode(&sample()).unwrap();
            *raw.pointer_mut(path).unwrap() = bad;
            assert!(decode(&raw).is_err(), "{path}");
        }
    }

    #[test]
    fn rejects_unknown_members_and_missing_metadata() {
        for path in ["", "/records/0", "/native/0"] {
            let mut raw = encode(&sample()).unwrap();
            raw.pointer_mut(path).unwrap()["unknown"] = json!(1);
            assert!(decode(&raw).is_err(), "{path}");
        }
        for key in ["author", "reason", "at", "revision", "value"] {
            let mut raw = encode(&sample()).unwrap();
            raw["native"][0].as_object_mut().unwrap().remove(key);
            assert!(decode(&raw).is_err(), "{key}");
        }
    }
}
