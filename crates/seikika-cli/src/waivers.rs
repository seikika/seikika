//! `waiver` records for `seikika describe portal`: each accepted failure with its exit, and
//! whether the committed results still need it (D01M8Z2FXGPT86NTKBEAVKGYMW1).

use seikika_model::manifest::Waiver;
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

/// The committed outcome of the rule `w` waives. When the committed results score this portal's
/// waivers but not this one, they were recorded before it. A pass there, or no row for the entity,
/// says nothing about the failure it was written for, so it is `unrecorded` until the results are
/// updated (#843). A waiver card whose baseline leaves out passing rows would look the same every
/// time, so the package keeps its floor below the top level.
fn waived_outcome(results: &Value, portal: &str, w: &Waiver) -> Option<&'static str> {
    let found = outcome(results, &w.scorecard, &w.entity, &w.rule);
    let ids = || {
        let cards = results["results"].as_object().into_iter().flatten();
        cards.flat_map(|(_, rows)| rows.as_object().into_iter().flatten().map(|(id, _)| id))
    };
    let prefix = format!("waiver:{portal}/");
    let predates =
        ids().any(|id| id.starts_with(&prefix)) && !ids().any(|id| *id == id_of(portal, w));
    if predates && matches!(found, None | Some("pass")) {
        return Some("unrecorded");
    }
    found
}

fn id_of(portal: &str, w: &Waiver) -> String {
    format!("waiver:{portal}/{}/{}/{}", w.scorecard, w.rule, w.entity)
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
            let found = results.and_then(|r| waived_outcome(r, portal, w));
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
            ("waiver".to_owned(), id_of(portal, w), data)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pass recorded before the waiver says nothing about the failure it was written for (#843).
    #[test]
    fn a_pass_from_before_the_waiver_does_not_make_it_unneeded() {
        let waiver: Waiver = serde_json::from_value(json!({
            "entity": "thing:b", "scorecard": "quality", "rule": "tested",
            "decision": "D01M8Z2FXGPT86NTKBEAVKGYMW1", "reason": "Accepted.", "expires": "2099-12-31"
        }))
        .unwrap();
        let results = |row: Value, waivers: Value| {
            let quality = if row.is_null() {
                json!({})
            } else {
                json!({"thing:b": row})
            };
            json!({"results": {"quality": quality, "meta-waiver": waivers}})
        };
        let (pass, fail) = (json!({"level": "gold"}), json!({"failing": {"tested": 1}}));
        let own = json!({"waiver:demo/quality/tested/thing:b": {"level": "gold"}});
        let other = json!({"waiver:demo/quality/tested/thing:a": {"level": "gold"}});
        let elsewhere = json!({"waiver:child/quality/tested/thing:a": {"level": "gold"}});
        for (row, waivers, expected) in [
            (&pass, &own, Some("pass")),
            (&pass, &other, Some("unrecorded")),
            (&fail, &other, Some("fail")),
            (&Value::Null, &other, Some("unrecorded")),
            (&Value::Null, &own, None),
            // Nothing shows that these results score this portal's waivers at all.
            (&pass, &elsewhere, Some("pass")),
            (&pass, &json!({}), Some("pass")),
        ] {
            let found = waived_outcome(&results(row.clone(), waivers.clone()), "demo", &waiver);
            assert_eq!(found, expected, "{row} {waivers}");
        }
    }
}
