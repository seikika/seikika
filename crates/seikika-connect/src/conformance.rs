//! Run the connector conformance kit against a connector process over stdio.
//!
//! `seikika connector test` uses this kit. The checks themselves live in
//! [`seikika_connect_core::conformance`], so the browser sandbox runs the same ones; this module
//! starts the process, writes each exchange's lines to stdin and reads stdout until the awaited
//! `complete` or the timeout. See [`seikika_connect_core::conformance::Kit`] for the list of
//! checks.
//!
//! Use [`drive_resync`] to inspect raw messages from a single resync.

use crate::stdio::FrameReader;
use seikika_connect_core::conformance::{Kit, TIMEOUT_MS, command, correlated};
use serde_json::{Value, json};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

pub use seikika_connect_core::conformance::CheckResult;

struct Conn {
    child: Child,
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

    /// The exit status, if the process has ended (or ends within a moment, as after closing
    /// stdout): a connector that exits on a config error never registers, and saying it exited is
    /// more use than "no message before the timeout".
    async fn exited(&mut self) -> Option<std::process::ExitStatus> {
        tokio::time::timeout(Duration::from_millis(500), self.child.wait())
            .await
            .ok()?
            .ok()
    }

    async fn send_line(&mut self, line: &str) {
        let _ = self.stdin.write_all(format!("{line}\n").as_bytes()).await;
        let _ = self.stdin.flush().await;
    }

    /// Write `lines`, then collect messages until the `complete` for `id`.
    async fn exchange(&mut self, lines: &[String], id: &str, timeout: Duration) -> Vec<Value> {
        let deadline = tokio::time::Instant::now() + timeout;
        for line in lines {
            if tokio::time::timeout_at(deadline, self.send_line(line))
                .await
                .is_err()
            {
                return Vec::new();
            }
        }
        let mut out = Vec::new();
        while let Some(m) = self.read(deadline).await {
            let done = m["type"] == "complete" && m["command_id"] == id;
            out.push(m);
            if done {
                break;
            }
        }
        out
    }
}

fn spawn(program: &str, args: &[String], envs: &[(String, String)]) -> std::io::Result<Conn> {
    let mut child = Command::new(program)
        .args(args)
        .envs(envs.iter().cloned())
        .envs([crate::STDIO_PROTOCOL])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()?;
    let stdin = child.stdin.take().expect("piped stdin");
    let lines = FrameReader::new(BufReader::new(child.stdout.take().expect("piped stdout")));
    Ok(Conn {
        child,
        stdin,
        lines,
    })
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
    let mut conn = match spawn(program, args, envs) {
        Ok(c) => c,
        Err(e) => {
            return vec![CheckResult {
                name: "starts".into(),
                passed: false,
                detail: format!("cannot start {program}: {e}"),
            }];
        }
    };
    let mut kit = Kit::new(records);
    let t = Duration::from_millis(TIMEOUT_MS);
    let first = conn.read(tokio::time::Instant::now() + t).await;
    let exited = match first {
        None => conn.exited().await,
        Some(_) => None,
    };
    kit.on_register(first);
    while let Some(ex) = kit.next_exchange() {
        let msgs = conn
            .exchange(
                &ex.lines,
                &ex.await_id,
                Duration::from_millis(ex.timeout_ms),
            )
            .await;
        kit.reply(msgs);
    }
    explain_exit(kit.into_results(), exited)
}

/// Say that a connector which never registered exited, and with what status: its stderr, which
/// the kit passes through, says why (a config it rejects, a missing secret).
fn explain_exit(
    mut results: Vec<CheckResult>,
    exited: Option<std::process::ExitStatus>,
) -> Vec<CheckResult> {
    if let Some(status) = exited
        && let Some(r) = results.iter_mut().find(|r| r.name == "registers first")
    {
        r.detail = format!("exited ({status}) before registering; its stderr says why");
    }
    results
}

/// Starts a connector and runs only the kit's checks on its `register` message (that it registers,
/// and that its capabilities name only the declared `records` kinds), then stops it. Cheap enough
/// to run for every instance in a portal, where [`run`] would resync each one.
pub async fn register(
    program: &str,
    args: &[String],
    envs: &[(String, String)],
    records: &[String],
) -> Vec<CheckResult> {
    let mut conn = match spawn(program, args, envs) {
        Ok(c) => c,
        Err(e) => {
            return vec![CheckResult {
                name: "starts".into(),
                passed: false,
                detail: format!("cannot start {program}: {e}"),
            }];
        }
    };
    let mut kit = Kit::new(records);
    let first = conn
        .read(tokio::time::Instant::now() + Duration::from_millis(TIMEOUT_MS))
        .await;
    let exited = match first {
        None => conn.exited().await,
        Some(_) => None,
    };
    kit.on_register(first);
    explain_exit(kit.into_results(), exited)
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
    drive(program, args, envs, kinds, None).await
}

/// Like [`drive_resync`], as a portal that has read the connector before: `welcome` is the message
/// it sends after the registration, with the features it lists and the `state` it kept. A connector
/// then reports what only a portal is told, such as why a read is incomplete.
///
/// # Errors
///
/// Returns an error in the same cases as [`drive_resync`].
///
/// # Panics
///
/// Panics without a Tokio runtime with process I/O and time enabled.
pub async fn drive_portal_resync(
    program: &str,
    args: &[String],
    envs: &[(String, String)],
    kinds: &[String],
    welcome: &Value,
) -> Result<Vec<Value>, String> {
    drive(program, args, envs, kinds, Some(welcome)).await
}

async fn drive(
    program: &str,
    args: &[String],
    envs: &[(String, String)],
    kinds: &[String],
    welcome: Option<&Value>,
) -> Result<Vec<Value>, String> {
    let mut conn =
        spawn(program, args, envs).map_err(|e| format!("cannot start {program}: {e}"))?;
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
    seikika_connect_core::session::open(&reg)?;
    let id = "cmd_drive";
    let command = command(id, json!({"command": "resync", "kinds": kinds}));
    let lines: Vec<String> = welcome
        .into_iter()
        .chain([&command])
        .map(Value::to_string)
        .collect();
    let msgs = conn.exchange(&lines, id, t).await;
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
    #[cfg(unix)]
    #[tokio::test]
    async fn a_connector_that_exits_before_registering_says_so() {
        let args = ["-c".to_owned(), "echo bad config >&2; exit 2".to_owned()];
        let records = ["item".to_owned()];
        for results in [
            super::run("sh", &args, &[], &records).await,
            super::register("sh", &args, &[], &records).await,
        ] {
            let first = results
                .iter()
                .find(|r| r.name == "registers first")
                .unwrap();
            assert!(!first.passed);
            let said = &first.detail;
            assert!(
                said.starts_with("exited (exit status: 2) before registering"),
                "{said}"
            );
        }
    }
}
