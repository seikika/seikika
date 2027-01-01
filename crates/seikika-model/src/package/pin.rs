//! What `seikika.lock` pins a package to. The format is specified in
//! `docs/reference/package-identity.md`, with test vectors in `tests/package-pins.json`.
//!
//! A pin is `v2:sha256:<64 hex>`: the SHA-256 of a listing that names each file's own SHA-256 and
//! path, so no two packages share a listing. A pin of 64 bare hex digits is the first format, which
//! ran names and contents together. It is still checked, and `seikika install` replaces it.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;

/// What every current pin starts with: the version of the listing, then the hash function.
pub const PREFIX: &str = "v2:sha256:";
/// The first line of the listing, so that its hash is never the hash of another kind of document.
const HEADER: &str = "seikika-package/v2\n";

/// How a pin that matches was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// [`PREFIX`] and a digest: names one package only.
    Current,
    /// Bare hex from before [`PREFIX`]: other arrangements of the same bytes match it too.
    Old,
}

/// What `format` says in a lock this version can read.
pub const LOCK_FORMAT: &str = "seikika-lock/v1";

/// Parse the text of `seikika.lock`, or say why its pins cannot be read. A lock in another format
/// is refused: taking it for one without pins would trust whatever is served now.
pub fn parse_lock(text: &str) -> Result<Value, String> {
    let lock: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let maps = [&lock["connectors"], &lock["packages"]];
    if !lock.is_object() || !maps.iter().all(|m| m.is_null() || m.is_object()) {
        return Err("it holds no maps of pins".into());
    }
    match &lock["format"] {
        Value::Null => Ok(lock),
        format if format == LOCK_FORMAT => Ok(lock),
        format => Err(format!(
            "its format is {format}, and this version of Seikika reads {LOCK_FORMAT:?}"
        )),
    }
}

/// The pin of the package at `dir`, or why it can have none: a file that cannot be read, a
/// symbolic link or special file, or a name that is not the same on every system.
pub fn pin(dir: &Path) -> Result<String, String> {
    let mut files = Vec::new();
    list(dir, "", &mut files)?;
    files.sort();
    let mut listing = Sha256::new();
    listing.update(HEADER);
    for path in files {
        let content = std::fs::read(dir.join(&path)).map_err(|e| format!("{path}: {e}"))?;
        listing.update(format!("{}  {path}\n", hex(&Sha256::digest(content))));
    }
    Ok(format!("{PREFIX}{}", hex(&listing.finalize())))
}

/// Compare the package at `dir` with `pinned` from `seikika.lock`.
pub fn check(dir: &Path, pinned: &str) -> Result<Format, String> {
    let digits = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
    let (got, format) = if pinned.strip_prefix(PREFIX).is_some_and(digits) {
        (pin(dir)?, Format::Current)
    } else if digits(pinned) {
        (super::content_hash(dir), Format::Old)
    } else {
        return Err(format!(
            "seikika.lock pins it as {pinned:?}, which this version of Seikika does not know; use the version that wrote the lock, or a later one"
        ));
    };
    if got == pinned {
        Ok(format)
    } else {
        Err(format!(
            "content {got} doesn't match seikika.lock ({pinned})"
        ))
    }
}

/// Add the package-relative path of every file below `dir` to `files`. `prefix` is `dir`'s own
/// path with a trailing `/`, or empty for the package itself.
fn list(dir: &Path, prefix: &str, files: &mut Vec<String>) -> Result<(), String> {
    let at = |e: std::io::Error| format!("{}: {e}", dir.display());
    for entry in std::fs::read_dir(dir).map_err(at)? {
        let entry = entry.map_err(at)?;
        let name = entry.file_name();
        let name = name
            .to_str()
            .filter(|n| !n.contains(|c: char| c == '\\' || c.is_control()))
            .ok_or_else(|| {
                format!("{prefix}{name:?}: a file name in a package is UTF-8 without control characters or backslashes")
            })?;
        let path = format!("{prefix}{name}");
        if name == ".git" {
            if prefix.is_empty() {
                continue; // Git's own data, when the package is a whole checkout.
            }
            return Err(format!("{path}: a package holds no nested Git repository"));
        }
        // The entry's own type: a link is not followed.
        let kind = entry.file_type().map_err(at)?;
        if kind.is_dir() {
            list(&entry.path(), &format!("{path}/"), files)?;
        } else if kind.is_file() {
            files.push(path);
        } else {
            return Err(format!(
                "{path}: a package holds only files and directories, not links or special files"
            ));
        }
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
