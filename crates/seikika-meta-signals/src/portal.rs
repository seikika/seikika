//! The portal record: the meta rule that gates each root fact, rationale that defers to
//! judgement, the rubrics' candidates rolled up, and the meta cards' committed levels.

use crate::Record;
use seikika_model::Manifest;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Rationale sentences that hand a question to judgement instead of a rule (`not gated`,
/// `takes judgement`, `paired model runs`): where the standards say a check is still owed. A text
/// search, so it lists candidates for the root's assessor rather than deciding anything.
fn deferred_rationales(m: &Manifest) -> Vec<String> {
    static WORDS: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let words = WORDS.get_or_init(|| {
        regex::Regex::new(
            r"(?i)\b(not gated|ungated|takes judgement|only judgement|paired model runs)\b",
        )
        .expect("valid regex")
    });
    let mut out = Vec::new();
    for sc in &m.scorecards {
        let texts = std::iter::once((sc.name.clone(), sc.rationale.as_deref())).chain(
            sc.rules
                .iter()
                .map(|r| (format!("{}/{}", sc.name, r.name), r.rationale.as_deref())),
        );
        for (at, text) in texts {
            for sentence in text.unwrap_or_default().split(". ") {
                if words.is_match(sentence) {
                    out.push(format!("{at}: {}", sentence.trim().trim_end_matches('.')));
                }
            }
        }
    }
    out
}

/// The meta rule that already decides each root fact: the assessor cites it rather than judging
/// the fact again (docs/design/root-findings.md §5).
const GATED: [&str; 8] = [
    "unscoredFamilies: meta-portal/scores-every-part",
    "nestedRubrics: meta-portal/judges-each-chain-once",
    "refreshVerdicts: meta-portal/within-budget",
    "deterministicCandidates: meta-rubric/judgement-only",
    "campaigns (track, end date, length, milestone): meta-campaign",
    "campaigns (closed when past their end or met): health-campaign",
    "tracks (goal, scorecards, open campaigns): meta-track",
    "waivers (lapsed, needed, bounded, mitigated): meta-waiver",
];

/// What the committed results say about this portal's nodes: per meta card, how many reached each
/// level, and the nodes left at none (the first few, to cite). Cards on the root itself are left
/// out, so the rollup never reads its own score.
fn committed_levels(
    m: &Manifest,
    results: &Value,
    meta_cards: &BTreeSet<&str>,
) -> (Vec<String>, Vec<String>) {
    const WEAKEST: usize = 12;
    let portal = m.portal.name.as_str();
    let root_kinds = seikika_derive::model_kinds::model_families(m)
        .remove(&seikika_derive::model_kinds::ModelPart::Portal)
        .unwrap_or_default();
    // An id is this portal's when some part after a colon names it: `rule:<portal>/…`, and for an
    // assessment, the entity it judges (`assessment:<rubric>/rubric:<portal>/…`).
    let ours = |id: &str| {
        id.split(':')
            .skip(1)
            .any(|part| part == portal || part.starts_with(&format!("{portal}/")))
    };
    let (mut levels, mut weakest) = (Vec::new(), Vec::new());
    for sc in m.scorecards.iter().filter(|s| {
        meta_cards.contains(s.name.as_str())
            && !m
                .kinds
                .iter()
                .any(|k| s.targets_kind(k) && root_kinds.contains(k.name.as_str()))
    }) {
        let rows = results["results"][&sc.name].as_object();
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for (id, row) in rows.into_iter().flatten().filter(|(id, _)| ours(id)) {
            let level = row["level"].as_str().unwrap_or("unknown");
            if level == "skipped" {
                continue;
            }
            *counts.entry(level).or_default() += 1;
            if level == "none" {
                weakest.push(format!("{} · {id}", sc.name));
            }
        }
        if counts.is_empty() {
            continue;
        }
        let order = sc.levels.iter().rev().map(String::as_str).chain(["none"]);
        let parts: Vec<String> = order
            .filter_map(|l| counts.get(l).map(|n| format!("{n} {l}")))
            .collect();
        levels.push(format!("{}: {}", sc.name, parts.join(", ")));
    }
    let at_none = weakest.len();
    weakest.truncate(WEAKEST);
    if at_none > WEAKEST {
        weakest.push(format!("… {} more", at_none - WEAKEST));
    }
    (levels, weakest)
}

/// The meta-standards, whose levels the rollup reads: scorecards over the portal's own model and
/// over kinds that declare `role: meta` (D01M99MSSYG6AVHB0KMES4WRTK9).
fn meta_cards(m: &Manifest) -> BTreeSet<&str> {
    let meta = seikika_derive::model_kinds::meta_kinds(m);
    m.scorecards
        .iter()
        .filter(|s| seikika_derive::model_kinds::is_meta_scorecard(m, s, &meta))
        .map(|s| s.name.as_str())
        .collect()
}

/// The `portal` record for `m`, from its `rubric` records and, when given, its committed results.
pub(crate) fn record(
    m: &Manifest,
    rubrics: &[Record],
    results: Option<&Value>,
    review_hash: Option<String>,
) -> Record {
    let candidates: Vec<String> = rubrics
        .iter()
        .flat_map(|r| {
            let name = r.data["name"].as_str().unwrap_or_default().to_owned();
            r.data["deterministicCandidates"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(move |c| format!("{name}/{c}"))
        })
        .collect();
    let (levels, weakest) = results
        .map(|r| committed_levels(m, r, &meta_cards(m)))
        .unwrap_or_default();
    Record {
        kind: "portal",
        external_id: format!("portal:{}", m.portal.name),
        data: json!({
            "portal": m.portal.name, "name": m.portal.name,
            "deterministicCandidates": candidates,
            "deferredToJudgement": deferred_rationales(m),
            "gatedBy": GATED,
            // From the committed results: information for the root's assessor.
            "metaLevels": levels, "atNone": weakest,
            "reviewRubricHash": review_hash,
        }),
    }
}
