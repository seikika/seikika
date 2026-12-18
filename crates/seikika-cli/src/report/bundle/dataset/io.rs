//! Local dataset transport. Keep the operator's directory isolated from
//! concurrent writers. Manifests supply digests, never paths or URLs.
mod strict;

use super::remote::Origin;
use crate::install::hex;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const ROOT: &str = "dataset.json";
const ROOT_LIMIT: u64 = 4 * 1024 * 1024;
const LIMIT: u64 = 128 * 1024 * 1024;

/// Parse a single unambiguous UTF-8 JSON document with at most 64 container levels.
pub(super) fn strict(bytes: &[u8]) -> Result<Value, String> {
    strict::parse(bytes)
}

struct Budget {
    files: usize,
    bytes: u64,
}

impl Budget {
    fn new() -> Self {
        Self {
            files: 4096,
            bytes: LIMIT,
        }
    }

    // Count every reference. Deduplication on disk cannot reduce the work
    // needed to parse and evaluate the same bytes in separate components.
    fn charge(&mut self, bytes: u64) -> Result<(), String> {
        if self.files == 0 || bytes > self.bytes {
            return Err("dataset exceeds 4096 files or 128 MiB".into());
        }
        self.files -= 1;
        self.bytes -= bytes;
        Ok(())
    }
}

fn filename(digest: &str, extension: &str) -> Result<String, String> {
    if !matches!(extension, "json" | "ndjson")
        || digest.len() != 64
        || !digest
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        return Err("invalid dataset part name".into());
    }
    Ok(format!("{digest}.{extension}"))
}

fn regular(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() != 1 {
            return false;
        }
    }
    meta.is_file()
}

/// A bounded set of content-addressed reads under a single directory.
pub(super) struct Files {
    dir: PathBuf,
    budget: Budget,
    origin: Option<Origin>,
    valid_until: u64,
}

impl Files {
    /// Open a stable directory in the trusted workspace.
    pub(super) fn new(dir: &Path) -> Result<Self, String> {
        // Remove trailing separators before checking the final component.
        let dir: PathBuf = dir.components().collect();
        if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Err("expected a direct dataset directory".into());
        }
        Ok(Self {
            dir,
            budget: Budget::new(),
            origin: None,
            valid_until: u64::MAX,
        })
    }

    /// Authorize fetches only through an explicit local configuration.
    pub(super) fn with_origin(dir: &Path, config: Option<&Path>) -> Result<Self, String> {
        let Some(path) = config else {
            return Self::new(dir);
        };
        let origin = Origin::open(path, dir)?;
        let mut files = Self::new(dir)?;
        files.origin = Some(origin);
        Ok(files)
    }

    /// Do not allow transport latency to extend root freshness.
    pub(super) fn expire_at(&mut self, deadline: u64) {
        self.valid_until = deadline;
    }

    /// Require the exact root digest supplied by the operator.
    pub(super) fn root(&mut self, digest: &str) -> Result<Vec<u8>, String> {
        self.read(ROOT, digest, ROOT_LIMIT)
    }

    /// Verify a part against its parent manifest before decoding.
    pub(super) fn part(&mut self, digest: &str, extension: &str) -> Result<Vec<u8>, String> {
        self.read(&filename(digest, extension)?, digest, LIMIT)
    }

    fn read(&mut self, name: &str, digest: &str, limit: u64) -> Result<Vec<u8>, String> {
        let path = if let Some(origin) = &mut self.origin {
            // A cache may contain multiple roots. Validate the operator pin
            // before constructing ANY pathname or starting transport.
            let key = if name == ROOT {
                filename(digest, "json")?
            } else {
                name.to_owned()
            };
            if self.budget.files == 0 {
                return Err("dataset exceeds file limit".into());
            }
            let target = self.dir.join(key);
            origin.ensure(&target, name, digest, self.budget.bytes.min(limit))?;
            target
        } else {
            self.dir.join(name)
        };
        let invalid = "expected a regular dataset file within its size limit";
        let meta = path.symlink_metadata().map_err(|_| invalid)?;
        if !regular(&meta) || meta.len() > limit {
            return Err(invalid.into());
        }
        self.budget.charge(meta.len())?;
        let file = fs::File::open(path).map_err(|_| invalid)?;
        if !regular(&file.metadata().map_err(|_| invalid)?) {
            return Err(invalid.into());
        }
        let mut bytes = Vec::new();
        file.take(meta.len() + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| invalid)?;
        if bytes.len() as u64 != meta.len() || hex(&bytes) != digest {
            return Err("dataset digest mismatch".into());
        }
        if super::now() > self.valid_until {
            return Err("expired dataset during import".into());
        }
        Ok(bytes)
    }
}

/// Publish the root manifest last. An interrupted export without a root is
/// unreadable, and a competing export can never replace the destination.
pub(super) struct Writer {
    dir: PathBuf,
    budget: Budget,
    parts: BTreeMap<String, tempfile::TempPath>,
    staging: tempfile::TempDir,
}

impl Writer {
    /// Reserve private staging space next to a new destination.
    pub(super) fn new(dir: &Path) -> Result<Self, String> {
        if !matches!(dir.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound) {
            return Err("use a new dataset directory".into());
        }
        let parent = dir
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let staging = tempfile::tempdir_in(parent).map_err(|e| format!("staging dataset: {e}"))?;
        Ok(Self {
            dir: dir.to_owned(),
            budget: Budget::new(),
            parts: BTreeMap::new(),
            staging,
        })
    }

    fn stage(&self, bytes: &[u8]) -> Result<tempfile::TempPath, String> {
        let mut file =
            tempfile::NamedTempFile::new_in(self.staging.path()).map_err(|e| e.to_string())?;
        file.write_all(bytes)
            .and_then(|_| file.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        Ok(file.into_temp_path())
    }

    /// Stage immutable part bytes and return their lowercase SHA-256 digest.
    pub(super) fn part(&mut self, bytes: &[u8], extension: &str) -> Result<String, String> {
        self.budget.charge(bytes.len() as u64)?;
        let digest = hex(bytes);
        let name = filename(&digest, extension)?;
        if !self.parts.contains_key(&name) {
            let file = self.stage(bytes)?;
            self.parts.insert(name, file);
        }
        Ok(digest)
    }

    /// Publish all parts and return the digest of the final root manifest.
    pub(super) fn finish(mut self, manifest: &[u8]) -> Result<String, String> {
        if manifest.len() as u64 > ROOT_LIMIT {
            return Err("dataset manifest exceeds 4 MiB".into());
        }
        self.budget.charge(manifest.len() as u64)?;
        let root = self.stage(manifest)?;
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder
            .create(&self.dir)
            .map_err(|e| format!("creating dataset: {e}"))?;
        for (name, file) in self.parts.into_iter().chain([(ROOT.to_owned(), root)]) {
            file.persist_noclobber(self.dir.join(name))
                .map_err(|e| format!("publishing dataset: {}", e.error))?;
        }
        Ok(hex(manifest))
    }
}

#[cfg(test)]
mod tests;
