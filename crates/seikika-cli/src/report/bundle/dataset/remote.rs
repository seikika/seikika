//! Fetch missing immutable blobs from one operator-selected location.
//! This cache stores bytes only. Admission and policy checks run on every read.
mod adapters;
mod http;

use super::strict;
use crate::install::hex;
use serde::Deserialize;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::runtime::{Builder, Runtime};

const INVALID: &str = "invalid dataset origin";
const TIMEOUT: Duration = Duration::from_secs(30);
const DEADLINE: Duration = Duration::from_secs(300);

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    deny_unknown_fields,
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Config {
    Directory {
        path: PathBuf,
    },
    Http {
        base: String,
        token_env: Option<String>,
    },
    Command {
        argv: Vec<String>,
        #[serde(default)]
        env: Vec<String>,
    },
    S3 {
        prefix: String,
        endpoint: Option<String>,
    },
    Github {
        repository: String,
        artifact_id: u64,
    },
}

fn config(path: &Path) -> Result<Config, String> {
    let bytes = local(path, 64 * 1024)?;
    let value = strict(&bytes).map_err(|_| INVALID)?;
    serde_json::from_value(value).map_err(|_| INVALID.into())
}

/// Return the directory source so the CLI protects original files from output.
pub(in crate::report::bundle) fn directory_origin(path: &Path) -> Result<Option<PathBuf>, String> {
    match config(path)? {
        Config::Directory { path } => Ok(Some(path)),
        _ => Ok(None),
    }
}

fn local(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let invalid = "expected a direct dataset origin file within the size limit";
    let m = path.symlink_metadata().map_err(|_| invalid)?;
    if !m.is_file() || m.len() > limit {
        return Err(invalid.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if m.nlink() != 1 {
            return Err(invalid.into());
        }
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(m.len() + 1).read_to_end(&mut bytes))
        .map_err(|_| invalid)?;
    if bytes.len() as u64 != m.len() {
        return Err(invalid.into());
    }
    Ok(bytes)
}

fn separate(source: &Path, cache: &Path) -> Result<(), String> {
    let src = source.canonicalize().map_err(|_| INVALID)?;
    let dest = if cache.exists() {
        cache.canonicalize().map_err(|_| INVALID)?
    } else {
        let parent = cache
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        parent
            .canonicalize()
            .map_err(|_| INVALID)?
            .join(cache.file_name().ok_or(INVALID)?)
    };
    if src.starts_with(&dest) || dest.starts_with(&src) {
        return Err("use separate dataset source and cache directories".into());
    }
    Ok(())
}

fn prepare_cache(dir: &Path, path: &Path) -> Result<(), String> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    if let Err(e) = builder.create(dir)
        && e.kind() != ErrorKind::AlreadyExists
    {
        return Err("cannot create dataset cache".into());
    }
    if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err("expected a direct dataset cache directory".into());
    }
    let dest = dir.canonicalize().map_err(|_| INVALID)?;
    if path.canonicalize().map_err(|_| INVALID)?.starts_with(&dest)
        || !matches!(dir.join("dataset.json").symlink_metadata(),Err(e) if e.kind()==ErrorKind::NotFound)
    {
        return Err("use a dedicated dataset cache outside all source files".into());
    }
    Ok(())
}

/// One pinned read session. Connections and a downloaded Actions archive
/// are shared across all cold misses and dropped at the end of the read.
pub(super) struct Origin {
    source: Source,
    runtime: Runtime,
    started: Instant,
}
enum Source {
    Directory(PathBuf),
    Http(http::Http),
    Command(adapters::Adapter),
}

impl Origin {
    /// Read operator settings from a regular local file only.
    pub(super) fn open(path: &Path, cache: &Path) -> Result<Self, String> {
        let source = match config(path)? {
            Config::Directory { path: directory } => {
                let dir: PathBuf = directory.components().collect();
                if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                    return Err(INVALID.into());
                }
                separate(&dir, cache)?;
                separate(&dir, path)?;
                Source::Directory(dir)
            }
            Config::Http { base, token_env } => Source::Http(http::Http::new(&base, token_env)?),
            other => Source::Command(adapters::Adapter::new(other)?),
        };
        prepare_cache(cache, path)?;
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "cannot start dataset transport")?;
        Ok(Self {
            source,
            runtime,
            started: Instant::now(),
        })
    }

    /// Populate only absent files. The caller always reopens and checks
    /// actual cache bytes, including any other writer's winning publication.
    pub(super) fn ensure(
        &mut self,
        target: &Path,
        name: &str,
        digest: &str,
        limit: u64,
    ) -> Result<(), String> {
        match target.symlink_metadata() {
            Ok(_) => return Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(_) => return Err("cannot inspect dataset cache".into()),
        }
        let timeout = DEADLINE
            .checked_sub(self.started.elapsed())
            .ok_or("dataset download expired")?;
        let bytes = match &mut self.source {
            Source::Directory(dir) => local(&dir.join(name), limit)?,
            source => self.runtime.block_on(async {
                tokio::time::timeout(timeout.min(TIMEOUT), source.fetch(name, limit))
                    .await
                    .map_err(|_| "dataset download timed out")?
            })?,
        };
        if hex(&bytes) != digest {
            return Err("dataset origin digest mismatch".into());
        }
        store(target, &bytes)
    }
}

impl Source {
    async fn fetch(&mut self, name: &str, limit: u64) -> Result<Vec<u8>, String> {
        match self {
            Self::Http(http) => http.fetch(name, limit).await,
            Self::Command(adapter) => adapter.fetch(name, limit).await,
            Self::Directory(_) => Err(INVALID.into()),
        }
    }
}

fn store(target: &Path, bytes: &[u8]) -> Result<(), String> {
    let failure = "cannot write dataset cache";
    let mut file =
        tempfile::NamedTempFile::new_in(target.parent().ok_or(failure)?).map_err(|_| failure)?;
    file.write_all(bytes)
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| failure)?;
    match file.persist_noclobber(target) {
        Ok(_) => Ok(()),
        Err(err) if err.error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(_) => Err(failure.into()),
    }
}

#[cfg(test)]
mod tests;
