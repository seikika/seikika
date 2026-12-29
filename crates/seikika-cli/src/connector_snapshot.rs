//! Validate a one-shot resync before the offline CLI exports its records.

use serde_json::Value;
use std::collections::BTreeSet;

pub(crate) fn validate(frame: &Value) -> Result<(), String> {
    if seikika_model::schema::connector_messages().is_valid(frame) {
        Ok(())
    } else {
        Err(rejected(frame))
    }
}

/// Which message the connector contract refuses, and why, as the served portal's log says it.
fn rejected(frame: &Value) -> String {
    let what = match (frame["type"].as_str(), frame["externalId"].as_str()) {
        (Some(ty), Some(id)) => format!("{ty} {id:?}"),
        (Some(ty), None) => format!("{ty} message"),
        (None, _) => "message".into(),
    };
    let problems: Vec<String> = seikika_connect::core::check::problems(frame, None)
        .iter()
        .map(|problem| {
            let said = problem.to_string();
            // The schema's message quotes the value, which can be a secret in the wrong place.
            match frame.pointer(&problem.pointer) {
                Some(value) => said.replace(&value.to_string(), "the value"),
                None => said,
            }
        })
        .collect();
    format!(
        "the connector sent an invalid {what}: {}",
        problems.join("; ")
    )
}

pub(crate) struct Snapshot<'a> {
    kinds: &'a [String],
    remaining: BTreeSet<&'a str>,
    /// How many errors the connector logged. They do not fail the read.
    pub(crate) errors: usize,
}

impl<'a> Snapshot<'a> {
    pub(crate) fn new(kinds: &'a [String]) -> Self {
        Self {
            kinds,
            remaining: kinds.iter().map(String::as_str).collect(),
            errors: 0,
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
            Some("log") if matches!(frame["level"].as_str(), Some("warn" | "error")) => {
                let message = frame["message"].as_str().unwrap_or_default();
                let level = frame["level"].as_str().unwrap_or("warn");
                self.errors += usize::from(level == "error");
                eprintln!("connector {level}: {message}");
            }
            Some("register" | "command") => return Err("unexpected frame during resync".into()),
            _ => {}
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::validate;
    use serde_json::json;

    #[test]
    fn a_refused_record_is_named_with_the_fix() {
        let record = json!({"type": "record", "kind": "user", "externalId": "org/org.yaml#ada",
            "data": {"secret": "s3cret"}});
        let said = validate(&record).unwrap_err();
        for part in [
            "record \"org/org.yaml#ada\"",
            "/externalId",
            "`user:org/org.yaml#ada`",
        ] {
            assert!(said.contains(part), "{part}: {said}");
        }
        assert!(!said.contains("s3cret"));
        let misplaced = json!({"type": "record", "kind": "user", "externalId": "user:ada",
            "data": "password=s3\"cret"});
        let said = validate(&misplaced).unwrap_err();
        assert!(said.contains("/data: the value is not of type"), "{said}");
        assert!(!said.contains("password"), "{said}");
        assert!(
            validate(&json!({"kind": "user"}))
                .unwrap_err()
                .contains("type")
        );
        let good = json!({"type": "record", "kind": "user", "externalId": "user:ada", "data": {}});
        assert_eq!(validate(&good), Ok(()));
    }
}
