//! Aggregate observations from the publications visible to this audience.
use super::rebellion::{PublicAssignment, PublicCase};
use seikika_model::rebellion::{Binding, Review, Stance};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const FRESH_FOR: u64 = 7 * 24 * 60 * 60;

#[cfg(test)]
thread_local! {
    /// Child reports walked on this thread, so a test can tell a cached rollup from a new one.
    pub(super) static WALKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

type Standard = (String, String, String);
type Heads = BTreeMap<String, PublicCase>;
type Exposure = (String, String, String);

#[derive(Default)]
struct Inventory {
    exposures: BTreeMap<Exposure, Observation>,
    legacy: usize,
    missing: usize,
    stale: usize,
    invalid: usize,
    advertised: bool,
}

#[derive(Default)]
struct Observation {
    // Multiple delivery paths can carry an older case head. A disagreement needs
    // provenance reconciliation before either version contributes to a rate.
    state: Option<(Binding, Heads)>,
    conflicting: bool,
    standards: BTreeSet<Standard>,
    incomplete: bool,
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str().filter(|s| !s.trim().is_empty())
}

/// Canonicalize the case set by ID so delivery order never changes a vote.
fn read_state(row: &Value) -> Option<(Binding, Heads)> {
    let row: PublicAssignment = PublicAssignment::deserialize(row).ok()?;
    let binding = row.binding;
    if binding.scope.trim().is_empty() || binding.validate_target().is_err() {
        return None;
    }
    if let Some(digest) = &binding.rule_digest {
        let hex = digest.strip_prefix("sha256:")?;
        if hex.len() != 64
            || !hex
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return None;
        }
    }
    let mut heads = BTreeMap::new();
    for case in row.cases {
        if (case.gate == seikika_model::rebellion::Gate::NotApplicable)
            != binding.meta_standard.is_some()
            || case.case_id.trim().is_empty()
            || case.head.trim().is_empty()
            || heads.insert(case.case_id.clone(), case).is_some()
        {
            return None;
        }
    }
    Some((binding, heads))
}

impl Inventory {
    fn read(&mut self, publication: &Value, now: u64) {
        self.advertised = true;
        if !publication["error"].is_null() {
            self.missing += 1;
            return;
        }
        if publication["format"] != "seikika-rebellion/v1" {
            self.legacy += 1;
            return;
        }
        let (Some(adopter), Some(time), Some(assignments)) = (
            field(publication, "adopter"),
            publication["asOf"].as_u64(),
            publication["assignments"].as_array(),
        ) else {
            self.invalid += 1;
            return;
        };
        if time > now {
            self.invalid += 1;
            return;
        }
        let fresh = now - time <= FRESH_FOR;
        self.stale += usize::from(!fresh);
        for row in assignments {
            let (Some(id), Some(revision)) = (field(row, "id"), field(row, "revision")) else {
                self.invalid += 1;
                continue;
            };
            let key = (adopter.to_owned(), id.to_owned(), revision.to_owned());
            let obs = self.exposures.entry(key).or_default();
            let (Some(issuer), Some(standard)) = (field(row, "issuer"), field(row, "standard"))
            else {
                obs.incomplete |= fresh;
                self.invalid += 1;
                continue;
            };
            obs.standards
                .insert((issuer.to_owned(), standard.to_owned(), revision.to_owned()));
            if fresh {
                if let Some(state) = read_state(row) {
                    match &obs.state {
                        Some(existing) => obs.conflicting |= existing != &state,
                        None => obs.state = Some(state),
                    }
                } else {
                    obs.incomplete = true;
                    self.invalid += 1;
                }
            }
        }
    }

    /// Visit each child report and everything nested in it. A node is a child's report and
    /// whether its entry carries an error.
    fn visit<'a>(&mut self, nodes: impl IntoIterator<Item = (&'a Value, bool)>, now: u64) {
        let mut pending: Vec<_> = nodes.into_iter().collect();
        while let Some((report, error)) = pending.pop() {
            #[cfg(test)]
            WALKED.with(|walked| walked.set(walked.get() + 1));
            if !report.is_object() || error {
                self.missing += 1;
                continue;
            }
            if let Some(section) = report.get("rebellion").filter(|v| !v.is_null()) {
                self.read(section, now);
            } else {
                self.legacy += 1;
            }
            for field in ["children", "sourceTree"] {
                if let Some(nested) = report[field].as_array() {
                    pending.extend(nested.iter().map(node));
                }
            }
        }
    }
}

#[derive(Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Counts {
    observed_assignments: usize,
    active_rejections: usize,
    unknown_assignments: usize,
}

#[derive(Default)]
struct CaseMetrics {
    ever_rejected: usize,
    unknown_history: usize,
    acknowledgment: Vec<u64>,
    disposition: Vec<u64>,
    open_ages: Vec<u64>,
    open_hearings: usize,
    hearing_ages: Vec<u64>,
    open_appeals: usize,
    appeal_ages: Vec<u64>,
    unknown_first_disposition: usize,
}

impl CaseMetrics {
    fn observe_assignment(&mut self, cases: &Heads, now: u64) {
        if cases
            .values()
            .any(|case| case.stance == Stance::Rejected || case.ever_rejected == Some(true))
        {
            self.ever_rejected += 1;
        } else if cases.values().any(|case| case.ever_rejected.is_none()) {
            self.unknown_history += 1;
        }
        for case in cases.values() {
            self.observe_timing(case, now);
        }
    }

    fn observe_timing(&mut self, case: &PublicCase, now: u64) {
        let elapsed = |from: Option<u64>, until: Option<u64>| {
            let end = until.filter(|end| *end <= now)?;
            end.checked_sub(from?)
        };
        self.acknowledgment
            .extend(elapsed(case.opened_at, case.acknowledged_at));
        self.disposition
            .extend(elapsed(case.opened_at, case.first_decided_at));
        // Older snapshots only report the latest operative decision. It could follow a remand.
        self.unknown_first_disposition +=
            usize::from(case.first_decided_at.is_none() && case.decided_at.is_some());
        if !matches!(case.stance, Stance::Challenged | Stance::Rejected) {
            return;
        }
        let age = elapsed(case.pending_since, Some(now));
        match case.review {
            Review::Open | Review::Acknowledged | Review::Remanded => {
                self.open_hearings += 1;
                self.hearing_ages.extend(age);
            }
            Review::Appealed => {
                self.open_appeals += 1;
                self.appeal_ages.extend(age);
            }
            _ => return,
        }
        self.open_ages.extend(elapsed(case.opened_at, Some(now)));
    }
}

/// A child entry as a node to visit: its report, and whether the entry carries an error.
pub(super) fn node(child: &Value) -> (&Value, bool) {
    (&child["report"], !child["error"].is_null())
}

pub(super) fn rollup(local: Option<&Value>, children: &[Value], now: u64) -> Option<Value> {
    rollup_nodes(local, children.iter().map(node), now)
}

/// [`rollup`] over child reports read in place, so a caller need not clone them into entries.
pub(super) fn rollup_nodes<'a>(
    local: Option<&Value>,
    children: impl IntoIterator<Item = (&'a Value, bool)>,
    now: u64,
) -> Option<Value> {
    let mut inventory = Inventory::default();
    if let Some(section) = local.filter(|s| !s.is_null()) {
        inventory.read(section, now);
    }
    inventory.visit(children, now);
    if !inventory.advertised {
        return None;
    }
    let mut counts = Counts::default();
    let mut by_standard: BTreeMap<Standard, Counts> = BTreeMap::new();
    let mut conflicts = 0;
    let mut metrics = CaseMetrics::default();
    for obs in inventory.exposures.into_values() {
        let ambiguous = obs.conflicting || obs.standards.len() > 1;
        conflicts += usize::from(ambiguous);
        let known = !ambiguous && !obs.incomplete && obs.state.is_some();
        let rejected = known
            && obs.state.as_ref().is_some_and(|(_, heads)| {
                heads.values().any(|case| case.stance == Stance::Rejected)
            });
        if known && let Some((_, cases)) = &obs.state {
            metrics.observe_assignment(cases, now);
        }
        let update = |c: &mut Counts| {
            c.observed_assignments += usize::from(known);
            c.unknown_assignments += usize::from(!known);
            c.active_rejections += usize::from(rejected);
        };
        update(&mut counts);
        if obs.standards.len() == 1 {
            update(
                by_standard
                    .entry(obs.standards.into_iter().next().unwrap())
                    .or_default(),
            );
        }
    }
    let standards: Vec<_> = by_standard.into_iter().map(|((issuer,standard,revision),c)| json!({
        "issuer":issuer,"standard":standard,"revision":revision,"observedAssignments":c.observed_assignments,
        "activeRejections":c.active_rejections,"unknownAssignments":c.unknown_assignments
    })).collect();
    Some(json!({
        "format":"seikika-rebellion-summary/v1","asOf":now, "freshForSeconds": FRESH_FOR,
        "observedAssignments":counts.observed_assignments, "activeRejections":counts.active_rejections,
        "unknownAssignments":counts.unknown_assignments,"conflictingAssignments":conflicts,
        "missingSources":inventory.missing,"staleSources":inventory.stale,"legacySources":inventory.legacy,
        "invalidObservations":inventory.invalid,"standards":standards,
        "everRejectedAssignments":metrics.ever_rejected, "unknownHistoryAssignments":metrics.unknown_history,
        "acknowledgmentSeconds":distribution(metrics.acknowledgment), "dispositionSeconds":distribution(metrics.disposition),
        "openCaseAgeSeconds":distribution(metrics.open_ages),
        "openHearingCount":metrics.open_hearings, "openHearingAgeSeconds":distribution(metrics.hearing_ages),
        "openAppealCount":metrics.open_appeals, "openAppealAgeSeconds":distribution(metrics.appeal_ages),
        "unknownFirstDispositionCases":metrics.unknown_first_disposition
    }))
}

/// Nearest-rank percentiles keep the unit in elapsed seconds, including at n=1.
fn distribution(mut values: Vec<u64>) -> Value {
    values.sort_unstable();
    let rank = |percent: usize| values.get((values.len() * percent).div_ceil(100).checked_sub(1)?);
    json!({"count":values.len(), "p50":rank(50), "p90":rank(90)})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn publication(time: u64, mut cases: Value) -> Value {
        for case in cases.as_array_mut().unwrap() {
            case["gate"] = json!("enforcing");
            case["review"] = json!("open");
            case["updatedAt"] = json!(time);
        }
        json!({"format":"seikika-rebellion/v1","adopter":"team","asOf":time,"assignments":[{
            "id":"deployment","scope":"service:one","issuer":"package:x","standard":"approval","revision":"v1","scorecard":"release","rule":"protected","cases":cases
        }]})
    }

    #[test]
    fn meta_hearings_count_without_an_executable_rule_and_require_both_pins() {
        let mut observation = publication(
            100,
            json!([{"caseId":"C","head":"E","stance":"rejected","openedAt":90}]),
        );
        let row = &mut observation["assignments"][0];
        row.as_object_mut().unwrap().remove("scorecard");
        row.as_object_mut().unwrap().remove("rule");
        row["cases"][0]["gate"] = json!("notApplicable");
        row["revision"] = json!("a".repeat(40));
        row["metaStandard"] = json!({"stewardRole":"operator","subjectRevision":"b".repeat(40)});
        let measured = rollup(Some(&observation), &[], 100).unwrap();
        assert_eq!(measured["observedAssignments"], 1);
        assert_eq!(measured["activeRejections"], 1);
        observation["assignments"][0]["metaStandard"]["subjectRevision"] = json!("latest");
        assert_eq!(
            rollup(Some(&observation), &[], 100).unwrap()["observedAssignments"],
            0
        );
    }

    #[test]
    fn measures_distinct_assignments_and_discloses_missing_coverage() {
        let now = FRESH_FOR + 100;
        let p = publication(
            now,
            json!([{"caseId":"C","head":"E","stance":"rejected","openedAt":now-20,"acknowledgedAt":now-5}]),
        );
        let child = json!({"key":"a","report":{"rebellion":p}});
        let children = [
            child.clone(),
            json!({"key":"b","report":{"children":[child]}}),
            json!({"key":"offline","error":"unavailable"}),
        ];
        let summary = rollup(None, &children, now).unwrap();
        assert_eq!(summary["observedAssignments"], 1);
        assert_eq!(summary["activeRejections"], 1);
        assert_eq!(summary["everRejectedAssignments"], 1);
        assert_eq!(summary["missingSources"], 1);
        assert_eq!(summary["legacySources"], 1);
        assert_eq!(summary["acknowledgmentSeconds"]["p50"], 15);
        assert_eq!(summary["openCaseAgeSeconds"]["p90"], 20);
    }

    #[test]
    fn an_appeal_and_its_remand_have_separate_backlogs_and_keep_first_disposition() {
        let mut p = publication(
            100,
            json!([{"caseId":"C","head":"E","stance":"rejected","openedAt":10}]),
        );
        let case = &mut p["assignments"][0]["cases"][0];
        case["review"] = json!("appealed");
        case["firstDecidedAt"] = json!(30);
        case["decidedAt"] = json!(30);
        case["pendingSince"] = json!(70);
        let s = rollup(Some(&p), &[], 100).unwrap();
        assert_eq!(s["dispositionSeconds"]["p50"], 20);
        assert_eq!(s["openCaseAgeSeconds"]["p50"], 90);
        assert_eq!(s["openAppealCount"], 1);
        assert_eq!(s["openAppealAgeSeconds"]["p50"], 30);
        assert_eq!(s["openHearingCount"], 0);

        let case = &mut p["assignments"][0]["cases"][0];
        case["review"] = json!("remanded");
        case["decidedAt"] = Value::Null;
        case["pendingSince"] = json!(84);
        let s = rollup(Some(&p), &[], 100).unwrap();
        assert_eq!(s["openAppealCount"], 0);
        assert_eq!(s["openHearingCount"], 1);
        assert_eq!(s["openHearingAgeSeconds"]["p50"], 16);
        assert_eq!(s["dispositionSeconds"]["p50"], 20);

        let case = &mut p["assignments"][0]["cases"][0];
        case["review"] = json!("corrected");
        case["decidedAt"] = json!(96);
        case["pendingSince"] = Value::Null;
        let s = rollup(Some(&p), &[], 100).unwrap();
        assert_eq!(s["openHearingCount"], 0);
        assert_eq!(s["openCaseAgeSeconds"]["count"], 0);
        assert_eq!(s["dispositionSeconds"]["p50"], 20);
    }

    #[test]
    fn legacy_pending_appeal_counts_even_without_a_known_appeal_date() {
        let mut p = publication(
            100,
            json!([{"caseId":"C","head":"E","stance":"rejected","openedAt":10,"decidedAt":30}]),
        );
        p["assignments"][0]["cases"][0]["review"] = json!("appealed");
        let s = rollup(Some(&p), &[], 100).unwrap();
        assert_eq!(s["openAppealCount"], 1);
        assert_eq!(s["openAppealAgeSeconds"]["count"], 0);
        assert_eq!(s["openCaseAgeSeconds"]["count"], 1);
        assert_eq!(s["dispositionSeconds"]["count"], 0);
        assert_eq!(s["unknownFirstDispositionCases"], 1);
        p["assignments"][0]["cases"][0]["stance"] = json!("withdrawn");
        let s = rollup(Some(&p), &[], 100).unwrap();
        assert_eq!(s["openAppealCount"], 0);
    }

    #[test]
    fn legacy_only_federations_keep_the_original_report_shape() {
        assert!(rollup(None, &[json!({"report":{"children":[]}})], 42).is_none());
    }

    #[test]
    fn disagreeing_versions_of_the_same_binding_or_head_are_quarantined() {
        let mut first = publication(
            100,
            json!([{"caseId":"C","head":"event","stance":"rejected"}]),
        );
        let binding = &mut first["assignments"][0];
        binding["ruleDigest"] = json!(format!("sha256:{}", "1".repeat(64)));
        for (field, value) in [
            ("scorecard", json!("other-card")),
            ("rule", json!("other-rule")),
            ("scope", json!("service:two")),
            ("ruleDigest", json!(format!("sha256:{}", "2".repeat(64)))),
            ("ruleDigest", Value::Null),
        ] {
            let mut second = first.clone();
            second["assignments"][0][field] = value;
            assert_conflict(&first, second, field);
        }
        for (field, value) in [
            ("gate", json!("held")),
            ("review", json!("acknowledged")),
            ("updatedAt", json!(99)),
            ("holdUntil", json!(101)),
            ("everRejected", json!(true)),
            ("openedAt", json!(80)),
            ("acknowledgedAt", json!(90)),
            ("decidedAt", json!(95)),
            ("firstDecidedAt", json!(93)),
            ("pendingSince", json!(98)),
            ("head", json!("different-event")),
            ("stance", json!("withdrawn")),
        ] {
            let mut second = first.clone();
            second["assignments"][0]["cases"][0][field] = value;
            assert_conflict(&first, second, field);
        }
    }

    fn assert_conflict(first: &Value, second: Value, field: &str) {
        let summary = rollup(Some(first), &[json!({"report":{"rebellion":second}})], 100).unwrap();
        assert_eq!(summary["conflictingAssignments"], 1, "field {field}");
        assert_eq!(summary["unknownAssignments"], 1);
        assert_eq!(summary["observedAssignments"], 0);
        assert_eq!(summary["activeRejections"], 0);
        assert_eq!(summary["everRejectedAssignments"], 0);
    }

    #[test]
    fn invalid_stance_on_a_second_path_prevents_a_false_zero() {
        let current = publication(10, json!([]));
        let unknown = publication(10, json!([{"caseId":"C","head":"E","stance":"future"}]));
        let summary = rollup(
            Some(&current),
            &[json!({"report":{"rebellion":unknown}})],
            10,
        )
        .unwrap();
        assert_eq!(summary["unknownAssignments"], 1);
        assert_eq!(summary["observedAssignments"], 0);
        assert_eq!(summary["invalidObservations"], 1);
    }

    #[test]
    fn malformed_fresh_binding_is_unknown_and_cannot_override_a_valid_sibling() {
        let first = publication(10, json!([]));
        for (field, value) in [
            ("rule", Value::Null),
            ("issuer", Value::Null),
            ("ruleDigest", json!("bad-pin")),
        ] {
            let mut other = first.clone();
            other["assignments"][0][field] = value;
            let summary =
                rollup(Some(&first), &[json!({"report":{"rebellion":other}})], 10).unwrap();
            assert_eq!(summary["invalidObservations"], 1, "field {field}");
            assert_eq!(summary["observedAssignments"], 0);
            assert_eq!(summary["unknownAssignments"], 1);
        }
    }

    #[test]
    fn conflicting_fresh_snapshots_and_stale_publications_are_unknown() {
        let now = FRESH_FOR + 100;
        let current = publication(now, json!([]));
        let conflicting = publication(now, json!([{"caseId":"C","head":"E","stance":"rejected"}]));
        let mut stale = publication(1, json!([]));
        stale["adopter"] = json!("other-team");
        let summary = rollup(
            Some(&current),
            &[
                json!({"report":{"rebellion":conflicting}}),
                json!({"report":{"rebellion":stale}}),
            ],
            now,
        )
        .unwrap();
        assert_eq!(summary["observedAssignments"], 0);
        assert_eq!(summary["unknownAssignments"], 2);
        assert_eq!(summary["conflictingAssignments"], 1);
        assert_eq!(summary["staleSources"], 1);
        assert_eq!(summary["activeRejections"], 0);
    }
}
