//! Voice facts for the root `portal` record: whether the portal adopted a rebellion charter, how
//! its cases were answered, and which rules are contested (docs/design/root-findings.md §2,
//! D01M8Z2FXGPT86NTKBEAVKGYMW1). `meta-voice` scores them.

use seikika_model::rebellion::{self, Review, Stance};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Seconds since the Unix epoch, the clock the rebellion journal keeps.
pub(crate) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The charter's state (`adopted`, `empty`, `missing` or `invalid: …`) and the assignments that
/// name no steward or appeal owner, or set no deadline.
fn charter(root: &std::path::Path) -> (String, Vec<String>) {
    if !root.join(rebellion::POLICY_FILE).exists() {
        return ("missing".to_owned(), vec![]);
    }
    let p = match rebellion::policy(root) {
        Ok(p) => p,
        Err(e) => return (format!("invalid: {e}"), vec![]),
    };
    let gaps = p
        .assignments
        .iter()
        .flat_map(|a| {
            let id = &a.binding.id;
            [
                a.stewards
                    .is_empty()
                    .then(|| format!("{id} names no steward")),
                a.appeal_owners
                    .is_empty()
                    .then(|| format!("{id} names no appeal owner")),
                a.acknowledge_within_seconds
                    .is_none()
                    .then(|| format!("{id} sets no time to acknowledge")),
                a.decide_within_seconds
                    .is_none()
                    .then(|| format!("{id} sets no time to decide")),
            ]
        })
        .flatten()
        .collect();
    let state = if p.assignments.is_empty() {
        "empty"
    } else {
        "adopted"
    };
    (state.to_owned(), gaps)
}

/// Open cases past their acknowledge or decide deadline at `now`.
fn overdue(cases: &[rebellion::Case], now: u64) -> Vec<String> {
    cases
        .iter()
        .filter(|c| {
            matches!(
                c.review,
                Review::Open | Review::Acknowledged | Review::Remanded
            )
        })
        .filter_map(|c| {
            if c.acknowledged_at.is_none() && c.acknowledge_by.is_some_and(|due| now >= due) {
                Some(format!("{} is not acknowledged", c.case_id))
            } else if c.decide_by.is_some_and(|due| now >= due) {
                Some(format!("{} is not decided", c.case_id))
            } else {
                None
            }
        })
        .collect()
}

/// Rules contested by waivers and upheld rejections, each with the share of its applicable
/// entities in `results`, and the largest share in percent.
fn contested(
    m: &seikika_model::Manifest,
    cases: &[rebellion::Case],
    results: Option<&Value>,
) -> (Vec<String>, u64) {
    // One count per (rule, entity): a lapsed waiver no longer contests, and an entity both
    // waived and rejected counts once.
    let mut seen: BTreeSet<(String, String, String)> = BTreeSet::new();
    for w in m.waivers.iter().filter(|w| w.lapsed.is_none()) {
        seen.insert((w.scorecard.clone(), w.rule.clone(), w.entity.clone()));
    }
    for c in cases {
        let b = &c.assignment;
        if !b.rule.is_empty()
            && c.stance == Stance::Rejected
            && matches!(c.review, Review::Upheld | Review::Affirmed)
        {
            seen.insert((b.scorecard.clone(), b.rule.clone(), b.scope.clone()));
        }
    }
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for (card, rule, _) in seen {
        *counts.entry((card, rule)).or_default() += 1;
    }
    let applicable = |card: &str| -> Option<usize> {
        let rows = results?["results"][card].as_object()?;
        Some(rows.values().filter(|r| r["level"] != "skipped").count())
    };
    let mut max_percent = 0u64;
    let lines = counts
        .into_iter()
        .map(
            |((card, rule), n)| match applicable(&card).filter(|a| *a > 0) {
                Some(a) => {
                    let p = (n * 100 / a) as u64;
                    max_percent = max_percent.max(p);
                    format!("{card}/{rule}: {n} of {a} entities waived or rejected ({p}%)")
                }
                None => {
                    format!("{card}/{rule}: {n} waived or rejected, applicable entities unknown")
                }
            },
        )
        .collect();
    (lines, max_percent)
}

/// The voice fields for the portal at `local.root`, as of `now` (Unix seconds). `results` are the
/// committed results, which give each rule's applicable entities.
pub(crate) fn facts(
    local: &crate::portal::Local,
    results: Option<&Value>,
    now: u64,
) -> Map<String, Value> {
    let (charter, mut gaps) = charter(&local.root);
    let cases = if charter == "adopted" {
        // An unreadable journal is a gap, not an empty record: no case can be shown answered.
        rebellion::list(&local.root, now).unwrap_or_else(|e| {
            gaps.push(format!("the case journal cannot be read: {e}"));
            vec![]
        })
    } else {
        vec![]
    };
    let (contested, max_percent) = contested(&local.manifest, &cases, results);
    let answered = cases
        .iter()
        .filter(|c| c.first_decided_at.is_some())
        .count();
    let mut out = Map::new();
    out.insert("charter".into(), json!(charter));
    out.insert("charterGaps".into(), json!(gaps));
    out.insert("cases".into(), json!(cases.len()));
    out.insert("answeredCases".into(), json!(answered));
    out.insert("overdueCases".into(), json!(overdue(&cases, now)));
    out.insert("contestedRules".into(), json!(contested));
    out.insert("maxContestedPercent".into(), json!(max_percent));
    out
}

#[cfg(test)]
mod tests {
    fn local(root: &std::path::Path, waivers: &str) -> crate::portal::Local {
        let manifest = serde_norway::from_str(&format!(
            "apiVersion: seikika.com/v1alpha1\nportal: {{name: demo, owner: group:a, seikika: \"0.1\"}}\nwaivers: {waivers}\n"
        ))
        .unwrap();
        crate::portal::Local {
            root: root.to_owned(),
            manifest,
            derived: Default::default(),
            fixture_records: Default::default(),
            packages: Vec::new(),
            card_files: Default::default(),
        }
    }

    #[test]
    fn a_missing_or_incomplete_charter_and_contested_rules_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let f = super::facts(&local(dir.path(), "[]"), None, 0);
        assert_eq!(f["charter"], "missing");
        std::fs::write(
            dir.path().join("rebellion-policy.json"),
            r#"{"adopter":"a","assignments":[{"id":"x","issuer":"i","standard":"s","revision":"r",
                "scope":"repository:a","scorecard":"ready","rule":"tested","stewards":["group:a"]}]}"#,
        )
        .unwrap();
        let waiver = "[{entity: 'thing:a', scorecard: ready, rule: tested, decision: D1, reason: r, expires: 2099-01-01}]";
        let results = serde_json::json!({"results": {"ready": {
            "thing:a": {"level": "none"}, "thing:b": {"level": "bronze"},
            "thing:c": {"level": "bronze"}, "thing:d": {"level": "skipped"}}}});
        let f = super::facts(&local(dir.path(), waiver), Some(&results), 0);
        assert_eq!(f["charter"], "adopted");
        assert_eq!(
            f["charterGaps"],
            serde_json::json!([
                "x names no appeal owner",
                "x sets no time to acknowledge",
                "x sets no time to decide"
            ])
        );
        assert_eq!(
            f["contestedRules"],
            serde_json::json!(["ready/tested: 1 of 3 entities waived or rejected (33%)"])
        );
        assert_eq!(f["maxContestedPercent"], 33);
    }
}
