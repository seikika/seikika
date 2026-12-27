//! Implement the record reads for a connector and serve them over stdio or HTTP.
//!
//! Implement [`Source`] and use [`Out`] to report the results of each command. The transport
//! sends registration, acknowledgement, and completion messages for you. Keep stdout reserved
//! for protocol messages in stdio mode. Use stderr or [`Out::log`] for diagnostics.
//!
//! # Examples
//!
//! This connector serves one record kind. Add `seikika-connect`, `serde_json`, and `tokio` with
//! `macros` and `rt` enabled to your binary crate. The example compiles as a doctest and waits
//! for portal commands when run as a binary. Use `seikika connector test` with a manifest that
//! declares `example-item` to exercise the protocol.
//!
//! ```no_run
//! use seikika_connect::sdk::{Out, Source, run_stdio};
//! use serde_json::{Value, json};
//!
//! struct Example;
//!
//! impl Source for Example {
//!     fn name(&self) -> &str { "example" }
//!     fn version(&self) -> &str { env!("CARGO_PKG_VERSION") }
//!
//!     fn capabilities(&self) -> Value {
//!         json!({"refresh": {"example-item": ["external_ids"]}, "resync": ["example-item"]})
//!     }
//!
//!     async fn handle(&mut self, command: &Value, out: &mut Out) -> Result<(), String> {
//!         const KIND: &str = "example-item";
//!         const ID: &str = "example:alpha";
//!         let item = || json!({"title": "Alpha"});
//!         match command["command"].as_str() {
//!             Some("refresh") if command["kind"] == KIND => {
//!                 let ids = command["external_ids"].as_array().ok_or("external_ids required")?;
//!                 for id in ids {
//!                     let id = id.as_str().ok_or("expected a string id")?;
//!                     if id == ID {
//!                         out.record(KIND, id, item());
//!                     } else {
//!                         out.not_found(KIND, id);
//!                     }
//!                 }
//!             }
//!             Some("resync") if command["kinds"].as_array().is_some_and(|k| k.contains(&json!(KIND))) => {
//!                 out.record(KIND, ID, item());
//!                 out.snapshot_complete(KIND);
//!             }
//!             _ => return Err("unsupported command or kind".into()),
//!         }
//!         Ok(())
//!     }
//! }
//!
//! #[tokio::main(flavor = "current_thread")]
//! async fn main() {
//!     run_stdio(Example).await;
//! }
//! ```

use serde_json::{Value, json};
use std::collections::VecDeque;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

/// Supplies a connector's registration and command handlers.
///
/// The SDK calls the handler one command at a time. Make repeated reads safe: Seikika delivers
/// at least once, so the same command id can arrive again after a restart, and a second refresh of
/// the same scope should return the same records when the upstream data is unchanged.
///
/// The transport acknowledges each command as it arrives and keeps reading while a handler runs.
/// When the command's `deadline` passes, or Seikika sends `cancel` for it, the transport drops the
/// handler's future, sends the messages already written to [`Out`], and completes the command
/// `cancelled`. A command whose deadline has already passed is completed without calling the
/// handler.
#[allow(async_fn_in_trait)]
pub trait Source {
    /// Returns the connector name declared in the portal manifest.
    fn name(&self) -> &str;
    /// Returns the connector package version reported during registration.
    ///
    /// Use `env!("CARGO_PKG_VERSION")` in your connector crate to report its version.
    fn version(&self) -> &str;
    /// Returns the control capabilities reported during registration.
    ///
    /// Set `refresh` to an object mapping record kinds to lists of supported scopes, such as
    /// `external_ids`. Set `resync` to the list of kinds this connector can read in full.
    fn capabilities(&self) -> Value;
    /// Handles one command and writes result messages to `out`.
    ///
    /// Read the requested `kind` and scope for `refresh`, or the requested `kinds` for `resync`.
    /// A connector that lists actions in `capabilities.actions` also gets `preview` and `run`
    /// for them: answer a preview with [`Out::effect`], [`Out::warning`], [`Out::blocker`] and
    /// [`Out::plan`], changing nothing; carry out a run, report what it wrote as records and its
    /// values with [`Out::output`], and treat a repeated `run_id` as the same run.
    /// A connector that lists `capabilities.reads` also gets `read`, about the one record in
    /// `external_ids`: answer with [`Out::output`], or [`Out::not_found`]. Seikika starts a
    /// process for each `read` and stores nothing of the answer.
    /// Finish a full read with [`Out::snapshot_complete`]. For an external ID refresh, report
    /// each requested ID even when the source cannot find it.
    ///
    /// # Errors
    ///
    /// Return an error message if the request is unsupported or the read fails. The SDK sends a
    /// `failed` completion with error code `source`. Messages already written to `out` are still
    /// sent, so emit a snapshot completion marker only after a successful full read of its kind.
    async fn handle(&mut self, command: &Value, out: &mut Out) -> Result<(), String>;

    /// Called with the portal's `welcome` once it accepts the registration, before any command.
    /// It names the portal's features and, if one was kept, the connector-wide cursor in
    /// `state`. A portal without `welcome` never calls this. The default does nothing.
    fn welcome(&mut self, welcome: &Value) {
        let _ = welcome;
    }

    /// Waits until the source has changed, and returns the kinds to read again in full.
    ///
    /// The SDK polls this between commands, if the portal's `welcome` lists `open`. It then opens
    /// a `resync` of the kinds itself, and passes that to [`Source::handle`]. The future is
    /// dropped whenever a command arrives, so keep what it learned in `self`. Name only kinds
    /// that `capabilities.resync` lists. The default never returns, for a source that is read
    /// only when the portal asks.
    async fn changed(&mut self) -> Vec<String> {
        std::future::pending().await
    }
}

/// A record's size on the wire that still fits a frame, with room for a time and the line's end.
const MAX_RECORD: usize = seikika_connect_core::stdio::MAX_FRAME_BYTES - 1024;
/// How much of a diagnostic text is sent.
const MAX_TEXT: usize = 4096;
/// How many errors a completion lists. Seikika keeps fewer.
const MAX_ERRORS: usize = 100;

/// The bytes `value` takes as JSON. Escapes can make that several times its text.
fn encoded_len(value: &Value) -> usize {
    struct Count(usize);
    impl std::io::Write for Count {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0 += bytes.len();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    serde_json::to_writer(&mut count, value).map_or(usize::MAX, |()| count.0)
}

/// The start of a diagnostic text, such as a tool's whole output.
fn brief(text: &str) -> String {
    let end = text.floor_char_boundary(MAX_TEXT);
    match end < text.len() {
        true => format!("{}…", &text[..end]),
        false => text.to_owned(),
    }
}

/// Values that nobody should see, and text without them.
#[derive(Debug, Clone, Default)]
pub struct Hidden(Vec<String>);

impl Hidden {
    /// Hide `secret`, as it is and as JSON writes it.
    pub fn add(&mut self, secret: &str) {
        let quoted = json!(secret).to_string();
        for form in [secret, quoted.trim_matches('"')] {
            if !form.is_empty() && !self.0.iter().any(|h| h == form) {
                self.0.push(form.to_owned());
            }
        }
        // A secret may contain another one.
        self.0.sort_by_key(|h| std::cmp::Reverse(h.len()));
    }

    /// `text` with `***` in place of each hidden value.
    pub fn clear(&self, text: &str) -> String {
        let clear = |text: String, hidden: &String| match text.contains(hidden) {
            true => text.replace(hidden, "***"),
            false => text,
        };
        self.0.iter().fold(text.to_owned(), clear)
    }

    /// [`Hidden::clear`] for each string in `value`, and for a number that is one.
    pub fn clear_in(&self, value: &mut Value) {
        match value {
            Value::String(s) => *s = self.clear(s),
            Value::Array(items) => items.iter_mut().for_each(|i| self.clear_in(i)),
            Value::Object(fields) => fields.values_mut().for_each(|v| self.clear_in(v)),
            Value::Number(n) => {
                let text = n.to_string();
                if self.0.contains(&text) {
                    *value = json!("***");
                }
            }
            _ => {}
        }
    }
}

/// Buffers messages and completion counts for the current command.
///
/// The transport makes this value available to [`Source::handle`] and sends the buffered
/// messages after the handler returns.
pub struct Out {
    lines: Vec<Value>,
    command_id: Option<String>,
    records: u64,
    not_found: u64,
    errors: Vec<Value>,
    /// The features the portal's `welcome` listed, or `None` before a `welcome`: then the
    /// portal may be a release that knows only the first release's messages.
    features: Option<Vec<String>>,
    retry_after: Option<u64>,
    /// The action fields of the `complete`: effects, warnings, blockers, plan, outputs, tracks.
    result: serde_json::Map<String, Value>,
    /// What [`Out::hide`] keeps out of the messages.
    hidden: Hidden,
}

impl Out {
    fn new(command_id: Option<String>) -> Self {
        Out {
            lines: Vec::new(),
            command_id,
            records: 0,
            not_found: 0,
            errors: Vec::new(),
            features: None,
            retry_after: None,
            result: serde_json::Map::new(),
            hidden: Hidden::default(),
        }
    }

    /// Keeps `secret` out of this command's messages: logs, errors, effects, warnings, blockers
    /// and outputs show `***` instead. A `plan` is returned to the connector as it was given, so
    /// do not put a secret in it.
    pub fn hide(&mut self, secret: &str) {
        self.hidden.add(secret);
    }

    /// `text` as it may be sent. The secrets go first, or a cut could leave a part of one.
    fn shown(&self, text: &str) -> String {
        brief(&self.hidden.clear(text))
    }

    /// The messages as they may be sent.
    fn cleared(&self, mut lines: Vec<Value>) -> Vec<Value> {
        const TEXT: [&str; 6] = [
            "message", "errors", "effects", "warnings", "blockers", "outputs",
        ];
        if !self.hidden.0.is_empty() {
            for line in &mut lines {
                for key in TEXT {
                    if let Some(value) = line.get_mut(key) {
                        self.hidden.clear_in(value);
                    }
                }
            }
        }
        lines
    }

    /// Whether the portal's `welcome` listed `feature`, such as `progress`. Without a `welcome`,
    /// none is listed.
    pub fn has(&self, feature: &str) -> bool {
        self.features.iter().flatten().any(|f| f == feature)
    }

    /// Reports how far the command has got, if the portal accepts `progress`; otherwise does
    /// nothing. `unit` names what `done` and `total` count, such as `records`.
    pub fn progress(&mut self, done: u64, total: Option<u64>, unit: &str) {
        if let (true, Some(c)) = (self.has("progress"), &self.command_id) {
            let mut m = json!({"type": "progress", "command_id": c, "done": done, "unit": unit});
            if let Some(t) = total {
                m["total"] = json!(t);
            }
            self.lines.push(m);
        }
    }

    /// Asks Seikika to deliver the command again after `secs` if the handler then returns an
    /// error: for a temporary upstream failure, not a wrong configuration. Without the portal's
    /// `retry` feature the failure is final, as before.
    pub fn retry_after(&mut self, secs: u64) {
        self.retry_after = Some(secs);
    }

    /// Reports one cursor for the whole connector, such as a change-log position every kind
    /// shares, if the portal accepts `connector_state`; returns whether it was sent. Seikika
    /// keeps it once this command succeeds and returns it in the next `welcome`.
    pub fn connector_state(&mut self, cursor: &str) -> bool {
        if !self.has("connector_state") {
            return false;
        }
        let mut m = json!({"type": "state", "cursor": cursor});
        if let Some(c) = &self.command_id {
            m["command_id"] = json!(c);
        }
        self.lines.push(m);
        true
    }

    fn push_result(&mut self, key: &str, value: Value) {
        match self.result.get_mut(key).and_then(Value::as_array_mut) {
            Some(list) => list.push(value),
            None => {
                self.result.insert(key.into(), json!([value]));
            }
        }
    }

    /// For a `preview`: one change the run would make, such as
    /// `{"resource": "github:installation/4413", "operation": "grant"}`. For a `run`: one change
    /// it made; Seikika fails a run that reports an effect the requester did not confirm.
    pub fn effect(&mut self, effect: Value) {
        self.push_result("effects", effect);
    }

    /// For a `preview`: something the requester should know before confirming.
    pub fn warning(&mut self, message: &str) {
        self.push_result("warnings", json!(message));
    }

    /// For a `preview`: why the action cannot run now. Seikika refuses to run it.
    pub fn blocker(&mut self, message: &str) {
        self.push_result("blockers", json!(message));
    }

    /// For a `preview`: what the connector wants back with the run, such as ids it resolved.
    /// Seikika binds it to the confirmation and returns it unchanged as the run's `plan`.
    pub fn plan(&mut self, plan: Value) {
        self.result.insert("plan".into(), plan);
    }

    /// For a `run`: one value it produced, readable as `outputs.<name>` by the postcondition.
    /// For a `read`: one part of the answer.
    pub fn output(&mut self, name: &str, value: Value) {
        let outputs = self.result.entry("outputs").or_insert_with(|| json!({}));
        outputs[name] = value;
    }

    /// For a `run` that carries on after it returns, such as a dispatched workflow: the record
    /// that reports it. Seikika refreshes that record until its `data.state` is `succeeded`,
    /// `failed` or `cancelled`.
    pub fn tracks(&mut self, kind: &str, external_id: &str) {
        self.result.insert(
            "tracks".into(),
            json!({"kind": kind, "externalId": external_id}),
        );
    }

    /// For a `run`: where it carries on, such as a workflow run and its page, shown with the
    /// run. Sent at once if the portal accepts `actions`; otherwise does nothing.
    pub fn external(&mut self, id: &str, url: Option<&str>) {
        if let (true, Some(c)) = (self.has("actions"), &self.command_id) {
            let mut external = json!({"id": id});
            if let Some(u) = url {
                external["url"] = json!(u);
            }
            self.lines
                .push(json!({"type": "ack", "command_id": c, "external": external}));
        }
    }

    /// Reports a failure that affects part of the command, such as one id whose lookup failed.
    ///
    /// The command still completes, as `partial` instead of `succeeded`. Return an error from
    /// [`Source::handle`] instead when nothing useful was read.
    pub fn error(&mut self, code: &str, message: &str, external_id: Option<&str>) {
        let mut e = json!({"code": code, "message": self.shown(message)});
        if let Some(id) = external_id {
            e["externalId"] = json!(id);
        }
        self.errors.push(e);
    }

    /// Reports a resume point for `refresh … since` on `kind`. Seikika keeps it once this command
    /// succeeds, and sends it back as `since` when a freshness policy needs the kind again. A
    /// portal that sent no `welcome` gets the cursor untagged, as its release expects, and keeps
    /// it at once.
    pub fn state(&mut self, kind: &str, cursor: &str) {
        let mut m = json!({"type": "state", "kind": kind, "cursor": cursor});
        if let (Some(_), Some(c)) = (&self.features, &self.command_id) {
            m["command_id"] = json!(c);
        }
        self.lines.push(m);
    }

    /// Reports the current data for a record and increments the completion's record count.
    ///
    /// Use a connector-declared record kind and a stable external ID such as `example:alpha`.
    /// The ID needs a lowercase alphanumeric or hyphenated prefix, a colon, and a nonempty
    /// suffix. Supply the data object expected by the portal's mapping for that kind.
    ///
    /// A record whose JSON is larger than a protocol frame (8 MiB) would end the connector's
    /// session. It is left out with a warning, so a full read removes an earlier version of it.
    pub fn record(&mut self, kind: &str, external_id: &str, data: Value) {
        self.push_record(kind, external_id, data, None);
    }

    fn push_record(&mut self, kind: &str, external_id: &str, data: Value, observed: Option<u64>) {
        let mut m =
            json!({"type": "record", "kind": kind, "externalId": external_id, "data": data});
        if let Some(c) = &self.command_id {
            m["command_id"] = json!(c);
        }
        let size = encoded_len(&m);
        if size > MAX_RECORD {
            let what = format!(
                "{external_id}: the {kind} record takes {size} bytes, more than {MAX_RECORD}; skipped"
            );
            return self.log("warn", &what);
        }
        if let Some(at) = observed {
            m["observed_at"] = json!(crate::hub::rfc3339(at));
        }
        self.records += 1;
        self.lines.push(m);
    }

    /// Reports a record as [`Self::record`] does, with the time the source was read.
    ///
    /// Pass whole Unix seconds. The time goes in the envelope's `observed_at`, not in `data`,
    /// so reading an unchanged source twice yields identical data. Mappings read it as
    /// `observedAt`.
    pub fn record_observed(&mut self, kind: &str, external_id: &str, data: Value, unix_secs: u64) {
        self.push_record(kind, external_id, data, Some(unix_secs));
    }

    /// Reports an explicit deletion of a known record in the source.
    ///
    /// Use [`Self::not_found`] when reporting a lookup miss during a scoped refresh.
    pub fn delete(&mut self, kind: &str, external_id: &str) {
        let mut m = json!({"type": "delete", "kind": kind, "externalId": external_id});
        if let Some(c) = &self.command_id {
            m["command_id"] = json!(c);
        }
        self.lines.push(m);
    }

    /// Reports that a requested external ID could not be found during a scoped refresh.
    ///
    /// This accounts for the ID in the refresh result. Use [`Self::delete`] to request removal.
    pub fn not_found(&mut self, kind: &str, external_id: &str) {
        self.not_found += 1;
        if let Some(c) = &self.command_id {
            self.lines.push(json!({"type": "not_found", "kind": kind, "externalId": external_id, "command_id": c}));
        }
    }

    /// Marks the end of a full read of `kind` during a resync.
    ///
    /// Emit this marker after all records for the kind, including after a successful empty
    /// read. The portal can use it to reconcile records absent from the snapshot.
    pub fn snapshot_complete(&mut self, kind: &str) {
        if let Some(c) = &self.command_id {
            self.lines
                .push(json!({"type": "snapshot_complete", "kind": kind, "command_id": c}));
        }
    }

    /// Sends people a notification in the portal, if its `welcome` lists `notifications` (the
    /// manifest sets `notify: true` on this connector); returns whether it was sent.
    ///
    /// `id` is the connector's own id for what this is about: the same one again updates that
    /// notification instead of sending another. Only people who may view `entity` see it. Put
    /// the optional fields, such as `body`, `to`, `severity`, `topic` and `link`, in `more`.
    pub fn notify(&mut self, id: &str, entity: &str, title: &str, more: Value) -> bool {
        if !self.has("notifications") {
            return false;
        }
        let mut m = json!({"type": "notification", "id": id, "entity": entity, "title": title});
        for (key, value) in more.as_object().into_iter().flatten() {
            m[key] = value.clone();
        }
        self.lines.push(m);
        true
    }

    /// Takes back the notification this connector sent with `id`, such as when an incident is
    /// over; returns whether the portal accepts notifications.
    pub fn withdraw_notification(&mut self, id: &str) -> bool {
        if !self.has("notifications") {
            return false;
        }
        self.lines
            .push(json!({"type": "notification", "id": id, "withdrawn": true}));
        true
    }

    /// Adds a diagnostic log message to the command's output.
    ///
    /// Use a protocol level such as `info`, `warn`, or `error`. Keep credentials out of `message`.
    pub fn log(&mut self, level: &str, message: &str) {
        let message = self.shown(message);
        self.lines
            .push(json!({"type": "log", "level": level, "message": message}));
    }
}

/// The registration. It leaves out `protocol`, which means v1: releases through v0.5.0 refuse a
/// `register` that names it, and the portal's `welcome` states the version instead.
fn register(src: &impl Source, instance: &str) -> Value {
    json!({"type": "register", "connector": src.name(), "version": src.version(),
           "instance": instance, "capabilities": src.capabilities()})
}

fn complete(id: &str, status: &str, out: &Out, extra: Option<Value>) -> Value {
    let kept = out.errors.iter().take(MAX_ERRORS);
    let errors: Vec<Value> = kept.cloned().chain(extra).collect();
    let mut m = json!({"type": "complete", "command_id": id, "status": status,
                       "counts": {"records": out.records, "not_found": out.not_found}});
    if !errors.is_empty() {
        m["errors"] = json!(errors);
    }
    for (k, v) in &out.result {
        m[k] = v.clone();
    }
    m
}

/// The `complete` for a handler that returned `result`: `succeeded`, `partial` when it reported
/// errors, or `failed`, retryable if it asked and the portal accepts `retry`.
fn outcome(id: &str, out: &Out, result: Result<(), String>) -> Value {
    match result {
        Ok(()) if out.errors.is_empty() => complete(id, "succeeded", out, None),
        Ok(()) => complete(id, "partial", out, None),
        Err(e) => {
            let mut err = json!({"code": "source", "message": out.shown(&e)});
            if let (true, Some(secs)) = (out.has("retry"), out.retry_after) {
                err["retryable"] = json!(true);
                err["retry_after"] = json!(secs);
            }
            complete(id, "failed", out, Some(err))
        }
    }
}

/// Work the connector starts itself (`open`), such as a refresh for a webhook burst or a
/// subscription update, or its own scheduled full read.
///
/// Build one from the portal's `welcome`, which [`Source::welcome`] receives; a portal whose
/// `welcome` does not list `open` gets `None`, and the connector should wait for a command
/// instead. Write results to [`Opened::out`] as in [`Source::handle`], then send what
/// [`Opened::finish`] returns, in order and in one batch, with [`push`]. Seikika tracks the work
/// like a command it sent, but never delivers it again: if the connector stops first, the work
/// fails and the connector opens it again. A connector that [`run_stdio`] runs has no [`push`]: it
/// says what to read again through [`Source::changed`].
pub struct Opened {
    open: Value,
    out: Out,
}

impl Opened {
    /// A refresh of `external_ids` of `kind`, if `welcome` lists `open`. The portal refuses it
    /// unless `capabilities.refresh` lists `external_ids` for `kind`.
    pub fn refresh(welcome: &Value, kind: &str, external_ids: &[&str]) -> Option<Self> {
        Self::new(
            welcome,
            json!({"command": "refresh", "kind": kind, "external_ids": external_ids}),
        )
    }

    /// A full read of `kinds`, if `welcome` lists `open`. Finish each kind with
    /// [`Out::snapshot_complete`], as for a portal's `resync`; the portal refuses kinds that
    /// `capabilities.resync` does not list.
    pub fn resync(welcome: &Value, kinds: &[&str]) -> Option<Self> {
        Self::new(welcome, json!({"command": "resync", "kinds": kinds}))
    }

    fn new(welcome: &Value, mut open: Value) -> Option<Self> {
        let features = features_of(welcome);
        if !features.iter().any(|f| f == "open") {
            return None;
        }
        let id = opened_id();
        open["type"] = json!("open");
        open["command_id"] = json!(id);
        let mut out = Out::new(Some(id));
        out.features = Some(features);
        Some(Opened { open, out })
    }

    /// Says why the connector opened the work, such as `push: org/repo`; shown on the command.
    #[must_use]
    pub fn reason(mut self, reason: &str) -> Self {
        self.open["reason"] = json!(reason);
        self
    }

    /// The id the connector chose: `cmd_` and a letter, so it never matches one Seikika assigns.
    pub fn command_id(&self) -> &str {
        self.open["command_id"].as_str().unwrap_or_default()
    }

    /// Where results go, as for a command Seikika sent.
    pub fn out(&mut self) -> &mut Out {
        &mut self.out
    }

    /// `open`, the results, and the `complete` that `result` calls for, as one batch.
    pub fn finish(mut self, result: Result<(), String>) -> Vec<Value> {
        let id = self.command_id().to_owned();
        let mut lines = vec![self.open.take()];
        lines.append(&mut self.out.lines);
        lines.push(outcome(&id, &self.out, result));
        self.out.cleared(lines)
    }
}

/// A fresh id for opened work: unique within the process, and across restarts by the clock.
fn opened_id() -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_micros());
    format!("cmd_open{micros:x}n{n:x}")
}

/// Where the transport sends what a connector writes.
#[allow(async_fn_in_trait)]
trait Emit {
    async fn emit(&mut self, msgs: Vec<Value>);
}

struct Stdout(tokio::io::Stdout);

impl Emit for Stdout {
    async fn emit(&mut self, msgs: Vec<Value>) {
        for m in msgs {
            let _ = self.0.write_all(format!("{m}\n").as_bytes()).await;
        }
        let _ = self.0.flush().await;
    }
}

/// What a running command's transport heard while the handler ran.
enum Interrupt {
    Cancelled,
    Deadline,
}

/// When the command must stop: the end of its deadline's second, the moment Seikika would mark
/// it `timed_out`.
fn deadline_of(cmd: &Value) -> Option<tokio::time::Instant> {
    let secs = cmd["deadline"]
        .as_str()
        .and_then(seikika_connect_core::time::parse_rfc3339)?;
    let left = (secs * 1000 + 999).saturating_sub(crate::hub::now_ms());
    Some(tokio::time::Instant::now() + Duration::from_millis(left))
}

/// The next message from the portal, or the `open` of a full read once the source has changed.
/// `None` when `rx` closes.
async fn next(
    src: &mut impl Source,
    rx: &mut mpsc::Receiver<Value>,
    may_open: bool,
) -> Option<Value> {
    loop {
        tokio::select! {
            biased;
            message = rx.recv() => return message,
            kinds = src.changed(), if may_open => if !kinds.is_empty() {
                return Some(json!({"type": "open", "command": "resync",
                    "command_id": opened_id(), "kinds": kinds, "reason": "the source changed"}));
            },
        }
    }
}

/// Serves commands from `rx` one at a time, acknowledging each on arrival and honouring
/// deadlines and `cancel`. Returns when `rx` closes and the queue is empty.
async fn serve(
    src: &mut impl Source,
    rx: &mut mpsc::Receiver<Value>,
    emit: &mut impl Emit,
    mut features: Option<Vec<String>>,
) {
    let mut queue: VecDeque<Value> = VecDeque::new();
    let mut closed = false;
    loop {
        let cmd = match queue.pop_front() {
            Some(c) => c,
            None if closed => return,
            None => {
                let may_open = features.iter().flatten().any(|f| f == "open");
                match next(src, rx, may_open).await {
                    Some(c) if c["type"] == "open" => c,
                    Some(c) => match accept(c, &mut queue, emit).await {
                        Some(c) => c,
                        None => continue,
                    },
                    None => return,
                }
            }
        };
        // A `welcome` read while a command ran waits its turn in the queue, so commands after
        // it see its features.
        if cmd["type"] == "welcome" {
            features = Some(features_of(&cmd));
            src.welcome(&cmd);
            continue;
        }
        let id = cmd["command_id"].as_str().unwrap_or_default().to_owned();
        let mut out = Out::new(Some(id.clone()));
        out.features.clone_from(&features);
        let deadline = deadline_of(&cmd);
        if deadline.is_some_and(|d| d <= tokio::time::Instant::now()) {
            let late = json!({"code": "deadline_exceeded", "message": "the command's deadline passed before it started"});
            emit.emit(vec![complete(&id, "cancelled", &out, Some(late))])
                .await;
            continue;
        }
        let interrupt = {
            let handler = src.handle(&cmd, &mut out);
            tokio::pin!(handler);
            let sleep = tokio::time::sleep_until(deadline.unwrap_or_else(|| {
                tokio::time::Instant::now() + Duration::from_secs(86_400 * 365)
            }));
            tokio::pin!(sleep);
            loop {
                tokio::select! {
                    result = &mut handler => break Ok(result),
                    () = &mut sleep => break Err(Interrupt::Deadline),
                    next = rx.recv(), if !closed => match next {
                        None => closed = true,
                        Some(c) => {
                            if c["command"] == "cancel" && c["target"] == id.as_str() {
                                break Err(Interrupt::Cancelled);
                            }
                            if let Some(c) = accept(c, &mut queue, emit).await {
                                queue.push_back(c);
                            }
                        }
                    },
                }
            }
        };
        let mut lines = std::mem::take(&mut out.lines);
        // Work the source asked for is announced in the batch that holds its results.
        if cmd["type"] == "open" {
            lines.insert(0, cmd);
        }
        lines.push(match interrupt {
            Ok(result) => outcome(&id, &out, result),
            Err(Interrupt::Deadline) => complete(&id, "cancelled", &out, Some(json!({"code": "deadline_exceeded", "message": "the command passed its deadline"}))),
            Err(Interrupt::Cancelled) => complete(&id, "cancelled", &out, Some(json!({"code": "cancelled", "message": "cancelled by Seikika"}))),
        });
        emit.emit(out.cleared(lines)).await;
    }
}

fn features_of(welcome: &Value) -> Vec<String> {
    welcome["features"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f.as_str().map(str::to_owned))
        .collect()
}

/// Handles one incoming line: acknowledge a command, or apply a cancel to the queue. Returns
/// the command, or a `welcome`, when it should be taken in turn.
async fn accept(c: Value, queue: &mut VecDeque<Value>, emit: &mut impl Emit) -> Option<Value> {
    if c["type"] == "welcome" {
        return Some(c);
    }
    if c["command"] == "cancel" {
        let target = c["target"].as_str().unwrap_or_default();
        if let Some(pos) = queue.iter().position(|q| q["command_id"] == target) {
            queue.remove(pos);
            let out = Out::new(None);
            emit.emit(vec![complete(target, "cancelled", &out, None)])
                .await;
            return None;
        }
        // Not queued here: a run that finished but carries on elsewhere (`tracks`) is stopped by
        // the handler, which gets the cancel as a command of its own.
        if c["command_id"].is_null() {
            return None;
        }
    }
    emit.emit(vec![json!({"type": "ack", "command_id": c["command_id"]})])
        .await;
    Some(c)
}

/// Runs an in-image connector over newline-delimited JSON on stdin and stdout.
///
/// Run this on a Tokio runtime. It registers on stdout, then serves commands one at a time until
/// stdin closes. Each command is acknowledged on arrival. The portal's `welcome` is handed to
/// [`Source::welcome`]; other messages a newer portal may send are skipped, and a line that is not
/// JSON is skipped with a `log` warning. Output write failures are discarded. If the host explicitly
/// selects an unsupported wire major, this function reports it on stderr and returns before
/// registration. Send application diagnostics to stderr so stdout stays machine-readable.
///
/// # Panics
///
/// Panics if polled outside a Tokio runtime.
pub async fn run_stdio(mut src: impl Source) {
    let (key, version) = crate::STDIO_PROTOCOL;
    if std::env::var_os(key).is_some_and(|v| v != version) {
        eprintln!("unsupported Seikika connector protocol");
        return;
    }
    let mut stdout = Stdout(tokio::io::stdout());
    let instance = format!("{}-{}", src.name(), std::process::id());
    stdout.emit(vec![register(&src, &instance)]).await;
    let (tx, mut rx) = mpsc::channel(64);
    let (warn_tx, mut warn_rx) = mpsc::unbounded_channel::<Value>();
    tokio::spawn(async move {
        let mut lines = BufReader::new(tokio::io::stdin()).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            match serde_json::from_str::<Value>(&line) {
                Ok(cmd) if cmd["type"] == "command" || cmd["type"] == "welcome" => {
                    if tx.send(cmd).await.is_err() {
                        return;
                    }
                }
                // A message type this SDK does not know comes from a newer portal: skip it.
                Ok(other) if other.is_object() => {}
                _ => {
                    let shown: String = line.chars().take(80).collect();
                    let _ = warn_tx.send(json!({"type": "log", "level": "warn",
                        "message": format!("skipped a line that is not a JSON command: {shown}")}));
                }
            }
        }
    });
    let mut forward = WithWarnings {
        out: stdout,
        warnings: &mut warn_rx,
    };
    serve(&mut src, &mut rx, &mut forward, None).await;
}

/// Writes pending warnings before each emit.
struct WithWarnings<'a, E> {
    out: E,
    warnings: &'a mut mpsc::UnboundedReceiver<Value>,
}

impl<E: Emit> Emit for WithWarnings<'_, E> {
    async fn emit(&mut self, mut msgs: Vec<Value>) {
        let mut warnings = Vec::new();
        while let Ok(w) = self.warnings.try_recv() {
            warnings.push(w);
        }
        warnings.append(&mut msgs);
        self.out.emit(warnings).await;
    }
}

fn jitter() -> u64 {
    // Jitter only spreads retries out; the clock's sub-second digits are random enough.
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    u64::from(n).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

struct Remote {
    http: reqwest::Client,
    url: String,
    name: String,
    token: Option<String>,
    /// With the portal's `batch_sequence`: this instance and the last batch number sent.
    numbered: Option<(String, std::sync::atomic::AtomicU64)>,
}

impl Remote {
    fn auth(&self, r: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.token {
            Some(t) => r.bearer_auth(t),
            None => r.header("x-seikika-connector", &self.name),
        }
    }

    /// Posts one batch, numbered `seq` when the portal orders batches. Returns the response body.
    async fn post(&self, msgs: &[Value], seq: Option<u64>) -> Result<Value, PostError> {
        let mut r = self.auth(self.http.post(format!("{}/v1/ingest", self.url)).json(msgs));
        if let (Some((instance, _)), Some(seq)) = (&self.numbered, seq) {
            r = r
                .header("seikika-instance", instance)
                .header("seikika-batch", seq.to_string());
        }
        let resp = r
            .send()
            .await
            .map_err(|e| PostError::Failed(e.to_string()))?;
        let expected = resp
            .headers()
            .get("seikika-batch-expected")
            .and_then(|v| v.to_str().ok()?.parse().ok());
        match (resp.status(), expected) {
            (s, Some(n)) if s == reqwest::StatusCode::CONFLICT => Err(PostError::Expected(n)),
            (s, _) if s.is_client_error() => Err(PostError::Rejected(s.to_string())),
            (s, _) if !s.is_success() => Err(PostError::Failed(s.to_string())),
            _ => Ok(resp.json().await.unwrap_or_default()),
        }
    }
}

/// Why a post did not apply.
enum PostError {
    /// The portal refused the batch as invalid (4xx): sending it again cannot help.
    Rejected(String),
    /// The portal expects batch number `n` first: an earlier batch never arrived.
    Expected(u64),
    /// The request failed or the portal had an error (5xx): try again.
    Failed(String),
}

impl std::fmt::Display for PostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PostError::Rejected(e) => write!(f, "the portal rejected the batch: {e}"),
            PostError::Expected(n) => write!(f, "the portal expects batch {n} first"),
            PostError::Failed(e) => write!(f, "{e}"),
        }
    }
}

/// How much one request to a portal holds, in bytes, unless a single message takes more. Releases
/// before 0.20 refuse a body over 2 MiB.
const MAX_BATCH: usize = 1536 * 1024;

/// `msgs` in order, in parts of about [`MAX_BATCH`].
fn batches(msgs: Vec<Value>) -> Vec<Vec<Value>> {
    let mut parts = vec![Vec::new()];
    let mut size = 0;
    for m in msgs {
        let more = encoded_len(&m) + 1;
        if size > 0 && size + more > MAX_BATCH {
            parts.push(Vec::new());
            size = 0;
        }
        size += more;
        parts.last_mut().expect("never empty").push(m);
    }
    parts
}

impl Emit for &Remote {
    /// Sends the messages in as many requests as they need. When one of them does not arrive, the
    /// rest is not sent: a completion must not vouch for records that the portal never got.
    async fn emit(&mut self, msgs: Vec<Value>) {
        for part in batches(msgs) {
            if !self.deliver(part).await {
                return;
            }
        }
    }
}

impl Remote {
    /// Whether the portal has the batch. Retries with jittered backoff, except a batch that the
    /// portal rejects as invalid (4xx).
    async fn deliver(&self, msgs: Vec<Value>) -> bool {
        let mut backoff = seikika_connect_core::backoff::Backoff::new(500, 30_000, 60_000);
        // One number per batch, kept across retries, so the portal applies a resend once.
        let mut seq = self
            .numbered
            .as_ref()
            .map(|(_, n)| n.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1);
        for _ in 0..6 {
            match self.post(&msgs, seq).await {
                Ok(_) => return true,
                Err(PostError::Rejected(e)) => {
                    eprintln!("seikika: the portal rejected a batch: {e}");
                    return false;
                }
                // An earlier batch was dropped: this one takes its number, so later ones apply.
                Err(PostError::Expected(n)) if seq.is_some_and(|s| n < s) => {
                    eprintln!("seikika: batch {n} never arrived; sending this batch as {n}");
                    if let Some((_, counter)) = &self.numbered {
                        counter.store(n, std::sync::atomic::Ordering::SeqCst);
                    }
                    seq = Some(n);
                }
                Err(PostError::Expected(_) | PostError::Failed(_)) => {
                    tokio::time::sleep(Duration::from_millis(backoff.next_delay(0, jitter()))).await
                }
            }
        }
        eprintln!(
            "seikika: dropped a batch after 6 attempts; the command will time out or be delivered again"
        );
        false
    }
}

/// Registers a remote connector and long-polls the portal for commands.
///
/// Run this on a Tokio runtime. Pass the portal base URL without a trailing slash. Supply the
/// connector's bearer token, or pass `None` to identify it with `x-seikika-connector` in dev mode.
/// After registration this loops until cancelled. Failed polls back off exponentially with jitter
/// (1 s to 30 s); each command's acknowledgement goes out as it arrives, and result batches are
/// retried with backoff.
///
/// # Errors
///
/// Returns an error if the registration request fails or responds with a client or server error.
///
/// # Panics
///
/// Panics if the HTTP client cannot initialize, for example if TLS setup fails.
pub async fn run_remote(
    mut src: impl Source,
    url: &str,
    token: Option<&str>,
) -> Result<(), String> {
    let mut remote = Remote {
        http: reqwest::Client::new(),
        url: url.to_owned(),
        name: src.name().to_owned(),
        token: token.map(str::to_owned),
        numbered: None,
    };
    // A container's pid is often 1 on every start: the clock tells restarts apart, so Seikika
    // delivers the old instance's work again.
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_micros() % 0x100_0000);
    let instance = format!("{}-{}-{started:x}", remote.name, std::process::id());
    let answer = remote
        .post(&[register(&src, &instance)], None)
        .await
        .map_err(|e| e.to_string())?;
    // A portal without `welcome` answers without one: the connector uses no features.
    let features = answer["welcome"]
        .is_object()
        .then(|| features_of(&answer["welcome"]));
    if features.is_some() {
        src.welcome(&answer["welcome"]);
    }
    if features.iter().flatten().any(|f| f == "batch_sequence") {
        remote.numbered = Some((instance, std::sync::atomic::AtomicU64::new(0)));
    }
    let remote = std::sync::Arc::new(remote);
    let (tx, mut rx) = mpsc::channel(64);
    let poller = remote.clone();
    tokio::spawn(async move {
        let mut backoff = seikika_connect_core::backoff::Backoff::default();
        loop {
            let req = poller.auth(poller.http.get(format!(
                "{}/v1/connectors/{}/commands?wait=25",
                poller.url, poller.name
            )));
            let cmds: Value = match req.send().await {
                Ok(r) if r.status().is_success() => {
                    backoff = seikika_connect_core::backoff::Backoff::default();
                    r.json().await.unwrap_or_default()
                }
                _ => {
                    tokio::time::sleep(Duration::from_millis(backoff.next_delay(0, jitter())))
                        .await;
                    continue;
                }
            };
            for cmd in cmds["commands"].as_array().into_iter().flatten() {
                if tx.send(cmd.clone()).await.is_err() {
                    return;
                }
            }
        }
    });
    let mut emit = &*remote;
    serve(&mut src, &mut rx, &mut emit, features).await;
    Ok(())
}

/// Sends unsolicited messages to the portal's ingest endpoint, in order and in as many requests as
/// their size needs. When one fails, the rest is not sent, and the portal has those before it.
///
/// Call this on a Tokio runtime from a webhook or other event receiver. Pass the portal base URL
/// without a trailing slash and a list of connector protocol messages. Supply a connector bearer
/// token, or pass `None` to identify `connector` with `x-seikika-connector` in dev mode.
/// A successful HTTP status returns the decoded body of the last response, or JSON `null` if decoding fails.
///
/// # Errors
///
/// Returns an error if the request fails or the portal returns an unsuccessful HTTP status.
///
/// # Panics
///
/// Panics if the HTTP client cannot initialize, for example if TLS setup fails.
pub async fn push(
    url: &str,
    connector: &str,
    token: Option<&str>,
    msgs: Vec<Value>,
) -> Result<Value, String> {
    let client = reqwest::Client::new();
    let mut answer = Value::Null;
    for part in batches(msgs) {
        let r = client.post(format!("{url}/v1/ingest")).json(&part);
        let r = match token {
            Some(t) => r.bearer_auth(t),
            None => r.header("x-seikika-connector", connector),
        };
        let resp = r.send().await.map_err(|e| e.to_string())?;
        let status = resp.status();
        answer = resp.json().await.unwrap_or_default();
        if !status.is_success() {
            return Err(format!("{status}: {answer}"));
        }
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_hidden_before_a_long_text_is_cut() {
        let mut out = Out::new(Some("cmd_1".into()));
        for secret in ["abc", "abcdef", "two\nlines"] {
            out.hide(secret);
        }
        out.log("info", &format!("{}abcdef", "x".repeat(MAX_TEXT - 2)));
        out.log("info", r#"abcdef, "two\nlines""#);
        let failed = format!("{}abcdef", "x".repeat(MAX_TEXT - 2));
        let mut lines = std::mem::take(&mut out.lines);
        lines.push(outcome("cmd_1", &out, Err(failed)));
        let shown = json!(out.cleared(lines)).to_string();
        for part in ["ab", "def", "lines"] {
            assert!(!shown.contains(part), "{part}");
        }
        assert!(shown.contains(r#"***, \"***\""#), "{shown}");
    }

    #[test]
    fn a_hidden_secret_is_in_nothing_that_an_action_reports() {
        let mut out = Out::new(Some("cmd_1".into()));
        out.hide("s3cret");
        out.hide("4711");
        out.effect(json!({"resource": "app:s3cret", "operation": "rotate"}));
        out.warning("s3cret expires");
        out.blocker("s3cret was refused");
        out.output("deep", json!({"list": ["a", "is s3cret"], "number": 4711}));
        // Cut after the third letter of the secret.
        out.error(
            "upstream",
            &format!("{}s3cret", "x".repeat(MAX_TEXT - 3)),
            None,
        );
        let done = outcome("cmd_1", &out, Ok(()));
        let sent = out.cleared(vec![done]).remove(0);
        assert_eq!(sent["effects"][0]["resource"], "app:***");
        assert_eq!(sent["warnings"], json!(["*** expires"]));
        assert_eq!(sent["blockers"], json!(["*** was refused"]));
        let deep = json!({"list": ["a", "is ***"], "number": "***"});
        assert_eq!(sent["outputs"]["deep"], deep);
        let error = sent["errors"][0]["message"].as_str().unwrap();
        assert!(!error.contains("s3c"), "{}", &error[MAX_TEXT - 9..]);
    }

    /// Whoever pushes takes an answer for the portal having the messages.
    #[tokio::test]
    async fn a_refused_push_is_an_error_and_ends_the_batch() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        for status in ["401 Unauthorized", "422 Unprocessable", "503 Unavailable"] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}", listener.local_addr().unwrap());
            let requests = tokio::spawn(async move {
                let mut answered = 0;
                while let Ok(Ok((mut sock, _))) =
                    tokio::time::timeout(Duration::from_millis(500), listener.accept()).await
                {
                    answered += 1;
                    let body = r#"{"detail":"no"}"#;
                    let answer = format!(
                        "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    sock.write_all(answer.as_bytes()).await.unwrap();
                    // Until the sender closes, or it would see a reset instead of the answer.
                    let mut rest = vec![0; 65_536];
                    while sock.read(&mut rest).await.is_ok_and(|n| n > 0) {}
                }
                answered
            });
            // Two requests' worth.
            let data = json!({"text": "x".repeat(MAX_BATCH - 100)});
            let record = |id: &str| json!({"type": "record", "kind": "item", "externalId": id, "data": data});
            let sent = push(&url, "c", None, vec![record("item:1"), record("item:2")]).await;
            let error = sent.unwrap_err();
            assert!(
                error.contains(&status[..3]) && error.contains("no"),
                "{error}"
            );
            assert_eq!(requests.await.unwrap(), 1, "the rest is not sent");
        }
    }

    #[test]
    fn an_observation_time_goes_in_the_envelope_not_the_data() {
        let data = json!({"target": "checkout@production"});
        let mut first = Out::new(Some("cmd_1".into()));
        first.record_observed(
            "worker-deployments",
            "worker-deployments:a",
            data.clone(),
            1,
        );
        let mut second = Out::new(Some("cmd_1".into()));
        second.record_observed(
            "worker-deployments",
            "worker-deployments:a",
            data.clone(),
            2,
        );
        let (a, b) = (&first.lines[0], &second.lines[0]);
        assert_eq!(a["observed_at"], "1970-01-01T00:00:01Z");
        assert_eq!(b["observed_at"], "1970-01-01T00:00:02Z");
        assert_eq!(a["data"], data);
        assert_eq!(
            a["data"], b["data"],
            "reads a second apart yield identical data"
        );
        assert_eq!(a["command_id"], "cmd_1");
        assert_eq!(first.records, 1);
    }

    #[test]
    fn nothing_a_source_reports_exceeds_a_frame() {
        let mut out = Out::new(Some("cmd_1".into()));
        // Six bytes each as JSON, so neither text is near the limit by itself.
        let long = "\u{1}".repeat(MAX_RECORD / 6);
        out.record("item", "item:long", json!({"text": long}));
        out.record_observed("item", "item:late", json!({"text": long}), 1);
        out.record("item", "item:a", json!({}));
        out.log("error", &"é".repeat(MAX_RECORD));
        for _ in 0..2 * MAX_ERRORS {
            out.error("lookup", &long, None);
        }
        let id = |m: &Value| m["externalId"].as_str().unwrap_or("log").to_owned();
        let sent: Vec<String> = out.lines.iter().map(id).collect();
        assert_eq!(sent, ["log", "log", "item:a", "log"]);
        let why = out.lines[0]["message"].as_str().unwrap();
        assert!(why.starts_with("item:long: the item record takes"), "{why}");
        assert_eq!(out.records, 1);
        let done = outcome("cmd_1", &out, Err(long));
        for line in out.lines.iter().chain([&done]) {
            assert!(encoded_len(line) <= seikika_connect_core::stdio::MAX_FRAME_BYTES);
        }
    }

    #[test]
    fn opened_work_waits_for_the_portal_and_arrives_as_one_batch() {
        assert!(Opened::refresh(&json!({"type": "welcome"}), "item", &["item:1"]).is_none());
        let welcome = json!({"type": "welcome", "protocol": 1, "seikika": "1",
                             "features": ["open", "progress"]});
        let mut a = Opened::refresh(&welcome, "item", &["item:1", "item:2"])
            .unwrap()
            .reason("push: org/repo");
        let b = Opened::resync(&welcome, &["item"]).unwrap();
        assert_ne!(a.command_id(), b.command_id());
        a.out().record("item", "item:1", json!({}));
        a.out().not_found("item", "item:2");
        a.out().progress(2, Some(2), "records");
        let msgs = a.finish(Ok(()));
        let types: Vec<_> = msgs.iter().map(|m| m["type"].as_str().unwrap()).collect();
        assert_eq!(
            types,
            ["open", "record", "not_found", "progress", "complete"]
        );
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../seikika-model/schema/connector-messages.schema.json"
        );
        let schema: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let current = jsonschema::validator_for(&schema).unwrap();
        for m in &msgs {
            assert!(current.is_valid(m), "{m}");
        }
        // The portal's own rules take it: registered, the work is tracked and settles.
        let mut hub = seikika_connect_core::hub::HubCore::new();
        let reg = json!({"type": "register", "connector": "src", "version": "1", "instance": "i",
                         "capabilities": {"resync": ["item"], "refresh": {"item": ["external_ids"]}}});
        hub.on_messages("src", &[reg], 1, 1_000);
        let id = msgs[0]["command_id"].as_str().unwrap().to_owned();
        hub.check_open("src", &msgs[0], 1_000).unwrap();
        hub.on_messages("src", &msgs, 1, 1_000);
        assert_eq!(
            hub.command(&id).unwrap().status,
            seikika_connect_core::hub::Status::Succeeded
        );
        let failed = b.finish(Err("upstream 500".into()));
        assert_eq!(failed.last().unwrap()["status"], "failed");
    }

    struct Collect(Vec<Value>);
    impl Emit for Collect {
        async fn emit(&mut self, msgs: Vec<Value>) {
            self.0.extend(msgs);
        }
    }

    struct Pager;
    impl Source for Pager {
        fn name(&self) -> &str {
            "pager"
        }
        fn version(&self) -> &str {
            "1"
        }
        fn capabilities(&self) -> Value {
            json!({"resync": ["incident"]})
        }
        async fn handle(&mut self, _: &Value, out: &mut Out) -> Result<(), String> {
            let more = json!({"severity": "high", "to": ["group:payments"]});
            let sent = [
                out.notify("inc-1", "service:pay", "Payments are down", more),
                out.notify("inc-1", "service:pay", "Payments are slow", json!({})),
                out.withdraw_notification("inc-1"),
            ];
            out.record("incident", "incident:1", json!({"sent": sent}));
            Ok(())
        }
    }

    #[tokio::test]
    async fn notifications_are_sent_only_to_a_portal_that_lists_them() {
        let sent = |features: Value| async move {
            let (tx, mut rx) = mpsc::channel(8);
            // The first command runs before the portal has said what it knows.
            for m in [
                cmd("cmd_early", "", "2099-01-01T00:00:00Z"),
                json!({"type": "welcome", "protocol": "v1", "features": features}),
                cmd("cmd_1", "", "2099-01-01T00:00:00Z"),
            ] {
                tx.send(m).await.unwrap();
            }
            drop(tx);
            let mut out = Collect(vec![]);
            serve(&mut Pager, &mut rx, &mut out, None).await;
            let of = |kind| {
                let messages = out.0.iter().filter(move |m| m["type"] == kind);
                messages.cloned().collect::<Vec<_>>()
            };
            let told: Vec<_> = of("record")
                .iter()
                .map(|m| m["data"]["sent"].clone())
                .collect();
            assert_eq!(of("complete").len(), 2);
            (of("notification"), told)
        };
        let no = json!([false, false, false]);
        assert_eq!(
            sent(json!(["progress"])).await,
            (vec![], vec![no.clone(), no.clone()])
        );

        let (messages, told) = sent(json!(["notifications"])).await;
        assert_eq!(told, [no, json!([true, true, true])]);
        let expected = [
            json!({"type": "notification", "id": "inc-1", "entity": "service:pay",
                "title": "Payments are down", "severity": "high", "to": ["group:payments"]}),
            json!({"type": "notification", "id": "inc-1", "entity": "service:pay",
                "title": "Payments are slow"}),
            json!({"type": "notification", "id": "inc-1", "withdrawn": true}),
        ];
        assert_eq!(messages, expected);
    }

    struct Slow;
    impl Source for Slow {
        fn name(&self) -> &str {
            "slow"
        }
        fn version(&self) -> &str {
            "1"
        }
        fn capabilities(&self) -> Value {
            json!({"resync": ["item"]})
        }
        async fn handle(&mut self, cmd: &Value, out: &mut Out) -> Result<(), String> {
            out.record("item", "item:1", json!({}));
            if cmd["reason"] == "slow" {
                tokio::time::sleep(Duration::from_secs(3600)).await;
            }
            if cmd["reason"] == "partial" {
                out.error("upstream_unavailable", "503", Some("item:2"));
            }
            Ok(())
        }
    }

    fn cmd(id: &str, reason: &str, deadline: &str) -> Value {
        json!({"type":"command","command_id":id,"command":"resync","kinds":["item"],"reason":reason,"deadline":deadline})
    }

    #[tokio::test]
    async fn the_sdk_acks_on_arrival_and_honours_cancel_deadlines_and_partial_results() {
        let (tx, mut rx) = mpsc::channel(8);
        let future = "2099-01-01T00:00:00Z";
        tx.send(cmd("cmd_late", "fast", "2000-01-01T00:00:00Z"))
            .await
            .unwrap();
        tx.send(cmd("cmd_slow", "slow", future)).await.unwrap();
        tx.send(cmd("cmd_queued", "fast", future)).await.unwrap();
        tx.send(
            json!({"type":"command","command_id":"cmd_x","command":"cancel","target":"cmd_queued"}),
        )
        .await
        .unwrap();
        tx.send(
            json!({"type":"command","command_id":"cmd_y","command":"cancel","target":"cmd_slow"}),
        )
        .await
        .unwrap();
        tx.send(cmd("cmd_part", "partial", future)).await.unwrap();
        drop(tx);
        let mut out = Collect(vec![]);
        serve(&mut Slow, &mut rx, &mut out, None).await;
        let done = |id: &str| {
            out.0
                .iter()
                .find(|m| m["type"] == "complete" && m["command_id"] == id)
                .cloned()
                .unwrap()
        };
        assert_eq!(done("cmd_late")["errors"][0]["code"], "deadline_exceeded");
        assert_eq!(done("cmd_slow")["status"], "cancelled");
        assert_eq!(done("cmd_queued")["status"], "cancelled");
        assert_eq!(done("cmd_part")["status"], "partial");
        let ack = out
            .0
            .iter()
            .position(|m| m["type"] == "ack" && m["command_id"] == "cmd_queued")
            .unwrap();
        let slow_done = out
            .0
            .iter()
            .position(|m| m["type"] == "complete" && m["command_id"] == "cmd_slow")
            .unwrap();
        assert!(ack < slow_done, "acknowledged while another command ran");
        assert!(register(&Slow, "slow-1").get("protocol").is_none());
    }

    struct Flaky(Vec<Value>);
    impl Source for Flaky {
        fn name(&self) -> &str {
            "flaky"
        }
        fn version(&self) -> &str {
            "1"
        }
        fn capabilities(&self) -> Value {
            json!({"resync": ["item"]})
        }
        fn welcome(&mut self, w: &Value) {
            self.0.push(w.clone());
        }
        async fn handle(&mut self, _: &Value, out: &mut Out) -> Result<(), String> {
            // Every other message the SDK writes, so the released-host test below sees them all.
            out.record("item", "item:a", json!({"id": "a"}));
            out.record_observed("item", "item:b", json!({"id": "b"}), 1);
            out.delete("item", "item:c");
            out.not_found("item", "item:d");
            out.state("item", "page:2");
            out.snapshot_complete("item");
            out.log("info", "read two pages");
            out.error("upstream", "one page failed", Some("item:e"));
            out.progress(1, Some(2), "pages");
            out.connector_state("lsn:7");
            out.retry_after(30);
            Err("upstream returned 503".into())
        }
    }

    /// Before a `welcome` the SDK uses no feature; after one it uses those it lists.
    #[tokio::test]
    async fn features_are_used_only_once_the_portal_lists_them() {
        let (tx, mut rx) = mpsc::channel(8);
        let future = "2099-01-01T00:00:00Z";
        tx.send(cmd("cmd_before", "", future)).await.unwrap();
        tx.send(json!({"type":"welcome","protocol":"v1","features":["progress","connector_state","retry","later"],"state":"lsn:6"}))
            .await
            .unwrap();
        tx.send(cmd("cmd_after", "", future)).await.unwrap();
        drop(tx);
        let mut out = Collect(vec![]);
        let mut src = Flaky(vec![]);
        serve(&mut src, &mut rx, &mut out, None).await;
        assert_eq!(src.0[0]["state"], "lsn:6");
        let of = |id: &str, ty: &str| {
            out.0
                .iter()
                .filter(|m| m["command_id"] == id && m["type"] == ty)
                .cloned()
                .collect::<Vec<_>>()
        };
        assert!(of("cmd_before", "progress").is_empty() && of("cmd_before", "state").is_empty());
        let before = of("cmd_before", "complete")[0]["errors"]
            .as_array()
            .and_then(|e| e.last().cloned())
            .unwrap();
        assert!(before.get("retryable").is_none());
        assert_eq!(of("cmd_after", "progress")[0]["total"], 2);
        let states = of("cmd_after", "state");
        assert!(
            states.iter().any(|m| m["kind"] == "item"),
            "tagged once welcomed"
        );
        assert!(
            states
                .iter()
                .any(|m| m.get("kind").is_none() && m["cursor"] == "lsn:7")
        );
        let after = of("cmd_after", "complete")[0]["errors"]
            .as_array()
            .and_then(|e| e.last().cloned())
            .unwrap();
        assert_eq!(
            (after["retryable"].clone(), after["retry_after"].clone()),
            (json!(true), json!(30))
        );
        for m in &out.0 {
            assert!(
                seikika_connect_core::check::problems(m, Some(&["item".into()])).is_empty(),
                "{m}"
            );
        }
    }

    /// A source whose files changed once.
    struct Edited(bool);
    impl Source for Edited {
        fn name(&self) -> &str {
            "edited"
        }
        fn version(&self) -> &str {
            "1"
        }
        fn capabilities(&self) -> Value {
            json!({"resync": ["item"]})
        }
        async fn handle(&mut self, cmd: &Value, out: &mut Out) -> Result<(), String> {
            assert_eq!(cmd["kinds"], json!(["item"]));
            out.record("item", "item:1", json!({}));
            out.snapshot_complete("item");
            Ok(())
        }
        async fn changed(&mut self) -> Vec<String> {
            if std::mem::take(&mut self.0) {
                return vec!["item".into()];
            }
            std::future::pending().await
        }
    }

    #[tokio::test]
    async fn a_changed_source_opens_its_own_resync_if_the_portal_allows_it() {
        for (features, expected) in [
            (
                json!(["open"]),
                vec!["open", "record", "snapshot_complete", "complete"],
            ),
            (json!(["progress"]), vec![]),
        ] {
            let (tx, mut rx) = mpsc::channel(8);
            tx.send(json!({"type": "welcome", "features": features}))
                .await
                .unwrap();
            let mut out = Collect(vec![]);
            let mut src = Edited(true);
            let served = serve(&mut src, &mut rx, &mut out, None);
            let _ = tokio::time::timeout(Duration::from_millis(300), served).await;
            let types: Vec<_> = out.0.iter().map(|m| m["type"].as_str().unwrap()).collect();
            assert_eq!(types, expected);
            let ids: std::collections::BTreeSet<_> =
                out.0.iter().map(|m| m["command_id"].as_str()).collect();
            assert!(ids.len() <= 1, "one command: {ids:?}");
            for m in &out.0 {
                assert!(
                    seikika_connect_core::check::problems(m, Some(&["item".into()])).is_empty(),
                    "{m}"
                );
            }
        }
    }

    struct Apps;
    impl Source for Apps {
        fn name(&self) -> &str {
            "apps"
        }
        fn version(&self) -> &str {
            "1"
        }
        fn capabilities(&self) -> Value {
            json!({"refresh": {"installation": ["external_ids"]},
                   "actions": {"install-app": {"preview": true, "cancel": true}}})
        }
        async fn handle(&mut self, cmd: &Value, out: &mut Out) -> Result<(), String> {
            let app = cmd["inputs"]["app"].as_str().unwrap_or_default();
            match cmd["command"].as_str() {
                Some("refresh") => {
                    out.record("installation", "installation:1", json!({"app": "renovate"}))
                }
                Some("preview") => {
                    out.effect(json!({"resource": "github:installation/1", "operation": "grant"}));
                    out.warning("asks for administration:read");
                    out.plan(json!({"installation": 1}));
                }
                Some("run") => {
                    out.external("wf-9", Some("https://ci.example/9"));
                    out.record("installation", "installation:1", json!({"app": app}));
                    out.output("installation_id", json!(cmd["plan"]["installation"]));
                }
                _ => return Err("unknown command".into()),
            }
            Ok(())
        }
    }

    /// One connector reads and acts: the same handler answers `refresh`, `preview` and `run`,
    /// and every line it writes is a valid connector message.
    #[tokio::test]
    async fn one_connector_reads_previews_and_runs() {
        let (tx, mut rx) = mpsc::channel(8);
        let future = "2099-01-01T00:00:00Z";
        let ctx = json!({"action": "install-app", "action_version": "sha256:1",
            "entity": {"id": "repository:web"}, "inputs": {"app": "snyk"},
            "identity": {"mode": "user", "principal": "user:bob"}, "deadline": future});
        let with = |id: &str, command: &str, extra: Value| {
            let mut m = ctx.clone();
            m["type"] = json!("command");
            m["command_id"] = json!(id);
            m["command"] = json!(command);
            for (k, v) in extra.as_object().unwrap() {
                m[k] = v.clone();
            }
            m
        };
        tx.send(json!({"type":"welcome","protocol":"v1","features":["actions"]}))
            .await
            .unwrap();
        tx.send(
            json!({"type":"command","command_id":"cmd_r","command":"refresh","kind":"installation",
            "external_ids":["installation:1"],"priority":"interactive","deadline":future}),
        )
        .await
        .unwrap();
        tx.send(with("cmd_p", "preview", json!({}))).await.unwrap();
        tx.send(with(
            "cmd_x",
            "run",
            json!({"run_id": "run_1", "confirmed_effects": [], "plan": {"installation": 1}}),
        ))
        .await
        .unwrap();
        drop(tx);
        let mut out = Collect(vec![]);
        serve(&mut Apps, &mut rx, &mut out, None).await;
        let done = |id: &str| {
            out.0
                .iter()
                .find(|m| m["type"] == "complete" && m["command_id"] == id)
                .cloned()
                .unwrap()
        };
        assert_eq!(done("cmd_r")["status"], "succeeded");
        let preview = done("cmd_p");
        assert_eq!(preview["effects"][0]["operation"], "grant");
        assert_eq!(preview["plan"]["installation"], 1);
        assert_eq!(done("cmd_x")["outputs"]["installation_id"], 1);
        assert!(
            out.0
                .iter()
                .any(|m| m["type"] == "ack" && m["external"]["id"] == "wf-9")
        );
        for m in &out.0 {
            assert!(
                seikika_connect_core::check::problems(m, Some(&["installation".into()])).is_empty(),
                "{m}"
            );
        }
        assert!(seikika_connect_core::check::problems(&register(&Apps, "a-1"), None).is_empty());
    }

    /// After a batch was dropped, the portal expects its number: the next batch takes it, so
    /// numbering does not stall on a gap for good.
    #[tokio::test]
    async fn a_batch_after_a_dropped_one_takes_its_number() {
        use std::sync::atomic::{AtomicU64, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let mut seen = vec![];
            for _ in 0..2 {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 65_536];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_lowercase();
                let seq = req
                    .lines()
                    .find_map(|l| l.strip_prefix("seikika-batch: "))
                    .unwrap()
                    .trim()
                    .to_owned();
                let reply = if seq == "5" {
                    "HTTP/1.1 409 Conflict\r\nseikika-batch-expected: 3\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                } else {
                    "HTTP/1.1 202 Accepted\r\ncontent-type: application/json\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}"
                };
                sock.write_all(reply.as_bytes()).await.unwrap();
                seen.push(seq);
            }
            seen
        });
        let remote = Remote {
            http: reqwest::Client::builder().no_proxy().build().unwrap(),
            url,
            name: "c".into(),
            token: None,
            // Batches up to 4 were sent; 3 never arrived.
            numbered: Some(("c-1".into(), AtomicU64::new(4))),
        };
        let mut emit = &remote;
        emit.emit(vec![
            json!({"type": "log", "level": "info", "message": "x"}),
        ])
        .await;
        let seen = tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .expect("the batch was sent again under the expected number")
            .unwrap();
        assert_eq!(seen, vec!["5", "3"]);
        assert_eq!(
            remote.numbered.as_ref().unwrap().1.load(Ordering::SeqCst),
            3
        );
    }

    /// A portal that answers its requests with `statuses` in turn, and what it was sent.
    async fn recorded(statuses: &'static [u16], msgs: Vec<Value>) -> Vec<Vec<Value>> {
        use std::sync::atomic::AtomicU64;
        use tokio::io::{AsyncBufReadExt as _, AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (tx, mut rx) = mpsc::unbounded_channel();
        let server = tokio::spawn(async move {
            for status in statuses {
                let (sock, _) = listener.accept().await.unwrap();
                let mut sock = BufReader::new(sock);
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    sock.read_line(&mut line).await.unwrap();
                    let line = line.to_lowercase();
                    if let Some(n) = line.strip_prefix("content-length: ") {
                        length = n.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                }
                let mut body = vec![0; length];
                sock.read_exact(&mut body).await.unwrap();
                tx.send(serde_json::from_slice(&body).unwrap()).unwrap();
                let reply = format!(
                    "HTTP/1.1 {status} X\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{{}}"
                );
                sock.write_all(reply.as_bytes()).await.unwrap();
            }
        });
        let remote = Remote {
            http: reqwest::Client::builder().no_proxy().build().unwrap(),
            url,
            name: "c".into(),
            token: None,
            numbered: Some(("c-1".into(), AtomicU64::new(0))),
        };
        (&remote).emit(msgs).await;
        server.abort();
        let mut seen = Vec::new();
        while let Ok(batch) = rx.try_recv() {
            seen.push(batch);
        }
        seen
    }

    #[tokio::test]
    async fn much_to_send_goes_in_several_requests_or_not_at_all() {
        let record = |id: usize, size: usize| json!({"id": id, "text": "x".repeat(size)});
        let msgs = vec![
            record(0, MAX_BATCH / 2),
            record(1, MAX_BATCH / 3),
            record(2, 2 * MAX_BATCH),
            record(3, 1),
        ];
        let ids = |sent: Vec<Vec<Value>>| -> Vec<Vec<u64>> {
            let ids = |b: &Vec<Value>| b.iter().map(|m| m["id"].as_u64().unwrap()).collect();
            sent.iter().map(ids).collect()
        };
        let sent = recorded(&[202, 202, 202], msgs.clone()).await;
        assert_eq!(ids(sent), [vec![0, 1], vec![2], vec![3]]);
        // The last says that all of it was sent, so it does not go out alone.
        let sent = recorded(&[202, 413, 202], msgs).await;
        assert_eq!(ids(sent), [vec![0, 1], vec![2]]);
    }

    /// Without a `welcome`, everything the SDK writes is valid for the oldest host a connector
    /// may meet: the frozen v0.5.0 message schema, whose objects are closed to unknown keys.
    #[tokio::test]
    async fn without_a_welcome_a_released_host_accepts_every_message() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../seikika-connect-core/tests/fixtures/connector-messages.v0.5.0.schema.json"
        );
        let schema: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let released = jsonschema::validator_for(&schema).unwrap();
        let (tx, mut rx) = mpsc::channel(8);
        tx.send(cmd("cmd_1", "", "2099-01-01T00:00:00Z"))
            .await
            .unwrap();
        drop(tx);
        let mut out = Collect(vec![register(&Flaky(vec![]), "flaky-1")]);
        let mut src = Flaky(vec![]);
        serve(&mut src, &mut rx, &mut out, None).await;
        let types: std::collections::BTreeSet<&str> =
            out.0.iter().filter_map(|m| m["type"].as_str()).collect();
        assert_eq!(types.len(), 9, "every message type: {types:?}");
        for m in &out.0 {
            let errors: Vec<String> = released.iter_errors(m).map(|e| e.to_string()).collect();
            assert!(errors.is_empty(), "v0.5.0 would reject {m}: {errors:?}");
        }
    }
}
