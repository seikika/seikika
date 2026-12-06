//! Drives the built adapter over stdio the way the portal does: register, `welcome`, commands.

#![allow(dead_code)]

use serde_json::{Value, json};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

pub const BIN: &str = env!("CARGO_BIN_EXE_seikika-connector-singer");

/// A fixture file under `tests/fixtures`.
pub fn fixture(rel: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(rel)
        .display()
        .to_string()
}

/// A config whose tap is `fault-tap.sh MODE MARKS`, with `orders` read as `order`.
pub fn fault_config(mode: &str, marks: &Path, source_config: Value) -> Value {
    json!({
        "name": "shop",
        "source": {"command": ["sh", fixture("taps/fault-tap.sh"), mode, marks.display().to_string()]},
        "sourceConfig": source_config,
        "streams": {"orders": {"kind": "order"}}
    })
}

pub struct Adapter {
    child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    stderr: tokio::task::JoinHandle<String>,
    /// Every stdout line read so far, as written.
    pub raw: Vec<String>,
}

impl Adapter {
    /// Starts the adapter with `config`, reads its `register` and sends a `welcome` that lists
    /// `connector_state` (and `state`, the kept connector cursor, when given).
    pub async fn start(config: &Value, kept: Option<&str>) -> (Self, Value) {
        let mut child = Command::new(BIN)
            .env("SEIKIKA_CONNECTOR_CONFIG", config.to_string())
            .envs([seikika_connect::STDIO_PROTOCOL])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("the adapter starts");
        let stdin = child.stdin.take().unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut err = child.stderr.take().unwrap();
        let stderr = tokio::spawn(async move {
            let mut text = String::new();
            let _ = err.read_to_string(&mut text).await;
            text
        });
        let mut a = Adapter {
            child,
            stdin,
            lines,
            stderr,
            raw: vec![],
        };
        let register = a.next(Duration::from_secs(30)).await.expect("register");
        assert_eq!(register["type"], "register", "{register}");
        let mut welcome = json!({"type": "welcome", "protocol": "v1", "seikika": "test",
                                 "features": ["open", "connector_state", "retry", "progress"]});
        if let Some(state) = kept {
            welcome["state"] = json!(state);
        }
        a.send(&welcome).await;
        (a, register)
    }

    pub async fn send(&mut self, msg: &Value) {
        self.stdin
            .write_all(format!("{msg}\n").as_bytes())
            .await
            .unwrap();
        self.stdin.flush().await.unwrap();
    }

    /// Sends a command with a far deadline unless `body` sets one.
    pub async fn command(&mut self, id: &str, body: Value) {
        let mut cmd = json!({"type": "command", "command_id": id, "reason": "test",
                             "priority": "background", "deadline": "2099-01-01T00:00:00Z"});
        cmd.as_object_mut()
            .unwrap()
            .extend(body.as_object().unwrap().clone());
        self.send(&cmd).await;
    }

    async fn next(&mut self, timeout: Duration) -> Option<Value> {
        let line = tokio::time::timeout(timeout, self.lines.next_line())
            .await
            .ok()?
            .ok()??;
        self.raw.push(line.clone());
        Some(serde_json::from_str(&line).expect("stdout is JSON"))
    }

    /// Messages up to and including the `complete` of `id`.
    pub async fn until_complete(&mut self, id: &str, timeout: Duration) -> Vec<Value> {
        let deadline = tokio::time::Instant::now() + timeout;
        let mut out = vec![];
        loop {
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            let m = self
                .next(left)
                .await
                .unwrap_or_else(|| panic!("no complete for {id}; got {out:#?}"));
            let done = m["type"] == "complete" && m["command_id"] == id;
            out.push(m);
            if done {
                return out;
            }
        }
    }

    /// Closes stdin, waits for the adapter to exit, and returns its whole stdout and stderr.
    pub async fn close(mut self) -> (String, String) {
        drop(self.stdin);
        while let Ok(Ok(Some(line))) =
            tokio::time::timeout(Duration::from_secs(10), self.lines.next_line()).await
        {
            self.raw.push(line);
        }
        let _ = tokio::time::timeout(Duration::from_secs(10), self.child.wait()).await;
        let stderr = self.stderr.await.unwrap_or_default();
        (self.raw.join("\n"), stderr)
    }
}

pub fn of_type<'a>(msgs: &'a [Value], ty: &str) -> Vec<&'a Value> {
    msgs.iter().filter(|m| m["type"] == ty).collect()
}

pub fn complete(msgs: &[Value]) -> &Value {
    msgs.last()
        .filter(|m| m["type"] == "complete")
        .expect("ends with complete")
}

/// Waits up to `timeout` for `path` to exist.
pub async fn wait_for(path: &Path, timeout: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + timeout;
    while tokio::time::Instant::now() < deadline {
        if path.exists() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    path.exists()
}
