//! Notice when a file or directory that the connector read from a local checkout changes.
//!
//! Every read notes the path and how it looked just before. Between commands the connector looks
//! at those paths again, so it follows exactly what the catalog is made of: a new repository
//! changes `root`, a new file changes the directory a pattern searched, and a missing file is
//! noted as missing. Comparing files works on every file system, including mounts into a
//! container, where the operating system's change events often do not arrive.

use crate::documents::inside;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// The shortest pause between two looks.
const PAUSE: Duration = Duration::from_secs(1);
/// The longest wait for files to settle, when something keeps writing.
const SETTLE: Duration = Duration::from_secs(10);
/// A look may take one part in this many of the time.
const SHARE: u32 = 50;

/// How a path looked: when it was modified and its size, or `None` when nothing was there.
type Look = Option<(SystemTime, u64)>;

fn look(path: &Path) -> Look {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// The paths read since the last change, and the kinds the portal keeps.
#[derive(Default)]
pub struct Watch {
    seen: Mutex<BTreeMap<PathBuf, Look>>,
    kinds: BTreeSet<String>,
}

impl Watch {
    /// Note a path just before it is read. The first look counts: if a later command reads a
    /// changed file for one kind, the change is still news for the others.
    pub fn saw(&self, path: &Path) {
        let mut seen = self.seen.lock().expect("no holder panics");
        if !seen.contains_key(path) {
            seen.insert(path.to_owned(), look(path));
        }
    }

    /// [`Self::saw`] for a path that a repository's own files may choose. One that leads out of the
    /// repository at `base` is not noted: a log file that always grows would otherwise have the
    /// portal read everything again and again.
    pub fn saw_in(&self, base: &Path, path: &Path) {
        if inside(base, path) || std::fs::symlink_metadata(path).is_err() {
            self.saw(path);
        }
    }

    /// Note the kinds of a full read. A change reads all of them again.
    pub fn wants(&mut self, kinds: &[String]) {
        self.kinds.extend(kinds.iter().cloned());
    }

    /// The noted paths that look different now.
    fn differences(&self) -> BTreeMap<PathBuf, Look> {
        let seen = self.seen.lock().expect("no holder panics");
        seen.iter()
            .map(|(path, before)| (path, before, look(path)))
            .filter(|(_, before, now)| *before != now)
            .map(|(path, _, now)| (path.clone(), now))
            .collect()
    }

    /// Wait until something changed and then stayed the same for one pause, so that half of a
    /// `git pull` is not read. Forgets the paths, which the next read notes again. Dropping the
    /// future loses nothing.
    pub async fn changed(&mut self) -> Vec<String> {
        let mut pause = PAUSE;
        let mut before = BTreeMap::new();
        let mut since = None;
        loop {
            tokio::time::sleep(pause).await;
            let started = Instant::now();
            let now = self.differences();
            pause = PAUSE.max(started.elapsed() * SHARE);
            if now.is_empty() {
                since = None;
            } else if now == before || since.get_or_insert(started).elapsed() >= SETTLE {
                self.seen.lock().expect("no holder panics").clear();
                return self.kinds.iter().cloned().collect();
            }
            before = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("seikika-watch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    async fn within(watch: &mut Watch, secs: u64) -> Option<Vec<String>> {
        tokio::time::timeout(Duration::from_secs(secs), watch.changed())
            .await
            .ok()
    }

    #[tokio::test]
    async fn an_edit_a_new_file_and_a_removal_are_changes_and_nothing_else_is() {
        let dir = scratch("changes");
        let (file, missing) = (dir.join("a.yaml"), dir.join("later/b.yaml"));
        std::fs::write(&file, "one").unwrap();
        let mut watch = Watch::default();
        watch.wants(&["component".into()]);
        let note = |watch: &Watch| [&file, &missing].map(|p| watch.saw(p));

        note(&watch);
        assert_eq!(within(&mut watch, 3).await, None, "nothing changed");
        std::fs::write(&file, "three").unwrap();
        assert_eq!(within(&mut watch, 5).await, Some(vec!["component".into()]));

        note(&watch);
        std::fs::create_dir(dir.join("later")).unwrap();
        std::fs::write(&missing, "x").unwrap();
        assert!(within(&mut watch, 5).await.is_some(), "a file appeared");

        note(&watch);
        std::fs::remove_file(&file).unwrap();
        assert!(within(&mut watch, 5).await.is_some(), "a file went away");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn a_change_another_command_already_read_is_still_news() {
        let dir = scratch("first");
        let file = dir.join("a.yaml");
        std::fs::write(&file, "one").unwrap();
        let mut watch = Watch::default();
        watch.wants(&["component".into(), "api".into()]);
        watch.saw(&file);
        std::fs::write(&file, "three").unwrap();
        watch.saw(&file);
        assert_eq!(within(&mut watch, 5).await.map(|k| k.len()), Some(2));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_path_that_leads_out_of_the_repository_is_not_followed() {
        let dir = scratch("outside");
        let (repo, log) = (dir.join("web"), dir.join("busy.log"));
        std::fs::create_dir(&repo).unwrap();
        std::fs::write(&log, "one").unwrap();
        std::os::unix::fs::symlink(&log, repo.join("link.yaml")).unwrap();
        let mut watch = Watch::default();
        watch.wants(&["component".into()]);
        for path in ["../busy.log", "link.yaml", "missing.yaml"] {
            watch.saw_in(&repo, &repo.join(path));
        }
        std::fs::write(&log, "three").unwrap();
        assert_eq!(within(&mut watch, 3).await, None);
        std::fs::write(repo.join("missing.yaml"), "x").unwrap();
        assert!(within(&mut watch, 5).await.is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
