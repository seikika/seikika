//! Findings: the fail and unsure verdicts of assessments, as records with stable ids
//! (D01M92BWVJ8GY2QDM4CWQ0H5RMR, docs/design/assessment-trust.md §5).
//!
//! A finding is open while the latest assessment of its subject against its rubric fails or is
//! unsure of its criterion. Its id names the rubric, the subject and the criterion's identity, the
//! first name it had, so rewording or renaming the criterion and re-assessing the subject keep it.
//! It closes when a fresh assessment passes the criterion, or when what it was about goes away: the
//! criterion is removed from the rubric or the subject from the portal. [`closures`] tells those
//! apart from a finding that vanished because its assessment was edited or deleted.

use crate::assessment::{external_id, identity};
use seikika_model::manifest::Rubric;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// `finding:<rubric>/<entity>#<criterion>`, with `/<part>` for a verdict about named parts. The
/// criterion is named by its identity under `r`, so the id survives a rename that `replaces` it.
pub fn finding_id(r: Option<&Rubric>, doc: &Value, criterion: &str, part: Option<&str>) -> String {
    let named = r
        .and_then(|r| r.criteria.iter().find(|c| c.name == criterion))
        .map_or(criterion, identity);
    format!(
        "finding:{}/{}#{}",
        doc["rubric"].as_str().unwrap_or_default(),
        doc["entity"].as_str().unwrap_or_default(),
        key(named, part)
    )
}

/// What a finding is about within its assessment: the criterion's identity, then `/<part>`.
fn key(identity: &str, part: Option<&str>) -> String {
    match part {
        Some(p) => format!("{identity}/{p}"),
        None => identity.to_owned(),
    }
}

/// The date part of an ISO 8601 date or date-time, for comparing `since` with `at`.
fn day(v: &Value) -> Option<&str> {
    v.as_str().and_then(|s| s.get(..10))
}

/// The findings an assessment raises, as `(id, record)`: one per fail or unsure verdict, or one per
/// part a verdict names. `doc` is the assessment with verdicts named as `r` names its criteria now
/// ([`crate::assessment::canonical`]); `due` lists the criteria `r` asks to answer again, whose
/// findings are carried until they are.
pub fn findings(
    r: Option<&Rubric>,
    doc: &Value,
    due: &[String],
    path: Option<&str>,
) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for v in doc["verdicts"].as_array().into_iter().flatten() {
        let (Some(criterion), Some(verdict)) = (v["criterion"].as_str(), v["verdict"].as_str())
        else {
            continue;
        };
        if verdict == "pass" {
            continue;
        }
        let parts: Vec<Option<&str>> = match v["parts"].as_array() {
            Some(parts) if !parts.is_empty() => parts.iter().map(Value::as_str).collect(),
            _ => vec![None],
        };
        for part in parts {
            let id = finding_id(r, doc, criterion, part);
            let key = id.rsplit_once('#').map_or("", |(_, k)| k).to_owned();
            let since = v
                .get("since")
                .filter(|s| s.is_string())
                .unwrap_or(&doc["at"]);
            let quotes = v["quotes"].as_array().map_or(0, Vec::len);
            out.push((
                id,
                json!({
                    "rubric": doc["rubric"], "subject": doc["entity"], "key": key,
                    "criterion": criterion,
                    "part": part, "verdict": verdict, "reason": v["reason"],
                    "suggestion": v.get("suggestion").cloned().unwrap_or(Value::Null),
                    "quotes": quotes, "since": since, "at": doc["at"],
                    "assessor": doc["assessor"]["name"], "assessment": external_id(doc),
                    "subjectHash": doc["subjectHash"], "due": due.iter().any(|d| d == criterion),
                    "path": path,
                }),
            ));
        }
    }
    out
}

/// Problems with the findings an assessment records: a `since` on a passing verdict, or one later
/// than the assessment's `at`.
pub fn problems(doc: &Value) -> Vec<String> {
    let at = day(&doc["at"]);
    let mut out = Vec::new();
    for v in doc["verdicts"].as_array().into_iter().flatten() {
        let Some(since) = day(&v["since"]) else {
            continue;
        };
        let name = v["criterion"].as_str().unwrap_or_default();
        if v["verdict"] == "pass" {
            out.push(format!(
                "{name} passes, so it raises no finding to date with `since`; remove it"
            ));
        } else if at.is_some_and(|at| since > at) {
            out.push(format!(
                "{name}: `since` {since} is after the assessment's `at`"
            ));
        }
    }
    out
}

/// The `since` each open finding of `previous` carries forward, keyed by criterion: the
/// assessment's own `since` for the criterion, else its `at`. A brief writes them into the
/// template, so a re-assessment that still fails a criterion keeps the day it was first raised.
pub fn carried(previous: &Value) -> BTreeMap<String, String> {
    previous["verdicts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["verdict"] == "fail" || v["verdict"] == "unsure")
        .filter_map(|v| {
            let since = day(&v["since"]).or_else(|| day(&previous["at"]))?;
            Some((v["criterion"].as_str()?.to_owned(), since.to_owned()))
        })
        .collect()
}

/// How a finding open at the base closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closure {
    /// A later assessment passed the criterion (or no longer names the part).
    Passed,
    /// The rubric no longer has the criterion, or the rubric is gone.
    Retired,
    /// The subject is no longer in the portal.
    SubjectRemoved,
    /// The verdict turned to pass in an assessment with the same `at` and subject version: an
    /// edit, not a fresh pass.
    Edited,
    /// The assessment is gone while its subject and criterion remain.
    Deleted,
}

impl Closure {
    /// The name `seikika assess findings` prints.
    pub fn name(self) -> &'static str {
        match self {
            Closure::Passed => "passed",
            Closure::Retired => "retired",
            Closure::SubjectRemoved => "subject-removed",
            Closure::Edited => "edited",
            Closure::Deleted => "deleted",
        }
    }

    /// Whether this is an allowed way for a finding to close: by a fresh pass, or because what it
    /// was about is gone. An edit or a deletion closes it without anyone judging it again.
    pub fn allowed(self) -> bool {
        !matches!(self, Closure::Edited | Closure::Deleted)
    }
}

/// How each finding of `before` that is not open `now` closed. `before` maps finding ids to their
/// records at the base; `assessments` are the current assessment documents, named as their
/// rubrics name criteria now; `rubric` looks up a current rubric and `subject_exists` an entity.
pub fn closures(
    before: &BTreeMap<String, Value>,
    now: &BTreeMap<String, Value>,
    assessments: &BTreeMap<String, Value>,
    rubric: &dyn Fn(&str) -> Option<Rubric>,
    subject_exists: &dyn Fn(&str) -> bool,
) -> Vec<(String, Closure)> {
    let mut out = Vec::new();
    for (id, f) in before.iter().filter(|(id, _)| !now.contains_key(*id)) {
        let text = |k: &str| f[k].as_str().unwrap_or_default();
        // The criterion's identity: the key before any `/<part>`.
        let first = text("key").split('/').next().unwrap_or_default();
        let kept =
            rubric(text("rubric")).is_some_and(|r| r.criteria.iter().any(|c| identity(c) == first));
        let closure = if !subject_exists(text("subject")) {
            Closure::SubjectRemoved
        } else if !kept {
            Closure::Retired
        } else {
            match assessments.get(text("assessment")) {
                None => Closure::Deleted,
                // A fresh pass has a new `at`, or reads a new version of a subject fixed since.
                Some(doc) if doc["at"] == f["at"] && doc["subjectHash"] == f["subjectHash"] => {
                    Closure::Edited
                }
                Some(_) => Closure::Passed,
            }
        };
        out.push((id.clone(), closure));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rubric(v: Value) -> Rubric {
        serde_json::from_value(v).expect("rubric")
    }

    fn reviewed() -> Rubric {
        rubric(json!({"name": "r", "kind": "Thing", "criteria": [
            {"name": "reader-fit", "replaces": ["audience-fit"], "revision": 2, "question": "Fits?"},
            {"name": "rules-hold", "revision": 1, "question": "Do the rules hold?"}]}))
    }

    fn doc(at: &str, verdicts: Value) -> Value {
        json!({"rubric": "r", "entity": "thing:a", "subjectHash": "h", "at": at,
               "assessor": {"name": "agent"}, "verdicts": verdicts})
    }

    #[test]
    fn a_finding_keeps_its_id_through_a_rename_and_splits_by_part() {
        let r = reviewed();
        let d = doc(
            "2026-12-01",
            json!([
                {"criterion": "reader-fit", "verdict": "fail", "reason": "x", "since": "2026-11-02"},
                {"criterion": "rules-hold", "verdict": "unsure", "reason": "y", "parts": ["one", "two"]},
            ]),
        );
        let found = findings(Some(&r), &d, &["reader-fit".into()], Some("a.yaml"));
        let ids: Vec<_> = found.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "finding:r/thing:a#audience-fit",
                "finding:r/thing:a#rules-hold/one",
                "finding:r/thing:a#rules-hold/two"
            ]
        );
        assert_eq!(found[0].1["since"], "2026-11-02");
        assert_eq!(found[0].1["due"], true);
        assert_eq!(found[1].1["since"], "2026-12-01");
        assert_eq!(found[1].1["part"], "one");
        assert_eq!(found[1].1["assessment"], "assessment:r/thing:a");
    }

    #[test]
    fn since_belongs_to_open_findings_and_comes_before_the_assessment() {
        let d = doc(
            "2026-12-01",
            json!([
                {"criterion": "reader-fit", "verdict": "pass", "reason": "x", "since": "2026-11-02"},
                {"criterion": "rules-hold", "verdict": "fail", "reason": "y", "since": "2026-12-03"},
            ]),
        );
        assert_eq!(problems(&d).len(), 2);
        assert_eq!(
            carried(&d),
            BTreeMap::from([("rules-hold".to_owned(), "2026-12-03".to_owned())])
        );
    }

    #[test]
    fn only_a_fresh_pass_or_a_vanished_subject_or_criterion_closes_a_finding() {
        let r = reviewed();
        let base = doc(
            "2026-11-01",
            json!([{"criterion": "reader-fit", "verdict": "fail", "reason": "x"},
                   {"criterion": "rules-hold", "verdict": "fail", "reason": "y"}]),
        );
        let before: BTreeMap<_, _> = findings(Some(&r), &base, &[], None).into_iter().collect();
        let close = |now_doc: Option<Value>, r: Option<Rubric>, exists: bool| {
            let assessments: BTreeMap<_, _> = now_doc
                .iter()
                .map(|d| (external_id(d), d.clone()))
                .collect();
            let now: BTreeMap<_, _> = now_doc
                .iter()
                .flat_map(|d| findings(r.as_ref(), d, &[], None))
                .collect();
            let lookup = |_: &str| r.clone();
            closures(&before, &now, &assessments, &lookup, &|_| exists)
                .into_iter()
                .map(|(id, c)| (id.rsplit('#').next().unwrap().to_owned(), c.name()))
                .collect::<Vec<_>>()
        };
        let passing = json!([{"criterion": "reader-fit", "verdict": "pass", "reason": "x"},
                             {"criterion": "rules-hold", "verdict": "fail", "reason": "y"}]);
        // Re-assessed later: a fresh pass. The still-failing finding stays open.
        assert_eq!(
            close(
                Some(doc("2026-12-01", passing.clone())),
                Some(r.clone()),
                true
            ),
            [("audience-fit".to_owned(), "passed")]
        );
        // Re-assessed the same day after the subject changed: a fresh pass.
        let mut fixed = doc("2026-11-01", passing.clone());
        fixed["subjectHash"] = json!("h2");
        assert_eq!(
            close(Some(fixed), Some(r.clone()), true),
            [("audience-fit".to_owned(), "passed")]
        );
        // The verdict flipped in place: not a fresh pass.
        assert_eq!(
            close(Some(doc("2026-11-01", passing)), Some(r.clone()), true),
            [("audience-fit".to_owned(), "edited")]
        );
        // The file is gone while the subject and criteria remain.
        let gone = close(None, Some(r.clone()), true);
        assert!(gone.iter().all(|(_, c)| *c == "deleted"), "{gone:?}");
        // The subject is gone, or the rubric dropped the criteria.
        assert!(
            close(None, Some(r), false)
                .iter()
                .all(|(_, c)| *c == "subject-removed")
        );
        let other = rubric(json!({"name": "r", "kind": "Thing", "criteria": [
            {"name": "new", "revision": 1, "question": "New?"}]}));
        assert!(
            close(None, Some(other), true)
                .iter()
                .all(|(_, c)| *c == "retired")
        );
        assert!(!Closure::Deleted.allowed() && Closure::Retired.allowed());
    }
}
