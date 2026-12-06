//! What moves one entity up a level on one scorecard, computed once for every reader.
//!
//! The report UI, the REST view and the MCP `entity_view` tool all show the same next step, so the
//! rule lives here rather than in each client.

use seikika_model::manifest::Scorecard;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Outcomes that count towards a level.
fn passing(outcome: &str) -> bool {
    outcome == "pass" || outcome == "waived"
}

/// A check that was not run (`unknown`) or does not apply (`skipped`) is not a failure.
fn failing(outcome: &str) -> bool {
    !passing(outcome) && outcome != "skipped" && outcome != "unknown"
}

/// The position of a rule's level on the scorecard's ladder, if the ladder names it.
fn rank(sc: &Scorecard, rule: &str) -> Option<usize> {
    let level = &sc.rules.iter().find(|r| r.name == rule)?.level;
    sc.levels.iter().position(|l| l == level)
}

/// Rules at or below `cap` on the ladder whose outcome matches `keep`, sorted by name.
fn at_or_below(
    sc: &Scorecard,
    outcomes: &BTreeMap<String, String>,
    cap: Option<usize>,
    keep: fn(&str) -> bool,
) -> Vec<String> {
    let Some(cap) = cap else { return Vec::new() };
    outcomes
        .iter()
        .filter(|(rule, outcome)| keep(outcome) && rank(sc, rule).is_some_and(|r| r <= cap))
        .map(|(rule, _)| rule.clone())
        .collect()
}

/// Checks at or below the held level that did not run: the level holds only if they pass.
pub fn provisional(
    sc: &Scorecard,
    level: &str,
    outcomes: &BTreeMap<String, String>,
) -> Vec<String> {
    let held = sc.levels.iter().position(|l| l == level);
    at_or_below(sc, outcomes, held, |o| o == "unknown")
}

/// The level after `level`, or the first level for an entity that holds none.
fn next_level<'a>(sc: &'a Scorecard, level: &str) -> Option<&'a String> {
    if level == "none" {
        return sc.levels.first();
    }
    let i = sc.levels.iter().position(|l| l == level)?;
    sc.levels.get(i + 1)
}

/// The next step on one scorecard.
///
/// `state` is `unrun` (the held level rests on checks that did not run), `top`, `blocked` (the
/// failing rules that stand between the entity and `level`), or `none` (no step to show, such as
/// a skipped scorecard).
pub fn next_step(sc: &Scorecard, level: &str, outcomes: &BTreeMap<String, String>) -> Value {
    let unsure = provisional(sc, level, outcomes);
    if !unsure.is_empty() {
        return json!({"state": "unrun", "rules": unsure});
    }
    if level != "none" && sc.levels.last().is_some_and(|l| l == level) {
        return json!({"state": "top"});
    }
    let Some(next) = next_level(sc, level) else {
        return json!({"state": "none"});
    };
    let cap = sc.levels.iter().position(|l| l == next);
    let need = at_or_below(sc, outcomes, cap, failing);
    if need.is_empty() {
        return json!({"state": "none"});
    }
    json!({"state": "blocked", "level": next, "rules": need})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> Scorecard {
        serde_json::from_value(json!({
            "name": "health", "kind": "Repository", "owner": "group:platform",
            "levels": ["bronze", "silver", "gold"],
            "rules": [
                {"name": "readme", "level": "bronze", "check": "true"},
                {"name": "owner", "level": "bronze", "check": "true"},
                {"name": "ci", "level": "silver", "check": "true"},
                {"name": "sbom", "level": "gold", "check": "true"}
            ]
        }))
        .unwrap()
    }

    fn outcomes(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(r, o)| ((*r).into(), (*o).into()))
            .collect()
    }

    #[test]
    fn blocked_lists_failing_rules_up_to_the_next_level() {
        let o = outcomes(&[
            ("readme", "pass"),
            ("owner", "pass"),
            ("ci", "fail"),
            ("sbom", "fail"),
        ]);
        assert_eq!(
            next_step(&card(), "bronze", &o),
            json!({"state": "blocked", "level": "silver", "rules": ["ci"]})
        );
    }

    #[test]
    fn none_targets_the_first_level() {
        let o = outcomes(&[("readme", "fail"), ("owner", "pass"), ("ci", "fail")]);
        assert_eq!(
            next_step(&card(), "none", &o),
            json!({"state": "blocked", "level": "bronze", "rules": ["readme"]})
        );
    }

    #[test]
    fn unrun_checks_at_the_held_level_come_first() {
        let o = outcomes(&[("readme", "unknown"), ("owner", "pass"), ("ci", "fail")]);
        assert_eq!(
            next_step(&card(), "bronze", &o),
            json!({"state": "unrun", "rules": ["readme"]})
        );
        assert_eq!(provisional(&card(), "bronze", &o), ["readme"]);
    }

    #[test]
    fn top_and_skipped() {
        let o = outcomes(&[]);
        assert_eq!(next_step(&card(), "gold", &o), json!({"state": "top"}));
        assert_eq!(next_step(&card(), "skipped", &o), json!({"state": "none"}));
    }

    #[test]
    fn waived_and_skipped_rules_do_not_block() {
        let o = outcomes(&[("readme", "waived"), ("owner", "skipped"), ("ci", "fail")]);
        assert_eq!(next_step(&card(), "none", &o), json!({"state": "none"}));
    }
}
