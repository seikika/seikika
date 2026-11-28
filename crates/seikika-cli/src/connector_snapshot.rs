//! Validate a one-shot resync before the offline CLI exports its records.

use serde_json::Value;
use std::collections::BTreeSet;

pub(crate) fn validate(frame: &Value) -> Result<(), String> {
    if seikika_model::schema::connector_messages().is_valid(frame) {
        Ok(())
    } else {
        Err("invalid connector message schema".into())
    }
}

pub(crate) struct Snapshot<'a> {
    kinds: &'a [String],
    remaining: BTreeSet<&'a str>,
}

impl<'a> Snapshot<'a> {
    pub(crate) fn new(kinds: &'a [String]) -> Self {
        Self {
            kinds,
            remaining: kinds.iter().map(String::as_str).collect(),
        }
    }

    /// Caller has already filtered foreign command IDs. True means a successful terminal frame.
    pub(crate) fn observe(&mut self, frame: &Value) -> Result<bool, String> {
        validate(frame)?;
        let kind = frame["kind"].as_str().unwrap_or_default();
        match frame["type"].as_str() {
            Some("record" | "delete") => {
                if !self.kinds.iter().any(|k| k == kind)
                    || (frame.get("command_id").is_some() && !self.remaining.contains(kind))
                {
                    return Err(format!("unexpected data for kind {kind}"));
                }
            }
            Some("snapshot_complete") if !self.remaining.remove(kind) => {
                return Err(format!("unexpected snapshot_complete for {kind}"));
            }
            Some("complete") if frame["status"] != "succeeded" => {
                return Err(format!("resync {}: {}", frame["status"], frame["errors"]));
            }
            Some("complete") if !self.remaining.is_empty() => {
                return Err(format!(
                    "missing snapshot_complete for {}",
                    self.remaining
                        .iter()
                        .copied()
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            Some("complete") => return Ok(true),
            Some("register" | "command") => return Err("unexpected frame during resync".into()),
            _ => {}
        }
        Ok(false)
    }
}
