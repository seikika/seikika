//! Durable served runs. One lease covers each read-modify-write transition and
//! stays with the worker during dispatch. Readers always use committed records.
use super::{Run, runs_dir};
use crate::AppState;
use crate::notifications::run_changes;
use crate::state::{LocalPublicationGuard, PermissionGuard};
use seikika_connect::core::check::replace_nul;
use seikika_store::notifications::FileInbox;
use seikika_store::pg::{Inbox, PgRunLease, RECONCILABLE_STATES};
use std::borrow::Cow;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct RunLease {
    place: Place,
    audit: Arc<crate::audit::Log>,
}

enum Place {
    Postgres(PgRunLease),
    Files(FileLease),
}

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// What Postgres can store of a run: it has no NUL, which the output of a command can hold.
fn storable(run: &Run) -> Result<Cow<'_, Run>, String> {
    let mut doc = serde_json::to_value(run).map_err(error)?;
    if !replace_nul(&mut doc) {
        return Ok(Cow::Borrowed(run));
    }
    serde_json::from_value(doc).map(Cow::Owned).map_err(error)
}

/// Store what a run did. When the connection that owned the run was lost meanwhile, as in a restart
/// of the database, take the run again. Nobody else can know what it did.
pub(super) async fn keep_outcome(
    s: &AppState,
    mut held: RunLease,
    run: &Run,
) -> Result<(), String> {
    let Err(mut problem) = held.save_outcome(run).await else {
        return Ok(());
    };
    if s.pg.is_none() {
        return Err(problem);
    }
    drop(held);
    for _ in 0..OUTCOME_TRIES {
        let again = async {
            let Some(mut lease) = lease(s, &run.id).await? else {
                return Err("another worker has the run".into());
            };
            match get(s, &run.id).await? {
                Some(now) if now.is_terminal() && !now.was_interrupted() => Ok(()),
                Some(_) => lease.save_outcome(run).await,
                None => Err("the run is not stored".into()),
            }
        };
        match again.await {
            Ok(()) => return Ok(()),
            Err(e) => problem = e,
        }
        tokio::time::sleep(OUTCOME_RETRY).await;
    }
    Err(problem)
}

/// For ten minutes in all.
const OUTCOME_TRIES: u32 = 300;
const OUTCOME_RETRY: std::time::Duration = std::time::Duration::from_secs(2);

fn safe_id(id: &str) -> bool {
    id.starts_with("run_")
        && id.len() <= 100
        && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

pub(super) async fn lease(s: &AppState, id: &str) -> Result<Option<RunLease>, String> {
    if !safe_id(id) {
        return Err("invalid run id".into());
    }
    let place = if let Some(pg) = &s.pg {
        let lease = pg.try_run_lease(id).await.map_err(error)?;
        lease.map(Place::Postgres)
    } else {
        let directory = runs_dir(&s.manifest.portal.name);
        let id = id.to_owned();
        let lease = blocking(move || FileLease::acquire(directory, &id)).await?;
        lease.map(Place::Files)
    };
    let audit = s.audit.clone();
    Ok(place.map(|place| RunLease { place, audit }))
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(f).await.map_err(error)?
}

/// How often [`FileLease::acquire`] tries a held lock, and how long it waits between tries. About a
/// second in all: whoever holds it may be writing the run and its notifications to a slow disk, as
/// a server does for the waiting runs when it starts.
const LOCK_ATTEMPTS: u32 = 200;
const LOCK_RETRY: std::time::Duration = std::time::Duration::from_millis(5);

#[derive(Clone)]
pub(super) struct FileLease {
    directory: PathBuf,
    _lock: Arc<LockedRunFile>,
}

struct LockedRunFile(File);

impl Drop for LockedRunFile {
    fn drop(&mut self) {
        // A spawning child can still hold a copy of the descriptor until exec. Unlock the
        // file description explicitly when the last lease holder has finished with the run.
        let _ = self.0.unlock();
    }
}

impl FileLease {
    fn acquire(directory: PathBuf, id: &str) -> Result<Option<Self>, String> {
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(directory.join(format!(".{id}.lock")))
            .map_err(error)?;
        // Give another worker time to finish a short transition before reporting the run as busy.
        let mut attempts = 1;
        loop {
            match lock.try_lock() {
                Ok(()) => {
                    return Ok(Some(Self {
                        directory,
                        _lock: Arc::new(LockedRunFile(lock)),
                    }));
                }
                Err(std::fs::TryLockError::WouldBlock) if attempts < LOCK_ATTEMPTS => {
                    attempts += 1;
                    std::thread::sleep(LOCK_RETRY);
                }
                Err(std::fs::TryLockError::WouldBlock) => return Ok(None),
                Err(e) => return Err(error(e)),
            }
        }
    }

    async fn save(
        &self,
        run: &Run,
        publication: Option<LocalPublicationGuard>,
    ) -> Result<(), String> {
        let run = run.clone();
        self.write(publication, move |directory| {
            write_file(
                directory,
                &run.id,
                &serde_json::to_vec(&run).map_err(error)?,
            )?;
            notify(directory, &run);
            Ok(())
        })
        .await
    }

    async fn write<T: Send + 'static>(
        &self,
        publication: Option<LocalPublicationGuard>,
        f: impl FnOnce(&Path) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let lease = self.clone();
        blocking(move || {
            let result = f(&lease.directory);
            // A cancelled waiter cannot unlock an in-flight rename and fsync.
            drop(lease);
            drop(publication);
            result
        })
        .await
    }
}

pub(super) async fn get(s: &AppState, id: &str) -> Result<Option<Run>, String> {
    if !safe_id(id) {
        return Ok(None);
    }
    let run: Option<Run> = if let Some(pg) = &s.pg {
        pg.run_doc(id, &s.manifest.portal.name)
            .await
            .map_err(error)?
            .map(|doc| serde_json::from_str(&doc))
            .transpose()
            .map_err(error)?
    } else {
        let path = runs_dir(&s.manifest.portal.name).join(format!("{id}.json"));
        blocking(move || match fs::read(&path) {
            Ok(doc) => serde_json::from_slice(&doc).map(Some).map_err(error),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(error(e)),
        })
        .await?
    };
    Ok(run.filter(|r| r.id == id && r.portal == s.manifest.portal.name))
}

pub(super) async fn records(s: &AppState, unfinished_only: bool) -> Result<Vec<Run>, String> {
    let portal = s.manifest.portal.name.clone();
    if let Some(pg) = &s.pg {
        let docs = pg
            .portal_runs(&portal, unfinished_only)
            .await
            .map_err(error)?;
        return blocking(move || {
            docs.into_iter()
                .map(|doc| serde_json::from_str(&doc).map_err(error))
                .collect()
        })
        .await;
    }
    let directory = runs_dir(&portal);
    blocking(move || file_records(&directory, &portal, unfinished_only)).await
}

fn file_records(directory: &Path, portal: &str, unfinished_only: bool) -> Result<Vec<Run>, String> {
    let mut runs = Vec::new();
    for entry in fs::read_dir(directory).map_err(error)? {
        let path = entry.map_err(error)?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            let doc = fs::read(path).map_err(error)?;
            let run: Run = serde_json::from_slice(&doc).map_err(error)?;
            if run.portal == portal
                && (!unfinished_only || RECONCILABLE_STATES.contains(&run.state.as_str()))
            {
                runs.push(run);
            }
        }
    }
    runs.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(runs)
}

pub(crate) fn private_directory(directory: &Path) -> Result<(), String> {
    make_private(directory).map_err(|e| {
        format!(
            "{}: {e}; set SEIKIKA_STATE_DIR to a directory this server can write",
            directory.display()
        )
    })
}

fn make_private(directory: &Path) -> Result<(), String> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(directory).map_err(error)?;
    if !directory.symlink_metadata().map_err(error)?.is_dir() {
        return Err("run state must be a directory".into());
    }
    // Protect old records as soon as a pre-upgrade directory is reopened.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        File::open(directory)
            .and_then(|dir| dir.set_permissions(fs::Permissions::from_mode(0o700)))
            .map_err(error)?;
    }
    Ok(())
}

/// Send what the saved run calls for. The run is already committed, so a failure here is logged
/// and `actions::renotify` sends it at the next start.
fn notify(runs: &Path, run: &Run) {
    let Some(directory) = runs.parent() else {
        return;
    };
    if let Err(e) = FileInbox::new(directory).notify(&run.portal, &run_changes(run)) {
        tracing::error!(error = %e, run = run.id, "could not notify about a run");
    }
}

fn write_file(directory: &Path, id: &str, doc: &[u8]) -> Result<(), String> {
    let mut file = tempfile::NamedTempFile::new_in(directory).map_err(error)?;
    file.write_all(doc).map_err(error)?;
    file.as_file().sync_all().map_err(error)?;
    file.persist(directory.join(format!("{id}.json")))
        .map_err(error)?;
    File::open(directory)
        .and_then(|d| d.sync_all())
        .map_err(error)
}

impl RunLease {
    /// Count the state a stored run has reached, and record that it ended.
    pub(super) fn record_run(&self, run: &Run) {
        seikika_telemetry::catalog::record_run(&run.action, &run.state);
        self.audit.finished(run);
    }

    pub(super) async fn admit(
        &mut self,
        token: &str,
        run: &Run,
        generation: i64,
        guard: &PermissionGuard,
    ) -> Result<bool, String> {
        let run = &*storable(run)?;
        let doc = serde_json::to_string(run).map_err(error)?;
        let changes = run_changes(run);
        let inbox = Inbox {
            portal: &run.portal,
            changes: &changes,
        };
        match &mut self.place {
            Place::Postgres(pg) => pg
                .admit(
                    token,
                    seikika_exec::run::token_issued(token).ok_or("invalid confirmation")? as i64,
                    &run.id,
                    &doc,
                    (&run.snapshot, generation),
                    inbox,
                )
                .await
                .map_err(error),
            Place::Files(lease) => {
                let token = token.to_owned();
                let run = run.clone();
                lease
                    .write(Some(guard.local.clone()), move |directory| {
                        // Older versions stored random run IDs plus a separate token journal.
                        // New runs use a digest of the token as their ID, making one durable
                        // file both the admission receipt and the execution record.
                        match fs::read_to_string(directory.join("spent-tokens")) {
                            Ok(journal)
                                if journal.lines().any(|line| {
                                    line.split_once(' ').is_some_and(|(t, _)| t == token)
                                }) =>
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
                        write_file(directory, &run.id, doc.as_bytes())?;
                        notify(directory, &run);
                        Ok(true)
                    })
                    .await
            }
        }
    }

    pub(super) async fn save_authorized(
        &mut self,
        run: &Run,
        snapshot: &crate::Published,
        guard: &PermissionGuard,
    ) -> Result<(), String> {
        let run = &*storable(run)?;
        let changes = run_changes(run);
        match &mut self.place {
            Place::Postgres(pg) => {
                let doc = serde_json::to_string(run).map_err(error)?;
                pg.save_authorized(
                    &run.id,
                    &doc,
                    (&snapshot.snapshot_id, snapshot.permission_generation),
                    Inbox {
                        portal: &run.portal,
                        changes: &changes,
                    },
                )
                .await
                .map_err(error)?;
            }
            Place::Files(lease) => lease.save(run, Some(guard.local.clone())).await?,
        }
        self.record_run(run);
        Ok(())
    }

    /// Store a run that has reached a state.
    pub(super) async fn save(&mut self, run: &Run) -> Result<(), String> {
        self.save_again(run).await?;
        self.record_run(run);
        Ok(())
    }

    /// Store what a run did, waiting for the database as long as it takes.
    pub(super) async fn save_outcome(&mut self, run: &Run) -> Result<(), String> {
        let run = &*storable(run)?;
        if let Place::Postgres(pg) = &mut self.place {
            let doc = serde_json::to_string(run).map_err(error)?;
            let changes = run_changes(run);
            let inbox = Inbox {
                portal: &run.portal,
                changes: &changes,
            };
            pg.save_outcome(&run.id, &doc, inbox).await.map_err(error)?;
            self.record_run(run);
            return Ok(());
        }
        self.save(run).await
    }

    /// Store a run whose state has not changed since it was stored last.
    pub(super) async fn save_again(&mut self, run: &Run) -> Result<(), String> {
        let run = &*storable(run)?;
        let changes = run_changes(run);
        match &mut self.place {
            Place::Postgres(pg) => {
                let doc = serde_json::to_string(run).map_err(error)?;
                let inbox = Inbox {
                    portal: &run.portal,
                    changes: &changes,
                };
                pg.save(&run.id, &doc, inbox).await.map_err(error)
            }
            Place::Files(lease) => lease.save(run, None).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn record(id: &str, state: &str, portal: &str) -> Run {
        serde_json::from_value(json!({"id": id, "action": "test", "action_version": "v",
            "entity": "repo:test", "inputs": {}, "requested_by": "user:ann", "via": "api",
            "portal": portal, "executor": "command", "snapshot": "", "effects": [],
            "approval": {"required": false, "approvers": []}, "state": state, "events": [],
            "outputs": {}}))
        .unwrap()
    }

    #[test]
    fn ordinary_viewers_receive_only_run_summary_fields() {
        let mut r = record("run_demo", "succeeded", "org");
        r.outputs = json!({"internal": "private result"});
        let summary = super::super::run_summary(&r);
        assert_eq!(
            summary,
            json!({"id":"run_demo","state":"succeeded","entity":"repo:test","action":"test","started":null})
        );
    }

    #[cfg(unix)]
    #[test]
    fn both_existing_directories_and_replaced_records_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("runs");
        fs::create_dir(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        private_directory(&dir).unwrap();
        let path = dir.join("run_test.json");
        fs::write(&path, "legacy").unwrap();
        write_file(&dir, "run_test", b"replacement").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"replacement");
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }

    #[test]
    fn file_reconciliation_selects_only_actionable_states() {
        let tmp = tempfile::tempdir().unwrap();
        let mut expected = Vec::new();
        for state in [
            "running",
            "confirmed",
            "awaiting_approval",
            "approved",
            "dispatched",
            "proposed",
            "previewed",
            "executor_succeeded",
            "verifying",
            "succeeded",
            "rejected",
            "failed",
            "cancelled",
            "unverified",
        ] {
            let run = record(&format!("run_{state}"), state, "fixture");
            write_file(tmp.path(), &run.id, &serde_json::to_vec(&run).unwrap()).unwrap();
            if !matches!(
                state,
                "awaiting_approval"
                    | "succeeded"
                    | "rejected"
                    | "failed"
                    | "cancelled"
                    | "unverified"
            ) {
                expected.push(run.id);
            }
        }
        let other = record("run_other", "running", "other");
        write_file(tmp.path(), &other.id, &serde_json::to_vec(&other).unwrap()).unwrap();
        let runs = file_records(tmp.path(), "fixture", true).unwrap();
        expected.sort();
        assert_eq!(runs.into_iter().map(|r| r.id).collect::<Vec<_>>(), expected);
        assert_eq!(
            file_records(tmp.path(), "fixture", false).unwrap().len(),
            14
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn cancelled_file_write_keeps_both_locks_until_it_finishes() {
        let tmp = tempfile::tempdir().unwrap();
        let lease = FileLease::acquire(tmp.path().to_owned(), "run_test")
            .unwrap()
            .unwrap();
        let publication = Arc::new(tokio::sync::RwLock::new(()));
        let local = Arc::new(publication.clone().read_owned().await);
        let (started, entered) = tokio::sync::oneshot::channel();
        let (release, gate) = std::sync::mpsc::channel();
        let (done, finished) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(async move {
            lease
                .write(Some(local), move |dir| {
                    started.send(()).unwrap();
                    gate.recv_timeout(std::time::Duration::from_secs(5))
                        .unwrap();
                    fs::write(dir.join("receipt"), "committed").map_err(error)?;
                    done.send(()).unwrap();
                    Ok(())
                })
                .await
        });
        entered.await.unwrap();
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        assert!(
            FileLease::acquire(tmp.path().to_owned(), "run_test")
                .unwrap()
                .is_none()
        );
        assert!(publication.try_write().is_err());
        release.send(()).unwrap();
        finished.await.unwrap();
        let _permit = tokio::time::timeout(std::time::Duration::from_secs(5), publication.write())
            .await
            .unwrap();
        assert!(
            FileLease::acquire(tmp.path().to_owned(), "run_test")
                .unwrap()
                .is_some()
        );
        assert_eq!(
            fs::read_to_string(tmp.path().join("receipt")).unwrap(),
            "committed"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_last_lease_releases_the_lock_with_an_inherited_descriptor_open() {
        let tmp = tempfile::tempdir().unwrap();
        let lease = FileLease::acquire(tmp.path().to_owned(), "run_test")
            .unwrap()
            .unwrap();
        let held_descriptor = lease._lock.0.try_clone().unwrap();
        let writer = lease.clone();
        drop(lease);
        assert!(
            FileLease::acquire(tmp.path().to_owned(), "run_test")
                .unwrap()
                .is_none()
        );
        drop(writer);
        assert!(
            FileLease::acquire(tmp.path().to_owned(), "run_test")
                .unwrap()
                .is_some()
        );
        drop(held_descriptor);
    }

    #[cfg(unix)]
    #[test]
    fn a_released_lease_is_free_while_children_are_spawned() {
        let tmp = tempfile::tempdir().unwrap();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let spawner = std::thread::spawn({
            let stop = stop.clone();
            move || {
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    let mut child = std::process::Command::new("true").spawn().unwrap();
                    child.wait().unwrap();
                }
            }
        });
        let free = (0..2000).all(|_| {
            drop(FileLease::acquire(tmp.path().to_owned(), "run_test").unwrap());
            FileLease::acquire(tmp.path().to_owned(), "run_test")
                .unwrap()
                .is_some()
        });
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        spawner.join().unwrap();
        assert!(free, "a dropped lease was still locked");
    }
}
