//! Reviews of definitions distributed with an explicitly trusted package.
//! The package cannot select consumer entities, files or paths to write.

use super::{due_criteria, problems, quote_problems, rubric_hash};
use seikika_model::Manifest;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    format: String,
    reviews: Vec<Review>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Review {
    kind: String,
    name: String,
    definition_sha256: String,
    rubric: String,
    rubric_sha256: String,
    assessor: Value,
    at: String,
    verdicts: Vec<Value>,
}

/// A verified package judgment, bound to the consumer's local entity ID.
pub struct BoundReview {
    /// Stable reference to the original bytes, never a writable assessment path.
    pub source: String,
    /// Root for resolving package-relative citations.
    pub root: PathBuf,
    /// A normal assessment, with the original assessor, verdicts and date.
    pub document: Value,
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn digest(value: &impl serde::Serialize) -> Option<String> {
    Some(hex(&serde_json::to_vec(value).ok()?))
}

fn scorecard_digest(card: &seikika_model::manifest::Scorecard, legacy: bool) -> Option<String> {
    let mut portable = card.clone();
    portable.owner.clear();
    portable.track = None;
    // Only the package release label changes on a version bump. Keep the resolved
    // procedure, package identity and source file in the reviewed definition.
    if !legacy && let Some(source) = portable.guidance.as_mut().and_then(|g| g.source.as_mut()) {
        source.version.clear();
    }
    digest(&portable)
}

/// Definition and rubric pins for authors. Ownership and track placement are
/// local decisions. A guidance release label only affects the local subject hash.
pub fn pins(m: &Manifest, kind: &str, name: &str, rubric: &str) -> Option<Value> {
    let r = seikika_model::rubrics::rubric(m, kind, Some(rubric)).ok()?;
    if r.subject() != "hash"
        || !r.lifecycle.is_empty()
        || r.scope_field.is_some()
        || r.calibration.is_some()
    {
        return None;
    }
    let (definition, subject) = match kind {
        "Scorecard" => {
            let card = m.scorecards.iter().find(|s| s.name == name)?;
            (scorecard_digest(card, false)?, digest(card)?)
        }
        "Rubric" => {
            let hash = digest(m.rubrics.iter().find(|s| s.name == name)?)?;
            (hash.clone(), hash)
        }
        _ => return None,
    };
    Some(
        json!({"definitionSha256":definition,"rubricSha256":digest(r)?,"subjectHash":&subject[..12]}),
    )
}

fn confined(root: &Path, file: &str) -> bool {
    let path = Path::new(file);
    path.components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
        && root
            .join(path)
            .canonicalize()
            .is_ok_and(|p| p.starts_with(root) && p.is_file())
}

impl Review {
    fn bind(
        self,
        m: &Manifest,
        dir: &Path,
        root: &Path,
        sha: &str,
    ) -> Result<Option<BoundReview>, String> {
        let key = (self.kind.clone(), self.name.clone());
        if m.review_sources.get(&key).map(PathBuf::as_path) != Some(dir)
            || m.review_sources
                .get(&("Rubric".into(), self.rubric.clone()))
                .map(PathBuf::as_path)
                != Some(dir)
        {
            return Err(format!("review outside the package: {key:?}"));
        }
        let Some(pin) = pins(m, &self.kind, &self.name, &self.rubric) else {
            return Ok(None);
        };
        if pin["rubricSha256"] != self.rubric_sha256 {
            return Ok(None);
        }
        // Early bundles pinned the version too. Recompute that exact digest from
        // the loaded card so those reviews still bind only to the original inputs.
        if pin["definitionSha256"] != self.definition_sha256 {
            let legacy = m
                .scorecards
                .iter()
                .find(|s| self.kind == "Scorecard" && s.name == self.name)
                .and_then(|card| scorecard_digest(card, true));
            if legacy.as_deref() != Some(self.definition_sha256.as_str()) {
                return Ok(None);
            }
        }
        let r = seikika_model::rubrics::rubric(m, &self.kind, Some(&self.rubric))?;
        let entity = format!(
            "{}:{}/{}",
            self.kind.to_ascii_lowercase(),
            m.portal.name,
            self.name
        );
        let source = format!("package:{sha}/reviews.json#{}:{}", self.kind, self.name);
        let doc = json!({"apiVersion":"seikika.com/assessment/v1","entity":entity,
            "subjectHash":pin["subjectHash"],"rubric":self.rubric,"rubricHash":rubric_hash(r),
            "assessor":self.assessor,"at":self.at,"verdicts":self.verdicts,
            "summary":format!("Package author review of {}. Definition SHA-256 {}. Source {source}.",self.name,self.definition_sha256)});
        let mut errors = problems(m, &doc);
        if self.verdicts.len() != r.criteria.len()
            || !due_criteria(r, &doc).is_empty()
            || self.assessor["name"]
                .as_str()
                .is_none_or(|s| s.trim().is_empty())
        {
            errors.push("incomplete or anonymous assessment".into());
        }
        for row in &self.verdicts {
            if row["quotes"].as_array().is_none_or(|qs| {
                qs.is_empty()
                    || qs
                        .iter()
                        .any(|q| q["path"].as_str().is_none_or(|p| !confined(root, p)))
            }) {
                return Err(format!(
                    "{source}: every verdict needs a citation inside the package"
                ));
            }
        }
        errors.extend(quote_problems(&doc, root));
        if !errors.is_empty() {
            return Err(format!("{source}: {}", errors.join("; ")));
        }
        Ok(Some(BoundReview {
            source,
            root: root.to_owned(),
            document: doc,
        }))
    }
}

/// Load only opted-in bundles. A definition or rubric change withdraws credit.
/// Invalid or duplicate reviews fail closed before consumers use any of them.
pub fn reviews(m: &Manifest) -> Result<Vec<BoundReview>, String> {
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    for dir in m.review_sources.values().collect::<BTreeSet<_>>() {
        let root = dir.canonicalize().map_err(|e| e.to_string())?;
        let file = root.join("reviews.json");
        let metadata = file
            .symlink_metadata()
            .map_err(|e| format!("{}: {e}", file.display()))?;
        if !metadata.is_file() || metadata.len() > 4 * 1024 * 1024 {
            return Err("invalid package reviews.json".into());
        }
        let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
        let sha = hex(&bytes);
        let bundle: Bundle =
            serde_json::from_slice(&bytes).map_err(|e| format!("reviews.json: {e}"))?;
        if bundle.format != "seikika.definition-reviews/1" {
            return Err("unsupported package review format".into());
        }
        for review in bundle.reviews {
            if !seen.insert((
                review.kind.clone(),
                review.name.clone(),
                review.rubric.clone(),
            )) {
                return Err("duplicate package assessment".into());
            }
            if let Some(row) = review.bind(m, dir, &root, &sha)? {
                result.push(row)
            }
        }
    }
    Ok(result)
}
