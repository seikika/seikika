//! `waiver` records for `seikika describe portal`: each accepted failure with its exit, and
//! whether the committed results still need it (D01M8Z2FXGPT86NTKBEAVKGYMW1).

use serde_json::{Value, json};

/// The day a decision file records in its `decided:` front matter (`YYYY-MM-DD`).
fn decided(root: &std::path::Path, id: &str) -> Option<String> {
    let text = std::fs::read_to_string(root.join(format!("../docs/decisions/{id}.md"))).ok()?;
    text.lines()
        .find_map(|line| line.strip_prefix("decided:"))
        .map(|v| v.trim().chars().take(10).collect())
}

/// The committed outcome of `card/rule` on `entity`: `waived`, `fail`, `unknown` or `pass`.
pub(crate) fn outcome(
    results: &Value,
    card: &str,
    entity: &str,
    rule: &str,
) -> Option<&'static str> {
    let row = results["results"][card].get(entity)?;
    let listed = |key: &str| row[key].as_array().into_iter().flatten().any(|v| v == rule);
    Some(if listed("waived") {
        "waived"
    } else if row["failing"].get(rule).is_some() {
        "fail"
    } else if listed("unknown") || row["level"] == "skipped" {
        "unknown"
    } else {
        "pass"
    })
}

/// One `waiver` record per waiver in the manifest. `results` are the committed results, when
/// `describe portal --results` was given.
pub(crate) fn records(
    local: &crate::portal::Local,
    results: Option<&Value>,
    today: &str,
) -> Vec<(String, String, Value)> {
    let m = &local.manifest;
    let portal = &m.portal.name;
    let day = crate::model::day_number;
    m.waivers
        .iter()
        .map(|w| {
            let decided = decided(&local.root, &w.decision);
            let expires = w.expires.as_deref();
            let span = expires.and_then(day).zip(decided.as_deref().and_then(day));
            let found = results.and_then(|r| outcome(r, &w.scorecard, &w.entity, &w.rule));
            let mitigations_pass = results.map(|r| {
                !w.mitigations.is_empty()
                    && w.mitigations.iter().all(|m| {
                        m.split_once('/').is_some_and(|(card, rule)| {
                            outcome(r, card, &w.entity, rule) == Some("pass")
                        })
                    })
            });
            let data = json!({
                "portal": portal, "entity": w.entity, "scorecard": w.scorecard, "rule": w.rule,
                "decision": w.decision, "decided": decided,
                "category": w.category.as_deref().unwrap_or("waiver"),
                "expires": expires,
                "daysLeft": expires.and_then(day).zip(day(today)).map(|(e, t)| e - t),
                "days": span.map(|(e, d)| e - d),
                "lapsed": w.lapsed,
                "pinned": w.until.len(),
                "mitigations": w.mitigations,
                "mitigationsPass": mitigations_pass,
                "outcome": found,
                "hash": crate::model::hash(w),
            });
            (
                "waiver".to_owned(),
                format!("waiver:{portal}/{}/{}/{}", w.scorecard, w.rule, w.entity),
                data,
            )
        })
        .collect()
}
