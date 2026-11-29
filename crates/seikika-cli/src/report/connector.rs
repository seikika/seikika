//! Run a single offline resync, returning data only after a complete, successful snapshot.

use crate::connector_snapshot::{Snapshot, validate};
use seikika_connect::stdio::FrameReader;
use serde_json::{Value, json};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};

const COMMAND_ID: &str = "cmd_report";

pub(super) fn resync(
    name: &str,
    program: &str,
    config: &Value,
    kinds: &[String],
    cwd: Option<&std::path::Path>,
) -> Result<Vec<Value>, String> {
    let timeout = match std::env::var("SEIKIKA_REPORT_CONNECTOR_TIMEOUT_SECS") {
        Err(std::env::VarError::NotPresent) => 900,
        value => value
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|v| *v > 0)
            .ok_or("SEIKIKA_REPORT_CONNECTOR_TIMEOUT_SECS must be a positive 32-bit integer")?,
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(run(program, config, kinds, timeout, cwd))
        .map_err(|e| format!("connector {name}: {e}"))
}

async fn run(
    program: &str,
    config: &Value,
    kinds: &[String],
    timeout: u32,
    cwd: Option<&std::path::Path>,
) -> Result<Vec<Value>, String> {
    let mut command = Command::new(program);
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    let mut child = command
        .envs([seikika_connect::STDIO_PROTOCOL])
        .env("SEIKIKA_CONNECTOR_CONFIG", config.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("cannot start {program}: {e}"))?;
    let result = tokio::time::timeout(
        Duration::from_secs(timeout.into()),
        exchange(&mut child, kinds),
    )
    .await
    .unwrap_or_else(|_| Err(format!("resync timed out after {timeout}s")));
    if result.is_err() {
        let _ = child.start_kill();
        let _ = child.wait().await;
    }
    result
}

async fn exchange(child: &mut Child, kinds: &[String]) -> Result<Vec<Value>, String> {
    let mut frames = FrameReader::new(BufReader::new(child.stdout.take().expect("piped stdout")));
    let first = frames.next_frame().await.map_err(|e| e.to_string())?;
    let Some((registration, _)) = first.filter(|(m, _)| m["type"] == "register") else {
        return Err("expected connector registration".into());
    };
    validate(&registration)?;
    let cmd = json!({"type":"command", "command":"resync", "command_id":COMMAND_ID, "kinds":kinds});
    {
        let mut stdin = child.stdin.take().expect("piped stdin");
        stdin
            .write_all(format!("{cmd}\n").as_bytes())
            .await
            .map_err(|e| e.to_string())?;
    } // Closing stdin lets a serial connector exit after the resync.
    let mut snapshot = Snapshot::new(kinds);
    let mut rows = Vec::new();
    loop {
        let (mut frame, _) = frames
            .next_frame()
            .await
            .map_err(|e| e.to_string())?
            .ok_or("exited before a successful resync")?;
        if frame.get("command_id").is_some_and(|id| id != COMMAND_ID) {
            continue;
        }
        if snapshot.observe(&frame)? {
            break;
        }
        if matches!(frame["type"].as_str(), Some("record" | "delete")) {
            frame
                .as_object_mut()
                .expect("validated message")
                .remove("command_id");
            rows.push(frame);
        }
    }
    drop(frames);
    let status = child.wait().await.map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("resync process exited with {status}"));
    }
    Ok(rows)
}
