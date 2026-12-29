//! Message validation with errors a connector author can act on, and the split of one batch into
//! the messages to apply, the messages to quarantine and the messages that reject the batch.
//!
//! The rules are the [connector message schema] plus one portal rule: a record or delete may only
//! name a kind its connector declares in the manifest. Each message is checked against the schema
//! branch for its own `type`, so an error names the field that is wrong instead of reporting that
//! no `oneOf` branch matched, and a hint suggests the likely fix (`external_id` → `externalId`).
//!
//! [connector message schema]: https://github.com/seikika/seikika/blob/main/crates/seikika-model/schema/connector-messages.schema.json

use jsonschema::Validator;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::OnceLock;

/// One reason a message is invalid.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Problem {
    /// JSON pointer into the message, empty for the whole message.
    pub pointer: String,
    /// What is wrong.
    pub message: String,
    /// How to fix it, when there is a likely fix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if !self.pointer.is_empty() {
            write!(f, "{}: ", self.pointer)?;
        }
        f.write_str(&self.message)?;
        if let Some(h) = &self.hint {
            write!(f, " (hint: {h})")?;
        }
        Ok(())
    }
}

/// The longest external id in bytes. PostgreSQL indexes ids, and a page of an index holds no more
/// than about 2,700 bytes of one entry, connector and kind included.
pub const MAX_EXTERNAL_ID: usize = 2_000;

/// Replaces each NUL character in `value`, keys included, with U+FFFD, and says whether there was
/// one. JSON can carry NUL and PostgreSQL cannot store it, so a host calls this on what it
/// receives, before that changes anything.
///
/// # Examples
///
/// ```
/// use seikika_connect_core::check::replace_nul;
/// use serde_json::json;
///
/// let mut message = json!({"type": "log", "message": "a\u{0}b"});
/// assert!(replace_nul(&mut message));
/// assert_eq!(message["message"], "a\u{fffd}b");
/// assert!(!replace_nul(&mut message));
/// ```
pub fn replace_nul(value: &mut Value) -> bool {
    let clean = |text: &str| text.replace('\0', "\u{FFFD}");
    match value {
        Value::String(text) if text.contains('\0') => {
            *text = clean(text);
            true
        }
        Value::Array(items) => items
            .iter_mut()
            .fold(false, |found, item| replace_nul(item) | found),
        Value::Object(map) => {
            let keys = map.keys().any(|k| k.contains('\0'));
            if keys {
                let entries = std::mem::take(map).into_iter();
                map.extend(entries.map(|(k, v)| (clean(&k), v)));
            }
            map.values_mut()
                .fold(keys, |found, item| replace_nul(item) | found)
        }
        _ => false,
    }
}

/// Message `type` values and their schema branch.
pub const MESSAGE_TYPES: &[(&str, &str)] = &[
    ("register", "register"),
    ("command", "command"),
    ("welcome", "welcome"),
    ("open", "open"),
    ("ack", "ack"),
    ("record", "record"),
    ("delete", "delete"),
    ("not_found", "notFound"),
    ("state", "state"),
    ("snapshot_complete", "snapshotComplete"),
    ("complete", "complete"),
    ("progress", "progress"),
    ("notification", "notification"),
    ("log", "log"),
];

/// Capability keys this portal reads. Others are ignored with a warning (see
/// [`capability_warnings`]), so a connector can declare what a later portal reads.
pub const CAPABILITIES: &[&str] = &[
    "refresh",
    "resync",
    "max_concurrency",
    "rate_limit",
    "durations",
    "actions",
    "reads",
];

/// Field names the protocol uses anywhere, for "did you mean" hints.
const FIELDS: &[&str] = &[
    "type",
    "protocol",
    "connector",
    "version",
    "instance",
    "capabilities",
    "refresh",
    "resync",
    "max_concurrency",
    "rate_limit",
    "remaining",
    "resets_at",
    "command_id",
    "command",
    "kind",
    "kinds",
    "external_ids",
    "selector",
    "since",
    "reason",
    "priority",
    "deadline",
    "target",
    "attempt",
    "externalId",
    "data",
    "observed_at",
    "cursor",
    "status",
    "counts",
    "errors",
    "code",
    "message",
    "level",
    "features",
    "seikika",
    "durations",
    "read",
    "reads",
    "retryable",
    "retry_after",
    "done",
    "total",
    "unit",
    "actions",
    "preview",
    "cancel",
    "action",
    "action_version",
    "entity",
    "inputs",
    "identity",
    "mode",
    "principal",
    "related",
    "run_id",
    "confirmed_effects",
    "plan",
    "external",
    "effects",
    "warnings",
    "blockers",
    "outputs",
    "tracks",
    "resource",
    "operation",
    "id",
    "title",
    "body",
    "to",
    "severity",
    "topic",
    "link",
    "withdrawn",
];

fn branches() -> &'static HashMap<&'static str, Validator> {
    static V: OnceLock<HashMap<&'static str, Validator>> = OnceLock::new();
    V.get_or_init(|| {
        let root: Value = serde_json::from_str(seikika_model::schema::CONNECTOR_MESSAGES_SCHEMA)
            .expect("embedded schema is valid JSON");
        MESSAGE_TYPES
            .iter()
            .map(|(ty, def)| {
                let schema = json!({
                    "$schema": root["$schema"],
                    "$defs": root["$defs"],
                    "$ref": format!("#/$defs/{def}"),
                });
                let v = jsonschema::options()
                    .with_draft(jsonschema::Draft::Draft202012)
                    .should_validate_formats(true)
                    .build(&schema)
                    .expect("embedded schema branch compiles");
                (*ty, v)
            })
            .collect()
    })
}

fn squash(s: &str) -> String {
    s.chars()
        .filter(|c| *c != '_' && *c != '-')
        .flat_map(char::to_lowercase)
        .collect()
}

/// The protocol word `word` most likely meant, if one differs only in case, `_` or `-`, or by
/// one edit.
pub fn did_you_mean<'a>(word: &str, candidates: &[&'a str]) -> Option<&'a str> {
    let w = squash(word);
    candidates
        .iter()
        .find(|c| squash(c) == w && **c != word)
        .or_else(|| {
            candidates
                .iter()
                .find(|c| w.len() > 3 && edit_distance(&squash(c), &w) == 1)
        })
        .copied()
}

fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut row = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            row.push(
                (prev[j] + usize::from(ca != cb))
                    .min(prev[j + 1] + 1)
                    .min(row[j] + 1),
            );
        }
        prev = row;
    }
    prev[b.len()]
}

fn quoted(message: &str) -> Vec<&str> {
    message.split('\'').skip(1).step_by(2).collect()
}

/// How to fix a `command_id` that does not match: an answer copies the command's id, and an
/// `open` makes up its own.
fn command_id_hint(msg: &Value) -> &'static str {
    if msg["type"] == "open" {
        "an opened command's id is `cmd_` and letters or digits, with at least one letter, such as `cmd_wal16b3748`"
    } else {
        "copy `command_id` from the command exactly; it starts with `cmd_`"
    }
}

fn hint_for(pointer: &str, message: &str, msg: &Value) -> Option<String> {
    if message.contains("unexpected") || message.contains("not allowed") {
        let names = quoted(message);
        let fixes: Vec<String> = names
            .iter()
            .filter_map(|n| did_you_mean(n, FIELDS).map(|f| format!("rename `{n}` to `{f}`")))
            .collect();
        return Some(if fixes.is_empty() {
            format!(
                "remove {}; put connector-only fields in `data`, or prefix them with `x_`",
                names
                    .iter()
                    .map(|n| format!("`{n}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else {
            fixes.join("; ")
        });
    }
    if message.contains("is a required property") {
        let missing = quoted(message)
            .first()
            .copied()
            .unwrap_or_default()
            .to_owned();
        let close = msg.as_object().and_then(|o| {
            o.keys()
                .find(|k| did_you_mean(k, &[missing.as_str()]).is_some())
        });
        return Some(match (missing.as_str(), close) {
            (_, Some(k)) => format!("rename `{k}` to `{missing}`"),
            ("command_id", _) => {
                "results of a command carry its `command_id`, copied from the command".into()
            }
            ("data", _) => "send the record's fields as an object in `data`".into(),
            _ => format!("add `{missing}`"),
        });
    }
    if pointer.ends_with("/externalId") && message.contains("does not match") {
        let kind = msg["kind"].as_str().unwrap_or("kind");
        let id = msg["externalId"].as_str().unwrap_or("id");
        return Some(format!(
            "prefix the id with its kind and a colon, such as `{kind}:{id}`"
        ));
    }
    if pointer.ends_with("/command_id") && message.contains("does not match") {
        return Some(command_id_hint(msg).into());
    }
    if pointer.ends_with("/kind") && message.contains("does not match") {
        return Some("kinds are lowercase words with dashes, such as `service`".into());
    }
    if pointer.ends_with("observed_at") || pointer.ends_with("resets_at") {
        return Some("use RFC 3339 in UTC, such as `2026-12-05T10:00:00Z`".into());
    }
    if pointer == "/status" {
        return Some("one of `succeeded`, `partial`, `failed` or `cancelled`".into());
    }
    if pointer == "/data" {
        return Some("`data` is an object of the record's fields".into());
    }
    None
}

/// Every problem with one message, with hints. `declared` lists the record kinds the connector
/// declares in the manifest; `None` skips that rule.
///
/// # Examples
///
/// ```
/// use seikika_connect_core::check::problems;
/// use serde_json::json;
///
/// let msg = json!({"type": "record", "kind": "service", "external_id": "service:a", "data": {}});
/// let found = problems(&msg, None);
/// assert!(found.iter().any(|p| p.hint.as_deref() == Some("rename `external_id` to `externalId`")));
/// ```
pub fn problems(msg: &Value, declared: Option<&[String]>) -> Vec<Problem> {
    let Some(obj) = msg.as_object() else {
        return vec![Problem {
            pointer: String::new(),
            message: "a message is one JSON object per line".into(),
            hint: None,
        }];
    };
    let Some(ty) = obj.get("type").and_then(Value::as_str) else {
        return vec![Problem {
            pointer: "/type".into(),
            message: "every message needs a string `type`".into(),
            hint: Some(format!(
                "one of {}",
                MESSAGE_TYPES
                    .iter()
                    .map(|(t, _)| format!("`{t}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }];
    };
    let Some(validator) = branches().get(ty) else {
        let types: Vec<&str> = MESSAGE_TYPES.iter().map(|(t, _)| *t).collect();
        return vec![Problem {
            pointer: "/type".into(),
            message: format!("unknown message type `{ty}`"),
            hint: did_you_mean(ty, &types).map(|t| format!("did you mean `{t}`?")),
        }];
    };
    let mut out: Vec<Problem> = seikika_model::schema::errors(validator, msg)
        .into_iter()
        .map(|(pointer, message)| {
            let hint = hint_for(&pointer, &message, msg);
            Problem {
                pointer,
                message,
                hint,
            }
        })
        .collect();
    let id = obj.get("externalId").and_then(Value::as_str);
    if let Some(id) = id.filter(|id| id.len() > MAX_EXTERNAL_ID) {
        out.push(Problem {
            pointer: "/externalId".into(),
            message: format!("the id has {} bytes, more than {MAX_EXTERNAL_ID}", id.len()),
            hint: Some("use a shorter stable id, such as a hash of the long part".into()),
        });
    }
    if let (Some(declared), "record" | "delete") = (declared, ty)
        && let Some(kind) = obj.get("kind").and_then(Value::as_str)
        && kind != MEMORY_KIND
        && !declared.iter().any(|d| d == kind)
    {
        out.push(Problem {
            pointer: "/kind".into(),
            message: format!("record kind `{kind}` is not declared by this connector"),
            hint: Some(
                match did_you_mean(
                    kind,
                    &declared.iter().map(String::as_str).collect::<Vec<_>>(),
                ) {
                    Some(k) => format!("did you mean `{k}`?"),
                    None => "declare it under the connector's `records` in the manifest".into(),
                },
            ),
        });
    }
    out
}

/// Warnings for capability keys this portal does not read: ignored, so a connector can declare
/// what a later portal understands, but named, because a typo is ignored the same way.
///
/// # Examples
///
/// ```
/// use seikika_connect_core::check::capability_warnings;
/// use serde_json::json;
///
/// let reg = json!({"capabilities": {"resync": [], "max_concurency": 4}});
/// let w = capability_warnings(&reg);
/// assert!(w[0].contains("max_concurency") && w[0].contains("max_concurrency"));
/// ```
pub fn capability_warnings(register: &Value) -> Vec<String> {
    register["capabilities"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, _)| k)
        .filter(|k| !CAPABILITIES.contains(&k.as_str()) && !k.starts_with("x_"))
        .map(|k| match did_you_mean(k, CAPABILITIES) {
            Some(known) => format!(
                "capability `{k}` is not one this portal reads, so it is ignored; did you mean `{known}`?"
            ),
            None => format!("capability `{k}` is not one this portal reads, so it is ignored"),
        })
        .collect()
}

/// A message held back from the store because it is invalid, but attributable to one command.
#[derive(Debug, Clone, Serialize)]
pub struct Quarantined {
    /// Position in the batch.
    pub index: usize,
    /// The command the message answered.
    pub command_id: String,
    /// The message's kind, when it names one.
    pub kind: Option<String>,
    /// The message's external id, only when the id itself is well formed. A resync that loses a
    /// message without a usable id cannot prove any record absent.
    pub external_id: Option<String>,
    /// Why it was held back.
    pub problems: Vec<Problem>,
}

/// A message that invalidates its whole batch.
#[derive(Debug, Clone, Serialize)]
pub struct Rejected {
    /// Position in the batch.
    pub index: usize,
    /// Why.
    pub problems: Vec<Problem>,
}

/// How one batch splits.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Partition {
    /// Valid messages, in order.
    pub accepted: Vec<Value>,
    /// Invalid results of a known command: dropped, and reported on that command.
    pub quarantined: Vec<Quarantined>,
    /// Invalid messages Seikika cannot attribute. Any of these rejects the batch.
    pub rejected: Vec<Rejected>,
}

fn command_id(msg: &Value) -> Option<&str> {
    let id = msg.get("command_id")?.as_str()?;
    (id.len() > 4 && id.starts_with("cmd_") && id[4..].chars().all(|c| c.is_ascii_alphanumeric()))
        .then_some(id)
}

/// Whether `id` has the `<prefix>:<rest>` shape the schema requires.
pub fn well_formed_external_id(id: &str) -> bool {
    id.split_once(':').is_some_and(|(prefix, rest)| {
        !prefix.is_empty()
            && !rest.is_empty()
            && prefix
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    })
}

/// The messages of an ingest body: a JSON array, or one JSON object per line (NDJSON). Blank lines
/// are skipped, and an invalid JSON line reports its line number. The body comes
/// from the network, so this is a fuzz target (`fuzz/fuzz_targets/ingest.rs`).
///
/// # Errors
///
/// Returns an error for invalid UTF-8 or JSON.
pub fn parse_batch(body: &[u8]) -> Result<Vec<Value>, String> {
    let text = std::str::from_utf8(body).map_err(|e| e.to_string())?;
    if text.trim_start().starts_with('[') {
        return serde_json::from_str(text).map_err(|e| e.to_string());
    }
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, line)| serde_json::from_str(line).map_err(|e| format!("line {}: {e}", i + 1)))
        .collect()
}

/// The record kind that holds what a connector remembers at the portal. Every connector may store
/// it once `welcome` lists `memory`, and no manifest declares it.
pub const MEMORY_KIND: &str = "connector-memory";

/// Splits a batch. An invalid `record`, `delete` or `not_found` tagged with a well-formed command
/// id is quarantined: Seikika drops it, reports it on that command, and keeps the rest of the
/// batch. Any other invalid message rejects the batch, because Seikika cannot say what it meant.
pub fn partition(batch: Vec<Value>, declared: &[String]) -> Partition {
    let mut out = Partition::default();
    for (index, msg) in batch.into_iter().enumerate() {
        let found = problems(&msg, Some(declared));
        if found.is_empty() {
            out.accepted.push(msg);
            continue;
        }
        let ty = msg.get("type").and_then(Value::as_str);
        match (ty, command_id(&msg)) {
            (Some("record" | "delete" | "not_found"), Some(id)) => {
                out.quarantined.push(Quarantined {
                    index,
                    command_id: id.to_owned(),
                    kind: msg.get("kind").and_then(Value::as_str).map(str::to_owned),
                    external_id: msg
                        .get("externalId")
                        .and_then(Value::as_str)
                        .filter(|e| well_formed_external_id(e))
                        .map(str::to_owned),
                    problems: found,
                })
            }
            _ => out.rejected.push(Rejected {
                index,
                problems: found,
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hints(msg: Value) -> Vec<String> {
        problems(&msg, Some(&["service".into()]))
            .into_iter()
            .map(|p| p.to_string())
            .collect()
    }

    #[test]
    fn each_error_names_the_field_and_a_fix() {
        let h = hints(json!({"type":"record","kind":"service","externalId":"s1","data":{}}));
        assert_eq!(h.len(), 1, "{h:?}");
        assert!(h[0].contains("`service:s1`"), "{h:?}");
        let h = hints(json!({"type":"notFound","kind":"service","externalId":"service:a"}));
        assert!(h[0].contains("did you mean `not_found`"), "{h:?}");
        let h = hints(json!({"type":"complete","commandId":"cmd_1","status":"succeeded"}));
        assert!(
            h.iter()
                .any(|e| e.contains("rename `commandId` to `command_id`")),
            "{h:?}"
        );
        let h = hints(json!({"type":"record","kind":"team","externalId":"team:a","data":{}}));
        assert!(h[0].contains("not declared"), "{h:?}");
    }

    #[test]
    fn a_batch_is_an_array_or_one_object_per_line() {
        let array = parse_batch(br#" [{"type":"a"},{"type":"b"}]"#).unwrap();
        assert_eq!(array.len(), 2);
        let lines = parse_batch(b"{\"type\":\"a\"}\n\n  \n{\"type\":\"b\"}\n").unwrap();
        assert_eq!(lines, array);
        assert!(parse_batch(b"").unwrap().is_empty());
        let e = parse_batch(b"{\"type\":\"a\"}\n\n{oops").unwrap_err();
        assert!(e.starts_with("line 3: "), "{e}");
        assert!(parse_batch(b"[{\"type\":\"a\"}").is_err());
    }

    #[test]
    fn a_batch_requires_utf8_without_replacing_bytes() {
        for body in [
            b"[{\"type\":\"record\",\"externalId\":\"row:\xff\"}]".as_slice(),
            b"{\"type\":\"record\",\"externalId\":\"row:\xff\"}\n".as_slice(),
        ] {
            assert!(parse_batch(body).unwrap_err().contains("utf-8"));
        }
    }

    #[test]
    fn an_id_too_long_to_index_is_quarantined() {
        let record = |length: usize| {
            json!({"type": "record", "kind": "service", "data": {}, "command_id": "cmd_1",
                "externalId": format!("service:{}", "a".repeat(length - 8))})
        };
        let p = partition(
            vec![record(MAX_EXTERNAL_ID), record(MAX_EXTERNAL_ID + 1)],
            &["service".into()],
        );
        assert_eq!((p.accepted.len(), p.quarantined.len()), (1, 1));
        assert!(p.quarantined[0].problems[0].message.contains("2001 bytes"));
    }

    #[test]
    fn nul_is_replaced_wherever_it_is() {
        let mut m = json!({"a\0": ["x\0y", {"b": "\0"}], "n": 1, "ok": "z"});
        assert!(replace_nul(&mut m));
        assert_eq!(
            m,
            json!({"a\u{fffd}": ["x\u{fffd}y", {"b": "\u{fffd}"}], "n": 1, "ok": "z"})
        );
        assert!(!replace_nul(&mut m));
    }

    #[test]
    fn extension_fields_are_allowed() {
        assert!(hints(json!({"type":"record","kind":"service","externalId":"service:a","data":{},"x_trace":"1"})).is_empty());
    }

    #[test]
    fn tagged_results_are_quarantined_and_untagged_garbage_rejects() {
        let p = partition(
            vec![
                json!({"type":"record","kind":"service","externalId":"service:a","data":{},"command_id":"cmd_1"}),
                json!({"type":"record","kind":"service","externalId":"s2","data":{},"command_id":"cmd_1"}),
                json!({"type":"record","kind":"service","externalId":"service:c","data":7,"command_id":"cmd_1"}),
            ],
            &["service".into()],
        );
        assert_eq!(p.accepted.len(), 1);
        assert_eq!(p.quarantined.len(), 2);
        assert_eq!(
            p.quarantined[0].external_id, None,
            "a malformed id is not usable"
        );
        assert_eq!(p.quarantined[1].external_id.as_deref(), Some("service:c"));
        assert!(p.rejected.is_empty());
        let p = partition(
            vec![json!({"type":"record","kind":"service","data":{}})],
            &["service".into()],
        );
        assert_eq!(p.rejected.len(), 1);
    }
}
