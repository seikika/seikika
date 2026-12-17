//! `seikika-meta-signals`: the signals the meta-scoring package reads about a portal's standards
//! (docs/design/reserved-kinds.md §4, D01M91JBZYCJTWTDF6KFTVT5YPK).
//!
//! A tool, not part of the box: it reads a portal directory and prints connector `record` lines,
//! one per scorecard, rubric and portal, and gives the same output run by hand or by Seikika's
//! runner. The core describes what a portal *is*; these are one package's opinions about how well
//! it is made: text heuristics over rubric criteria and rationale, which criteria every assessment
//! passes, which meta rule already gates each fact, and the meta cards' committed levels.

mod determinism;
mod portal;
mod rubric;

use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// One connector record: its kind, external id and data.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// `scorecard`, `rubric` or `portal`.
    pub kind: &'static str,
    /// The id the core gives the same node (`rubric:<portal>/<name>`).
    pub external_id: String,
    /// The signals.
    pub data: Value,
}

impl Record {
    /// The record as one line of the connector protocol, as `seikika describe portal` prints it.
    pub fn line(&self) -> String {
        json!({"type": "record", "kind": self.kind, "externalId": self.external_id, "data": self.data})
            .to_string()
    }
}

/// A loaded portal: its directory and validated manifest.
struct Portal {
    root: PathBuf,
    manifest: seikika_model::Manifest,
}

fn load(path: &Path) -> Result<Portal, String> {
    let src = seikika_model::load::load(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (manifest, errors) = seikika_model::validate_source(&src);
    match manifest {
        Some(manifest) if errors.is_empty() => Ok(Portal {
            root: src.root,
            manifest,
        }),
        _ => Err(format!(
            "the portal {} is invalid; run `seikika validate {}`",
            path.display(),
            path.display()
        )),
    }
}

/// `a/b/../c` → `a/c`, without touching the file system, so ids and paths read as given.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir
                if matches!(
                    out.components().next_back(),
                    Some(std::path::Component::Normal(_))
                ) =>
            {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        out
    }
}

/// The portals a run describes: `portal` and each path in its `portal.describes`, as the core's
/// describer does.
pub fn portals(portal: &Path) -> Result<Vec<PathBuf>, String> {
    let first = load(portal)?;
    let dir = if portal.is_dir() {
        portal.to_path_buf()
    } else {
        portal.parent().map(Path::to_path_buf).unwrap_or_default()
    };
    let mut out = vec![portal.to_path_buf()];
    out.extend(
        first
            .manifest
            .portal
            .describes
            .iter()
            .map(|rel| normalize(&dir.join(rel))),
    );
    Ok(out)
}

/// The results file a run reads for `portal` when none is named: `results.json` in its directory,
/// where `seikika report --baseline` keeps it.
pub fn default_results(portal: &Path) -> Option<PathBuf> {
    let file = portal.join("results.json");
    (portal.is_dir() && file.is_file()).then_some(file)
}

/// Every record for `portal` and the portals it describes. `results`, the committed results of
/// `portal` itself, give the portal record's `metaLevels` and `atNone`.
pub fn describe(portal: &Path, results: Option<&Path>) -> Result<Vec<Record>, String> {
    let committed = results
        .map(|f| {
            let text = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
            serde_json::from_str::<Value>(&text).map_err(|e| format!("{}: {e}", f.display()))
        })
        .transpose()?;
    let mut out = Vec::new();
    for (i, path) in portals(portal)?.iter().enumerate() {
        let p = load(path)?;
        let mine = if i == 0 { committed.as_ref() } else { None };
        out.extend(records(&p, mine)?);
    }
    Ok(out)
}

/// The definition hash of the rubric named `name`, when the manifest declares it: the hash a
/// review card compares each assessment's `rubricHash` against.
fn review_rubric_hash(m: &seikika_model::Manifest, name: &str) -> Option<String> {
    m.rubrics
        .iter()
        .find(|rubric| rubric.name == name)
        .map(seikika_connect::assessment::rubric_hash)
}

fn records(p: &Portal, results: Option<&Value>) -> Result<Vec<Record>, String> {
    let m = &p.manifest;
    let name = m.portal.name.as_str();
    let scorecard_hash = review_rubric_hash(m, "scorecard-quality");
    let mut out: Vec<Record> = m
        .scorecards
        .iter()
        .map(|sc| Record {
            kind: "scorecard",
            external_id: format!("scorecard:{name}/{}", sc.name),
            data: json!({"portal": name, "name": sc.name, "reviewRubricHash": scorecard_hash}),
        })
        .collect();
    let rubrics = rubric::records(
        &p.root,
        m,
        review_rubric_hash(m, "rubric-quality").as_deref(),
    )?;
    let root = portal::record(
        m,
        &rubrics,
        results,
        review_rubric_hash(m, "portal-quality"),
    );
    out.extend(rubrics);
    out.push(root);
    Ok(out)
}
