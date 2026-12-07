//! Helpers the crate's unit tests share.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// Writes an executable script through a child `sh`, so its write descriptor never opens in the
/// test process. Tests here spawn processes from other threads: a fork that lands while this
/// process holds the script open for writing keeps that descriptor until the child execs, and
/// running the script in that window fails with `Text file busy` (ETXTBSY, #494).
pub(crate) fn write_executable(path: &Path, body: &str) {
    let mut child = Command::new("sh")
        .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "sh"])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(body.as_bytes())
        .unwrap();
    assert!(
        child.wait().unwrap().success(),
        "cannot write {}",
        path.display()
    );
}
