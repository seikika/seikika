//! The inventory and the evidence come from independent inputs.
use regex::Regex;
use seikika_connect::files::glob;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(super) fn digest(bytes: &[u8]) -> String {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sha256:{hex}")
}

pub(super) fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    String::from_utf8(output.stdout).map_err(|_| "inventory requires UTF-8 paths".into())
}

pub(super) struct Inventory {
    pub paths: Vec<String>,
    pub head: Option<String>,
    pub base: Option<String>,
}

fn list_paths(root: &Path, base: Option<&str>) -> Result<String, String> {
    match base {
        Some(commit) => {
            let mut diff = git(
                root,
                &[
                    "diff",
                    "--no-ext-diff",
                    "--name-only",
                    "-z",
                    "--diff-filter=ACMRT",
                    commit,
                    "--",
                ],
            )?;
            diff.push_str(&git(
                root,
                &["ls-files", "-z", "--others", "--exclude-standard"],
            )?);
            Ok(diff)
        }
        None => git(
            root,
            &[
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ],
        ),
    }
}

pub(super) fn inventory(
    root: &Path,
    base: Option<&str>,
    path: Option<&str>,
) -> Result<Inventory, String> {
    if !git(root, &["rev-parse", "--show-prefix"])?
        .trim_end()
        .is_empty()
    {
        return Err("supply the Git checkout root".into());
    }
    let head = git(root, &["rev-parse", "--verify", "HEAD"])
        .ok()
        .map(|s| s.trim().into());
    let base = base
        .map(|s| {
            git(
                root,
                &[
                    "rev-parse",
                    "--verify",
                    "--end-of-options",
                    &format!("{s}^{{commit}}"),
                ],
            )
        })
        .transpose()?
        .map(|s| s.trim().to_owned());
    let listed = list_paths(root, base.as_deref())?;
    let directory = root.canonicalize().map_err(|e| e.to_string())?;
    let mut paths = BTreeSet::new();
    for file in listed
        .split_terminator('\0')
        .filter(|p| path.is_none_or(|selected| selected == *p))
    {
        match fs::symlink_metadata(root.join(file)) {
            Ok(m) if m.is_file() => {
                let absolute = directory.join(file);
                if absolute
                    .canonicalize()
                    .map_err(|e| format!("{file}: {e}"))?
                    == absolute
                {
                    paths.insert(file.to_owned());
                }
            }
            Ok(_) => (),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                continue;
            }
            Err(e) => return Err(format!("{file}: {e}")),
        }
    }
    if path.is_some() && paths.is_empty() {
        return Err("selected path is outside this inventory".into());
    }
    Ok(Inventory {
        paths: paths.into_iter().collect(),
        head,
        base,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    format: String,
    portal: String,
    assignments: Vec<Assignment>,
    #[serde(default, rename = "fileTypeReviewExclude")]
    review_exclude: Vec<String>,
    #[serde(default, rename = "fileTypeReviews")]
    reviews: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Assignment {
    scorecard: String,
    files: Vec<String>,
    #[serde(default)]
    exclude: Vec<String>,
    prefix: Option<String>,
    definition: Option<String>,
}

pub(super) enum Subject {
    Path(String),
    Definition(String),
}

pub(super) struct Selection {
    pub card: String,
    pub files: Vec<Regex>,
    pub exclude: Vec<Regex>,
    pub subject: Subject,
}

pub(super) fn patterns(globs: &[String]) -> Result<Vec<Regex>, String> {
    globs.iter().map(|g| glob(g)).collect()
}

pub(super) struct Profile {
    pub portal: String,
    pub digest: String,
    pub selections: Vec<Selection>,
    pub review_exclude: Vec<Regex>,
    pub reviews: BTreeMap<String, String>,
}

pub(super) fn profile(root: &Path, explicit: Option<&PathBuf>) -> Result<Option<Profile>, String> {
    let path = explicit
        .cloned()
        .unwrap_or_else(|| root.join(".seikika/coverage.json"));
    let bytes = match fs::read(&path) {
        Err(e) if explicit.is_none() && e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(None);
        }
        other => other.map_err(|e| format!("{}: {e}", path.display()))?,
    };
    let p: Policy =
        serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    if p.format != "seikika-coverage-policy/v1" || p.portal.trim().is_empty() {
        return Err("expected seikika-coverage-policy/v1 and a portal name".into());
    }
    if p.reviews
        .iter()
        .any(|(kind, review)| kind.trim().is_empty() || review.trim().is_empty())
    {
        return Err("fileTypeReviews needs a type and nonblank review for every entry".into());
    }
    let mut selections = vec![];
    for a in p.assignments {
        if a.scorecard.trim().is_empty()
            || a.files.is_empty()
            || a.files.iter().any(String::is_empty)
        {
            return Err("every assignment needs a scorecard and file patterns".into());
        }
        let subject = match (a.prefix, a.definition.as_deref()) {
            (Some(s), None) if !s.is_empty() => Subject::Path(s),
            (
                None,
                Some(k @ ("rule" | "scorecard" | "kind" | "field" | "connector" | "rubric")),
            ) => Subject::Definition(format!("{k}:")),
            _ => {
                return Err(format!(
                    "{}: supply one subject prefix or supported definition kind",
                    a.scorecard
                ));
            }
        };
        selections.push(Selection {
            card: a.scorecard,
            files: patterns(&a.files)?,
            exclude: patterns(&a.exclude)?,
            subject,
        });
    }
    Ok(Some(Profile {
        portal: p.portal,
        digest: digest(&bytes),
        selections,
        review_exclude: patterns(&p.review_exclude)?,
        reviews: p.reviews,
    }))
}

#[derive(Deserialize)]
pub(super) struct Score {
    pub level: String,
    pub rules: Option<BTreeMap<String, String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Evidence {
    format: String,
    pub portal: String,
    pub snapshot: String,
    pub source_revision: Option<String>,
    pub fixtures: bool,
    pub skipped_connectors: Vec<String>,
    pub scores: BTreeMap<String, BTreeMap<String, Score>>,
}

pub(super) fn report(path: &Path, profile: Option<&Profile>) -> Result<(Evidence, String), String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let r: Evidence = serde_json::from_slice(&bytes).map_err(|e| {
        format!(
            "{}: expected full 'seikika report -o json' with portal, snapshot and scores: {e}",
            path.display()
        )
    })?;
    if r.format != crate::report::FORMAT
        || r.snapshot.is_empty()
        || r.portal.is_empty()
        || profile.is_some_and(|p| r.portal != p.portal)
    {
        return Err("wrong report format, snapshot or portal for the coverage policy".into());
    }
    Ok((r, digest(&bytes)))
}
