//! The connector conformance kit as a state machine, so `seikika connector test` (a child process
//! over stdio) and the browser sandbox (a Web Worker) run the same checks.
//!
//! A driver starts the connector, gives its first message to [`Kit::on_register`], then loops:
//! take the next [`Exchange`] from [`Kit::next_exchange`], write its lines, read messages until the
//! `complete` for [`Exchange::await_id`] or the timeout, and hand them to [`Kit::reply`]. When
//! [`Kit::next_exchange`] returns `None`, [`Kit::results`] holds every check in order.
//!
//! The checks:
//!
//! 1. The connector registers first, with a valid message naming only manifest record kinds, and
//!    states the protocol version it speaks.
//! 2. A `resync` of each advertised kind acknowledges, emits records of that kind tagged with the
//!    command id, closes with one `snapshot_complete`, and completes `succeeded`.
//! 3. Every message validates; failures carry a hint.
//! 4. A scoped `refresh` returns exactly the requested ids, reports an unknown id as `not_found`,
//!    returns the same data when repeated, and serves a redelivered command id again.
//! 5. A command whose deadline has passed ends without reading the source.
//! 6. A `cancel` of a running command ends it.
//! 7. The connector keeps serving after a `cancel` for an unknown command and after a malformed
//!    command line.
//! 8. It ignores what a newer portal adds: the first exchange also carries the `welcome` a portal
//!    sends after `register` (with a feature name no portal has yet), a message type no portal
//!    sends yet, and a command field no portal sets yet. The command must still complete.
//! 9. For a connector that lists `capabilities.actions`: a `preview` of each action that declares
//!    `preview: true` completes without reporting records, and a `run` of an action it does not list
//!    completes `failed` without reporting records or effects. The kit never runs a listed action:
//!    that changes the system, so a connector tests its runs against its own sandbox.

use crate::check;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The outcome of one connector conformance check.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CheckResult {
    /// Human-readable check name.
    pub name: String,
    /// Whether the observed messages satisfied the check.
    pub passed: bool,
    /// Observed result or failure detail. May be empty.
    pub detail: String,
}

/// Lines to send to the connector, and what to wait for.
#[derive(Debug, Clone, Serialize)]
pub struct Exchange {
    /// What this exchange tests.
    pub label: String,
    /// Raw lines to write, each without its trailing newline.
    pub lines: Vec<String>,
    /// Read until the `complete` carrying this command id.
    pub await_id: String,
    /// Give up after this long.
    pub timeout_ms: u64,
}

/// How long the kit waits for registration and for each exchange.
pub const TIMEOUT_MS: u64 = 30_000;
const MISSING: &str = "missing:does-not-exist";

#[derive(Debug, Clone, PartialEq)]
enum Step {
    Resync(usize),
    RefreshA,
    RefreshB,
    Redeliver,
    EmptyRefresh,
    Deadline,
    CancelRunning,
    UnknownCancel,
    Garbage,
    Preview(usize),
    UnknownAction,
    Done,
}

/// A conformance run in progress.
#[derive(Debug)]
pub struct Kit {
    declared: BTreeSet<String>,
    reg: Value,
    resync_kinds: Vec<String>,
    step: Step,
    results: Vec<CheckResult>,
    sample: Option<(String, String)>,
    resync_errors: Vec<String>,
    first: Vec<Value>,
    second: Vec<Value>,
    /// The exchange that carried the additions of a newer portal, until its reply.
    future: Option<String>,
    welcomed: bool,
}

/// Diagnostics, cursor messages and notifications can be unsolicited. The result of a command must
/// carry that command's ID even when there is only one request in flight.
pub fn correlated(m: &Value, id: &str) -> bool {
    match m["type"].as_str() {
        Some("state") => m.get("command_id").is_none() || m["command_id"] == id,
        Some("log") if m.get("command_id").is_none() => true,
        // About an entity, not an answer: the message has no `command_id`.
        Some("notification") => true,
        _ => m["command_id"] == id,
    }
}

/// Whether `msgs` close `kind`'s snapshot exactly once, after its last record.
pub fn closes_snapshot(msgs: &[Value], kind: &str) -> bool {
    let mut closed = false;
    for m in msgs {
        match m["type"].as_str() {
            Some("snapshot_complete") if !closed && m["kind"] == kind => closed = true,
            Some("snapshot_complete") => return false,
            Some("record" | "delete") if closed => return false,
            _ => {}
        }
    }
    closed
}

/// Checks one resync exchange, returning whether it passed and what was seen.
pub fn resync_check(msgs: &[Value], kind: &str, id: &str) -> (bool, String) {
    let records: Vec<&Value> = msgs.iter().filter(|m| m["type"] == "record").collect();
    let wrong_kind = records.iter().filter(|m| m["kind"] != kind).count();
    let untagged = records.iter().filter(|m| m["command_id"] != id).count();
    let snap = closes_snapshot(msgs, kind);
    let done = msgs
        .last()
        .filter(|m| m["type"] == "complete" && m["command_id"] == id);
    let complete = done.map(|m| m["status"].clone()).unwrap_or(Value::Null);
    let reason: String = done
        .and_then(|m| m["errors"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|e| e["message"].as_str())
        .map(|e| format!(": {e}"))
        .collect();
    let acked = msgs
        .first()
        .is_some_and(|m| m["type"] == "ack" && m["command_id"] == id);
    let mut detail = format!(
        "{} records, ack={acked}, snapshot_complete={snap}, complete={complete}{reason}, wrong kind={wrong_kind}, untagged={untagged}",
        records.len()
    );
    if !acked {
        detail.push_str(" (hint: send `ack` with the command id before any result)");
    } else if untagged > 0 {
        detail.push_str(" (hint: copy the command's `command_id` onto every record it produces)");
    } else if !snap {
        detail.push_str(" (hint: after the last record of a full read, send one `snapshot_complete` for its kind)");
    } else if done.is_none() {
        detail.push_str(" (hint: end every command with `complete`)");
    }
    (
        acked
            && wrong_kind == 0
            && msgs.iter().all(|m| correlated(m, id))
            && snap
            && complete == "succeeded",
        detail,
    )
}

/// Whether a refresh of one present and one missing id succeeded in exactly four replies, not
/// counting `log`, `state` and `progress`.
pub fn refresh_succeeded(
    msgs: &[Value],
    id: &str,
    kind: &str,
    present: &str,
    missing: &str,
) -> bool {
    let events: Vec<_> = msgs
        .iter()
        .filter(|m| !matches!(m["type"].as_str(), Some("log" | "state" | "progress")))
        .collect();
    let [ack, first, second, done] = events.as_slice() else {
        return false;
    };
    let is_record =
        |m: &Value| m["type"] == "record" && m["kind"] == kind && m["externalId"] == present;
    let is_miss =
        |m: &Value| m["type"] == "not_found" && m["kind"] == kind && m["externalId"] == missing;
    msgs.iter().all(|m| correlated(m, id))
        && ack["type"] == "ack"
        && done["type"] == "complete"
        && done["status"] == "succeeded"
        && ((is_record(first) && is_miss(second)) || (is_miss(first) && is_record(second)))
}

/// Every schema problem in `msgs`, as `type pointer: message (hint)`.
pub fn invalid(msgs: &[Value]) -> Vec<String> {
    msgs.iter()
        .flat_map(|m| {
            check::problems(m, None)
                .into_iter()
                .map(|p| format!("{} {p}", m["type"]))
        })
        .collect()
}

/// The action fields the kit sends with a `preview` or `run` of `action`.
fn action_body(command: &str, action: &str) -> Value {
    let mut b = json!({"command": command, "action": action, "action_version": "conformance",
        "entity": {"id": "conformance:entity"}, "inputs": {}, "related": {},
        "identity": {"mode": "service", "principal": "service:conformance-kit"},
        "priority": "interactive"});
    if command == "run" {
        b["run_id"] = json!("run_conformance");
        b["confirmed_effects"] = json!([]);
    }
    b
}

/// What an action command must not report: records, deletes, or (for a refused run) effects.
fn side_effects(msgs: &[Value]) -> Vec<String> {
    msgs.iter()
        .filter_map(|m| match m["type"].as_str() {
            Some(t @ ("record" | "delete")) => Some(format!("{t} {}", m["externalId"])),
            Some("complete") if m["effects"].as_array().is_some_and(|e| !e.is_empty()) => {
                Some(format!("effects {}", m["effects"]))
            }
            _ => None,
        })
        .collect()
}

/// A command line with the kit's defaults.
pub fn command(id: &str, body: Value) -> Value {
    let mut c = json!({"type": "command", "command_id": id, "reason": "conformance", "priority": "background",
                       "deadline": "2099-01-01T00:00:00Z"});
    c.as_object_mut()
        .expect("object")
        .extend(body.as_object().expect("object").clone());
    c
}

fn ids(msgs: &[Value], ty: &str) -> BTreeSet<String> {
    msgs.iter()
        .filter(|m| m["type"] == ty)
        .filter_map(|m| m["externalId"].as_str().map(str::to_owned))
        .collect()
}

fn completion<'a>(msgs: &'a [Value], id: &str) -> Option<&'a Value> {
    msgs.iter()
        .find(|m| m["type"] == "complete" && m["command_id"] == id)
}

impl Kit {
    /// A kit for a connector whose manifest declares `records`.
    pub fn new(records: &[String]) -> Self {
        Self {
            declared: records.iter().cloned().collect(),
            reg: Value::Null,
            resync_kinds: vec![],
            step: Step::Done,
            results: vec![],
            sample: None,
            resync_errors: vec![],
            first: vec![],
            second: vec![],
            future: None,
            welcomed: false,
        }
    }

    fn check(&mut self, name: &str, passed: bool, detail: impl Into<String>) {
        self.results.push(CheckResult {
            name: name.into(),
            passed,
            detail: detail.into(),
        });
    }

    /// The actions the connector lists that declare their own preview.
    fn previewed(&self) -> Vec<String> {
        self.reg["capabilities"]["actions"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, a)| a["preview"] == true)
            .map(|(name, _)| name.clone())
            .collect()
    }

    fn lists_actions(&self) -> bool {
        self.reg["capabilities"]["actions"].is_object()
    }

    /// After the protocol checks: the action checks, or the end.
    fn after_protocol(&self) -> Step {
        if self.lists_actions() {
            Step::Preview(0)
        } else {
            Step::Done
        }
    }

    fn refresh_kind(&self) -> Option<String> {
        self.reg["capabilities"]["refresh"]
            .as_object()?
            .iter()
            .find_map(|(kind, scopes)| {
                scopes
                    .as_array()?
                    .iter()
                    .any(|v| v == "external_ids")
                    .then(|| kind.clone())
            })
    }

    /// Records the connector's first message, or `None` if it sent nothing in time.
    pub fn on_register(&mut self, first: Option<Value>) {
        let reg = first.unwrap_or(Value::Null);
        let ok = reg["type"] == "register";
        self.check(
            "registers first",
            ok,
            if ok {
                "first message: \"register\"".to_owned()
            } else if reg.is_null() {
                "no message before the timeout (hint: call connector(...) at start-up, before any upstream call)".to_owned()
            } else {
                format!("first message: {} (hint: send `register` before anything else)", reg["type"])
            },
        );
        let errs = invalid(std::slice::from_ref(&reg));
        self.check(
            "register message is valid",
            ok && errs.is_empty(),
            errs.join("; "),
        );
        let protocol = reg["protocol"].as_str();
        self.check(
            "states a protocol this portal speaks",
            protocol.is_none_or(|p| p == crate::session::PROTOCOL),
            match protocol {
                Some(p) if p == crate::session::PROTOCOL => format!("protocol {p}"),
                Some(p) => format!(
                    "protocol {p}; this portal speaks {}",
                    crate::session::PROTOCOL
                ),
                None => "omitted, so v1 (the portal's `welcome` states its version)".into(),
            },
        );
        self.resync_kinds = reg["capabilities"]["resync"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut advertised: BTreeSet<String> = self.resync_kinds.iter().cloned().collect();
        if let Some(refresh) = reg["capabilities"]["refresh"].as_object() {
            advertised.extend(refresh.keys().cloned());
        }
        let extra: Vec<&String> = advertised.difference(&self.declared).collect();
        let detail = if extra.is_empty() {
            String::new()
        } else {
            format!(
                "undeclared: {extra:?} (hint: add them to the connector's `records` in the manifest, or stop advertising them)"
            )
        };
        self.check(
            "capabilities only name declared record kinds",
            extra.is_empty(),
            detail,
        );
        self.reg = reg;
        self.step = if ok { Step::Resync(0) } else { Step::Done };
        self.advance_past_empty();
    }

    fn advance_past_empty(&mut self) {
        if let Step::Resync(i) = self.step
            && i >= self.resync_kinds.len()
        {
            let errs = std::mem::take(&mut self.resync_errors);
            self.check(
                "every resync message is valid",
                errs.is_empty(),
                errs.join("; "),
            );
            self.step = if self.sample.is_some() {
                Step::RefreshA
            } else if self.refresh_kind().is_some() {
                Step::EmptyRefresh
            } else {
                self.check(
                    "scoped refresh",
                    true,
                    "connector declares no external_ids refresh scope (skipped)",
                );
                Step::Deadline
            };
        }
    }

    fn exchange(label: &str, lines: Vec<Value>, await_id: &str) -> Exchange {
        Exchange {
            label: label.into(),
            lines: lines.iter().map(Value::to_string).collect(),
            await_id: await_id.into(),
            timeout_ms: TIMEOUT_MS,
        }
    }

    /// The next exchange to run, or `None` when the kit is done. The first one also carries what
    /// a newer portal would add (check 8).
    pub fn next_exchange(&mut self) -> Option<Exchange> {
        let mut ex = self.next_plain()?;
        if !self.welcomed {
            self.welcomed = true;
            let mut features: Vec<&str> = crate::hub::FEATURES.to_vec();
            features.push("a-feature-from-a-later-portal");
            let welcome = json!({"type": "welcome", "protocol": crate::session::PROTOCOL,
                                 "seikika": "conformance-kit", "features": features});
            let notice = json!({"type": "notice", "message": "a message type from a later portal"});
            if let Some(last) = ex.lines.last_mut()
                && let Ok(mut cmd) = serde_json::from_str::<Value>(last)
                && cmd["type"] == "command"
            {
                cmd["trace"] = json!("a field from a later portal");
                *last = cmd.to_string();
            }
            ex.lines
                .splice(0..0, [welcome.to_string(), notice.to_string()]);
            self.future = Some(ex.await_id.clone());
        }
        Some(ex)
    }

    /// A resync of the first resync kind with id `id`, or null if the connector has none.
    fn read(&self, id: &str) -> Value {
        match self.resync_kinds.first() {
            Some(k) => json!({"command": "resync", "kinds": [k], "command_id": id}),
            None => Value::Null,
        }
    }

    /// A command to run past its deadline: a resync, else a refresh of an unknown id.
    fn late_body(&self) -> Option<Value> {
        let body = self.read("cmd_late");
        if !body.is_null() {
            return Some(body);
        }
        let kind = self.refresh_kind()?;
        Some(json!({"command": "refresh", "kind": kind, "external_ids": [MISSING]}))
    }

    fn refresh_exchange(&self) -> Exchange {
        let (kind, ext) = self.sample.clone().expect("sample");
        let id = if self.step == Step::RefreshB {
            "cmd_refresh2"
        } else {
            "cmd_refresh1"
        };
        let body = json!({"command": "refresh", "kind": kind, "external_ids": [ext, MISSING]});
        Self::exchange("scoped refresh", vec![command(id, body)], id)
    }

    fn next_plain(&mut self) -> Option<Exchange> {
        loop {
            return Some(match &self.step {
                Step::Done => return None,
                Step::Resync(i) => {
                    let kind = &self.resync_kinds[*i];
                    let id = format!("cmd_resync{i}");
                    Self::exchange(
                        &format!("resync {kind}"),
                        vec![command(&id, json!({"command": "resync", "kinds": [kind]}))],
                        &id,
                    )
                }
                Step::RefreshA | Step::RefreshB | Step::Redeliver => self.refresh_exchange(),
                Step::EmptyRefresh => {
                    let kind = self.refresh_kind().expect("refresh kind");
                    let body = json!({"command":"refresh","kind":kind,"external_ids":[MISSING]});
                    Self::exchange(
                        "refresh an unknown id",
                        vec![command("cmd_empty", body)],
                        "cmd_empty",
                    )
                }
                Step::Deadline => {
                    let Some(mut body) = self.late_body() else {
                        self.step = Step::CancelRunning;
                        continue;
                    };
                    body["deadline"] = json!("2000-01-01T00:00:00Z");
                    Self::exchange(
                        "a command past its deadline",
                        vec![command("cmd_late", body)],
                        "cmd_late",
                    )
                }
                Step::CancelRunning => {
                    let body = self.read("cmd_stopme");
                    if body.is_null() {
                        self.step = Step::UnknownCancel;
                        continue;
                    }
                    let cancel = json!({"type": "command", "command_id": "cmd_stopmex", "command": "cancel", "target": "cmd_stopme"});
                    Self::exchange(
                        "cancel a running command",
                        vec![command("cmd_stopme", body), cancel],
                        "cmd_stopme",
                    )
                }
                Step::UnknownCancel => {
                    let cancel = json!({"type": "command", "command_id": "cmd_cancel", "command": "cancel", "target": "cmd_unknown"});
                    let body = self.read("cmd_after");
                    if body.is_null() {
                        self.check(
                            "keeps serving after cancel",
                            true,
                            "no resync kind to follow up with",
                        );
                        self.step = Step::Garbage;
                        continue;
                    }
                    Self::exchange(
                        "cancel an unknown command",
                        vec![cancel, command("cmd_after", body)],
                        "cmd_after",
                    )
                }
                Step::Garbage => {
                    let body = self.read("cmd_garbage");
                    if body.is_null() {
                        self.step = self.after_protocol();
                        continue;
                    }
                    let mut ex = Self::exchange(
                        "a malformed command line",
                        vec![command("cmd_garbage", body)],
                        "cmd_garbage",
                    );
                    ex.lines
                        .insert(0, "{\"type\":\"command\",\"command_id\":".into());
                    ex
                }
                Step::Preview(i) => {
                    let Some(action) = self.previewed().get(*i).cloned() else {
                        self.step = Step::UnknownAction;
                        continue;
                    };
                    let id = format!("cmd_preview{i}");
                    Self::exchange(
                        &format!("preview {action}"),
                        vec![command(&id, action_body("preview", &action))],
                        &id,
                    )
                }
                Step::UnknownAction => Self::exchange(
                    "run an action it does not list",
                    vec![command(
                        "cmd_unlisted",
                        action_body("run", "no-such-action-conformance"),
                    )],
                    "cmd_unlisted",
                ),
            });
        }
    }

    /// Check 8: the exchange that carried what a newer portal adds still completed.
    fn check_future(&mut self, msgs: &[Value]) {
        if let Some(id) = self.future.take() {
            let done = completion(msgs, &id).is_some();
            self.check(
                "ignores what a newer portal adds",
                done,
                if done {
                    "completed with a `welcome`, an unknown message type and an unknown command field in the stream".to_owned()
                } else {
                    format!("no `complete` for {id} after a `welcome`, an unknown message type and an unknown command field (hint: skip messages whose `type` you do not handle, and ignore fields you do not read)")
                },
            );
        }
    }

    fn after_resync(&mut self, i: usize, msgs: &[Value]) {
        let kind = self.resync_kinds[i].clone();
        let id = format!("cmd_resync{i}");
        let (passed, detail) = resync_check(msgs, &kind, &id);
        self.check(&format!("resync {kind}"), passed, detail);
        if self.sample.is_none()
            && self.reg["capabilities"]["refresh"][&kind]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x == "external_ids"))
            && let Some(r) = msgs.iter().find(|m| m["type"] == "record")
        {
            self.sample = Some((
                kind,
                r["externalId"].as_str().unwrap_or_default().to_owned(),
            ));
        }
        let keep = 5usize.saturating_sub(self.resync_errors.len());
        self.resync_errors
            .extend(invalid(msgs).into_iter().take(keep));
        self.step = Step::Resync(i + 1);
        self.advance_past_empty();
    }

    fn after_redeliver(&mut self, msgs: &[Value]) {
        let (kind, ext) = self.sample.clone().expect("sample");
        let (a, b) = (
            std::mem::take(&mut self.first),
            std::mem::take(&mut self.second),
        );
        let got = ids(&a, "record");
        self.check(
            "scoped refresh returns exactly the requested ids",
            got == BTreeSet::from([ext.clone()]),
            format!("records: {got:?}"),
        );
        self.check(
            "an unknown id is reported as not_found",
            ids(&a, "not_found").contains(MISSING),
            format!("not_found: {:?}{}", ids(&a, "not_found"), if ids(&a, "not_found").is_empty() { " (hint: answer every requested id the source lacks with `not_found`; silence leaves it unresolved)" } else { "" }),
        );
        let data = |m: &[Value]| {
            m.iter()
                .filter(|m| m["type"] == "record")
                .map(|m| m["data"].clone())
                .collect::<Vec<_>>()
        };
        self.check("refresh is idempotent", data(&a) == data(&b), String::new());
        self.check(
            "refreshes acknowledge and complete the requested scope",
            refresh_succeeded(&a, "cmd_refresh1", &kind, &ext, MISSING)
                && refresh_succeeded(&b, "cmd_refresh2", &kind, &ext, MISSING),
            format!("first exchange: {} messages, repeat: {}", a.len(), b.len()),
        );
        self.check(
            "a redelivered command id is served again",
            refresh_succeeded(msgs, "cmd_refresh1", &kind, &ext, MISSING) && data(msgs) == data(&a),
            format!("{} messages (Seikika delivers at least once; a repeated id must be handled, not ignored)", msgs.len()),
        );
        let mut errs = invalid(&a);
        errs.extend(invalid(&b));
        errs.extend(invalid(msgs));
        self.check(
            "every refresh message is valid",
            errs.is_empty(),
            errs.join("; "),
        );
        self.step = Step::Deadline;
    }

    fn after_empty_refresh(&mut self, msgs: &[Value]) {
        let kind = self.refresh_kind().unwrap_or_default();
        let replies: Vec<_> = msgs
            .iter()
            .filter(|m| !matches!(m["type"].as_str(), Some("log" | "state" | "progress")))
            .collect();
        let ok = msgs
            .iter()
            .all(|m| correlated(m, "cmd_empty") && check::problems(m, None).is_empty())
            && matches!(replies.as_slice(), [ack, miss, done]
                if ack["type"] == "ack" && miss["type"] == "not_found" && miss["externalId"] == MISSING
                && miss["kind"] == kind.as_str() && done["type"] == "complete" && done["status"] == "succeeded");
        self.check(
            "scoped refresh without a sample record",
            ok,
            "no record was available for a positive lookup; checked an unknown external ID",
        );
        self.step = Step::Deadline;
    }

    /// Hands over what the connector wrote during the last exchange.
    pub fn reply(&mut self, msgs: Vec<Value>) {
        self.check_future(&msgs);
        match self.step.clone() {
            Step::Done => {}
            Step::Resync(i) => self.after_resync(i, &msgs),
            Step::RefreshA => {
                self.first = msgs;
                self.step = Step::RefreshB;
            }
            Step::RefreshB => {
                self.second = msgs;
                self.step = Step::Redeliver;
            }
            Step::Redeliver => self.after_redeliver(&msgs),
            Step::EmptyRefresh => self.after_empty_refresh(&msgs),
            Step::Deadline => self.after_deadline(&msgs),
            Step::CancelRunning => self.after_cancel_running(&msgs),
            Step::UnknownCancel => self.after_unknown_cancel(&msgs),
            Step::Garbage => self.after_garbage(&msgs),
            Step::Preview(i) => self.after_preview(i, &msgs),
            Step::UnknownAction => self.after_unknown_action(&msgs),
        }
    }

    fn after_deadline(&mut self, msgs: &[Value]) {
        let done = completion(msgs, "cmd_late");
        let records = msgs.iter().filter(|m| m["type"] == "record").count();
        let status = done.map_or(Value::Null, |m| m["status"].clone());
        self.check(
            "a command past its deadline ends without reading",
            done.is_some() && status != "succeeded" && records == 0,
            format!("complete={status}, {records} records{}", if records > 0 || status == "succeeded" { " (hint: compare `deadline` with the clock before starting, and stop when it passes; complete `cancelled` with code `deadline_exceeded`)" } else { "" }),
        );
        self.step = Step::CancelRunning;
    }

    fn after_cancel_running(&mut self, msgs: &[Value]) {
        let status = completion(msgs, "cmd_stopme").map_or(Value::Null, |m| m["status"].clone());
        self.check(
            "a cancel ends a running command",
            status == "cancelled" || status == "succeeded",
            format!("complete={status}{}", match status.as_str() {
                Some("succeeded") => " (it finished before the cancel arrived)",
                Some("cancelled") => "",
                _ => " (hint: keep reading commands while one runs; on `cancel` for it, stop and complete `cancelled`)",
            }),
        );
        self.step = Step::UnknownCancel;
    }

    fn after_unknown_cancel(&mut self, msgs: &[Value]) {
        let ok = completion(msgs, "cmd_after").is_some_and(|m| m["status"] == "succeeded");
        self.check("keeps serving after cancel", ok, String::new());
        self.step = Step::Garbage;
    }

    fn after_garbage(&mut self, msgs: &[Value]) {
        let ok = completion(msgs, "cmd_garbage").is_some_and(|m| m["status"] == "succeeded");
        self.check(
            "keeps serving after a malformed command line",
            ok,
            if ok {
                String::new()
            } else {
                "hint: skip a command line that is not JSON and log it; do not exit".into()
            },
        );
        self.step = self.after_protocol();
    }

    fn after_preview(&mut self, i: usize, msgs: &[Value]) {
        let action = self.previewed()[i].clone();
        let id = format!("cmd_preview{i}");
        let done = completion(msgs, &id).map(|m| m["status"].clone());
        let extra = side_effects(
            &msgs
                .iter()
                .filter(|m| m["type"] != "complete")
                .cloned()
                .collect::<Vec<_>>(),
        );
        let errs = invalid(msgs);
        self.check(
            &format!("a preview of {action} reports no records"),
            done.is_some() && extra.is_empty() && errs.is_empty(),
            match (&done, extra.is_empty(), errs.is_empty()) {
                (None, _, _) => format!("no `complete` for {id}"),
                (Some(_), false, _) => format!(
                    "{} (hint: a preview is read-only: report effects, not records)",
                    extra.join(", ")
                ),
                (Some(_), true, false) => errs.join("; "),
                (Some(s), true, true) => format!("complete={s} for inputs the kit made up"),
            },
        );
        self.step = Step::Preview(i + 1);
    }

    fn after_unknown_action(&mut self, msgs: &[Value]) {
        let status = completion(msgs, "cmd_unlisted").map_or(Value::Null, |m| m["status"].clone());
        let extra = side_effects(msgs);
        self.check(
            "a run of an action it does not list fails without acting",
            status == "failed" && extra.is_empty(),
            format!(
                "complete={status}{}{}",
                if extra.is_empty() {
                    String::new()
                } else {
                    format!(", {}", extra.join(", "))
                },
                if status == "failed" && extra.is_empty() {
                    ""
                } else {
                    " (hint: complete `failed` with code `invalid` for an action you do not list)"
                }
            ),
        );
        self.step = Step::Done;
    }

    /// The checks so far, in order.
    pub fn results(&self) -> &[CheckResult] {
        &self.results
    }

    /// Consumes the kit and returns its checks.
    pub fn into_results(self) -> Vec<CheckResult> {
        self.results
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_closes_exactly_once_after_the_last_record() {
        let marker = json!({"type":"snapshot_complete","kind":"item"});
        let record = json!({"type":"record","kind":"item"});
        assert!(closes_snapshot(&[record.clone(), marker.clone()], "item"));
        assert!(!closes_snapshot(&[marker.clone(), record], "item"));
        assert!(!closes_snapshot(&[marker.clone(), marker], "item"));
    }

    #[test]
    fn refresh_rejects_incomplete_duplicate_and_unrelated_results() {
        let id = "cmd_refresh";
        let valid = [
            json!({"type":"ack", "command_id":id}),
            json!({"type":"not_found", "kind":"item", "externalId":"missing:x", "command_id":id}),
            json!({"type":"record", "kind":"item", "externalId":"item:1", "command_id":id, "data":{}}),
            json!({"type":"complete", "status":"succeeded", "command_id":id}),
        ];
        let passes = |msgs: &[Value]| refresh_succeeded(msgs, id, "item", "item:1", "missing:x");
        assert!(passes(&valid));
        assert!(!passes(&valid[..3]));
        let mut wrong = valid.clone();
        wrong[2]["command_id"] = json!("cmd_earlier");
        assert!(!passes(&wrong));
        let mut duplicate = valid.to_vec();
        duplicate.insert(2, valid[1].clone());
        assert!(!passes(&duplicate));
        let mut failed = valid;
        failed[3]["status"] = json!("failed");
        assert!(!passes(&failed));
    }

    /// A perfect in-memory connector, answering the kit directly.
    fn answer(line: &str, store: &[(&str, &str)], out: &mut Vec<Value>) {
        let Ok(cmd) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let id = cmd["command_id"].as_str().unwrap_or_default();
        match cmd["command"].as_str() {
            Some("cancel") => {}
            Some("resync") => {
                out.push(json!({"type":"ack","command_id":id}));
                if cmd["deadline"] == "2000-01-01T00:00:00Z" {
                    out.push(json!({"type":"complete","command_id":id,"status":"cancelled","errors":[{"code":"deadline_exceeded","message":"late"}]}));
                    return;
                }
                for (ext, name) in store {
                    out.push(json!({"type":"record","command_id":id,"kind":"item","externalId":ext,"data":{"name":name}}));
                }
                out.push(json!({"type":"snapshot_complete","command_id":id,"kind":"item"}));
                out.push(json!({"type":"complete","command_id":id,"status":"succeeded"}));
            }
            Some("refresh") => {
                out.push(json!({"type":"ack","command_id":id}));
                // The kit's `welcome` lists `progress`, so a connector may send it.
                out.push(json!({"type":"progress","command_id":id,"done":0,"total":2}));
                for ext in cmd["external_ids"].as_array().unwrap() {
                    match store.iter().find(|(e, _)| ext == e) {
                        Some((e, name)) => out.push(json!({"type":"record","command_id":id,"kind":"item","externalId":e,"data":{"name":name}})),
                        None => out.push(json!({"type":"not_found","command_id":id,"kind":"item","externalId":ext})),
                    }
                }
                out.push(json!({"type":"complete","command_id":id,"status":"succeeded"}));
            }
            Some("preview") => {
                out.push(json!({"type":"ack","command_id":id}));
                out.push(
                    json!({"type":"complete","command_id":id,"status":"succeeded",
                    "effects":[{"resource":"item:1","operation":"update"}]}),
                );
            }
            Some("run") => {
                out.push(json!({"type":"ack","command_id":id}));
                out.push(json!({"type":"complete","command_id":id,"status":"failed",
                    "errors":[{"code":"invalid","message":"no such action"}]}));
            }
            _ => {}
        }
    }

    fn drive(kit: &mut Kit, f: impl Fn(&str, &mut Vec<Value>)) {
        while let Some(ex) = kit.next_exchange() {
            let mut out = vec![];
            for line in &ex.lines {
                f(line, &mut out);
            }
            kit.reply(out);
        }
    }

    const ACTING: &str = r#"{"type":"register","protocol":"v1","connector":"c","version":"1","instance":"c-1",
        "capabilities":{"resync":["item"],"refresh":{"item":["external_ids"]},
        "actions":{"rename":{"preview":true},"poke":{}}}}"#;

    #[test]
    fn an_acting_connector_previews_without_records_and_refuses_an_unlisted_run() {
        let store = [("item:1", "one")];
        let mut kit = Kit::new(&["item".into()]);
        kit.on_register(Some(serde_json::from_str(ACTING).unwrap()));
        drive(&mut kit, |line, out| answer(line, &store, out));
        let failed: Vec<_> = kit.results().iter().filter(|r| !r.passed).collect();
        assert!(failed.is_empty(), "{failed:#?}");
        let names: Vec<_> = kit.results().iter().map(|r| r.name.as_str()).collect();
        assert!(
            names.contains(&"a preview of rename reports no records"),
            "{names:?}"
        );
        assert!(!names.iter().any(|n| n.contains("poke")), "{names:?}");
        assert!(names.contains(&"a run of an action it does not list fails without acting"));
    }

    #[test]
    fn a_preview_that_reports_records_or_a_run_that_acts_anyway_fails() {
        let store = [("item:1", "one")];
        let mut kit = Kit::new(&["item".into()]);
        kit.on_register(Some(serde_json::from_str(ACTING).unwrap()));
        drive(&mut kit, |line, out| {
            let cmd: Value = serde_json::from_str(line).unwrap_or_default();
            let id = cmd["command_id"].as_str().unwrap_or_default();
            match cmd["command"].as_str() {
                Some("preview" | "run") => {
                    out.push(json!({"type":"ack","command_id":id}));
                    out.push(json!({"type":"record","command_id":id,"kind":"item","externalId":"item:1","data":{"name":"x"}}));
                    out.push(
                        json!({"type":"complete","command_id":id,"status":"succeeded",
                        "effects":[{"resource":"item:1","operation":"update"}]}),
                    );
                }
                _ => answer(line, &store, out),
            }
        });
        let failed: Vec<_> = kit
            .results()
            .iter()
            .filter(|r| !r.passed)
            .map(|r| (r.name.as_str(), r.detail.as_str()))
            .collect();
        assert_eq!(failed.len(), 2, "{failed:#?}");
        assert!(failed[0].1.contains("record \"item:1\""), "{failed:#?}");
        assert!(
            failed[1].1.contains("complete=\"succeeded\""),
            "{failed:#?}"
        );
    }

    #[test]
    fn closing_only_the_first_advertised_kind_fails_the_second_exchange() {
        for close_second in [true, false] {
            let mut kit = Kit::new(&["item".into(), "team".into()]);
            kit.on_register(Some(json!({"type":"register","protocol":"v1","connector":"c","version":"1","instance":"c-1",
                "capabilities":{"resync":["item","team"]}})));
            drive(&mut kit, |line, out| {
                let start = out.len();
                answer(line, &[("item:1", "one")], out);
                if line.contains("cmd_resync1") {
                    for frame in &mut out[start..] {
                        if frame["kind"] == "item" {
                            frame["kind"] = json!("team");
                        }
                    }
                    if !close_second {
                        out.retain(|frame| frame["type"] != "snapshot_complete");
                    }
                }
            });
            let check = |name| kit.results().iter().find(|r| r.name == name).unwrap();
            assert!(check("resync item").passed);
            assert_eq!(check("resync team").passed, close_second);
            if !close_second {
                assert!(
                    check("resync team")
                        .detail
                        .contains("snapshot_complete=false")
                );
            }
        }
    }

    #[test]
    fn a_well_behaved_connector_passes_every_check() {
        let store = [("item:1", "one"), ("item:2", "two")];
        let mut kit = Kit::new(&["item".into()]);
        kit.on_register(Some(
            json!({"type":"register","protocol":"v1","connector":"c","version":"1","instance":"c-1",
            "capabilities":{"resync":["item"],"refresh":{"item":["external_ids"]}}}),
        ));
        while let Some(ex) = kit.next_exchange() {
            let mut out = vec![];
            for line in &ex.lines {
                answer(line, &store, &mut out);
            }
            kit.reply(out);
        }
        let failed: Vec<_> = kit.results().iter().filter(|r| !r.passed).collect();
        assert!(failed.is_empty(), "{failed:#?}");
        assert!(kit.results().len() >= 14, "{}", kit.results().len());
    }
}
