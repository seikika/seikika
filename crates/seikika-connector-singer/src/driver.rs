//! Runs a tap process (docs/design/connector-adapters.md §3.1, §3.4).
//!
//! The tap's config, catalog and state go in a private temp dir (mode 0700, files 0600), deleted
//! when the tap ends; only their paths go on argv, never a credential. The tap runs directly, with
//! no shell, in its own process group, without the adapter's `SEIKIKA_*` variables. Its stdout is
//! read line by line into the [`Translator`]; its stderr is copied to the adapter's stderr with
//! the config's values redacted.
//!
//! When Seikika cancels the command or its deadline passes, the SDK drops the handler. [`Tap`]'s
//! `Drop` then sends SIGTERM to the process group, waits [`GRACE`], and sends SIGKILL. Nothing
//! the tap writes after that is read, so a tap that saves state on SIGTERM and exits 0 still
//! keeps no cursor and closes no snapshot (§2.4).

use crate::redact::Redactor;
use crate::translate::{Action, End, Finish, Translator};
use seikika_connect::sdk::Out;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tempfile::TempDir;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdout, Command};

/// How long a signalled tap has between SIGTERM and SIGKILL.
pub const GRACE: Duration = Duration::from_secs(5);

/// How long a tap may run after it closed stdout.
pub const EXIT_WAIT: Duration = Duration::from_secs(30);

/// The longest stdout line read: an 8 MiB record fits; a runaway line does not exhaust memory.
const MAX_LINE: usize = 64 << 20;

/// The longest stderr line forwarded. A longer one is dropped, not cut, so no part of a secret
/// split across the cut escapes redaction.
const MAX_STDERR_LINE: usize = 16 << 10;

/// The files one run gives the tap.
pub struct RunFiles<'a> {
    pub config: &'a Value,
    pub catalog: Option<&'a Value>,
    pub state: Option<&'a Value>,
}

/// A started tap. Dropping it before [`Tap::reap`] terminates the process group.
struct Tap {
    child: Option<Child>,
    pid: Option<u32>,
    dir: Option<TempDir>,
}

impl Tap {
    /// Waits for the tap to exit and ends any process it left in its group. Returns its status
    /// and its files, which are deleted when the returned dir is dropped.
    ///
    /// The child stays in `self` while it is awaited, so a cancel or deadline that drops this
    /// future still terminates the group in `Drop`. A tap that closed stdout but does not exit
    /// within [`EXIT_WAIT`] is an error, and `Drop` terminates its group.
    async fn reap(mut self) -> (std::io::Result<ExitStatus>, Option<TempDir>) {
        let Some(child) = self.child.as_mut() else {
            return (
                Err(std::io::Error::other("the tap was already reaped")),
                None,
            );
        };
        match tokio::time::timeout(EXIT_WAIT, child.wait()).await {
            Ok(status) => {
                let mut child = self.child.take().expect("the tap just waited for");
                signal(self.pid, &mut child, Sig::Kill);
                (status, self.dir.take())
            }
            Err(_) => (
                Err(std::io::Error::other(format!(
                    "the tap closed stdout but did not exit within {} s",
                    EXIT_WAIT.as_secs()
                ))),
                None,
            ),
        }
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        let (pid, dir) = (self.pid, self.dir.take());
        match tokio::runtime::Handle::try_current() {
            Ok(rt) => {
                rt.spawn(async move {
                    signal(pid, &mut child, Sig::Term);
                    if tokio::time::timeout(GRACE, child.wait()).await.is_err() {
                        eprintln!(
                            "seikika-connector-singer: the tap ignored SIGTERM; sending SIGKILL"
                        );
                    }
                    signal(pid, &mut child, Sig::Kill);
                    let _ = child.wait().await;
                    drop(dir);
                });
            }
            Err(_) => {
                let _ = child.start_kill();
            }
        }
    }
}

enum Sig {
    Term,
    Kill,
}

/// Signals the tap's whole process group, so a wrapper's children go too.
#[cfg(unix)]
fn signal(pid: Option<u32>, _child: &mut Child, sig: Sig) {
    use rustix::process::{Pid, Signal, kill_process_group};
    let Some(pid) = pid
        .and_then(|p| i32::try_from(p).ok())
        .and_then(Pid::from_raw)
    else {
        return;
    };
    let sig = match sig {
        Sig::Term => Signal::TERM,
        Sig::Kill => Signal::KILL,
    };
    let _ = kill_process_group(pid, sig);
}

/// Without process groups or SIGTERM, the tap is killed.
#[cfg(not(unix))]
fn signal(_pid: Option<u32>, child: &mut Child, _sig: Sig) {
    let _ = child.start_kill();
}

/// Writes `value` to `path`, readable only by this user.
fn write_private(path: &Path, value: &Value) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options
        .open(path)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    file.write_all(&bytes)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(bytes)
}

/// A tap just started, with its pipes and what its config file held.
struct Started {
    tap: Tap,
    stdout: ChildStdout,
    stderr: ChildStderr,
    config_path: PathBuf,
    config_bytes: Vec<u8>,
}

/// Starts `argv` with the run's files, then `extra` arguments.
fn start(argv: &[String], files: &RunFiles<'_>, extra: &[&str]) -> Result<Started, String> {
    let dir = tempfile::Builder::new()
        .prefix("seikika-singer-")
        .tempdir()
        .map_err(|e| format!("cannot create a private temp dir: {e}"))?;
    let config_path = dir.path().join("config.json");
    let config_bytes = write_private(&config_path, files.config)?;
    let program = argv.first().ok_or("source.command is empty")?;
    let mut cmd = Command::new(program);
    cmd.args(&argv[1..]).arg("--config").arg(&config_path);
    if let Some(catalog) = files.catalog {
        let path = dir.path().join("catalog.json");
        write_private(&path, catalog)?;
        cmd.arg("--catalog").arg(path);
    }
    if let Some(state) = files.state {
        let path = dir.path().join("state.json");
        write_private(&path, state)?;
        cmd.arg("--state").arg(path);
    }
    cmd.args(extra);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("SEIKIKA_") {
            cmd.env_remove(key);
        }
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("cannot start the tap `{program}`: {e}"))?;
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let pid = child.id();
    let tap = Tap {
        child: Some(child),
        pid,
        dir: Some(dir),
    };
    Ok(Started {
        tap,
        stdout,
        stderr,
        config_path,
        config_bytes,
    })
}

/// One line of a stream, read with a length cap.
enum Line {
    Some,
    TooLong,
    Eof,
}

/// Reads the next line into `buf` (with its newline, if any). A line over `max` bytes is skipped
/// to its end and reported as [`Line::TooLong`].
async fn next_line<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    buf: &mut Vec<u8>,
    max: usize,
) -> std::io::Result<Line> {
    buf.clear();
    let mut over = false;
    loop {
        let chunk = reader.fill_buf().await?;
        if chunk.is_empty() {
            return Ok(match (over, buf.is_empty()) {
                (true, _) => Line::TooLong,
                (false, true) => Line::Eof,
                (false, false) => Line::Some,
            });
        }
        let (take, done) = match chunk.iter().position(|b| *b == b'\n') {
            Some(i) => (i + 1, true),
            None => (chunk.len(), false),
        };
        if !over && buf.len() + take > max {
            over = true;
            buf.clear();
        }
        if !over {
            buf.extend_from_slice(&chunk[..take]);
        }
        reader.consume(take);
        if done {
            return Ok(if over { Line::TooLong } else { Line::Some });
        }
    }
}

/// Copies the tap's stderr to ours, line by line, redacted.
async fn forward_stderr(stderr: ChildStderr, redactor: Redactor) {
    let mut reader = BufReader::new(stderr);
    let mut buf = Vec::new();
    loop {
        match next_line(&mut reader, &mut buf, MAX_STDERR_LINE).await {
            Ok(Line::Some) => {
                let text = String::from_utf8_lossy(&buf);
                eprintln!(
                    "tap: {}",
                    redactor.apply(text.trim_end_matches(['\n', '\r']))
                );
            }
            Ok(Line::TooLong) => eprintln!("tap: [a stderr line over 16 KiB was dropped]"),
            Ok(Line::Eof) | Err(_) => return,
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Writes one action to the command's output, redacting the text the adapter wrote itself.
fn apply(action: Action, out: &mut Out, redactor: &Redactor) {
    match action {
        Action::Record {
            kind,
            external_id,
            data,
            observed_at,
        } => out.record_observed(&kind, &external_id, data, observed_at),
        Action::Delete { kind, external_id } => out.delete(&kind, &external_id),
        Action::Error { code, message } => out.error(code, &redactor.apply(&message), None),
        Action::Log { level, message } => out.log(level, &redactor.apply(&message)),
        Action::SnapshotComplete { kind } => out.snapshot_complete(&kind),
        Action::State { kind, cursor } => out.state(&kind, &cursor),
        Action::ConnectorState { cursor } => {
            out.connector_state(&cursor);
        }
    }
}

/// Runs the tap once for a command and translates what it reads into `out`, which the SDK sends
/// when the command completes.
pub async fn run(
    argv: &[String],
    files: RunFiles<'_>,
    mut translator: Translator,
    redactor: &Redactor,
    out: &mut Out,
) -> Result<Finish, String> {
    let started = start(argv, &files, &[])?;
    let errors = tokio::spawn(forward_stderr(started.stderr, redactor.clone()));
    let mut reader = BufReader::new(started.stdout);
    let mut buf = Vec::new();
    loop {
        let actions = match next_line(&mut reader, &mut buf, MAX_LINE).await {
            Ok(Line::Eof) => break,
            Ok(Line::Some) => translator.line(&buf, now()),
            Ok(Line::TooLong) => translator.unreadable("a line longer than 64 MiB"),
            Err(e) => {
                let actions = translator.unreadable(&format!("stdout could not be read: {e}"));
                for a in actions {
                    apply(a, out, redactor);
                }
                break;
            }
        };
        for a in actions {
            apply(a, out, redactor);
        }
    }
    let (status, dir) = started.tap.reap().await;
    let rewritten = std::fs::read(&started.config_path).ok() != Some(started.config_bytes);
    drop(dir);
    let _ = errors.await;
    let end = if rewritten {
        End::Refused(
            "the tap rewrote its config file; Seikika refuses credential write-back (docs/design/connector-adapters.md §3.3)"
                .into(),
        )
    } else {
        match status {
            Ok(s) => s.code().map_or(End::Killed, End::Exited),
            Err(e) => End::Refused(format!("cannot wait for the tap: {e}")),
        }
    };
    let finish = translator.finish(end);
    for a in finish.actions.iter().cloned() {
        apply(a, out, redactor);
    }
    Ok(finish)
}

/// Runs the tap with `--discover` and returns the catalog it prints.
pub async fn discover(
    argv: &[String],
    config: &Value,
    redactor: &Redactor,
) -> Result<Value, String> {
    let files = RunFiles {
        config,
        catalog: None,
        state: None,
    };
    let started = start(argv, &files, &["--discover"])?;
    let (tap, stdout) = (started.tap, started.stdout);
    let errors = tokio::spawn(forward_stderr(started.stderr, redactor.clone()));
    let read = async {
        let mut text = Vec::new();
        let mut reader = BufReader::new(stdout);
        let mut buf = Vec::new();
        loop {
            match next_line(&mut reader, &mut buf, MAX_LINE).await {
                Ok(Line::Some) => text.extend_from_slice(&buf),
                Ok(Line::Eof) => return Ok(text),
                Ok(Line::TooLong) => {
                    return Err("the catalog has a line longer than 64 MiB".to_owned());
                }
                Err(e) => return Err(format!("cannot read the catalog: {e}")),
            }
        }
    };
    let text = tokio::time::timeout(Duration::from_secs(600), read)
        .await
        .map_err(|_| "the tap did not finish --discover within 600 s".to_owned())??;
    let (status, _) = tap.reap().await;
    let _ = errors.await;
    match status {
        Ok(s) if s.success() => {}
        Ok(s) => return Err(format!("the tap's --discover failed: {s}")),
        Err(e) => return Err(format!("cannot wait for the tap's --discover: {e}")),
    }
    serde_json::from_slice(&text)
        .map_err(|e| format!("the tap's --discover printed no JSON catalog: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn long_lines_are_skipped_whole() {
        let input: &[u8] = b"short\nthis line is far too long\nlast";
        let mut reader = BufReader::new(input);
        let mut buf = Vec::new();
        let mut seen = vec![];
        loop {
            match next_line(&mut reader, &mut buf, 10).await.unwrap() {
                Line::Some => seen.push(String::from_utf8(buf.clone()).unwrap()),
                Line::TooLong => seen.push("<too long>".into()),
                Line::Eof => break,
            }
        }
        assert_eq!(seen, vec!["short\n", "<too long>", "last"]);
    }

    #[cfg(unix)]
    #[test]
    fn run_files_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        write_private(&path, &serde_json::json!({"token": "x"})).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
