//! [`ExecStore`]: the [`Store`] contract served by an external process, so a team can keep a
//! portal's inputs in storage Seikika doesn't ship (SQLite, an object store, a document
//! database) without changing anything above the store.
//!
//! The adapter reads one JSON request per line on stdin and answers each with one JSON line on
//! stdout. Protocol 1:
//!
//! | Request | Answer |
//! |---|---|
//! | `{"op":"hello","protocol":1}` | `{"protocol":1,"name":"…"}` |
//! | `{"op":"apply","connector":"c","changes":[{"op":"upsert","kind","externalId","data","observedAt"},{"op":"delete","kind","externalId"}]}` | `{"version":n}` |
//! | `{"op":"put_native","values":[NativeValue…]}` | `{"version":n}`, or `{"conflict":"…"}` |
//! | `{"op":"version"}` | `{"version":n}` |
//! | `{"op":"snapshot"}` | `{"version":n,"records":[Record…],"native":[NativeValue…]}` |
//! | `{"op":"epoch"}` | `{"epoch":"…"}` |
//!
//! Any request may be answered `{"error":"…"}`. `apply` and `put_native` are atomic and each
//! advances the version by one. `put_native` follows [`crate::MemStore`]: a revision of zero takes
//! the next revision, and a nonzero revision must equal it, or nothing is written. Seikika sorts a
//! snapshot itself, so an adapter's row order never reaches derived state (P1). An adapter that
//! exits is started again on the next call.

use crate::{InputSnapshot, NativeValue, Record, Store, StoreError};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::Mutex;

/// The protocol version this Seikika speaks to a store adapter.
pub const PROTOCOL: u64 = 1;
/// A reply that takes longer than this fails the call.
const TIMEOUT: Duration = Duration::from_secs(30);

struct Process {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

/// A store whose inputs live behind an adapter process speaking protocol 1.
pub struct ExecStore {
    argv: Vec<String>,
    process: Mutex<Option<Process>>,
}

impl std::fmt::Debug for ExecStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExecStore")
            .field("argv", &self.argv)
            .finish()
    }
}

/// Why an exchange failed: the process never got the request, got it but gave no whole answer
/// (it may have applied it), or answered with an error (`Refused`, the process still in step) or
/// with something that isn't an answer (`Garbled`, the process dropped).
enum Failure {
    Undelivered(StoreError),
    Unanswered(StoreError),
    Refused(StoreError),
    Garbled(StoreError),
}

impl Failure {
    fn into_error(self) -> StoreError {
        match self {
            Self::Undelivered(e) | Self::Unanswered(e) | Self::Refused(e) | Self::Garbled(e) => e,
        }
    }
}

fn io(e: impl std::fmt::Display) -> StoreError {
    StoreError::Io(format!("store adapter: {e}"))
}

impl ExecStore {
    /// Start the adapter and check that it speaks protocol 1.
    pub async fn start(argv: Vec<String>) -> Result<Self, StoreError> {
        if argv.is_empty() {
            return Err(io("no command"));
        }
        let store = Self {
            argv,
            process: Mutex::new(None),
        };
        let process = store.started().await?;
        *store.process.lock().await = Some(process);
        Ok(store)
    }

    /// A fresh adapter process that has answered `hello` with protocol 1. Every process is
    /// checked, so a replaced binary on another protocol is refused when it is restarted too.
    async fn started(&self) -> Result<Process, StoreError> {
        let mut child = Command::new(&self.argv[0])
            .args(&self.argv[1..])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::inherit())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| io(format!("{}: {e}", self.argv[0])))?;
        let stdin = child.stdin.take().ok_or_else(|| io("no stdin"))?;
        let stdout = BufReader::new(child.stdout.take().ok_or_else(|| io("no stdout"))?);
        let mut process = Process {
            child,
            stdin,
            stdout,
        };
        let hello = round_trip(&mut process, &json!({"op": "hello", "protocol": PROTOCOL}))
            .await
            .map_err(Failure::into_error)?;
        match hello.get("protocol").and_then(Value::as_u64) {
            Some(PROTOCOL) => Ok(process),
            other => Err(io(format!(
                "speaks protocol {}, Seikika speaks {PROTOCOL}",
                other.map_or_else(|| "none".into(), |p| p.to_string())
            ))),
        }
    }

    /// Send one request and read one answer. A failed exchange drops the process, so a later
    /// call starts a fresh one rather than reading a stale reply. The request is sent once more
    /// to a fresh process when that can't apply a write twice: when the old process never read it
    /// (it had already exited), or when the request only reads.
    async fn call(&self, request: Value) -> Result<Value, StoreError> {
        let reads_only = matches!(
            request.get("op").and_then(Value::as_str),
            Some("version" | "snapshot" | "epoch")
        );
        match self.exchange(&request).await {
            Err(Failure::Undelivered(_)) | Err(Failure::Unanswered(_)) if reads_only => {
                self.exchange(&request).await.map_err(Failure::into_error)
            }
            Err(Failure::Undelivered(_)) => {
                self.exchange(&request).await.map_err(Failure::into_error)
            }
            other => other.map_err(Failure::into_error),
        }
    }

    async fn exchange(&self, request: &Value) -> Result<Value, Failure> {
        let mut slot = self.process.lock().await;
        // The process leaves the slot for the exchange and returns only after a whole answer:
        // a call cancelled half-way drops (and kills) it, rather than leaving its answer to be
        // read as the next call's.
        let mut process = match slot.take() {
            Some(process) => process,
            None => self.started().await.map_err(Failure::Undelivered)?,
        };
        let answer = round_trip(&mut process, request).await;
        if matches!(answer, Ok(_) | Err(Failure::Refused(_))) {
            *slot = Some(process);
        } else {
            let _ = process.child.start_kill();
            let _ = process.child.wait().await;
        }
        answer
    }

    fn version(value: &Value) -> Result<u64, StoreError> {
        value
            .get("version")
            .and_then(Value::as_u64)
            .ok_or_else(|| io("reply has no version"))
    }
}

/// The longest answer read from an adapter: a snapshot holds every input.
const MAX_REPLY: u64 = 1 << 30;

/// Write one request line and read one answer line, without dropping the process.
async fn round_trip(process: &mut Process, request: &Value) -> Result<Value, Failure> {
    let mut line = request.to_string();
    line.push('\n');
    let sent = tokio::time::timeout(TIMEOUT, async {
        process.stdin.write_all(line.as_bytes()).await?;
        process.stdin.flush().await
    })
    .await;
    match sent {
        Ok(Ok(())) => {}
        Ok(Err(e)) => return Err(Failure::Undelivered(io(e))),
        Err(_) => return Err(Failure::Unanswered(io("timed out"))),
    }
    let mut reply = String::new();
    let read = tokio::time::timeout(
        TIMEOUT,
        (&mut process.stdout).take(MAX_REPLY).read_line(&mut reply),
    )
    .await;
    match read {
        Ok(Ok(_)) if reply.ends_with('\n') => {}
        Ok(Ok(0)) => return Err(Failure::Unanswered(io("exited"))),
        Ok(Ok(_)) => {
            return Err(Failure::Unanswered(io(
                "the answer exceeds 1 GiB or has no end",
            )));
        }
        Ok(Err(e)) => return Err(Failure::Unanswered(io(e))),
        Err(_) => return Err(Failure::Unanswered(io("timed out"))),
    }
    let value: Value = serde_json::from_str(&reply)
        .map_err(|e| Failure::Garbled(io(format!("invalid reply: {e}"))))?;
    if let Some(conflict) = value.get("conflict").and_then(Value::as_str) {
        return Err(Failure::Refused(StoreError::Conflict(conflict.to_owned())));
    }
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(Failure::Refused(io(error)));
    }
    Ok(value)
}

/// Connector messages as the adapter's ordered changes: only `record` and `delete` carry data.
fn changes(batch: &[Value]) -> Vec<Value> {
    batch
        .iter()
        .filter_map(|msg| {
            let s = |k: &str| msg.get(k).and_then(Value::as_str).unwrap_or_default();
            match s("type") {
                "record" => Some(json!({
                    "op": "upsert", "kind": s("kind"), "externalId": s("externalId"),
                    "data": msg.get("data").cloned().unwrap_or(Value::Null),
                    "observedAt": msg.get("observed_at").and_then(Value::as_str),
                })),
                "delete" => {
                    Some(json!({"op": "delete", "kind": s("kind"), "externalId": s("externalId")}))
                }
                _ => None,
            }
        })
        .collect()
}

#[async_trait::async_trait]
impl Store for ExecStore {
    async fn ingest(&self, connector: &str, batch: &[Value]) -> Result<u64, StoreError> {
        let reply = self
            .call(json!({"op": "apply", "connector": connector, "changes": changes(batch)}))
            .await?;
        Self::version(&reply)
    }

    async fn put_native(&self, values: Vec<NativeValue>) -> Result<u64, StoreError> {
        let reply = self
            .call(json!({"op": "put_native", "values": values}))
            .await?;
        Self::version(&reply)
    }

    async fn input_version(&self) -> Result<u64, StoreError> {
        Self::version(&self.call(json!({"op": "version"})).await?)
    }

    async fn snapshot(&self) -> Result<InputSnapshot, StoreError> {
        let reply = self.call(json!({"op": "snapshot"})).await?;
        let version = Self::version(&reply)?;
        let field = |name: &str| {
            reply
                .get(name)
                .filter(|v| v.is_array())
                .cloned()
                .ok_or_else(|| io(format!("the snapshot has no {name}")))
        };
        let mut records: Vec<Record> =
            serde_json::from_value::<Vec<AdapterRecord>>(field("records")?)
                .map_err(|e| io(format!("records: {e}")))?
                .into_iter()
                .map(Record::from)
                .collect();
        let mut native: Vec<NativeValue> =
            serde_json::from_value(field("native")?).map_err(|e| io(format!("native: {e}")))?;
        records.sort_by(|a, b| {
            (&a.connector, &a.kind, &a.external_id).cmp(&(&b.connector, &b.kind, &b.external_id))
        });
        native.sort_by(|a, b| (&a.entity, &a.field).cmp(&(&b.entity, &b.field)));
        Ok(InputSnapshot {
            version,
            records,
            native,
        })
    }

    async fn epoch(&self) -> Result<String, StoreError> {
        let reply = self.call(json!({"op": "epoch"})).await?;
        reply
            .get("epoch")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| io("reply has no epoch"))
    }

    fn kind(&self) -> &'static str {
        "exec"
    }
}

/// A record as the adapter writes it (`externalId`, `observedAt`).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdapterRecord {
    connector: String,
    kind: String,
    external_id: String,
    #[serde(default)]
    data: Value,
    #[serde(default)]
    observed_at: Option<String>,
}

impl From<AdapterRecord> for Record {
    fn from(r: AdapterRecord) -> Self {
        Record {
            connector: r.connector,
            kind: r.kind,
            external_id: r.external_id,
            data: r.data,
            observed_at: r.observed_at,
        }
    }
}
