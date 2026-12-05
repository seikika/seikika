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
    /// Finish a full read with [`Out::snapshot_complete`]. For an external ID refresh, report
    /// each requested ID even when the source cannot find it.
    ///
    /// # Errors
    ///
    /// Return an error message if the request is unsupported or the read fails. The SDK sends a
    /// `failed` completion with error code `source`. Messages already written to `out` are still
    /// sent, so emit a snapshot completion marker only after a successful full read of its kind.
    async fn handle(&mut self, command: &Value, out: &mut Out) -> Result<(), String>;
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
}

impl Out {
    fn new(command_id: Option<String>) -> Self {
        Out {
            lines: Vec::new(),
            command_id,
            records: 0,
            not_found: 0,
            errors: Vec::new(),
        }
    }

    /// Reports a failure that affects part of the command, such as one id whose lookup failed.
    ///
    /// The command still completes, as `partial` instead of `succeeded`. Return an error from
    /// [`Source::handle`] instead when nothing useful was read.
    pub fn error(&mut self, code: &str, message: &str, external_id: Option<&str>) {
        let mut e = json!({"code": code, "message": message});
        if let Some(id) = external_id {
            e["externalId"] = json!(id);
        }
        self.errors.push(e);
    }

    /// Reports a resume point for `refresh … since` on `kind`. Seikika keeps it once this command
    /// succeeds, and sends it back as `since` when a freshness policy needs the kind again.
    pub fn state(&mut self, kind: &str, cursor: &str) {
        let mut m = json!({"type": "state", "kind": kind, "cursor": cursor});
        if let Some(c) = &self.command_id {
            m["command_id"] = json!(c);
        }
        self.lines.push(m);
    }

    /// Reports the current data for a record and increments the completion's record count.
    ///
    /// Use a connector-declared record kind and a stable external ID such as `example:alpha`.
    /// The ID needs a lowercase alphanumeric or hyphenated prefix, a colon, and a nonempty
    /// suffix. Supply the data object expected by the portal's mapping for that kind.
    pub fn record(&mut self, kind: &str, external_id: &str, data: Value) {
        self.records += 1;
        let mut m =
            json!({"type": "record", "kind": kind, "externalId": external_id, "data": data});
        if let Some(c) = &self.command_id {
            m["command_id"] = json!(c);
        }
        self.lines.push(m);
    }

    /// Reports a record as [`Self::record`] does, with the time the source was read.
    ///
    /// Pass whole Unix seconds. The time goes in the envelope's `observed_at`, not in `data`,
    /// so reading an unchanged source twice yields identical data. Mappings read it as
    /// `observedAt`.
    pub fn record_observed(&mut self, kind: &str, external_id: &str, data: Value, unix_secs: u64) {
        self.record(kind, external_id, data);
        if let Some(m) = self.lines.last_mut() {
            m["observed_at"] = json!(crate::hub::rfc3339(unix_secs));
        }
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

    /// Adds a diagnostic log message to the command's output.
    ///
    /// Use a protocol level such as `info`, `warn`, or `error`. Keep credentials out of `message`.
    pub fn log(&mut self, level: &str, message: &str) {
        self.lines
            .push(json!({"type": "log", "level": level, "message": message}));
    }
}

fn register(src: &impl Source, instance: &str) -> Value {
    json!({"type": "register", "protocol": seikika_connect_core::session::PROTOCOL,
           "connector": src.name(), "version": src.version(), "instance": instance,
           "capabilities": src.capabilities()})
}

fn complete(id: &str, status: &str, out: &Out, extra: Option<Value>) -> Value {
    let mut errors = out.errors.clone();
    errors.extend(extra);
    let mut m = json!({"type": "complete", "command_id": id, "status": status,
                       "counts": {"records": out.records, "not_found": out.not_found}});
    if !errors.is_empty() {
        m["errors"] = json!(errors);
    }
    m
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

/// Serves commands from `rx` one at a time, acknowledging each on arrival and honouring
/// deadlines and `cancel`. Returns when `rx` closes and the queue is empty.
async fn serve(src: &mut impl Source, rx: &mut mpsc::Receiver<Value>, emit: &mut impl Emit) {
    let mut queue: VecDeque<Value> = VecDeque::new();
    let mut closed = false;
    loop {
        let cmd = match queue.pop_front() {
            Some(c) => c,
            None if closed => return,
            None => match rx.recv().await {
                Some(c) => match accept(c, &mut queue, emit).await {
                    Some(c) => c,
                    None => continue,
                },
                None => return,
            },
        };
        let id = cmd["command_id"].as_str().unwrap_or_default().to_owned();
        let mut out = Out::new(Some(id.clone()));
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
        lines.push(match interrupt {
            Ok(Ok(())) if out.errors.is_empty() => complete(&id, "succeeded", &out, None),
            Ok(Ok(())) => complete(&id, "partial", &out, None),
            Ok(Err(e)) => complete(&id, "failed", &out, Some(json!({"code": "source", "message": e}))),
            Err(Interrupt::Deadline) => complete(&id, "cancelled", &out, Some(json!({"code": "deadline_exceeded", "message": "the command passed its deadline"}))),
            Err(Interrupt::Cancelled) => complete(&id, "cancelled", &out, Some(json!({"code": "cancelled", "message": "cancelled by Seikika"}))),
        });
        emit.emit(lines).await;
    }
}

/// Handles one incoming command line: acknowledge a command, or apply a cancel to the queue.
/// Returns the command when it should run.
async fn accept(c: Value, queue: &mut VecDeque<Value>, emit: &mut impl Emit) -> Option<Value> {
    if c["command"] == "cancel" {
        let target = c["target"].as_str().unwrap_or_default();
        if let Some(pos) = queue.iter().position(|q| q["command_id"] == target) {
            queue.remove(pos);
            let out = Out::new(None);
            emit.emit(vec![complete(target, "cancelled", &out, None)])
                .await;
        }
        return None;
    }
    emit.emit(vec![json!({"type": "ack", "command_id": c["command_id"]})])
        .await;
    Some(c)
}

/// Runs an in-image connector over newline-delimited JSON on stdin and stdout.
///
/// Run this on a Tokio runtime. It registers on stdout, then serves commands one at a time until
/// stdin closes. Each command is acknowledged on arrival; a line that is not a JSON command is
/// skipped with a `log` warning. Output write failures are discarded. If the host explicitly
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
                Ok(cmd) if cmd["type"] == "command" => {
                    if tx.send(cmd).await.is_err() {
                        return;
                    }
                }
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
    serve(&mut src, &mut rx, &mut forward).await;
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
}

impl Remote {
    fn auth(&self, r: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.token {
            Some(t) => r.bearer_auth(t),
            None => r.header("x-seikika-connector", &self.name),
        }
    }

    async fn post(&self, msgs: &[Value]) -> Result<(), String> {
        self.auth(self.http.post(format!("{}/v1/ingest", self.url)).json(msgs))
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

impl Emit for &Remote {
    /// Retries with jittered backoff; a batch the portal rejects as invalid (4xx) is not retried.
    async fn emit(&mut self, msgs: Vec<Value>) {
        let mut backoff = seikika_connect_core::backoff::Backoff::new(500, 30_000, 60_000);
        for _ in 0..6 {
            match self.post(&msgs).await {
                Ok(()) => return,
                Err(e) if e.contains("HTTP status client error") => {
                    eprintln!("seikika: the portal rejected a batch: {e}");
                    return;
                }
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(backoff.next_delay(0, jitter()))).await
                }
            }
        }
        eprintln!(
            "seikika: dropped a batch after 6 attempts; the command will time out or be delivered again"
        );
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
    let remote = std::sync::Arc::new(Remote {
        http: reqwest::Client::new(),
        url: url.to_owned(),
        name: src.name().to_owned(),
        token: token.map(str::to_owned),
    });
    // A container's pid is often 1 on every start: the clock tells restarts apart, so Seikika
    // delivers the old instance's work again.
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_micros() % 0x100_0000);
    let instance = format!("{}-{}-{started:x}", remote.name, std::process::id());
    remote.post(&[register(&src, &instance)]).await?;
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
    serve(&mut src, &mut rx, &mut emit).await;
    Ok(())
}

/// Sends one unsolicited batch to the portal's ingest endpoint.
///
/// Call this on a Tokio runtime from a webhook or other event receiver. Pass the portal base URL
/// without a trailing slash and a list of connector protocol messages. Supply a connector bearer
/// token, or pass `None` to identify `connector` with `x-seikika-connector` in dev mode.
/// A successful HTTP status returns the decoded response body, or JSON `null` if decoding fails.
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
    let mut r = reqwest::Client::new()
        .post(format!("{url}/v1/ingest"))
        .json(&msgs);
    r = match token {
        Some(t) => r.bearer_auth(t),
        None => r.header("x-seikika-connector", connector),
    };
    let resp = r.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    let body: Value = resp.json().await.unwrap_or_default();
    if status.is_success() {
        Ok(body)
    } else {
        Err(format!("{status}: {body}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    struct Collect(Vec<Value>);
    impl Emit for Collect {
        async fn emit(&mut self, msgs: Vec<Value>) {
            self.0.extend(msgs);
        }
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
        serve(&mut Slow, &mut rx, &mut out).await;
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
        assert_eq!(register(&Slow, "slow-1")["protocol"], "v1");
    }
}
