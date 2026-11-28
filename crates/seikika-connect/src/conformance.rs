//! Check a connector's registration, resync, refresh, and cancellation over stdio.
//!
//! `seikika connector test` uses this kit. [`run`] starts a connector and checks these behaviors:
//!
//! 1. The connector registers first, and its capabilities name only manifest record kinds.
//! 2. Registration and command responses validate against the [connector message schema].
//! 3. A `resync` of each advertised kind emits records of that kind, `snapshot_complete`, and a
//!    successful `complete`. Every record carries the command ID.
//! 4. A scoped `refresh` returns a record or `not_found` for each requested external ID.
//! 5. A lookup of an unknown external ID returns `not_found`.
//! 6. Repeating the same refresh yields the same records.
//! 7. The connector keeps serving after a `cancel` for an unknown command.
//!
//! Use [`drive_resync`] to inspect raw messages from a single resync.
//!
//! [connector message schema]: https://github.com/seikika/seikika/blob/main/crates/seikika-model/schema/connector-messages.schema.json

use crate::stdio::FrameReader;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

/// The outcome of one connector conformance check.
#[derive(Debug, Clone, Serialize)]
pub struct CheckResult {
    /// Human-readable check name.
    pub name: String,
    /// Whether the observed messages satisfied the check.
    pub passed: bool,
    /// Observed result or failure detail. May be empty.
    pub detail: String,
}

struct Conn {
    _child: Child,
    stdin: ChildStdin,
    lines: FrameReader<BufReader<ChildStdout>>,
}

impl Conn {
    async fn read(&mut self, deadline: tokio::time::Instant) -> Option<Value> {
        if tokio::time::Instant::now() >= deadline {
            return None;
        }
        match tokio::time::timeout_at(deadline, self.lines.next_frame()).await {
            Ok(Ok(Some((message, _)))) => Some(message),
            _ => None,
        }
    }

    async fn send(&mut self, v: &Value) {
        let _ = self.stdin.write_all(format!("{v}\n").as_bytes()).await;
        let _ = self.stdin.flush().await;
    }

    /// Send a command and collect messages until its `complete`.
    async fn exchange(&mut self, cmd: &Value, timeout: Duration) -> Vec<Value> {
        let deadline = tokio::time::Instant::now() + timeout;
        if tokio::time::timeout_at(deadline, self.send(cmd))
            .await
            .is_err()
        {
            return Vec::new();
        }
        let mut out = Vec::new();
        while let Some(m) = self.read(deadline).await {
            let done = m["type"] == "complete" && m["command_id"] == cmd["command_id"];
            out.push(m);
            if done {
                break;
            }
        }
        out
    }
}

// Diagnostics and cursor messages can be unsolicited. The result of a command
// must carry that command's ID even when there is only one request in flight.
fn correlated(m: &Value, id: &str) -> bool {
    match m["type"].as_str() {
        Some("state") => true,
        Some("log") if m.get("command_id").is_none() => true,
        _ => m["command_id"] == id,
    }
}

fn closes_snapshot(msgs: &[Value], kind: &str) -> bool {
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

fn resync_check(msgs: &[Value], kind: &str, id: &str) -> (bool, String) {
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
    (
        acked
            && wrong_kind == 0
            && msgs.iter().all(|m| correlated(m, id))
            && snap
            && complete == "succeeded",
        format!(
            "{} records, ack={acked}, snapshot_complete={snap}, complete={complete}{reason}, wrong kind={wrong_kind}, untagged={untagged}",
            records.len()
        ),
    )
}

fn refresh_succeeded(msgs: &[Value], id: &str, kind: &str, present: &str, missing: &str) -> bool {
    let events: Vec<_> = msgs
        .iter()
        .filter(|m| !matches!(m["type"].as_str(), Some("log" | "state")))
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

fn external_id_kind(reg: &Value) -> Option<&str> {
    reg["capabilities"]["refresh"]
        .as_object()?
        .iter()
        .find_map(|(kind, scopes)| {
            scopes
                .as_array()?
                .iter()
                .any(|v| v == "external_ids")
                .then_some(kind.as_str())
        })
}

async fn empty_refresh(conn: &mut Conn, kind: &str, timeout: Duration) -> bool {
    let id = "cmd_empty";
    let missing = "missing:does-not-exist";
    let body = json!({"command":"refresh","kind":kind,"external_ids":[missing]});
    let frames = conn.exchange(&command(id, body), timeout).await;
    let schema = seikika_model::schema::connector_messages();
    if !frames
        .iter()
        .all(|m| correlated(m, id) && schema.is_valid(m))
    {
        return false;
    }
    let replies: Vec<_> = frames
        .iter()
        .filter(|m| m["type"] != "log" && m["type"] != "state")
        .collect();
    let [ack, miss, done] = replies.as_slice() else {
        return false;
    };
    ack["type"] == "ack"
        && miss["type"] == "not_found"
        && miss["externalId"] == missing
        && miss["kind"] == kind
        && done["type"] == "complete"
        && done["status"] == "succeeded"
}

async fn after_cancel(conn: &mut Conn, kind: Option<&String>, t: Duration) -> bool {
    // 7. cancel for an unknown command, then still serving
    let cancel = json!({"type": "command", "command_id": "cmd_cancel", "command": "cancel", "target": "cmd_unknown"});
    if tokio::time::timeout(t, conn.send(&cancel)).await.is_err() {
        return false;
    }
    match kind {
        Some(kind) => conn
            .exchange(
                &command("cmd_after", json!({"command": "resync", "kinds": [kind]})),
                t,
            )
            .await
            .iter()
            .any(|m| {
                m["type"] == "complete"
                    && m["command_id"] == "cmd_after"
                    && m["status"] == "succeeded"
            }),
        None => true,
    }
}

fn command(id: &str, body: Value) -> Value {
    let mut c = json!({"type": "command", "command_id": id, "reason": "conformance", "priority": "background",
                       "deadline": "2099-01-01T00:00:00Z"});
    c.as_object_mut()
        .unwrap()
        .extend(body.as_object().unwrap().clone());
    c
}

/// Starts a connector and returns the outcomes of its conformance checks in execution order.
///
/// Pass the executable and its arguments separately. Use `envs` to override inherited environment
/// variables and pass the manifest's record kind names in `records`. Inspect each
/// [`CheckResult::passed`] to determine whether the connector passed. If the process fails to
/// start, the only result is a failing `starts` check.
///
/// # Panics
///
/// Panics without a Tokio runtime with process I/O and time enabled.
pub async fn run(
    program: &str,
    args: &[String],
    envs: &[(String, String)],
    records: &[String],
) -> Vec<CheckResult> {
    let mut results = Vec::new();
    let mut check = |name: &str, passed: bool, detail: String| {
        results.push(CheckResult {
            name: name.into(),
            passed,
            detail,
        })
    };
    let child = Command::new(program)
        .args(args)
        .envs(envs.iter().cloned())
        .envs([crate::STDIO_PROTOCOL])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => {
            check("starts", false, format!("cannot start {program}: {e}"));
            return results;
        }
    };
    let stdin = child.stdin.take().unwrap();
    let lines = FrameReader::new(BufReader::new(child.stdout.take().unwrap()));
    let mut conn = Conn {
        _child: child,
        stdin,
        lines,
    };
    let t = Duration::from_secs(30);
    let schema = seikika_model::schema::connector_messages();
    let invalid = |msgs: &[Value]| -> Vec<String> {
        msgs.iter()
            .flat_map(|m| {
                seikika_model::schema::errors(schema, m)
                    .into_iter()
                    .map(|(p, e)| format!("{}{p}: {e}", m["type"]))
            })
            .collect()
    };

    // 1. register
    let reg = conn
        .read(tokio::time::Instant::now() + t)
        .await
        .unwrap_or(Value::Null);
    let ok = reg["type"] == "register";
    let resync_kinds: BTreeSet<String> = reg["capabilities"]["resync"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    let declared: BTreeSet<String> = records.iter().cloned().collect();
    check(
        "registers first",
        ok,
        format!("first message: {}", reg["type"]),
    );
    let errs = invalid(std::slice::from_ref(&reg));
    check(
        "register message is valid",
        ok && errs.is_empty(),
        errs.join("; "),
    );
    let mut advertised = resync_kinds.clone();
    if let Some(refresh) = reg["capabilities"]["refresh"].as_object() {
        advertised.extend(refresh.keys().cloned());
    }
    let extra: Vec<&String> = advertised.difference(&declared).collect();
    check(
        "capabilities only name declared record kinds",
        extra.is_empty(),
        format!("undeclared: {extra:?}"),
    );

    // 3. resync each kind
    let mut resync_errors = Vec::new();
    let mut sample: Option<(String, String)> = None;
    for (i, kind) in resync_kinds.iter().enumerate() {
        let id = format!("cmd_resync{i}");
        let msgs = conn
            .exchange(
                &command(&id, json!({"command": "resync", "kinds": [kind]})),
                t,
            )
            .await;
        let (passed, detail) = resync_check(&msgs, kind, &id);
        check(&format!("resync {kind}"), passed, detail);
        if sample.is_none()
            && reg["capabilities"]["refresh"][kind]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x == "external_ids"))
            && let Some(r) = msgs.iter().find(|m| m["type"] == "record")
        {
            sample = Some((
                kind.clone(),
                r["externalId"].as_str().unwrap_or_default().to_owned(),
            ));
        }
        let keep = 5 - resync_errors.len();
        resync_errors.extend(invalid(&msgs).into_iter().take(keep));
    }
    check(
        "every resync message is valid",
        resync_errors.is_empty(),
        resync_errors.join("; "),
    );

    // 4–6. scoped refresh
    match sample {
        Some((kind, ext)) => {
            let body = json!({"command": "refresh", "kind": kind, "external_ids": [ext, "missing:does-not-exist"]});
            let a = conn
                .exchange(&command("cmd_refresh1", body.clone()), t)
                .await;
            let b = conn.exchange(&command("cmd_refresh2", body), t).await;
            let ids = |msgs: &[Value], ty: &str| -> BTreeSet<String> {
                msgs.iter()
                    .filter(|m| m["type"] == ty)
                    .filter_map(|m| m["externalId"].as_str().map(str::to_owned))
                    .collect()
            };
            let got = ids(&a, "record");
            check(
                "scoped refresh returns exactly the requested ids",
                got == BTreeSet::from([ext.clone()]),
                format!("records: {got:?}"),
            );
            check(
                "an unknown id is reported as not_found",
                ids(&a, "not_found").contains("missing:does-not-exist"),
                format!("not_found: {:?}", ids(&a, "not_found")),
            );
            let data = |msgs: &[Value]| {
                msgs.iter()
                    .filter(|m| m["type"] == "record")
                    .map(|m| m["data"].clone())
                    .collect::<Vec<_>>()
            };
            check("refresh is idempotent", data(&a) == data(&b), String::new());
            check(
                "refreshes acknowledge and complete the requested scope",
                refresh_succeeded(&a, "cmd_refresh1", &kind, &ext, "missing:does-not-exist")
                    && refresh_succeeded(&b, "cmd_refresh2", &kind, &ext, "missing:does-not-exist"),
                format!("first exchange: {} messages, repeat: {}", a.len(), b.len()),
            );
            let mut errs = invalid(&a);
            errs.extend(invalid(&b));
            check(
                "every refresh message is valid",
                errs.is_empty(),
                errs.join("; "),
            );
        }
        None if let Some(kind) = external_id_kind(&reg) => {
            let ok = empty_refresh(&mut conn, kind, t).await;
            check(
                "scoped refresh without a sample record",
                ok,
                "no record was available for a positive lookup; checked an unknown external ID"
                    .into(),
            );
        }
        None => check(
            "scoped refresh",
            true,
            "connector declares no external_ids refresh scope (skipped)".into(),
        ),
    }

    let still = after_cancel(&mut conn, resync_kinds.first(), t).await;
    check("keeps serving after cancel", still, String::new());
    results
}

/// Starts a connector, issues one `resync`, and returns the response messages.
///
/// Pass the executable and its arguments separately. Use `envs` to override inherited
/// environment variables. The returned batch starts after registration and includes the matching
/// `complete` message if received. It can be partial if the process stops responding or emits
/// invalid JSON. Check the completion status if you require a successful resync.
///
/// # Errors
///
/// Returns an error if the process fails to start, the first message is missing or isn't a
/// registration, or no response messages arrive.
///
/// # Panics
///
/// Panics without a Tokio runtime with process I/O and time enabled.
pub async fn drive_resync(
    program: &str,
    args: &[String],
    envs: &[(String, String)],
    kinds: &[String],
) -> Result<Vec<Value>, String> {
    let mut child = Command::new(program)
        .args(args)
        .envs(envs.iter().cloned())
        .envs([crate::STDIO_PROTOCOL])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("cannot start {program}: {e}"))?;
    let stdin = child.stdin.take().unwrap();
    let lines = FrameReader::new(BufReader::new(child.stdout.take().unwrap()));
    let mut conn = Conn {
        _child: child,
        stdin,
        lines,
    };
    let t = Duration::from_secs(60);
    let reg = conn
        .read(tokio::time::Instant::now() + t)
        .await
        .ok_or_else(|| "connector did not register".to_owned())?;
    if reg["type"] != "register" {
        return Err(format!(
            "first message was {}, expected register",
            reg["type"]
        ));
    }
    if !seikika_model::schema::connector_messages().is_valid(&reg) {
        return Err("invalid connector registration".into());
    }
    let id = "cmd_drive";
    let msgs = conn
        .exchange(
            &command(id, json!({"command": "resync", "kinds": kinds})),
            t,
        )
        .await;
    if msgs.is_empty() {
        return Err("no messages for resync".into());
    }
    if !msgs.iter().all(|m| correlated(m, id)) {
        return Err("response carries a missing or mismatched command ID".into());
    }
    Ok(msgs)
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
}
