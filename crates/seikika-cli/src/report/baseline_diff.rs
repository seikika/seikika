//! A reviewable baseline diff with deterministic names for the two versions.

use std::{fs, process::Command};

pub(super) fn diff(before: &str, after: &str) -> Result<String, String> {
    diff_files(before, after).map_err(|error| format!("baseline preview: {error}"))
}

fn diff_files(before: &str, after: &str) -> std::io::Result<String> {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("baseline.json"), before)?;
    fs::write(dir.path().join("proposed.json"), after)?;
    let output = Command::new("git")
        .current_dir(dir.path())
        .args([
            "diff",
            "--no-index",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--",
            "baseline.json",
            "proposed.json",
        ])
        .output()?;
    match output.status.code() {
        Some(0 | 1) => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
        _ => Err(std::io::Error::other(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )),
    }
}
