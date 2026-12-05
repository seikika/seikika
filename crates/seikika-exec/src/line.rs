//! The line to a portal's connectors (docs/design/action-runs.md §5): how the `connector` executor
//! sends one command (`preview`, `run`, a `refresh` of a run's tracked record, or `cancel`) and
//! reads how it ended. The messages are the connector protocol's
//! (`crates/seikika-model/schema/connector-messages.schema.json`); only the line differs.
//!
//! | Line | Used by | How a command travels |
//! |---|---|---|
//! | the server's hub (`seikika-api`) | `seikika serve` | on the connector's own session, supervised or long-polled, with the hub's queues, priorities and deadlines |
//! | [`Once`] | `seikika run` in a checkout | the connector is started for the one command: `register`, then `welcome`, the command, and its replies up to `complete` |
//! | [`Push`] | a `ci:` host of type `http` | one POST per command: `welcome` and the command as NDJSON; the response is `register`, then the replies |
//!
//! A host installs its line for its portal ([`install`]); the executor finds it by the portal a
//! run belongs to. Every reply is checked against the schema, and an invalid one ends the call.

use seikika_connect::core::{check, session};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

/// What a one-shot line honours: it reports `progress` and carries actions, nothing more.
pub const FEATURES: &[&str] = &["progress", "actions"];

/// One command to send.
#[derive(Debug, Clone)]
pub struct Call {
    /// `preview`, `run`, `refresh` or `cancel`.
    pub command: &'static str,
    /// The command's fields beyond `type`, `command_id`, `command` and `deadline`.
    pub body: Value,
    pub timeout: Duration,
    /// A `run` of an idempotent action, which a lost session may deliver again.
    pub idempotent: bool,
}

impl Call {
    /// A call of `command` with `body`, given `timeout` to end; not idempotent.
    pub fn new(command: &'static str, body: Value, timeout: Duration) -> Self {
        Self {
            command,
            body,
            timeout,
            idempotent: false,
        }
    }
}

/// How a command ended.
#[derive(Debug, Clone, Default)]
pub struct Reply {
    /// The id the command travelled under: a later `cancel` names it.
    pub command_id: String,
    /// `succeeded`, `partial`, `failed`, `cancelled` or `timed_out`.
    pub status: String,
    pub errors: Vec<Value>,
    /// The action fields of its `complete`: `effects`, `warnings`, `blockers`, `plan`,
    /// `outputs`, `tracks`.
    pub result: Value,
    /// For a run: where it carries on (`ack.external`).
    pub external: Option<Value>,
    pub progress: Vec<Value>,
    /// The records it answered with.
    pub records: Vec<Value>,
}

impl Reply {
    /// How `command_id` ended, from the messages its connector sent: they must include its
    /// `complete`.
    ///
    /// # Errors
    ///
    /// When no `complete` for it is among them.
    pub fn from_messages(command_id: &str, msgs: &[Value]) -> Result<Self, String> {
        let ours = |m: &&Value| m["command_id"] == command_id;
        let complete = msgs
            .iter()
            .filter(ours)
            .find(|m| m["type"] == "complete")
            .ok_or_else(|| format!("the connector ended without completing {command_id}"))?;
        let mut result = complete.clone();
        if let Some(o) = result.as_object_mut() {
            for k in [
                "type",
                "command_id",
                "status",
                "counts",
                "errors",
                "rate_limit",
            ] {
                o.remove(k);
            }
        }
        let strip = |m: &Value| {
            let mut m = m.clone();
            if let Some(o) = m.as_object_mut() {
                o.remove("type");
                o.remove("command_id");
            }
            m
        };
        Ok(Self {
            command_id: command_id.to_owned(),
            status: complete["status"].as_str().unwrap_or("failed").to_owned(),
            errors: complete["errors"].as_array().cloned().unwrap_or_default(),
            result,
            external: msgs
                .iter()
                .filter(ours)
                .filter(|m| m["type"] == "ack")
                .find_map(|m| m.get("external").cloned()),
            progress: msgs
                .iter()
                .filter(ours)
                .filter(|m| m["type"] == "progress")
                .map(strip)
                .collect(),
            records: msgs
                .iter()
                .filter(ours)
                .filter(|m| m["type"] == "record")
                .cloned()
                .map(|mut m| {
                    if let Some(o) = m.as_object_mut() {
                        o.remove("command_id");
                    }
                    m
                })
                .collect(),
        })
    }

    /// What its errors say, or its status when it gave none.
    pub fn error(&self) -> String {
        let said: Vec<String> = self
            .errors
            .iter()
            .map(|e| match (e["code"].as_str(), e["message"].as_str()) {
                (Some(c), Some(m)) => format!("{m} ({c})"),
                _ => e.to_string(),
            })
            .collect();
        if said.is_empty() {
            format!("the connector's command ended {}", self.status)
        } else {
            said.join("; ")
        }
    }
}

/// A host's way to its connectors.
pub trait Line: Send + Sync {
    /// The capabilities `connector` registered with.
    ///
    /// # Errors
    ///
    /// When the connector cannot be reached or has not registered.
    fn capabilities(&self, connector: &str) -> Result<Value, String>;

    /// Send `call` to `connector` and wait for it to end, up to its timeout.
    ///
    /// # Errors
    ///
    /// When the connector cannot be reached, or answers out of protocol.
    fn call(&self, connector: &str, call: Call) -> Result<Reply, String>;
}

fn lines() -> &'static Mutex<BTreeMap<String, Arc<dyn Line>>> {
    static LINES: OnceLock<Mutex<BTreeMap<String, Arc<dyn Line>>>> = OnceLock::new();
    LINES.get_or_init(Mutex::default)
}

/// Make `line` the way to `portal`'s connectors in this process, replacing any earlier one.
///
/// # Panics
///
/// On a poisoned lock.
pub fn install(portal: &str, line: Arc<dyn Line>) {
    lines().lock().unwrap().insert(portal.to_owned(), line);
}

thread_local! {
    static SCOPED: std::cell::RefCell<Vec<(String, Arc<dyn Line>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Run `f` with `line` as the way to `portal`'s connectors on this thread, ahead of the one
/// [`install`]ed for the process. A server scopes its own line around each action step, so two
/// servers for the same portal in one process (as tests start) never use each other's hub.
pub fn scoped<T>(portal: &str, line: Arc<dyn Line>, f: impl FnOnce() -> T) -> T {
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            SCOPED.with(|s| s.borrow_mut().pop());
        }
    }
    SCOPED.with(|s| s.borrow_mut().push((portal.to_owned(), line)));
    let _pop = Pop;
    f()
}

/// The way to `portal`'s connectors: the innermost [`scoped`] one on this thread, else the one
/// its host installed.
///
/// # Panics
///
/// On a poisoned lock.
pub fn get(portal: &str) -> Option<Arc<dyn Line>> {
    let scoped = SCOPED.with(|s| {
        s.borrow()
            .iter()
            .rev()
            .find(|(p, _)| p == portal)
            .map(|(_, l)| l.clone())
    });
    scoped.or_else(|| lines().lock().unwrap().get(portal).cloned())
}

/// The wire command: `body` plus the type, id, command and deadline.
pub fn message(command_id: &str, call: &Call) -> Value {
    let mut m = json!({"type": "command", "command_id": command_id, "command": call.command,
        "priority": if call.command == "refresh" { "verification" } else { "interactive" },
        "deadline": seikika_connect::hub::rfc3339(
            crate::run::now_secs() + call.timeout.as_secs().max(1))});
    if let (Some(o), Some(body)) = (m.as_object_mut(), call.body.as_object()) {
        for (k, v) in body {
            o.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    m
}

/// The `welcome` a one-shot line sends.
pub fn welcome() -> Value {
    json!({"type": "welcome", "protocol": session::PROTOCOL,
        "seikika": env!("CARGO_PKG_VERSION"), "features": FEATURES})
}

/// Check a reply against the schema and, when known, the kinds the connector declares.
fn checked(m: Value, kinds: Option<&[String]>) -> Result<Value, String> {
    let problems = check::problems(&m, kinds);
    if problems.is_empty() {
        return Ok(m);
    }
    Err(format!(
        "the connector sent an invalid message ({}): {}",
        problems
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; "),
        m
    ))
}

/// How [`Once`] starts one connector.
#[derive(Debug, Clone)]
pub struct Spawn {
    pub program: String,
    /// The connector's whole environment: its config and the process basics.
    pub env: Vec<(String, String)>,
    /// The record kinds the manifest declares for it.
    pub kinds: Vec<String>,
}

/// A line that starts the connector for each command and stops it after: for `seikika run` in
/// a checkout, where nothing keeps connectors running.
#[derive(Debug)]
pub struct Once {
    pub connectors: BTreeMap<String, Spawn>,
    /// Where connectors start: the portal's repository root.
    pub cwd: PathBuf,
    registered: Mutex<BTreeMap<String, Value>>,
}

impl Once {
    /// A line that starts each of `connectors` in `cwd`, once per command.
    pub fn new(connectors: BTreeMap<String, Spawn>, cwd: PathBuf) -> Self {
        Self {
            connectors,
            cwd,
            registered: Mutex::default(),
        }
    }

    /// Start `connector`, read its `register`, and hand over the session.
    fn start(&self, connector: &str) -> Result<Session, String> {
        let spawn = self
            .connectors
            .get(connector)
            .ok_or_else(|| format!("this portal runs no in-image connector named {connector}"))?;
        let mut child = Command::new(&spawn.program)
            .env_clear()
            .envs(spawn.env.iter().cloned())
            .envs([seikika_connect::STDIO_PROTOCOL])
            .current_dir(&self.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| {
                format!(
                    "cannot start connector {connector} ({}): {e}",
                    spawn.program
                )
            })?;
        let (tx, rx) = mpsc::channel();
        let stdout = child.stdout.take().ok_or("no stdout")?;
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut s = Session {
            child,
            rx,
            kinds: spawn.kinds.clone(),
        };
        let first = s.next(Instant::now() + Duration::from_millis(session::REGISTER_TIMEOUT_MS))?;
        if let Err(e) = session::open(&first) {
            s.stop();
            return Err(format!("connector {connector}: {e}"));
        }
        self.registered
            .lock()
            .unwrap()
            .insert(connector.to_owned(), first["capabilities"].clone());
        Ok(s)
    }
}

struct Session {
    child: std::process::Child,
    rx: mpsc::Receiver<String>,
    kinds: Vec<String>,
}

impl Session {
    /// The next message, by `until`.
    fn next(&mut self, until: Instant) -> Result<Value, String> {
        let wait = until.saturating_duration_since(Instant::now());
        let line = match self.rx.recv_timeout(wait) {
            Ok(l) => l,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                return Err("the connector did not answer in time".into());
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err("the connector exited before it answered".into());
            }
        };
        let m: Value = serde_json::from_str(&line)
            .map_err(|e| format!("the connector wrote a line that is not JSON ({e}): {line}"))?;
        checked(m, Some(&self.kinds))
    }

    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Line for Once {
    fn capabilities(&self, connector: &str) -> Result<Value, String> {
        if let Some(c) = self.registered.lock().unwrap().get(connector) {
            return Ok(c.clone());
        }
        let mut s = self.start(connector)?;
        s.stop();
        Ok(self.registered.lock().unwrap()[connector].clone())
    }

    fn call(&self, connector: &str, call: Call) -> Result<Reply, String> {
        let mut s = self.start(connector)?;
        // A run travels under its run id and a cancel names its target, so a connector can tell one
        // run from another across the processes this line starts.
        let id = match (call.body["run_id"].as_str(), call.body["target"].as_str()) {
            (Some(run), _) => format!(
                "cmd_{}",
                run.chars()
                    .filter(char::is_ascii_alphanumeric)
                    .collect::<String>()
            ),
            (None, Some(target)) => format!("{target}x"),
            _ => format!("cmd_{}", call.command),
        };
        let until = Instant::now() + call.timeout;
        let sent = (|| {
            let mut stdin = s.child.stdin.take().ok_or("no stdin")?;
            writeln!(stdin, "{}\n{}", welcome(), message(&id, &call)).map_err(|e| e.to_string())
            // Dropping stdin ends the session once the command is done.
        })();
        if let Err(e) = sent {
            s.stop();
            return Err(format!("connector {connector}: {e}"));
        }
        let mut msgs = vec![];
        loop {
            match s.next(until) {
                Ok(m) => {
                    let done = m["type"] == "complete" && m["command_id"] == id.as_str();
                    msgs.push(m);
                    if done {
                        break;
                    }
                }
                Err(e) => {
                    s.stop();
                    return Err(format!("connector {connector}: {e}"));
                }
            }
        }
        // A connector exits once its input ends; one that lingers is stopped.
        let grace = Instant::now() + Duration::from_secs(5);
        while Instant::now() < grace {
            if s.child.try_wait().ok().flatten().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        s.stop();
        Reply::from_messages(&id, &msgs)
    }
}

/// A line to a service that answers one POST per command: the body is `welcome` and the
/// command, as NDJSON; the response is the service's `register`, then its replies for that
/// command, as NDJSON or one JSON array. The bearer token comes from the variable `token_env`
/// names and is never recorded.
#[derive(Debug, Clone)]
pub struct Push {
    pub url: String,
    pub token_env: Option<String>,
    /// The record kinds the service may report, such as its tracked run's; `None`: any.
    pub kinds: Option<Vec<String>>,
}

impl Push {
    /// Send `call` under `command_id`.
    ///
    /// # Errors
    ///
    /// When the service cannot be reached, refuses, or answers out of protocol.
    pub fn call(&self, command_id: &str, call: &Call) -> Result<Reply, String> {
        let body = format!("{}\n{}\n", welcome(), message(command_id, call));
        let mut req = crate::http::client()
            .post(&self.url)
            .header("content-type", "application/x-ndjson")
            .body(body);
        if let Some(var) = &self.token_env {
            let token =
                std::env::var(var).map_err(|_| format!("set {var} to reach {}", self.url))?;
            req = req.bearer_auth(token);
        }
        let (st, text) = crate::http::send(req).map_err(|e| format!("{}: {e}", self.url))?;
        if !st.is_success() {
            return Err(format!("{} answered {st}: {}", self.url, text.trim()));
        }
        let msgs = parse_replies(&text)?;
        let (first, rest) = msgs
            .split_first()
            .ok_or_else(|| format!("{} answered with no messages", self.url))?;
        session::open(first).map_err(|e| format!("{}: {e}", self.url))?;
        let rest = rest
            .iter()
            .cloned()
            .map(|m| checked(m, self.kinds.as_deref()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("{}: {e}", self.url))?;
        Reply::from_messages(command_id, &rest).map_err(|e| format!("{}: {e}", self.url))
    }
}

/// A response body's messages: one JSON value (an array is a list of them), or NDJSON.
fn parse_replies(text: &str) -> Result<Vec<Value>, String> {
    let flat = |v: Value| match v {
        Value::Array(a) => a,
        v => vec![v],
    };
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        return Ok(flat(v));
    }
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            serde_json::from_str::<Value>(l)
                .map_err(|e| format!("a response line is not JSON ({e}): {l}"))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|v| v.into_iter().flat_map(flat).collect())
}
