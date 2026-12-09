//! Rubric selection and stable identities shared by assessment and publishing.

use crate::{
    Manifest,
    manifest::{Criterion, Rubric},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// The rubric named `name`, or the only rubric for `kind`.
pub fn rubric<'a>(m: &'a Manifest, kind: &str, name: Option<&str>) -> Result<&'a Rubric, String> {
    if let Some(n) = name.filter(|n| !n.is_empty()) {
        return m
            .rubrics
            .iter()
            .find(|r| r.name == n && r.kind == kind)
            .ok_or_else(|| format!("no rubric {n} for kind {kind}"));
    }
    let mut for_kind = m.rubrics.iter().filter(|r| r.kind == kind);
    match (for_kind.next(), for_kind.next()) {
        (Some(r), None) => Ok(r),
        (None, _) => Err(format!("the portal has no rubric for kind {kind}")),
        (Some(_), Some(_)) => Err(format!(
            "several rubrics assess {kind}: name one ({})",
            m.rubrics
                .iter()
                .filter(|r| r.kind == kind)
                .map(|r| r.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// Version of the rubric used to prepare an assessment. Documentation links can change without
/// invalidating a verdict.
///
/// A [revisioned] rubric is versioned by what its verdicts answer: each criterion's first name,
/// revision and evidence fields, with the rubric's kind, scope and subject. Rewording, renaming
/// and reordering keep its hash.
pub fn rubric_hash(r: &Rubric) -> String {
    if revisioned(r) {
        let mut criteria: Vec<_> = r
            .criteria
            .iter()
            .map(|c| json!([identity(c), c.revision, c.evidence_fields]))
            .collect();
        criteria.sort_by_key(Value::to_string);
        let key = json!(["rubric/v2", r.kind, r.scope_field, r.subject(), criteria]);
        return Sha256::digest(key.to_string())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
    }
    let mut definition = r.clone();
    definition.links.clear();
    definition.lifecycle.clear();
    // Calibration cases qualify assessors; they don't change what a verdict answers.
    definition.calibration = None;
    // Examples calibrate assessors; adding one doesn't change what a verdict answers.
    for criterion in &mut definition.criteria {
        criterion.examples.clear();
        // Checks triage for cheap assessors; they never pass a criterion.
        criterion.checks.clear();
    }
    let body = serde_json::to_vec(&definition).expect("rubric serializes");
    Sha256::digest(body)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Whether a rubric versions its criteria one by one: every criterion has a `revision`
/// (D01M92BWVFY8EDK7BBMXPY80K1G). Its verdicts then record the revision they answered, rewording a
/// criterion keeps them, a new revision makes only that criterion due, and a renamed criterion
/// names what it `replaces`.
pub fn revisioned(r: &Rubric) -> bool {
    !r.criteria.is_empty() && r.criteria.iter().all(|c| c.revision.is_some())
}

/// The name a criterion was first given: the oldest name it replaces, else its own.
pub fn identity(c: &Criterion) -> &str {
    c.replaces.last().unwrap_or(&c.name)
}
