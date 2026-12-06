//! One supervised stdio session, without I/O: the registration handshake and the batching of
//! everything the connector writes after it.
//!
//! The host reads frames, asks [`crate::hub::HubCore::accepts_session_response`] whether each one
//! is in scope, then hands it to [`Batcher::push`]. Batches go to the store whole: at
//! [`BATCH_MAX`] messages, at [`crate::stdio::MAX_FRAME_BYTES`] of payload, at a boundary
//! (`complete` or `snapshot_complete`), or when the host's [`BATCH_IDLE_MS`] timer fires and it
//! calls [`Batcher::flush`].

use crate::check;
use serde_json::Value;

/// The control-channel major version this crate speaks.
pub const PROTOCOL: &str = "v1";
/// How long a new process has to register.
pub const REGISTER_TIMEOUT_MS: u64 = 30_000;
/// Messages per batch.
pub const BATCH_MAX: usize = 500;
/// Idle time that flushes a partial batch.
pub const BATCH_IDLE_MS: u64 = 100;
/// How long past a deadline a supervised process may still owe a result before it is stopped.
pub const DEADLINE_GRACE_SECS: u64 = 5;

/// Checks a session's first message. Returns why the session must end, if it must.
///
/// # Examples
///
/// ```
/// use seikika_connect_core::session::open;
/// use serde_json::json;
///
/// let reg = json!({"type":"register","protocol":"v1","connector":"c","version":"1","instance":"c-1","capabilities":{}});
/// assert!(open(&reg).is_ok());
/// assert!(open(&json!({"type":"ack","command_id":"cmd_1"})).is_err());
/// ```
pub fn open(first: &Value) -> Result<(), String> {
    if first["type"] != "register" {
        return Err(format!(
            "expected connector registration first, got {}",
            first.get("type").map_or("no type".into(), Value::to_string)
        ));
    }
    if let Some(p) = first.get("protocol").and_then(Value::as_str)
        && p != PROTOCOL
    {
        return Err(format!(
            "the connector speaks protocol {p}; this portal speaks {PROTOCOL}"
        ));
    }
    let problems = check::problems(first, None);
    if !problems.is_empty() {
        return Err(format!(
            "invalid registration: {}",
            problems
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    Ok(())
}

/// What a pushed frame produced.
#[derive(Debug, Default, PartialEq)]
pub struct Pushed {
    /// Batches to ingest now, in order.
    pub batches: Vec<Vec<Value>>,
    /// A log message to record instead of ingesting.
    pub log: Option<Value>,
}

/// Groups a session's messages into ingest batches.
#[derive(Debug, Default)]
pub struct Batcher {
    batch: Vec<Value>,
    bytes: usize,
}

impl Batcher {
    /// An empty batcher.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one in-scope frame of `size` bytes.
    ///
    /// # Errors
    ///
    /// A second registration or an invalid log frame ends the session.
    pub fn push(&mut self, message: Value, size: usize) -> Result<Pushed, String> {
        let mut out = Pushed::default();
        match message["type"].as_str() {
            Some("log") => {
                let problems = check::problems(&message, None);
                if !problems.is_empty() {
                    return Err(format!("invalid connector log frame: {}", problems[0]));
                }
                out.log = Some(message);
                return Ok(out);
            }
            Some("register") => return Err("duplicate registration".into()),
            _ => {}
        }
        if self.bytes + size > crate::stdio::MAX_FRAME_BYTES && !self.batch.is_empty() {
            out.batches.push(self.flush());
        }
        let boundary = matches!(
            message["type"].as_str(),
            Some("complete" | "snapshot_complete")
        );
        self.bytes += size;
        self.batch.push(message);
        if boundary || self.batch.len() >= BATCH_MAX {
            out.batches.push(self.flush());
        }
        Ok(out)
    }

    /// Takes the partial batch.
    pub fn flush(&mut self) -> Vec<Value> {
        self.bytes = 0;
        std::mem::take(&mut self.batch)
    }

    /// Whether a partial batch is waiting.
    pub fn is_empty(&self) -> bool {
        self.batch.is_empty()
    }
}
