//! `seikika describe scorecards`: the scorecards and rules of one or more portals as connector
//! records, so a portal can score its own standards (docs/design/scorecards-for-scorecards.md).
//!
//! Each `rule` record carries what the manifest says (level, fix, evidence), what its CEL is made
//! of (size, nesting, loops, fields, functions), whether a test expectation names it, how it came
//! out over the portal's own fixtures, and — when a results file is given — how it comes out on
//! real data. Each `scorecard` record carries the same at the card level.
//!
//! The recursion stops here: scorecards that score scorecards (kinds fed by `scorecard` or `rule`
//! records) are described like any other — so the meta scorecard scores itself — but their *live*
//! outcomes are left out, so describing never depends on its own previous output.

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod boundary;
pub(crate) use boundary::Witnesses;
type Boundaries = BTreeMap<(String, String), Witnesses>;

type Pinned = BTreeMap<(String, String), BTreeSet<String>>;

pub(crate) fn test_mentions(
    assertions: Vec<seikika_expr::analysis::ScoreAssertion>,
) -> (Pinned, BTreeSet<String>) {
    let mut rules = Pinned::new();
    let mut cards = BTreeSet::new();
    for assertion in assertions {
        if let Some((rule, outcome)) = assertion.rule {
            rules
                .entry((assertion.card.clone(), rule))
                .or_default()
                .insert(outcome);
        }
        cards.insert(assertion.card);
    }
    (rules, cards)
}

/// `[pass, fail, unknown]` (or `[entities, fail, unknown]` for live results) per (scorecard, rule).
type RuleCounts = BTreeMap<(String, String), [u64; 3]>;
/// Entities per level, per scorecard.
type LevelCounts = BTreeMap<String, BTreeMap<String, u64>>;

/// Preserve default fixture counts. Named sets contribute only scored subjects
/// pinned by passing assertions, once per (set, card, entity). Entity lookups
/// remain local to the default model population, even when IDs repeat.
pub(crate) struct FixtureEvidence {
    pub(crate) boundaries: Boundaries,
    pub coverage: seikika_derive::testing::FixtureCoverage,
    pub rules: RuleCounts,
    pub levels: LevelCounts,
}

pub(crate) fn fixture_evidence(local: &crate::portal::Local) -> Result<FixtureEvidence, String> {
    use seikika_derive::testing;
    let (mut rules, mut levels) = fixture_outcomes(&local.derived);
    let mut boundaries = Boundaries::new();
    let mut coverage = testing::FixtureCoverage::default();
    crate::fixture_sets::visit(local, |name, files, derived| {
        if !name.is_empty()
            && testing::run(&local.root, files, derived.clone())?
                .iter()
                .any(|case| !case.passed)
        {
            return Ok(());
        }
        let verified = testing::verified_coverage(&local.root, files, derived.clone())?;
        if name.is_empty() {
            coverage.entities = verified.entities;
        } else {
            let subjects: BTreeSet<_> = verified
                .scores
                .iter()
                .map(|s| (&s.card, &s.entity))
                .collect();
            for (card, id) in subjects {
                let score = &derived.scores[card][id];
                count_score(&mut rules, &mut levels, card, score);
            }
        }
        boundary::collect(&local.manifest, &derived, &verified.scores, &mut boundaries);
        coverage.scores.extend(verified.scores);
        Ok(())
    })?;
    Ok(FixtureEvidence {
        boundaries,
        coverage,
        rules,
        levels,
    })
}

/// Per rule: outcome counts over the derived scores (`pass`, `fail`, `unknown`), and the levels
/// entities reached per scorecard.
pub(crate) fn fixture_outcomes(d: &seikika_derive::Derived) -> (RuleCounts, LevelCounts) {
    let (mut rules, mut levels): (RuleCounts, LevelCounts) = Default::default();
    for (card, entities) in &d.scores {
        for s in entities.values() {
            count_score(&mut rules, &mut levels, card, s);
        }
    }
    (rules, levels)
}

fn count_score(
    rules: &mut RuleCounts,
    levels: &mut LevelCounts,
    card: &str,
    s: &seikika_derive::Score,
) {
    *levels
        .entry(card.to_owned())
        .or_default()
        .entry(s.level.clone())
        .or_default() += 1;
    for (rule, outcome) in s.rules.iter().flatten() {
        let i = match outcome.as_str() {
            "pass" => 0,
            "fail" => 1,
            _ => 2,
        };
        rules.entry((card.to_owned(), rule.clone())).or_default()[i] += 1;
    }
}

/// Per rule from a `seikika-report/v1` results file: `[entities scored, failing, unknown]`.
fn live_outcomes(results: &Value, skip: &BTreeSet<String>) -> RuleCounts {
    let mut out = RuleCounts::new();
    for (card, rows) in results["results"].as_object().into_iter().flatten() {
        if skip.contains(card) {
            continue;
        }
        for row in rows.as_object().into_iter().flatten().map(|(_, r)| r) {
            if row["level"] == "skipped" {
                continue;
            }
            for (rule, _) in row["failing"].as_object().into_iter().flatten() {
                out.entry((card.clone(), rule.clone())).or_default()[1] += 1;
            }
            for rule in row["unknown"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                out.entry((card.clone(), rule.to_owned())).or_default()[2] += 1;
            }
            // every rule of the card was evaluated for this entity
            out.entry((card.clone(), String::new())).or_default()[0] += 1;
        }
    }
    out
}

fn cel(expr: &str) -> Value {
    match seikika_expr::analysis::analyse(expr) {
        Ok(a) => json!({"nodes": a.nodes, "depth": a.depth, "loops": a.comprehension_depth,
                        "fields": a.fields, "functions": a.functions, "undeclared": a.undeclared}),
        Err(e) => json!({"error": e}),
    }
}

fn words(s: Option<&str>) -> usize {
    s.map_or(0, |s| s.split_whitespace().count())
}

fn read_results(f: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", f.display()))
}

fn rules_per_level(sc: &seikika_model::manifest::Scorecard) -> Map<String, Value> {
    sc.levels
        .iter()
        .map(|level| {
            let count = sc.rules.iter().filter(|rule| rule.level == *level).count();
            (level.clone(), json!(count))
        })
        .collect()
}

/// The `scorecard` record: its manifest facts, test and fixture coverage, and the content hash
/// its assessments are keyed to.
fn scorecard_record(
    portal: &str,
    sc: &seikika_model::manifest::Scorecard,
    tested: bool,
    meta: bool,
    fixture_levels: BTreeMap<String, u64>,
) -> Value {
    json!({
        "portal": portal, "name": sc.name, "kind": sc.target_label(), "owner": sc.owner,
        "levels": sc.levels, "rulesPerLevel": rules_per_level(sc), "rules": sc.rules.len(),
        "appliesTo": sc.applies_to.is_some(), "tested": tested, "meta": meta,
        "described": crate::model::filled(&sc.description),
        "explained": crate::model::filled(&sc.rationale),
        "links": sc.links.len(), "fixtureLevels": fixture_levels,
        "track": sc.track, "title": sc.title,
        // What a column header or chip has to fit (docs/design/meta-standards.md S5, S6).
        "titleChars": sc.title.as_deref().unwrap_or(&sc.name).chars().count(),
        "maxRulesPerLevel": sc.levels.iter()
            .map(|l| sc.rules.iter().filter(|r| r.level == *l).count()).max().unwrap_or(0),
        "hash": crate::model::hash(sc),
    })
}

/// Add each campaign's progress from the committed results; without them both stay unknown.
fn campaign_progress(out: &mut [(String, String, Value)], results: Option<&Value>) {
    for (_, _, data) in out.iter_mut().filter(|(kind, _, _)| kind == "campaign") {
        let row =
            results.and_then(|r| r["campaigns"].get(data["name"].as_str().unwrap_or_default()));
        data["inScope"] = row.map_or(Value::Null, |r| r["inScope"].clone());
        data["short"] = row.map_or(Value::Null, |r| r["short"].clone());
    }
}

/// What a `rule` record reads besides the rule itself.
struct RuleFacts<'a> {
    portal: &'a str,
    card_id: &'a str,
    tested: &'a Pinned,
    fixture: &'a RuleCounts,
    boundaries: &'a Boundaries,
    /// Live outcomes and the entities the card scored, for a card that is not meta.
    live: Option<(&'a RuleCounts, u64)>,
    judged: &'a BTreeSet<(String, String)>,
    evidence: &'a crate::package_evidence::Evidence,
    manifest: &'a seikika_model::Manifest,
}

/// The `rule` record: its manifest facts, CEL shape, tested outcomes (the portal's own tests and,
/// for an unchanged package rule, the package's), fixture outcomes, and live outcomes.
fn rule_record(
    facts: &RuleFacts,
    sc: &seikika_model::manifest::Scorecard,
    r: &seikika_model::manifest::Rule,
) -> (String, String, Value) {
    let (portal, card_id) = (facts.portal, facts.card_id);
    let key = (sc.name.clone(), r.name.clone());
    let mut witnesses = facts.boundaries.get(&key).cloned().unwrap_or_default();
    let mut f = facts.fixture.get(&key).copied().unwrap_or_default();
    let mut outcomes = facts.tested.get(&key).cloned().unwrap_or_default();
    if let Some(e) = facts.evidence.rule(facts.manifest, sc, r) {
        f = crate::package_evidence::stronger(f, e.fixture);
        witnesses.0.extend(e.witnesses.0.iter().cloned());
        outcomes.extend(e.outcomes.iter().cloned());
    }
    let mut data = json!({
        "portal": portal, "scorecard": sc.name, "card": card_id, "name": r.name, "level": r.level,
        "fixWords": words(r.fix.as_deref()), "hasEvidence": r.evidence.is_some(),
        "definition": {"check": r.check, "evidence": r.evidence, "fix": r.fix},
        "check": cel(&r.check),
        "evidence": r.evidence.as_deref().map(cel),
        "tested": facts.tested.contains_key(&key) || !outcomes.is_empty(),
        "testedOutcomes": outcomes, "boundaryGaps":boundary::gaps(&r.check,&witnesses),
        "fixture": {"pass": f[0], "fail": f[1], "unknown": f[2]},
        "explained": crate::model::filled(&r.rationale),
        "links": r.links.len(),
        "basis": if facts.judged.contains(&key) { "judged" } else { "measured" },
    });
    if let Some((l, n)) = facts.live {
        let c = l.get(&key).copied().unwrap_or_default();
        data["live"] = json!({"entities": n, "fail": c[1], "unknown": c[2],
                              "pass": n.saturating_sub(c[1] + c[2])});
    }
    data["hash"] = json!(crate::model::hash(r));
    ("rule".into(), format!("rule:{card_id}/{}", r.name), data)
}

/// Records for one portal: `(kind, external id, data)`.
fn describe_portal(
    path: &Path,
    results: Option<&Path>,
) -> Result<Vec<(String, String, Value)>, String> {
    let local = crate::portal::load(path)?;
    let m = &local.manifest;
    let portal = m.portal.name.clone();
    let FixtureEvidence {
        coverage,
        boundaries,
        rules: fixture,
        levels: fixture_levels,
    } = fixture_evidence(&local)?;
    let (tested_rules, tested_cards) = test_mentions(coverage.scores);
    // What each included package's own test portal proves about the definitions it ships.
    let evidence = crate::package_evidence::gather(&local);
    let meta = seikika_derive::model_kinds::meta_kinds(m);
    let meta_cards: BTreeSet<String> = m
        .scorecards
        .iter()
        .filter(|s| seikika_derive::model_kinds::is_meta_scorecard(m, s, &meta))
        .map(|s| s.name.clone())
        .collect();
    let committed_results = results.map(read_results).transpose()?;
    let live = committed_results
        .as_ref()
        .map(|v| live_outcomes(v, &meta_cards));
    let judged = crate::judged::judged_rules(m);
    let mut out = Vec::new();
    for sc in &m.scorecards {
        let card_id = format!("{portal}/{}", sc.name);
        let live_entities = live
            .as_ref()
            .filter(|_| !meta_cards.contains(&sc.name))
            .map(|l| l.get(&(sc.name.clone(), String::new())).map_or(0, |c| c[0]));
        let shipped = evidence.card(m, sc);
        let levels = fixture_levels.get(&sc.name).cloned().unwrap_or_default();
        let mut data = scorecard_record(
            &portal,
            sc,
            tested_cards.contains(&sc.name) || shipped.is_some_and(|e| e.tested),
            meta_cards.contains(&sc.name),
            match shipped {
                Some(e) => crate::package_evidence::stronger_levels(levels, &e.fixture_levels),
                None => levels,
            },
        );
        if let Some(n) = live_entities {
            data["liveEntities"] = json!(n);
        }
        out.push(("scorecard".into(), format!("scorecard:{card_id}"), data));
        let facts = RuleFacts {
            portal: &portal,
            card_id: &card_id,
            tested: &tested_rules,
            fixture: &fixture,
            boundaries: &boundaries,
            live: live.as_ref().zip(live_entities),
            judged: &judged,
            evidence: &evidence,
            manifest: m,
        };
        out.extend(sc.rules.iter().map(|r| rule_record(&facts, sc, r)));
    }
    out.extend(crate::model::records(&local, &coverage.entities, &evidence));
    finish(&local, &mut out, committed_results.as_ref());
    Ok(out)
}

/// The records that read the committed results: campaign progress, waivers, and the root last,
/// since it rolls up every record before it (docs/design/standards-graph.md).
fn finish(
    local: &crate::portal::Local,
    out: &mut Vec<(String, String, Value)>,
    committed: Option<&Value>,
) {
    campaign_progress(out, committed);
    let today = seikika_derive::utc_ymd_today();
    out.extend(crate::waivers::records(local, committed, &today));
    let mut root = crate::standards_graph::root(local, out, committed);
    // Outside the hash: the journal changes with every hearing, and the voice card reads the clock.
    if let Some(data) = root.2.as_object_mut() {
        data.insert(
            "enrollmentGaps".into(),
            json!(crate::report::coverage::enrollment_gaps(
                &local.root,
                &local.manifest
            )),
        );
        let gaps: Vec<_> = out
            .iter()
            .filter(|(k, _, _)| k == "rule")
            .filter_map(|(_, _, rule)| {
                let missing = rule["boundaryGaps"].as_array()?;
                (!missing.is_empty()).then(|| {
                    format!(
                        "{}/{}",
                        rule["scorecard"].as_str().unwrap_or_default(),
                        rule["name"].as_str().unwrap_or_default()
                    )
                })
            })
            .collect();
        data.insert("boundaryGaps".into(), json!(gaps));
        data.extend(crate::voice::facts(local, committed, crate::voice::now()));
    }
    out.push(root);
}

/// Print `scorecard` and `rule` records for each portal; `results` pairs a portal path with its
/// results file (`.seikika=.seikika/results.json`).
pub fn describe(portals: &[PathBuf], results: &[String]) -> Result<(), String> {
    let files: BTreeMap<String, PathBuf> = results
        .iter()
        .filter_map(|s| {
            s.split_once('=')
                .map(|(p, f)| (p.trim_end_matches('/').to_owned(), PathBuf::from(f)))
        })
        .collect();
    for p in portals {
        let key = p.to_string_lossy().trim_end_matches('/').to_owned();
        for (kind, id, data) in describe_portal(p, files.get(&key).map(PathBuf::as_path))? {
            println!(
                "{}",
                json!({"type": "record", "kind": kind, "externalId": id, "data": data})
            );
        }
    }
    Ok(())
}
