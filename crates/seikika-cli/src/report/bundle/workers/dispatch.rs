//! One deadline covers both directions of the exchange and process exit.
//! Keep stderr, command arguments and raw output out of diagnostics.
use super::Binding;
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::{Child, Command},
    time::timeout,
};

const LIMIT: u64 = 16 * 1024 * 1024;

/// Execute only argv from the trusted operator map, with no shell expansion.
pub(super) fn run(binding: &Binding, line: &[u8]) -> Result<Vec<u8>, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "cannot start input worker runtime")?
        .block_on(start(binding, line))
}

async fn start(binding: &Binding, line: &[u8]) -> Result<Vec<u8>, String> {
    let (program, args) = binding
        .command
        .split_first()
        .ok_or("empty input worker command")?;
    let mut command = Command::new(program);
    command
        .args(args)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    if let Some(path) = std::env::var_os("PATH") {
        command.env("PATH", path);
    }
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn().map_err(|_| "cannot start input worker")?;
    let id = child.id();
    let result = timeout(
        Duration::from_secs(binding.timeout_seconds),
        exchange(&mut child, line),
    )
    .await
    .unwrap_or_else(|_| Err("input worker timed out".into()));
    cleanup(id);
    if result.is_err() {
        let _ = child.start_kill();
        let _ = timeout(Duration::from_secs(1), child.wait()).await;
    }
    result
}

// Kill local descendants too, including a writer that still holds stdout
// after its parent exits. Detached or remote work needs scheduler leases.
fn cleanup(_id: Option<u32>) {
    #[cfg(unix)]
    if let Some(pid) = _id.and_then(|id| rustix::process::Pid::from_raw(id as i32)) {
        let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
    }
}

async fn exchange(child: &mut Child, line: &[u8]) -> Result<Vec<u8>, String> {
    let mut input = child.stdin.take().ok_or("missing input worker stdin")?;
    let output = child.stdout.take().ok_or("missing input worker stdout")?;
    let write = async move {
        input
            .write_all(line)
            .await
            .map_err(|_| "cannot deliver input worker job")?;
        drop(input);
        Ok(())
    };
    let read = async move {
        let mut bytes = Vec::new();
        output
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .await
            .map_err(|_| "cannot read input worker result")?;
        if bytes.len() as u64 > LIMIT {
            return Err("input worker result exceeds 16 MiB");
        }
        Ok(bytes)
    };
    let (_, bytes) = tokio::try_join!(write, read)?;
    if !child
        .wait()
        .await
        .map_err(|_| "cannot wait for input worker")?
        .success()
    {
        return Err("input worker failed".into());
    }
    Ok(bytes)
}
