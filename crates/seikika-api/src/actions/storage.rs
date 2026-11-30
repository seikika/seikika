//! Durable served runs. One lease covers each read-modify-write transition and
//! stays with the worker during dispatch. Readers always use committed records.
use super::{Run, runs_dir};
use crate::AppState;
use seikika_store::pg::PgRunLease;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub(super) enum RunLease {
    Postgres(PgRunLease),
    Files { directory: PathBuf, _lock: File },
}

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn safe_id(id: &str) -> bool {
    id.starts_with("run_")
        && id.len() <= 100
        && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

pub(super) async fn lease(s: &AppState, id: &str) -> Result<Option<RunLease>, String> {
    if !safe_id(id) {
        return Err("invalid run id".into());
    }
    if let Some(pg) = &s.pg {
        return Ok(pg
            .try_run_lease(id)
            .await
            .map_err(error)?
            .map(RunLease::Postgres));
    }
    let directory = runs_dir(&s.manifest.portal.name);
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join(format!(".{id}.lock")))
        .map_err(error)?;
    match lock.try_lock() {
        Ok(()) => Ok(Some(RunLease::Files {
            directory,
            _lock: lock,
        })),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(e) => Err(error(e)),
    }
}

pub(super) async fn get(s: &AppState, id: &str) -> Result<Option<Run>, String> {
    if !safe_id(id) {
        return Ok(None);
    }
    let doc = if let Some(pg) = &s.pg {
        pg.run_doc(id, &s.manifest.portal.name)
            .await
            .map_err(error)?
    } else {
        match fs::read_to_string(runs_dir(&s.manifest.portal.name).join(format!("{id}.json"))) {
            Ok(doc) => Some(doc),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(error(e)),
        }
    };
    let run: Option<Run> = doc
        .map(|d| serde_json::from_str(&d))
        .transpose()
        .map_err(error)?;
    Ok(run.filter(|r| r.id == id && r.portal == s.manifest.portal.name))
}

pub(super) async fn records(s: &AppState, unfinished_only: bool) -> Result<Vec<Run>, String> {
    let docs = if let Some(pg) = &s.pg {
        pg.portal_runs(&s.manifest.portal.name, unfinished_only)
            .await
            .map_err(error)?
    } else {
        let mut docs = Vec::new();
        for entry in fs::read_dir(runs_dir(&s.manifest.portal.name)).map_err(error)? {
            let path = entry.map_err(error)?.path();
            if path.extension().is_some_and(|ext| ext == "json") {
                docs.push(fs::read_to_string(path).map_err(error)?);
            }
        }
        docs
    };
    let mut runs = Vec::new();
    for doc in docs {
        let run: Run = serde_json::from_str(&doc).map_err(error)?;
        if run.portal == s.manifest.portal.name {
            runs.push(run);
        }
    }
    runs.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(runs)
}

fn write_file(directory: &Path, run: &Run, doc: &[u8]) -> Result<(), String> {
    let tmp = directory.join(format!(".{}.tmp", run.id));
    let mut file = File::create(&tmp).map_err(error)?;
    file.write_all(doc).map_err(error)?;
    file.sync_all().map_err(error)?;
    fs::rename(tmp, directory.join(format!("{}.json", run.id))).map_err(error)?;
    File::open(directory)
        .and_then(|d| d.sync_all())
        .map_err(error)
}

impl RunLease {
    pub(super) async fn admit(
        &mut self,
        token: &str,
        run: &Run,
        generation: i64,
    ) -> Result<bool, String> {
        let doc = serde_json::to_string(run).map_err(error)?;
        match self {
            Self::Postgres(pg) => pg
                .admit(
                    token,
                    seikika_exec::run::token_issued(token).ok_or("invalid confirmation")? as i64,
                    &run.id,
                    &doc,
                    &run.snapshot,
                    generation,
                )
                .await
                .map_err(error),
            Self::Files { directory, .. } => {
                // Older versions stored random run IDs plus a separate token journal.
                // New runs use a digest of the token as their ID, making one durable
                // file both the admission receipt and the execution record.
                match fs::read_to_string(directory.join("spent-tokens")) {
                    Ok(journal)
                        if journal
                            .lines()
                            .any(|line| line.split_once(' ').is_some_and(|(t, _)| t == token)) =>
                    {
                        return Ok(false);
                    }
                    Err(e) if e.kind() != ErrorKind::NotFound => return Err(error(e)),
                    _ => {}
                }
                if directory
                    .join(format!("{}.json", run.id))
                    .try_exists()
                    .map_err(error)?
                {
                    return Ok(false);
                }
                write_file(directory, run, doc.as_bytes())?;
                Ok(true)
            }
        }
    }

    pub(super) async fn save_authorized(
        &mut self,
        run: &Run,
        snapshot: &crate::Published,
    ) -> Result<(), String> {
        match self {
            Self::Postgres(pg) => {
                let doc = serde_json::to_string(run).map_err(error)?;
                pg.save_authorized(
                    &run.id,
                    &doc,
                    &snapshot.snapshot_id,
                    snapshot.permission_generation,
                )
                .await
                .map_err(error)
            }
            Self::Files { .. } => self.save(run).await,
        }
    }

    pub(super) async fn save(&mut self, run: &Run) -> Result<(), String> {
        let doc = serde_json::to_string(run).map_err(error)?;
        match self {
            Self::Postgres(pg) => pg.save(&run.id, &doc).await.map_err(error),
            Self::Files { directory, .. } => write_file(directory, run, doc.as_bytes()),
        }
    }
}
