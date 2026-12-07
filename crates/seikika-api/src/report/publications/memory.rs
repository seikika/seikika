//! Accepted publications a server keeps under its state directory, so that a restart neither
//! forgets what it accepted (a child that went back in time is still refused) nor shows nothing
//! while a child is down. Only a served portal remembers; an offline report reads afresh.
//!
//! Each source has one file, `<state dir>/publications/<sha256 of the key>`: a line of JSON that
//! says what was accepted, then the publication's bytes exactly as the child sent them. A file is
//! replaced by an atomic rename, and on restore its bytes must match its digest, its source must
//! still be configured the same way and a pinned digest must still hold; otherwise it is removed
//! and the source is read afresh.
//!
//! The state directory is trusted like the server's own files: the digest catches a torn or
//! damaged file, not a forged one, so anyone who can write there can plant a publication for a
//! source without a pinned `digest`. Keep it owned by the server's user.

use super::{Accepted, MAX_BYTES, Source, parse};
use seikika_model::manifest::ReportSource;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const FORMAT: u64 = 1;
/// Room for the line of metadata ahead of a publication.
const META_BYTES: u64 = 64 * 1024;

/// A change to a source's file, made once the source lock is released.
#[derive(Debug)]
pub(super) enum Change {
    /// Replace the file with this publication.
    Write {
        file: PathBuf,
        key: String,
        identity: (String, Option<String>),
        contents: Vec<u8>,
    },
    /// The child no longer lets this parent read it: forget what it published.
    Remove { file: PathBuf, key: String },
}

impl Change {
    pub(super) fn key(&self) -> &str {
        match self {
            Change::Write { key, .. } | Change::Remove { key, .. } => key,
        }
    }

    /// Whether the source still holds what this change records, so an older change that lost a
    /// race to a newer one is skipped rather than written over it.
    pub(super) fn current(&self, source: &Source) -> bool {
        match self {
            Change::Write { identity, .. } => source
                .accepted
                .as_ref()
                .is_some_and(|a| (&a.digest, &a.commit) == (&identity.0, &identity.1)),
            Change::Remove { .. } => source.accepted.is_none(),
        }
    }

    pub(super) fn apply(self) -> std::io::Result<()> {
        match self {
            Change::Write { file, contents, .. } => write_atomic(&file, &contents),
            Change::Remove { file, .. } => match std::fs::remove_file(&file) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                other => other,
            },
        }
    }
}

/// The change that records a newly accepted publication, if this source remembers.
pub(super) fn record(source: &Source, bytes: &[u8]) -> Option<Change> {
    let file = source.memory.clone()?;
    let accepted = source.accepted.as_ref()?;
    let meta = json!({
        "format": FORMAT,
        "key": source.key,
        "source": fingerprint(&source.config),
        "digest": accepted.digest,
        "acceptedAt": accepted.accepted_at,
        "confirmedAt": accepted.confirmed_at,
        "etag": accepted.etag,
        "commit": accepted.commit,
        "epoch": accepted.epoch,
        "inputVersion": accepted.version,
        "asOf": accepted.as_of,
        "resets": source.resets,
    });
    let mut contents = serde_json::to_vec(&meta).ok()?;
    contents.push(b'\n');
    contents.extend_from_slice(bytes);
    Some(Change::Write {
        file,
        key: source.key.clone(),
        identity: (accepted.digest.clone(), accepted.commit.clone()),
        contents,
    })
}

/// What a source remembered, if its file is there and still holds for it: the publication and
/// the count of epoch resets. An error means the file must go.
pub(super) fn restore(source: &Source, file: &Path) -> Result<Option<(Accepted, u64)>, String> {
    let mut contents = Vec::new();
    match std::fs::File::open(file) {
        Ok(f) => f
            .take(MAX_BYTES + META_BYTES)
            .read_to_end(&mut contents)
            .map_err(|e| e.to_string())?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let split = contents
        .iter()
        .position(|b| *b == b'\n')
        .ok_or("no metadata line")?;
    let (line, bytes) = (&contents[..split], &contents[split + 1..]);
    let meta: Value = serde_json::from_slice(line).map_err(|_| "unreadable metadata")?;
    if meta["format"] != FORMAT || meta["key"] != source.key.as_str() {
        return Err("another format or source".into());
    }
    if meta["source"] != fingerprint(&source.config) {
        return Err("the source is configured differently now".into());
    }
    let (digest, report) = parse(bytes)?;
    if meta["digest"] != digest.as_str() {
        return Err("its bytes do not match their digest".into());
    }
    if let Some(pin) = &source.config.digest
        && !pin
            .strip_prefix("sha256:")
            .is_some_and(|hex| hex.eq_ignore_ascii_case(&digest))
    {
        return Err(format!("digest sha256:{digest} is not the pinned {pin}"));
    }
    // A pin added or changed since, or a planted file, is checked as a fresh read would be.
    let publisher = source.publisher(&report, bytes)?;
    let text = |field: &str| meta[field].as_str().map(str::to_owned);
    let accepted = Accepted {
        report,
        digest,
        accepted_at: meta["acceptedAt"].as_u64().unwrap_or_default(),
        confirmed_at: meta["confirmedAt"].as_u64().unwrap_or_default(),
        etag: text("etag"),
        commit: text("commit"),
        epoch: text("epoch"),
        version: meta["inputVersion"].as_u64(),
        as_of: text("asOf"),
        publisher,
    };
    Ok(Some((
        accepted,
        meta["resets"].as_u64().unwrap_or_default(),
    )))
}

/// What decides which publication a source reads, and as whom. A change to any of these makes
/// what was remembered belong to another source. Titles, audiences and timings do not.
fn fingerprint(config: &ReportSource) -> String {
    let identity = json!([
        config.path,
        config.url,
        config.token,
        config.git,
        config.git_ref,
        config.command,
        config.env,
    ]);
    Sha256::digest(identity.to_string().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Write to a temporary file beside the target, flush it to disk and rename it over the target,
/// so a crash leaves either the old file or the new one. Only the server's user can read it.
fn write_atomic(file: &Path, contents: &[u8]) -> std::io::Result<()> {
    let dir = file.parent().unwrap_or(Path::new("."));
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)?;
    let temporary = file.with_extension("tmp");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options.open(&temporary)?;
    out.write_all(contents)?;
    out.sync_all()?;
    drop(out);
    std::fs::rename(&temporary, file)?;
    // The rename itself is durable once the directory is flushed.
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}
