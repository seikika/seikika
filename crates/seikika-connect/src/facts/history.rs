//! Each file's last commit date, from one `git log` over a checkout's history (instead of one
//! process per file, which took 36 s on PostHog's 22,000 files).
//!
//! [`set_enabled`]`(false)` turns the field off: the history walk is the slowest part of a large
//! checkout, and only standards about staleness read it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

static ENABLED: AtomicBool = AtomicBool::new(true);

/// Per checkout root: each path's last commit date.
type Dates = Arc<BTreeMap<String, String>>;

static CACHE: OnceLock<Mutex<BTreeMap<PathBuf, Dates>>> = OnceLock::new();

/// Turn last-change dates on or off for this process (a connector's `"lastChange"` config).
pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

fn dates(root: &Path) -> Dates {
    let cache = CACHE.get_or_init(Default::default);
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    cache
        .entry(root.to_path_buf())
        .or_insert_with(|| {
            let mut map = BTreeMap::new();
            let out = std::process::Command::new("git")
                .args([
                    "log",
                    "--format=%x01%cs",
                    "--name-only",
                    "--relative",
                    "--no-renames",
                ])
                .current_dir(root)
                .output();
            let text = out.map(|o| o.stdout).unwrap_or_default();
            let mut date = String::new();
            for line in String::from_utf8_lossy(&text).lines() {
                if let Some(d) = line.strip_prefix('\u{1}') {
                    date = d.to_owned();
                } else if !line.is_empty() {
                    // Newest first: the first date seen for a path is its last change.
                    map.entry(line.to_owned()).or_insert_with(|| date.clone());
                }
            }
            Arc::new(map)
        })
        .clone()
}

/// The date (`YYYY-MM-DD`) of the last commit touching `path` (relative to `root`), if it is
/// tracked and dates are enabled.
pub fn last_change(root: &Path, path: &str) -> Option<String> {
    if !ENABLED.load(Ordering::Relaxed) {
        return None;
    }
    dates(root).get(path).cloned()
}
