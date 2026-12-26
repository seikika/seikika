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
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Coverage {
    source: String,
    revision: Option<String>,
    pub(super) status: &'static str,
    expected: Option<usize>,
    reported: usize,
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
}
