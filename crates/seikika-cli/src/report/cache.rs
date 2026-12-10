//! `--cache`: reuse a connector's last result when nothing it could have read has changed
//! (D01M94KN8R42HC18AW9MQAXDDP3).
//!
//! The key covers the connector (name, program and its size and modification time, resolved
//! config, record kinds, working directory), `PATH`, and the checkout's content: the `HEAD` tree,
//! the diff against it (staged and unstaged), and the bytes of every untracked file Git does not
//! ignore. So a second report on an unchanged checkout, say a gate then its Markdown, reuses each
//! cacheable result, and any edit runs every connector again. The language inventory can read
//! outside the checkout and is collected fresh. Files Git ignores, tool versions behind the
//! same `PATH`, and the network are outside the key: the cache is opt-in and for a local loop,
//! never for CI's gate.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Bumped when the stored form or the key changes, so old entries are never read.
const FORMAT: &str = "seikika-report-cache/v1";

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// The directory entries live in: `SEIKIKA_REPORT_CACHE_DIR`, else `$XDG_CACHE_HOME/seikika/report`,
/// else `~/.cache/seikika/report`.
pub(super) fn dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("SEIKIKA_REPORT_CACHE_DIR") {
        return Some(PathBuf::from(d));
    }
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("seikika").join("report"))
}

fn git(root: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    out.status.success().then_some(out.stdout)
}

/// A digest of the checkout's content, or `None` outside a Git work tree (nothing is cached).
pub(super) fn checkout(root: &Path) -> Option<String> {
    let mut h = Sha256::new();
    h.update(git(root, &["rev-parse", "HEAD^{tree}"])?);
    h.update(git(
        root,
        &["diff", "HEAD", "--binary", "--no-ext-diff", "--no-color"],
    )?);
    let top = String::from_utf8(git(root, &["rev-parse", "--show-toplevel"])?).ok()?;
    let top = Path::new(top.trim_end());
    // From the top, so the list covers the whole checkout, not the portal's directory alone.
    let untracked = git(top, &["ls-files", "-z", "--others", "--exclude-standard"])?;
    for name in untracked.split(|b| *b == 0).filter(|n| !n.is_empty()) {
        h.update(name);
        h.update([0]);
        // A file removed since `ls-files` ran, or unreadable, still changes the key by name.
        if let Ok(bytes) = std::fs::read(top.join(String::from_utf8_lossy(name).as_ref())) {
            h.update(Sha256::digest(&bytes));
        }
    }
    Some(hex(&h.finalize()))
}

/// One connector run: what it is, where it runs, and what it could have read.
pub(super) struct Run<'a> {
    pub name: &'a str,
    pub program: &'a str,
    pub config: &'a Value,
    pub kinds: &'a [String],
    pub cwd: Option<&'a Path>,
}

/// The entry's file name for `run` on the checkout digest `state`.
pub(super) fn key(run: &Run, state: &str) -> String {
    let mut h = Sha256::new();
    for part in [FORMAT, run.name, run.program, state] {
        h.update(part.as_bytes());
        h.update([0]);
    }
    // A rebuilt connector is a different program.
    let program = Path::new(run.program);
    if let Ok(meta) = std::fs::metadata(program) {
        h.update(meta.len().to_le_bytes());
        if let Ok(t) = meta.modified().and_then(|t| {
            t.duration_since(std::time::UNIX_EPOCH)
                .map_err(std::io::Error::other)
        }) {
            h.update(t.as_nanos().to_le_bytes());
        }
    }
    h.update(run.config.to_string().as_bytes());
    h.update([0]);
    h.update(
        serde_json::to_string(run.kinds)
            .unwrap_or_default()
            .as_bytes(),
    );
    h.update([0]);
    if let Some(cwd) = run.cwd {
        h.update(cwd.as_os_str().as_encoded_bytes());
    }
    h.update([0]);
    if let Some(path) = std::env::var_os("PATH") {
        h.update(path.as_encoded_bytes());
    }
    format!("{}.json", hex(&h.finalize()))
}

/// The stored result, if there is one and it reads back whole.
pub(super) fn load(dir: &Path, key: &str) -> Option<Vec<Value>> {
    let text = std::fs::read_to_string(dir.join(key)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Store a complete result. A failure to store only costs the next run its reuse.
pub(super) fn store(dir: &Path, key: &str, batch: &[Value]) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    // Write then rename, so a concurrent reader never sees half an entry.
    let tmp = dir.join(format!("{key}.{}.tmp", std::process::id()));
    let Ok(text) = serde_json::to_string(batch) else {
        return;
    };
    if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, dir.join(key)).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn repo() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("seikika-report-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let run = |args: &[&str]| {
            assert!(
                Command::new("git")
                    .arg("-C")
                    .arg(&dir)
                    .args(args)
                    .output()
                    .unwrap()
                    .status
                    .success(),
                "git {args:?}"
            );
        };
        run(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one").unwrap();
        std::fs::write(dir.join(".gitignore"), "ignored/\n").unwrap();
        run(&["add", "."]);
        run(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-qm",
            "first",
        ]);
        dir
    }

    #[test]
    fn the_key_follows_every_change_git_can_see_and_nothing_it_ignores() {
        let dir = repo();
        let clean = checkout(&dir).unwrap();
        assert_eq!(
            checkout(&dir).unwrap(),
            clean,
            "the same checkout, the same key"
        );
        std::fs::create_dir_all(dir.join("ignored")).unwrap();
        std::fs::write(dir.join("ignored/build.log"), "noise").unwrap();
        assert_eq!(
            checkout(&dir).unwrap(),
            clean,
            "an ignored file is outside the key"
        );
        std::fs::write(dir.join("a.txt"), "two").unwrap();
        let edited = checkout(&dir).unwrap();
        assert_ne!(edited, clean, "an edit to a tracked file");
        // From a subdirectory, as a portal under `.seikika/` asks: a file elsewhere still counts.
        std::fs::create_dir_all(dir.join("portal")).unwrap();
        std::fs::write(dir.join("portal/seikika.yaml"), "x").unwrap();
        let sub = checkout(&dir.join("portal")).unwrap();
        assert_eq!(
            checkout(&dir).unwrap(),
            sub,
            "the same key from any directory"
        );
        std::fs::write(dir.join("new.txt"), "x").unwrap();
        assert_ne!(
            checkout(&dir.join("portal")).unwrap(),
            sub,
            "an untracked file outside the portal"
        );
        let added = checkout(&dir).unwrap();
        assert_ne!(added, edited, "a new untracked file");
        std::fs::write(dir.join("new.txt"), "y").unwrap();
        assert_ne!(
            checkout(&dir).unwrap(),
            added,
            "an edit to an untracked file"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn outside_a_work_tree_nothing_is_cached() {
        let dir = std::env::temp_dir().join(format!("seikika-report-nogit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // GIT_CEILING_DIRECTORIES keeps git from finding a repository above the temp dir.
        let parent = dir.parent().unwrap().to_path_buf();
        let out = Command::new("git")
            .env("GIT_CEILING_DIRECTORIES", &parent)
            .arg("-C")
            .arg(&dir)
            .args(["rev-parse", "HEAD^{tree}"])
            .output()
            .unwrap();
        if out.status.success() {
            return; // The temp dir sits inside a work tree here; nothing to show.
        }
        assert!(checkout(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_entry_reads_back_and_a_different_connector_misses() {
        let dir = std::env::temp_dir().join(format!("seikika-report-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let kinds = vec!["thing".to_owned()];
        let config = json!({"root": "."});
        let run = Run {
            name: "workspace",
            program: "/nonexistent/seikika-connector-workspace",
            config: &config,
            kinds: &kinds,
            cwd: None,
        };
        let k = key(&run, "state");
        let batch = vec![json!({"type": "record", "id": "thing:a"})];
        store(&dir, &k, &batch);
        assert_eq!(load(&dir, &k), Some(batch));
        let other = Run {
            name: "proposals",
            ..run
        };
        assert_ne!(key(&other, "state"), k);
        assert_ne!(key(&run, "other state"), k);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
