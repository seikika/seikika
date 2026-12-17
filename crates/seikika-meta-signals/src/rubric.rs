//! Rubric signals: criteria that are not one question, criteria a check could decide, and
//! criteria every current assessment passes.

use crate::Record;
use seikika_model::Manifest;
use seikika_model::manifest::Rubric;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

/// A criterion is one answerable question: exactly one question mark, at the end, so an assessor
/// gives one verdict to one ask (docs/design/meta-standards.md B3).
pub(crate) fn one_question(question: &str) -> bool {
    let q = question.trim();
    q.ends_with('?') && q.matches('?').count() == 1
}

/// The portal's assessment files: `assessments/` and each `portal.assessmentDirectories` entry,
/// each read once.
fn assessment_files(root: &Path, m: &Manifest) -> Result<Vec<Value>, String> {
    let mut seen = std::collections::BTreeSet::new();
    let dirs = std::iter::once("assessments")
        .chain(m.portal.assessment_directories.values().map(String::as_str));
    let mut out = Vec::new();
    for dir in dirs {
        for rel in seikika_connect::files::walk(&root.join(dir)) {
            if !(rel.ends_with(".yaml") || rel.ends_with(".yml") || rel.ends_with(".json")) {
                continue;
            }
            let path = root.join(dir).join(&rel);
            if seen.insert(path.canonicalize().unwrap_or_else(|_| path.clone()))
                && let Ok(text) = std::fs::read_to_string(&path)
                && let Ok(doc) = serde_norway::from_str::<Value>(&text)
            {
                out.push(doc);
            }
        }
    }
    let local: std::collections::BTreeSet<_> = out
        .iter()
        .map(seikika_connect::assessment::external_id)
        .collect();
    let reviews = seikika_connect::assessment::package::reviews(m)?;
    out.extend(
        reviews
            .into_iter()
            .map(|review| review.document)
            .filter(|doc| !local.contains(&seikika_connect::assessment::external_id(doc))),
    );
    Ok(out)
}

/// Valid assessments on the current version of their rubric. A subject more than one file claims
/// is left out, as the core leaves it out.
pub(crate) fn current_assessments(root: &Path, m: &Manifest) -> Result<Vec<Value>, String> {
    let hashes: BTreeMap<_, _> = m
        .rubrics
        .iter()
        .map(|r| {
            let hash = seikika_connect::assessment::rubric_hash(r);
            (r.name.as_str(), (hash, r.require_rubric_hash))
        })
        .collect();
    let mut subjects = BTreeMap::new();
    for doc in assessment_files(root, m)? {
        let valid = seikika_connect::assessment::problems(m, &doc).is_empty();
        let key = seikika_connect::assessment::external_id(&doc);
        let current = hashes
            .get(doc["rubric"].as_str().unwrap_or_default())
            .is_some_and(|(expected, required)| {
                doc["rubricHash"]
                    .as_str()
                    .map_or(!required, |hash| expected == hash)
            });
        subjects
            .entry(key)
            .and_modify(|value| *value = None)
            .or_insert(valid.then_some((doc, current)));
    }
    Ok(subjects
        .into_values()
        .flatten()
        .filter_map(|(doc, current)| current.then_some(doc))
        .collect())
}

/// Criteria every verdict passed, once three or more current assessments used the rubric: a
/// criterion that never fails may not discriminate.
pub(crate) fn always_pass<'a>(r: &'a Rubric, docs: &[Value]) -> Vec<&'a String> {
    let used: Vec<&Value> = docs
        .iter()
        .filter(|d| d["rubric"] == r.name.as_str())
        .collect();
    if used.len() < 3 {
        return Vec::new();
    }
    let passes = |c: &str| {
        used.iter()
            .flat_map(|d| d["verdicts"].as_array().into_iter().flatten())
            .filter(|v| v["criterion"] == c)
            .all(|v| v["verdict"] == "pass")
    };
    r.criteria
        .iter()
        .map(|c| &c.name)
        .filter(|c| passes(c))
        .collect()
}

/// One `rubric` record per rubric of `m`.
pub(crate) fn records(
    root: &Path,
    m: &Manifest,
    review_hash: Option<&str>,
) -> Result<Vec<Record>, String> {
    let docs = current_assessments(root, m)?;
    let portal = m.portal.name.as_str();
    Ok(m.rubrics
        .iter()
        .map(|r| {
            let fields: Vec<String> = m
                .kinds
                .iter()
                .find(|k| k.name == r.kind)
                .map(|k| k.fields.keys().cloned().collect())
                .unwrap_or_default();
            let (deterministic, hints) = crate::determinism::candidates(&r.criteria, &fields);
            Record {
                kind: "rubric",
                external_id: format!("rubric:{portal}/{}", r.name),
                data: json!({
                    "portal": portal, "name": r.name,
                    "alwaysPass": always_pass(r, &docs),
                    "notOneQuestion": r.criteria.iter().filter(|c| !one_question(&c.question))
                        .map(|c| &c.name).collect::<Vec<_>>(),
                    // Criteria a rule or tool could decide instead of an agent, and signals a
                    // judgement word demoted to a hint (D01M8Y571ZWW2ETYM027VJ8N5AX).
                    "deterministicCandidates": deterministic,
                    "determinismHints": hints,
                    "reviewRubricHash": review_hash,
                }),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_criterion_is_one_question() {
        assert!(one_question("Does the rule measure its intent?"));
        assert!(!one_question("Is it cited? Is it fair?"));
        assert!(!one_question("Describe how well it measures its intent."));
        assert!(one_question("  Is it cited?  "));
    }

    fn rubric() -> Rubric {
        serde_json::from_value(json!({"name": "q", "kind": "Scorecard",
            "criteria": [{"name": "a", "question": "Is it sound?"},
                         {"name": "b", "question": "Is it fair?"}]}))
        .expect("rubric")
    }

    fn doc(b: &str) -> Value {
        json!({"rubric": "q", "verdicts": [{"criterion": "a", "verdict": "pass"},
                                           {"criterion": "b", "verdict": b}]})
    }

    #[test]
    fn a_criterion_every_assessment_passes_is_listed_after_three() {
        let r = rubric();
        assert!(always_pass(&r, &[doc("pass"), doc("pass")]).is_empty());
        assert_eq!(
            always_pass(&r, &[doc("pass"), doc("fail"), doc("pass")]),
            ["a"]
        );
        assert_eq!(
            always_pass(&r, &[doc("pass"), doc("pass"), doc("pass")]),
            ["a", "b"]
        );
    }
}
