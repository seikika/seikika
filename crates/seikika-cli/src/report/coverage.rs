//! Compare score rows with a separately maintained, portal-relative inventory.
use seikika_derive::{Derived, Score};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inventory {
    subjects: Vec<String>,
    tracked: Option<Tracked>,
}

/// The committed list is a floor. Additions immediately participate in
/// coverage, while a deletion cannot silently shrink the denominator.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tracked {
    prefix: String,
    include: Vec<String>,
    #[serde(default)]
    exclude: Vec<String>,
}

impl Tracked {
    fn discover(&self, root: &Path) -> Result<BTreeSet<String>, String> {
        if self.prefix.trim().is_empty() || self.prefix.chars().any(char::is_control) {
            return Err("expected a nonempty subject prefix".into());
        }
        let mut git = std::process::Command::new("git");
        let portal = root.canonicalize().map_err(|e| e.to_string())?;
        let checkout = if portal.ends_with(".seikika") {
            portal.parent().ok_or("no checkout")?
        } else {
            &portal
        };
        git.current_dir(checkout).args([
            "-c",
            "core.fsmonitor=false",
            "ls-files",
            "--cached",
            "-z",
            "--",
        ]);
        if self.include.is_empty() {
            return Err("expected at least one Git glob".into());
        }
        for (magic, pattern) in self
            .include
            .iter()
            .map(|p| ("glob", p))
            .chain(self.exclude.iter().map(|p| ("glob,exclude", p)))
        {
            if pattern.is_empty()
                || !Path::new(pattern)
                    .components()
                    .all(|c| matches!(c, Component::Normal(_)))
            {
                return Err("expected checkout-relative Git globs".into());
            }
            git.arg(format!(":({magic}){pattern}"));
        }
        let output = git.output().map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err("could not enumerate tracked files".into());
        }
        let paths = std::str::from_utf8(&output.stdout).map_err(|e| e.to_string())?;
        let mut ids = BTreeSet::new();
        for path in paths.split_terminator('\0') {
            if path.chars().any(char::is_control) {
                return Err("invalid tracked path".into());
            }
            ids.insert(format!("{}{path}", self.prefix));
        }
        if ids.is_empty() {
            return Err("tracked inventory matched no files".into());
        }
        Ok(ids)
    }
}

pub(crate) fn enrollment_gaps(root: &Path, manifest: &seikika_model::Manifest) -> Vec<String> {
    let mut gaps = Vec::new();
    let mut configured = false;
    for card in &manifest.scorecards {
        let Some(source) = card
            .expected_inventory
            .as_ref()
            .or_else(|| manifest.portal.expected_inventories.get(&card.name))
        else {
            continue;
        };
        configured = true;
        let row = compare(root, source, None);
        let reason = if row.error.is_some() {
            "inventory unavailable".to_owned()
        } else if row.tracked.is_none() {
            "no tracked discovery".to_owned()
        } else if !row.added.is_empty() || !row.removed.is_empty() {
            format!(
                "{} new, {} absent from Git",
                row.added.len(),
                row.removed.len()
            )
        } else {
            continue;
        };
        gaps.push(format!("{}: {reason}", card.name));
    }
    if !configured {
        gaps.push("No expected inventory configured".into());
    }
    gaps
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Coverage {
    source: String,
    revision: Option<String>,
    pub(super) status: &'static str,
    expected: Option<usize>,
    reported: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    tracked: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    added: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    removed: Vec<String>,
    observed_expected: Option<usize>,
    missing: Vec<String>,
    skipped: Vec<String>,
    unknown: Vec<String>,
    error: Option<String>,
}

impl Coverage {
    pub(super) fn summary(&self, card: &str) -> String {
        format!(
            "coverage {}: {} ({}/{} expected subjects evaluated){}{}{}{}\n",
            card,
            self.status,
            self.observed_expected
                .map_or_else(|| "?".into(), |n| n.to_string()),
            self.expected.map_or_else(|| "?".into(), |n| n.to_string()),
            if self.missing.is_empty() {
                String::new()
            } else {
                format!(", missing {}", self.missing.join(", "))
            },
            if self.skipped.is_empty() {
                String::new()
            } else {
                format!(", skipped {}", self.skipped.join(", "))
            },
            if self.unknown.is_empty() {
                String::new()
            } else {
                format!(", unknown {}", self.unknown.join(", "))
            },
            self.error
                .as_ref()
                .map_or_else(String::new, |message| format!(
                    ", {}: {message}",
                    self.source
                ))
        )
    }
}

fn undecided(score: &Score) -> bool {
    score.scope_unknown
        || score.rules.as_ref().is_none_or(|rules| {
            rules.is_empty() || rules.values().any(|outcome| outcome == "unknown")
        })
}

fn read(root: &Path, source: &str) -> Result<Vec<u8>, String> {
    let path = Path::new(source);
    if !path
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err("expected a path within the portal".into());
    }
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let path = root.join(path).canonicalize().map_err(|e| e.to_string())?;
    if !path.starts_with(root) || !path.is_file() {
        return Err("expected a regular file within the portal".into());
    }
    std::fs::read(path).map_err(|e| e.to_string())
}

fn compare(root: &Path, source: &str, scores: Option<&BTreeMap<String, Score>>) -> Coverage {
    let mut row = Coverage {
        source: source.into(),
        revision: None,
        status: "unknown",
        expected: None,
        tracked: None,
        added: vec![],
        removed: vec![],
        reported: scores.map_or(0, BTreeMap::len),
        observed_expected: None,
        missing: vec![],
        skipped: vec![],
        unknown: vec![],
        error: None,
    };
    let inventory = read(root, source).and_then(|bytes| {
        row.revision = Some(format!(
            "sha256:{}",
            Sha256::digest(&bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        ));
        let inventory: Inventory = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if inventory.subjects.is_empty() {
            return Err("the expected inventory contains no subjects".into());
        }
        let mut subjects = BTreeSet::new();
        for id in inventory.subjects {
            if id.trim().is_empty() || id.chars().any(char::is_control) || !subjects.insert(id) {
                return Err(
                    "expected unique nonempty subject IDs without control characters".into(),
                );
            }
        }
        if let Some(tracked) = inventory.tracked {
            let discovered = tracked.discover(root)?;
            row.tracked = Some(discovered.len());
            row.added = discovered.difference(&subjects).cloned().collect();
            row.removed = subjects.difference(&discovered).cloned().collect();
            subjects.extend(discovered);
        }
        Ok(subjects)
    });
    match inventory {
        Err(error) => row.error = Some(error),
        Ok(subjects) => {
            let expected = subjects.len();
            for id in subjects {
                match scores.and_then(|scores| scores.get(&id)) {
                    None => row.missing.push(id),
                    Some(score) if score.level == "skipped" => row.skipped.push(id),
                    Some(score) if undecided(score) => row.unknown.push(id),
                    Some(_) => {}
                }
            }
            let observed = expected - row.missing.len() - row.skipped.len();
            row.status = if observed == expected {
                "complete"
            } else {
                "incomplete"
            };
            row.expected = Some(expected);
            row.observed_expected = Some(observed);
        }
    }
    row
}

pub(crate) fn evaluate(
    root: &Path,
    manifest: &seikika_model::Manifest,
    derived: &mut Derived,
) -> BTreeMap<String, Coverage> {
    let mut rows = BTreeMap::new();
    let mut gaps = Vec::new();
    for card in &manifest.scorecards {
        let Some(source) = card
            .expected_inventory
            .as_ref()
            .or_else(|| manifest.portal.expected_inventories.get(&card.name))
        else {
            continue;
        };
        let row = compare(root, source, derived.scores.get(&card.name));
        // Checklist evidence may be public. Keep IDs, paths and OS errors in the local report.
        if row.error.is_some() {
            gaps.push(format!("{}: inventory unavailable", card.name));
        } else if row.status != "complete" || !row.unknown.is_empty() {
            gaps.push(format!(
                "{}: {} missing, {} skipped, {} unknown",
                card.name,
                row.missing.len(),
                row.skipped.len(),
                row.unknown.len()
            ));
        }
        rows.insert(card.name.clone(), row);
    }
    if rows.is_empty() {
        gaps.push("No expected inventory configured for this portal".into());
    }
    seikika_derive::FullRecompute.apply_execution_gaps(manifest, derived, &gaps);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_must_be_a_regular_file_inside_the_portal() {
        let repo = tempfile::tempdir().unwrap();
        let portal = repo.path().join("portal");
        std::fs::create_dir(&portal).unwrap();
        let outside = repo.path().join("outside.json");
        std::fs::write(&outside, b"{}").unwrap();
        for source in ["../outside.json", outside.to_str().unwrap(), ".", "absent"] {
            assert!(read(&portal, source).is_err(), "{source}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(outside, portal.join("link")).unwrap();
            assert!(read(&portal, "link").is_err());
        }
    }

    #[test]
    fn git_enrollment_keeps_removals_and_finds_new_files_without_reading_scores() {
        let repo = tempfile::tempdir().unwrap();
        let portal = repo.path().join(".seikika");
        std::fs::create_dir(&portal).unwrap();
        let git = |args: &[&str]| {
            assert!(
                std::process::Command::new("git")
                    .current_dir(repo.path())
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        git(&["init", "-q"]);
        std::fs::create_dir(repo.path().join("src")).unwrap();
        for name in [
            "src/new item.py",
            "ignored.py",
            "other.rs",
            "not-indexed.py",
        ] {
            std::fs::write(repo.path().join(name), "").unwrap();
        }
        git(&[
            "add",
            "-f",
            "--",
            "src/new item.py",
            "ignored.py",
            "other.rs",
        ]);
        let inventory = portal.join("expected.json");
        let data = serde_json::json!({"subjects":["file:old.py"],"tracked":{
            "prefix":"file:","include":["**/*.py"],"exclude":["ignored.py"]}});
        std::fs::write(&inventory, data.to_string()).unwrap();
        let row = compare(&portal, "expected.json", None);
        assert_eq!(row.expected, Some(2));
        assert_eq!(row.added, ["file:src/new item.py"]);
        assert_eq!(row.removed, ["file:old.py"]);
        assert_eq!(row.missing, ["file:old.py", "file:src/new item.py"]);
        assert_eq!(row.status, "incomplete");
        for pattern in ["", "../*.py", "*.none"] {
            let mut bad = data.clone();
            bad["tracked"]["include"] = serde_json::json!([pattern]);
            std::fs::write(&inventory, bad.to_string()).unwrap();
            assert!(compare(&portal, "expected.json", None).error.is_some());
        }
    }
}
