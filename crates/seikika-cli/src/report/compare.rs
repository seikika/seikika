//! Compare two ratchet results documents (docs/design/ratchets.md): which entities and rules got
//! worse, better or merely changed, with the new-entity floor and compact scorecards applied. Pure:
//! no files, no connectors; the gate in `ratchet.rs` and `--against` both use it.

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Give each regression whose evidence grew the keys `before` recorded for that rule.
pub(super) fn mark_known(regressions: &mut [Change], before: &Value) {
    for r in regressions
        .iter_mut()
        .filter(|r| r.whole_evidence && !r.by_identity)
    {
        let [rule] = r.rules.as_slice() else { continue };
        if let Some(keys) = before[&r.scorecard][&r.entity][rule].as_array() {
            r.known = Some(
                keys.iter()
                    .filter_map(|k| k.as_str().map(str::to_owned))
                    .collect(),
            );
        }
    }
}

/// How many rule outcomes in `results` are `unknown`.
pub(super) fn unknown_count(results: &Value) -> usize {
    results
        .as_object()
        .into_iter()
        .flatten()
        .flat_map(|(_, rows)| rows.as_object().into_iter().flatten())
        .map(|(_, row)| row["unknown"].as_array().map_or(0, Vec::len))
        .sum()
}

#[derive(Default)]
pub(super) struct Comparison {
    pub(super) regressions: Vec<Change>,
    pub(super) improvements: Vec<Change>,
    pub(super) other: Vec<Change>,
}

/// One difference from the baseline, on one entity of one scorecard. A regression also carries
/// its root cause (crate::causes): the rule's evidence and how to reproduce it, and for an
/// aggregate (a repository level) the constituent scorecards that fell and the entities that
/// made them fall.
#[derive(Debug, Clone, Default)]
pub(crate) struct Change {
    pub(crate) scorecard: String,
    pub(crate) entity: String,
    pub(crate) message: String,
    /// The rules this change is about (empty: every failing rule of the entity).
    pub(crate) rules: Vec<String>,
    /// What the rule found and how to see it with the tool alone.
    pub(crate) detail: Vec<String>,
    /// For an aggregate: the changes below it that caused it.
    pub(crate) causes: Vec<Change>,
    /// Show every evidence item, not the first few: the evidence grew, and the baseline keeps
    /// only counts, so the new item can be anywhere in the list.
    pub(crate) whole_evidence: bool,
    /// The keys of the rule's evidence in the baseline (crate::causes::evidence_key), when it
    /// recorded them: the detail then marks the new items instead of showing the whole list.
    pub(crate) known: Option<Vec<String>>,
    /// Whether `known` holds stable finding keys rather than normalized evidence hashes.
    pub(crate) by_identity: bool,
    /// Local decision IDs authorizing a hold of this exact regression.
    pub(crate) hold_cases: Vec<String>,
}

impl std::fmt::Display for Change {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} · {}: {}", self.scorecard, self.entity, self.message)
    }
}

impl Change {
    pub(super) fn to_json(&self, publish_case: &dyn Fn(&str) -> bool) -> Value {
        let mut v =
            json!({"scorecard": self.scorecard, "entity": self.entity, "message": self.message});
        if !self.hold_cases.is_empty() {
            let cases: Vec<_> = self
                .hold_cases
                .iter()
                .filter(|id| publish_case(id))
                .collect();
            v["holdCases"] = json!(cases);
            v["rules"] = json!(self.rules);
        }
        if !self.detail.is_empty() {
            v["detail"] = json!(self.detail);
        }
        if !self.causes.is_empty() {
            v["causes"] = Value::Array(
                self.causes
                    .iter()
                    .map(|cause| cause.to_json(publish_case))
                    .collect(),
            );
        }
        v
    }

    /// The change, then its detail and causes, indented under it.
    pub(crate) fn lines(&self, mark: &str, depth: usize) -> Vec<String> {
        let pad = "  ".repeat(depth);
        let head = if depth == 0 {
            format!("{mark} {self}")
        } else {
            format!("{pad}↳ {self}")
        };
        let mut out = vec![head];
        for d in &self.detail {
            out.push(format!("{pad}    {d}"));
        }
        for c in &self.causes {
            out.extend(c.lines(mark, depth + 1));
        }
        out
    }
}

/// Where a change is: a scorecard and an entity.
struct At<'a> {
    card: &'a str,
    id: &'a str,
}

impl At<'_> {
    fn say(&self, message: String) -> Change {
        Change {
            scorecard: self.card.to_owned(),
            entity: self.id.to_owned(),
            message,
            ..Change::default()
        }
    }

    /// A change about one rule.
    fn about(&self, rule: &str, message: String) -> Change {
        Change {
            rules: vec![rule.to_owned()],
            ..self.say(message)
        }
    }
}

/// Per scorecard: its levels, and the level new entities must reach (`ratchet.newEntitiesAtLeast`).
type NewPolicy = BTreeMap<String, (Vec<String>, String)>;

pub(super) fn new_policy(m: &seikika_model::Manifest) -> NewPolicy {
    m.scorecards
        .iter()
        .filter_map(|sc| {
            let min = sc.ratchet.as_ref()?.get("newEntitiesAtLeast")?.as_str()?;
            Some((sc.name.clone(), (sc.levels.clone(), min.to_owned())))
        })
        .collect()
}

/// Scorecards whose new-entity floor is their top level: every entity must pass every rule, so
/// the baseline records only those that don't. A file that is clean, new or not, adds nothing to
/// it, so adding clean files never makes the baseline stale.
pub(super) fn compact_cards(m: &seikika_model::Manifest) -> BTreeSet<String> {
    m.scorecards
        .iter()
        .filter(|sc| {
            let floor = sc
                .ratchet
                .as_ref()
                .and_then(|r| r["newEntitiesAtLeast"].as_str());
            floor.is_some() && floor == sc.levels.last().map(String::as_str)
        })
        .map(|sc| sc.name.clone())
        .collect()
}

/// An entity a scorecard skips (exempt or out of scope) and says nothing else about.
fn skipped_only(row: &Value) -> bool {
    row.as_object()
        .is_some_and(|o| o.len() == 1 && o.get("level").is_some_and(|l| l == "skipped"))
}

/// `results` without skipped-only entities (D01M94WTBR0D754M0GZ3H6W3AVV): the baseline never
/// stores them, and one written before that rule stores them without being stale.
pub(super) fn without_skipped(results: &Value) -> Value {
    let mut out = results.clone();
    for rows in out.as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
        if let Some(rows) = rows.as_object_mut() {
            rows.retain(|_, row| !skipped_only(row));
        }
    }
    out
}

/// The results as the baseline stores them: no skipped-only entities, and compact scorecards
/// keep only entities with a failing, unknown or waived rule.
pub(super) fn compacted(now: &Value, compact: &BTreeSet<String>) -> Value {
    let mut out = without_skipped(now);
    for card in compact {
        if let Some(rows) = out.get_mut(card).and_then(Value::as_object_mut) {
            rows.retain(|_, row| {
                row.get("failing").is_some()
                    || row.get("unknown").is_some()
                    || row.get("waived").is_some()
            });
        }
    }
    out
}

/// `none` is 0, then the scorecard's levels in order; `skipped` never falls short.
fn rank(levels: &[String], level: &str) -> Option<usize> {
    if level == "none" {
        return Some(0);
    }
    levels.iter().position(|l| l == level).map(|i| i + 1)
}

#[cfg(test)]
fn compare(before: &Value, after: &Value, policy: &NewPolicy) -> Comparison {
    compare_with(before, after, policy, &BTreeSet::new())
}

/// `compare`, where `compact` scorecards' baselines omit passing entities: an entity missing
/// from the baseline that passes now is no change, and one that fails is held to the floor.
pub(super) fn compare_with(
    before: &Value,
    after: &Value,
    policy: &NewPolicy,
    compact: &BTreeSet<String>,
) -> Comparison {
    let mut c = Comparison::default();
    let empty = Map::new();
    let cards: std::collections::BTreeSet<&String> = before
        .as_object()
        .unwrap_or(&empty)
        .keys()
        .chain(after.as_object().unwrap_or(&empty).keys())
        .collect();
    for card in cards {
        let (b, a) = (obj(&before[card]), obj(&after[card]));
        let is_compact = compact.contains(card.as_str());
        for (id, now) in &a {
            let at = At { card, id };
            // The baseline stores no skipped-only entity: one missing from it is no change.
            if !b.contains_key(id) && skipped_only(now) {
                continue;
            }
            if is_compact && !b.contains_key(id) {
                compact_regressions(&mut c, &at, now);
                continue;
            }
            match b.get(id) {
                // A scorecard new to the baseline baselines everything first (as Betterer's first
                // run does); the floor applies to entities that appear after that.
                None => new_entity(
                    &mut c,
                    &at,
                    now,
                    policy
                        .get(card.as_str())
                        .filter(|_| before.get(card).is_some()),
                ),
                Some(was) => compare_entity(&mut c, &at, was, now),
            }
        }
        for id in b.keys().filter(|id| !a.contains_key(*id)) {
            let at = At { card, id };
            if is_compact {
                // A tool reports only files with findings (SARIF without `artifacts`): gone means
                // its last finding was fixed, or the file was removed.
                c.improvements
                    .push(at.say("no longer reported (fixed, or the file is gone)".into()));
            } else {
                c.other.push(at.say("removed".into()));
            }
        }
    }
    c
}

/// A compact baseline omits clean entities. Each new failure can have its own
/// local hold. Unknown coverage independently prevents confirming the top-level floor.
fn compact_regressions(c: &mut Comparison, at: &At, now: &Value) {
    for rule in obj(&now["failing"]).keys() {
        c.regressions.push(Change {
            by_identity: now["findingKeys"][rule].is_array(),
            ..at.about(rule, format!("{rule} now fails (it was clean, or is new)"))
        });
    }
    let unknown = strings(&now["unknown"]);
    if !unknown.is_empty() {
        c.regressions.push(at.say(format!(
            "cannot confirm the new or previously clean entity meets the floor: unknown ({})",
            unknown.join(", ")
        )));
    }
}

fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect()
}

/// An entity the baseline doesn't have: a regression when it starts below the scorecard's floor.
fn new_entity(c: &mut Comparison, at: &At, now: &Value, floor: Option<&(Vec<String>, String)>) {
    let level = now["level"].as_str().unwrap_or("?");
    let short = floor.and_then(|(levels, min)| {
        let (have, need) = (rank(levels, level)?, rank(levels, min)?);
        (have < need).then_some(min)
    });
    match short {
        Some(min) => c
            .regressions
            .push(at.say(format!("new, at {level}; new entities must reach {min}"))),
        None => c.other.push(at.say(format!("new ({level})"))),
    }
}

/// One entity in both: rules that started failing or whose evidence grew are worse; unknown
/// outcomes on either side are reported but not compared.
fn compare_entity(c: &mut Comparison, at: &At, was: &Value, now: &Value) {
    if now["level"] == "skipped" && was["level"] != "skipped" {
        // Exempted or out of scope: not fixed, so neither better nor worse.
        c.other
            .push(at.say("now skipped (exempt or out of scope)".into()));
        return;
    }
    let (wf, nf) = (obj(&was["failing"]), obj(&now["failing"]));
    let (wu, nu) = (strings(&was["unknown"]), strings(&now["unknown"]));
    for rule in nu.iter().filter(|r| !wu.contains(r)) {
        c.other
            .push(at.say(format!("{rule} unknown now (its data is missing)")));
    }
    for (rule, n) in &nf {
        if wu.contains(rule) {
            c.other
                .push(at.about(rule, format!("{rule} known again: fails")));
        } else if let Some(m) = wf.get(rule) {
            let keys = (&was["findingKeys"][rule], &now["findingKeys"][rule]);
            match (keys.0.as_array(), keys.1.as_array()) {
                (Some(before), Some(after)) => identity_change(c, at, rule, before, after),
                _ => evidence_change(c, at, rule, m, n),
            }
        } else if was["level"] == "skipped" {
            c.other
                .push(at.about(rule, format!("no longer skipped; {rule} fails")));
        } else {
            c.regressions.push(Change {
                by_identity: now["findingKeys"][rule].is_array(),
                ..at.about(rule, format!("{rule} now fails"))
            });
        }
    }
    for rule in wf
        .keys()
        .filter(|r| !nf.contains_key(*r) && !nu.contains(r))
    {
        c.improvements.push(at.say(format!("{rule} now passes")));
    }
    if was["level"] != now["level"] && wf.keys().eq(nf.keys()) {
        c.other
            .push(at.say(format!("level {} → {}", was["level"], now["level"])));
    }
}

fn identity_change(c: &mut Comparison, at: &At, rule: &str, before: &[Value], after: &[Value]) {
    let added = super::findings::added(before, after);
    if added != 0 {
        c.regressions.push(Change {
            whole_evidence: true,
            known: Some(
                before
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect(),
            ),
            by_identity: true,
            ..at.about(rule, format!("{rule} has {added} new finding(s)"))
        });
    } else if after.len() < before.len() {
        let removed = before.len() - after.len();
        c.improvements
            .push(at.say(format!("{rule} removed {removed} finding(s)")));
    }
}

/// A rule failing on both sides: its evidence count may have grown (worse) or shrunk (better).
fn evidence_change(c: &mut Comparison, at: &At, rule: &str, was: &Value, now: &Value) {
    match (was.as_f64(), now.as_f64()) {
        (Some(m), Some(n)) if n > m => c.regressions.push(Change {
            whole_evidence: true,
            ..at.about(rule, format!("{rule} evidence grew {was} → {now}"))
        }),
        (Some(m), Some(n)) if n < m => c
            .improvements
            .push(at.about(rule, format!("{rule} evidence shrank {was} → {now}"))),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seikika_api::report::number;

    fn s(v: &[Change]) -> Vec<String> {
        v.iter().map(ToString::to_string).collect()
    }

    fn r(rows: Value) -> Value {
        json!({"card": rows})
    }

    #[test]
    fn lean_ratchet_cases_match_the_report() {
        let cases: Vec<(String, [bool; 5], bool)> =
            serde_json::from_str(include_str!("../../tests/ratchet.json")).unwrap();
        let states = [
            r(json!({"a":{"level":"gold"}})),
            r(json!({"a":{"level":"none","failing":{"docs":1}}})),
            r(json!({"a":{"level":"none","failing":{"docs":2}}})),
            r(json!({"a":{"level":"none","unknown":["docs"]}})),
            r(json!({"a":{"level":"skipped"}})),
        ];
        let policy = NewPolicy::new();
        let compact = BTreeSet::from(["card".to_owned()]);
        assert_eq!(cases.len(), states.len());
        for ((name, expected, floor), before) in cases.iter().zip(&states) {
            for (after, regresses) in states.iter().zip(expected) {
                let c = compare(before, after, &policy);
                assert_eq!(!c.regressions.is_empty(), *regresses, "{name} → {after}");
            }
            let c = compare_with(&r(json!({})), before, &policy, &compact);
            assert_eq!(!c.regressions.is_empty(), *floor, "compact → {name}");
        }
    }

    #[test]
    fn ratchet_flags_new_failures_and_growing_evidence() {
        let before =
            r(json!({"a": {"level": "bronze", "failing": {"docs": 3}}, "b": {"level": "gold"}}));
        let after = r(
            json!({"a": {"level": "bronze", "failing": {"docs": 4}}, "b": {"level": "silver", "failing": {"tests": null}}}),
        );
        let c = compare(&before, &after, &NewPolicy::new());
        assert_eq!(
            s(&c.regressions),
            [
                "card · a: docs evidence grew 3 → 4",
                "card · b: tests now fails"
            ]
        );
        // The baseline keeps counts, so a grown list's new item can be anywhere: show it whole.
        assert!(c.regressions[0].whole_evidence && !c.regressions[1].whole_evidence);
        assert!(c.improvements.is_empty());
    }

    #[test]
    fn new_entities_below_the_scorecards_floor_are_regressions() {
        let before = r(json!({"a": {"level": "gold"}}));
        let after = r(
            json!({"a": {"level": "gold"}, "b": {"level": "none", "failing": {"tested": null}}, "c": {"level": "bronze"}}),
        );
        let policy: NewPolicy = [(
            "card".to_owned(),
            (vec!["bronze".into(), "silver".into()], "bronze".into()),
        )]
        .into();
        let c = compare(&before, &after, &policy);
        assert_eq!(
            s(&c.regressions),
            ["card · b: new, at none; new entities must reach bronze"]
        );
        assert_eq!(s(&c.other), ["card · c: new (bronze)"]);
        assert!(
            compare(&before, &after, &NewPolicy::new())
                .regressions
                .is_empty()
        );
    }

    #[test]
    fn unknown_outcomes_are_neither_worse_nor_better() {
        let before =
            r(json!({"a": {"level": "none", "failing": {"lint": 2}}, "b": {"level": "gold"}}));
        let after = r(
            json!({"a": {"level": "none", "unknown": ["lint"]}, "b": {"level": "none", "unknown": ["lint"]}}),
        );
        let c = compare(&before, &after, &NewPolicy::new());
        assert!(
            c.regressions.is_empty() && c.improvements.is_empty(),
            "{:?} {:?}",
            c.regressions,
            c.improvements
        );
        assert_eq!(
            s(&c.other),
            [
                "card · a: lint unknown now (its data is missing)",
                "card · b: lint unknown now (its data is missing)",
                "card · b: level \"gold\" → \"none\""
            ]
        );
        assert_eq!(unknown_count(&after), 2);
        // and back: a rule known again that fails is reported, not counted as a regression
        let c = compare(&after, &before, &NewPolicy::new());
        assert!(c.regressions.is_empty());
        assert_eq!(c.other[0].to_string(), "card · a: lint known again: fails");
    }

    #[test]
    fn compact_scorecards_omit_clean_entities_and_still_catch_regressions() {
        let compact: BTreeSet<String> = ["card".to_owned()].into();
        let policy: NewPolicy =
            [("card".to_owned(), (vec!["clean".into()], "clean".into()))].into();
        let now = r(
            json!({"a": {"level": "none", "failing": {"no-matches": 2}}, "b": {"level": "clean"},
                           "c": {"level": "skipped"}}),
        );
        let stored = compacted(&now, &compact);
        assert_eq!(
            stored,
            r(json!({"a": {"level": "none", "failing": {"no-matches": 2}}}))
        );
        // Against that baseline: a new clean file is no change; a clean file that gains a match,
        // or a new file with one, is a regression; a fixed file is better; an exempted one is neither.
        let after = r(
            json!({"a": {"level": "clean"}, "b": {"level": "none", "failing": {"no-matches": 1}},
                             "d": {"level": "clean"}, "e": {"level": "none", "failing": {"no-matches": 1}}}),
        );
        let c = compare_with(&stored, &after, &policy, &compact);
        assert_eq!(
            s(&c.regressions),
            [
                "card · b: no-matches now fails (it was clean, or is new)",
                "card · e: no-matches now fails (it was clean, or is new)"
            ]
        );
        assert_eq!(s(&c.improvements), ["card · a: no-matches now passes"]);
        assert!(c.other.is_empty(), "{:?}", c.other);
        let skipped = r(json!({"a": {"level": "skipped"}}));
        let c = compare_with(&stored, &skipped, &policy, &compact);
        assert_eq!(
            s(&c.other),
            ["card · a: now skipped (exempt or out of scope)"]
        );
        let gone = r(json!({}));
        let c = compare_with(&stored, &gone, &policy, &compact);
        assert_eq!(
            s(&c.improvements),
            ["card · a: no longer reported (fixed, or the file is gone)"]
        );
    }

    #[test]
    fn the_baseline_stores_no_skipped_only_entities() {
        // Skipped-only rows are left out of every scorecard's baseline; a skipped row that says
        // more (a waiver) is kept.
        let now = r(json!({"a": {"level": "bronze"}, "b": {"level": "skipped"},
                           "c": {"level": "skipped", "waived": ["tested"]}}));
        let stored = compacted(&now, &BTreeSet::new());
        assert_eq!(
            stored,
            r(json!({"a": {"level": "bronze"},
                     "c": {"level": "skipped", "waived": ["tested"]}}))
        );
        // Against it, the skipped entity is no change; so is a baseline written before, which
        // still holds the row, and normalizes to the same thing.
        assert!(no_change(&compare(&stored, &now, &NewPolicy::new())));
        assert!(no_change(&compare(&now, &now, &NewPolicy::new())));
        assert_eq!(without_skipped(&now), stored);
        // An entity that was scored and is now skipped is still reported, as before.
        let skipped = r(json!({"a": {"level": "skipped"}}));
        let c = compare(&stored, &skipped, &NewPolicy::new());
        assert_eq!(
            s(&c.other),
            [
                "card · a: now skipped (exempt or out of scope)",
                "card · c: removed"
            ]
        );
        // One that stops being skipped is new to the baseline, so the new-entity floor applies.
        let policy: NewPolicy = [(
            "card".to_owned(),
            (vec!["bronze".into(), "silver".into()], "bronze".into()),
        )]
        .into();
        let scored = r(
            json!({"a": {"level": "bronze"}, "b": {"level": "none", "failing": {"tested": 1}},
                              "c": {"level": "skipped", "waived": ["tested"]}}),
        );
        assert_eq!(
            s(&compare(&stored, &scored, &policy).regressions),
            ["card · b: new, at none; new entities must reach bronze"]
        );
    }

    fn no_change(c: &Comparison) -> bool {
        c.regressions.is_empty() && c.improvements.is_empty() && c.other.is_empty()
    }

    #[test]
    fn measures_are_compared_as_numbers() {
        // A rule with a `measure` records it (1070 lines), so one more line is a regression.
        let before = r(json!({"f": {"level": "none", "failing": {"size": 1070}}}));
        let grew = r(json!({"f": {"level": "none", "failing": {"size": 1071}}}));
        let shrank = r(json!({"f": {"level": "none", "failing": {"size": 1069.5}}}));
        let c = compare(&before, &grew, &NewPolicy::new());
        assert_eq!(
            s(&c.regressions),
            ["card · f: size evidence grew 1070 → 1071"]
        );
        let c = compare(&before, &shrank, &NewPolicy::new());
        assert_eq!(
            s(&c.improvements),
            ["card · f: size evidence shrank 1070 → 1069.5"]
        );
        assert_eq!(number(1070.0), json!(1070));
        assert_eq!(number(2.5), json!(2.5));
    }

    #[test]
    fn ratchet_records_improvements_and_new_entities() {
        let before = r(json!({"a": {"level": "none", "failing": {"docs": 3, "tests": null}}}));
        let after = r(
            json!({"a": {"level": "none", "failing": {"docs": 1}}, "c": {"level": "none", "failing": {"x": null}}}),
        );
        let c = compare(&before, &after, &NewPolicy::new());
        assert!(c.regressions.is_empty());
        assert_eq!(
            s(&c.improvements),
            [
                "card · a: docs evidence shrank 3 → 1",
                "card · a: tests now passes"
            ]
        );
        assert_eq!(s(&c.other), ["card · c: new (none)"]);
    }
}
