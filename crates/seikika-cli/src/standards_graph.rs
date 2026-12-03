//! The root of a portal's standards graph: one `portal` record that rolls up its children.
//!
//! A portal's standards form a graph: tracks hold scorecards, scorecards hold rules, rubrics judge
//! kinds, and kinds hold fields and point at their parents through to-one relations. The root
//! record summarises that graph from the child records `describe portal` already emits, so the
//! root question ("does it have good meta-standards?") is asked over one record with one line per
//! family, not over every node. Its hash covers only the graph's shape: which nodes exist and how
//! they connect. Writing an assessment, editing a rule's text or adding a fixture leaves it alone,
//! so the root is re-judged when the structure changes, and never because it was judged
//! (docs/design/standards-graph.md, D01M8Y571ZWW2ETYM027VJ8N5AX).

use seikika_model::Manifest;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Record families `describe portal` emits, in the order the root lists them. `assessment`
/// records come from the workspace connector, so any connector's counts for that family.
pub(crate) const FAMILIES: [&str; 10] = [
    "portal",
    "track",
    "campaign",
    "scorecard",
    "rule",
    "kind",
    "field",
    "connector",
    "rubric",
    "assessment",
];

/// The kinds each family is mapped into: from a connector that also sends `scorecard` records
/// (the one running `describe portal`), or, for assessments, from any connector.
/// The same rule that marks the portal's model kinds everywhere else
/// (`seikika_derive::model_kinds`, D01M8Y7GGW77FDT9PYVJ3GN129S).
pub(crate) fn family_kinds(m: &Manifest) -> BTreeMap<&'static str, BTreeSet<String>> {
    seikika_derive::model_kinds::model_families(m)
        .into_iter()
        .map(|(part, kinds)| {
            (
                part.as_str(),
                kinds.into_iter().map(str::to_owned).collect(),
            )
        })
        .collect()
}

/// Rubrics that judge a node whose parent, through a to-one relation, is judged too: the same
/// chain paid for twice, where judging the parent alone would name the child to fix.
fn nested_rubrics(m: &Manifest) -> Vec<String> {
    let mut judged: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for r in &m.rubrics {
        judged
            .entry(r.kind.as_str())
            .or_default()
            .push(r.name.as_str());
    }
    let mut out = Vec::new();
    for r in &m.rubrics {
        let Some(kind) = m.kinds.iter().find(|k| k.name == r.kind) else {
            continue;
        };
        for (rel, to) in kind.relations.iter().filter(|(_, to)| !to.many) {
            if let Some(parent) = judged.get(to.to.as_str())
                && to.to != r.kind
            {
                out.push(format!(
                    "{} on {}, under {} on {} ({rel})",
                    r.name,
                    r.kind,
                    parent.join(" and "),
                    to.to
                ));
            }
        }
    }
    out
}

/// The root's subject: what its questions read that judging can't change. That is the
/// graph's nodes and edges (kinds and their relations, which kind each scorecard and rubric is on,
/// and each rubric's criteria), each track's goal documents, each campaign's dates and status, and
/// the waivers. Rule text, fixtures, scores and assessments are left out.
fn shape(m: &Manifest) -> Value {
    json!({
        "kinds": m.kinds.iter().map(|k| json!([k.name,
            k.relations.iter().map(|(n, r)| json!([n, r.to, r.many])).collect::<Vec<_>>()])).collect::<Vec<_>>(),
        "tracks": m.tracks.iter().map(|t| json!([t.name,
            t.links.iter().map(|l| &l.url).collect::<Vec<_>>()])).collect::<Vec<_>>(),
        "campaigns": m.campaigns.iter().map(|c| json!([c.name, c.track, c.start, c.end, c.draft, c.status]))
            .collect::<Vec<_>>(),
        "scorecards": m.scorecards.iter().map(|s| json!([s.name, s.kind, s.track])).collect::<Vec<_>>(),
        "rubrics": m.rubrics.iter().map(|r| json!([r.name, r.kind,
            r.criteria.iter().map(|c| &c.name).collect::<Vec<_>>()])).collect::<Vec<_>>(),
        // The reason and the exit are what the root's assessor judges, so editing them is due.
        "waivers": m.waivers.iter().map(|w| json!([w.entity, w.scorecard, w.rule, w.decision,
            w.reason.trim(), w.category, w.expires, w.until.iter().map(|p| [&p.file, &p.sha256])
            .collect::<Vec<_>>()])).collect::<Vec<_>>(),
    })
}

/// What the committed results say about this portal's nodes: per meta card, how many reached each
/// level, and the nodes left at none (the first few, to cite). Cards on the root itself are left
/// out, so the rollup never reads its own score.
fn committed_levels(
    m: &Manifest,
    results: &Value,
    meta_cards: &BTreeSet<String>,
) -> (Vec<String>, Vec<String>) {
    const WEAKEST: usize = 12;
    let portal = m.portal.name.as_str();
    let root_kinds = family_kinds(m).remove("portal").unwrap_or_default();
    // An id is this portal's when some part after a colon names it: `rule:<portal>/…`, and for an
    // assessment, the entity it judges (`assessment:<rubric>/rubric:<portal>/…`).
    let ours = |id: &str| {
        id.split(':')
            .skip(1)
            .any(|part| part == portal || part.starts_with(&format!("{portal}/")))
    };
    let (mut levels, mut weakest) = (Vec::new(), Vec::new());
    for sc in m
        .scorecards
        .iter()
        .filter(|s| meta_cards.contains(&s.name) && !root_kinds.contains(&s.kind))
    {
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

/// Each track with its scorecards, campaigns and the goal documents it links.
fn track_facts(m: &Manifest) -> Vec<String> {
    m.tracks
        .iter()
        .map(|t| {
            let cards = m
                .scorecards
                .iter()
                .filter(|s| s.track.as_deref() == Some(&t.name));
            let campaigns = m
                .campaigns
                .iter()
                .filter(|c| c.track.as_deref() == Some(&t.name));
            let goals: Vec<String> = t
                .links
                .iter()
                .map(|l| format!("{} <{}>", l.title, l.url))
                .collect();
            format!(
                "{}: scorecards [{}]; campaigns [{}]; goals [{}]",
                t.name,
                cards
                    .map(|s| s.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                campaigns
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                goals.join("; ")
            )
        })
        .collect()
}

/// Each campaign's track, dates and status, and its shortfall in the committed results.
fn campaign_facts(m: &Manifest, results: Option<&Value>) -> Vec<String> {
    m.campaigns
        .iter()
        .map(|c| {
            let status = match (c.draft, c.status.as_deref()) {
                (true, _) => "draft",
                (_, Some(s)) => s,
                _ => "open",
            };
            let progress = results
                .map(|r| &r["campaigns"][&c.name])
                .filter(|p| p.is_object());
            let goals: Vec<String> = c
                .includes
                .iter()
                .map(|i| {
                    let mut g = format!(
                        "{} at least {}",
                        i.scorecard,
                        i.at_least.as_deref().unwrap_or("its first level")
                    );
                    if !i.rules.is_empty() {
                        g.push_str(&format!(" on {}", i.rules.join(", ")));
                    }
                    g
                })
                .collect();
            format!(
                "{} ({}, track {}, {} to {}; goals [{}]){}",
                c.name,
                status,
                c.track.as_deref().unwrap_or("none"),
                c.start.as_deref().unwrap_or("no start"),
                c.end.as_deref().unwrap_or("no end"),
                goals.join("; "),
                progress.map_or(String::new(), |p| format!(
                    ": {} of {} short",
                    p["short"].as_u64().unwrap_or(0),
                    p["inScope"].as_u64().unwrap_or(0)
                ))
            )
        })
        .collect()
}

/// Who owns each family's definitions, and the share that falls to the portal owner: a family
/// owned wholly by one group gives affected teams no say in it.
fn owner_facts(m: &Manifest) -> Vec<String> {
    let portal_owner = m.portal.owner.as_str();
    let line = |family: &str, owners: Vec<String>| {
        let mut by: BTreeMap<String, usize> = BTreeMap::new();
        for o in &owners {
            *by.entry(o.clone()).or_default() += 1;
        }
        let at_root = by.get(portal_owner).copied().unwrap_or(0);
        format!(
            "{family}: {at_root} of {} owned by the portal owner {portal_owner}; owners [{}]",
            owners.len(),
            by.iter()
                .map(|(o, n)| format!("{o} {n}"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let owner = |v: Value| v["owner"].as_str().unwrap_or("none").to_owned();
    vec![
        line(
            "scorecard",
            m.scorecards.iter().map(|s| owner(json!(s))).collect(),
        ),
        line("track", m.tracks.iter().map(|t| owner(json!(t))).collect()),
        line(
            "campaign",
            m.campaigns.iter().map(|c| c.owner.clone()).collect(),
        ),
    ]
}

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

/// Each rubric with what it costs and what it has found: committed assessments, those with a fail
/// or unsure verdict, and the verdicts a refresh costs.
fn rubric_facts(m: &Manifest, rubrics: &[&Value], tallies: &Tallies) -> Vec<String> {
    m.rubrics
        .iter()
        .map(|r| {
            let (n, findings) = tallies.get(&r.name).copied().unwrap_or_default();
            let verdicts = rubrics
                .iter()
                .find(|d| d["name"] == r.name.as_str())
                .and_then(|d| d["refreshVerdicts"].as_u64())
                .unwrap_or(0);
            format!(
                "{} on {}: {n} assessed, {findings} with a fail or unsure, {verdicts} verdicts to refresh",
                r.name, r.kind
            )
        })
        .collect()
}

/// For each judged kind, the parents it points at through to-one relations: where its rubric
/// could move up to.
fn judged_parents(m: &Manifest) -> Vec<String> {
    let judged: BTreeSet<&str> = m.rubrics.iter().map(|r| r.kind.as_str()).collect();
    m.kinds
        .iter()
        .filter(|k| judged.contains(k.name.as_str()))
        .map(|k| {
            let parents: Vec<String> = k
                .relations
                .iter()
                .filter(|(_, r)| !r.many && r.to != k.name)
                .map(|(n, r)| format!("{} ({n})", r.to))
                .collect();
            if parents.is_empty() {
                format!("{}: no parent", k.name)
            } else {
                format!("{} → {}", k.name, parents.join(", "))
            }
        })
        .collect()
}

/// Valid, unambiguous committed assessments per rubric, on any version of it: how many, and how
/// many have a fail or unsure verdict.
pub(crate) type Tallies = BTreeMap<String, (usize, usize)>;

pub(crate) fn tallies(local: &crate::portal::Local) -> Tallies {
    let mut out = Tallies::new();
    for (doc, _) in crate::model::valid_assessments(local) {
        let Some(rubric) = doc["rubric"].as_str() else {
            continue;
        };
        let finding = doc["verdicts"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|v| v["verdict"] != "pass");
        let t = out.entry(rubric.to_owned()).or_default();
        t.0 += 1;
        t.1 += usize::from(finding);
    }
    out
}

/// The `portal` record for `local`, as `(record kind, external id, data)`, rolled up from the
/// child `records` already described and, when given, the committed results.
pub(crate) fn root(
    local: &crate::portal::Local,
    records: &[(String, String, Value)],
    results: Option<(&Value, &BTreeSet<String>)>,
) -> (String, String, Value) {
    let m = &local.manifest;
    (
        "portal".into(),
        format!("portal:{}", m.portal.name),
        portal_record(m, records, &tallies(local), results),
    )
}

/// The root record for the portal `m`, summarising the child records already in `records`, the
/// committed assessments' `tallies` and, when given, the committed results of the meta cards.
fn portal_record(
    m: &Manifest,
    records: &[(String, String, Value)],
    tallies: &Tallies,
    results: Option<(&Value, &BTreeSet<String>)>,
) -> Value {
    let mut counts: BTreeMap<&str, usize> = FAMILIES.iter().map(|f| (*f, 0)).collect();
    for (family, _, _) in records {
        if let Some(n) = counts.get_mut(family.as_str()) {
            *n += 1;
        }
    }
    counts.insert("portal", 1);
    counts.insert("assessment", tallies.values().map(|t| t.0).sum());
    let kinds = family_kinds(m);
    let scored: BTreeSet<&str> = m.scorecards.iter().map(|s| s.kind.as_str()).collect();
    let judged: BTreeSet<&str> = m.rubrics.iter().map(|r| r.kind.as_str()).collect();
    let covered = |family: &str, by: &BTreeSet<&str>| -> bool {
        kinds
            .get(family)
            .is_some_and(|ks| ks.iter().any(|k| by.contains(k.as_str())))
    };
    // A family with nodes and no scorecard over the kind they map into has no meta-standard.
    let unscored: Vec<&str> = FAMILIES
        .iter()
        .copied()
        .filter(|f| counts[f] > 0 && !covered(f, &scored))
        .collect();
    let rubrics: Vec<&Value> = records
        .iter()
        .filter(|(family, _, _)| family == "rubric")
        .map(|(_, _, data)| data)
        .collect();
    let candidates: Vec<String> = rubrics
        .iter()
        .flat_map(|r| {
            let name = r["name"].as_str().unwrap_or_default().to_owned();
            r["deterministicCandidates"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(move |c| format!("{name}/{c}"))
        })
        .collect();
    let verdicts: u64 = rubrics
        .iter()
        .filter_map(|r| r["refreshVerdicts"].as_u64())
        .sum();
    let (levels, weakest) = results
        .map(|(r, cards)| committed_levels(m, r, cards))
        .unwrap_or_default();
    json!({
        "portal": m.portal.name, "name": m.portal.name, "owner": m.portal.owner,
        "nodes": FAMILIES.iter().map(|f| format!("{f}: {}", counts[f])).collect::<Vec<_>>(),
        "unscoredFamilies": unscored,
        "judgedFamilies": FAMILIES.iter().filter(|f| covered(f, &judged)).collect::<Vec<_>>(),
        "rubrics": rubric_facts(m, &rubrics, tallies),
        "judgedParents": judged_parents(m),
        "nestedRubrics": nested_rubrics(m),
        "tracks": track_facts(m),
        "refreshVerdicts": verdicts,
        "deterministicCandidates": candidates,
        "waivers": m.waivers.iter().map(|w| format!("{} · {}/{}: {} ({})",
            w.entity, w.scorecard, w.rule, w.reason.trim(), w.decision)).collect::<Vec<_>>(),
        "campaigns": campaign_facts(m, results.map(|(r, _)| r)),
        "owners": owner_facts(m),
        "deferredToJudgement": deferred_rationales(m),
        "gatedBy": GATED,
        // From the committed results, when `describe portal --results` names them: information for
        // the root's assessor, outside the hash.
        "metaLevels": levels, "atNone": weakest,
        "reviewRubricHash": crate::model::review_rubric_hash(m, "portal-quality"),
        "hash": crate::model::hash(&shape(m)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(extra: Value) -> Manifest {
        let mut doc = json!({
            "apiVersion": "seikika.com/v1",
            "portal": {"name": "demo", "owner": "group:x", "seikika": "0"},
            "kinds": [
                {"name": "Scorecard", "identityFrom": [], "sources": {"default": []},
                 "fields": {"name": {"type": "string"}},
                 "map": [{"from": "meta/scorecard", "id": "record.name", "set": "{}"}]},
                {"name": "Rule", "identityFrom": [], "sources": {"default": []},
                 "fields": {"name": {"type": "string"}},
                 "relations": {"ruleOf": {"to": "Scorecard"}},
                 "map": [{"from": "meta/rule", "id": "record.name", "set": "{}"}]},
            ],
        });
        for (k, v) in extra.as_object().unwrap() {
            doc[k] = v.clone();
        }
        serde_json::from_value(doc).expect("manifest")
    }

    fn rubric(name: &str, kind: &str) -> Value {
        json!({"name": name, "kind": kind, "description": "d",
               "criteria": [{"name": "c", "question": "Is it sound?"}]})
    }

    #[test]
    fn root_lists_owner_shares_and_rationales_left_to_judgement() {
        let m = manifest(json!({"scorecards": [
            {"name": "a", "kind": "Scorecard", "owner": "group:x", "levels": ["bronze"],
             "rationale": "Speed needs a live portal and is not gated. Form is.",
             "rules": [{"name": "r", "level": "bronze", "check": "true"}]},
            {"name": "b", "kind": "Scorecard", "owner": "group:y", "levels": ["bronze"],
             "rules": [{"name": "r", "level": "bronze", "check": "true",
                        "rationale": "Whether it reads well takes judgement."}]},
        ]}));
        assert_eq!(
            owner_facts(&m)[0],
            "scorecard: 1 of 2 owned by the portal owner group:x; owners [group:x 1, group:y 1]"
        );
        assert_eq!(
            deferred_rationales(&m),
            [
                "a: Speed needs a live portal and is not gated",
                "b/r: Whether it reads well takes judgement",
            ]
        );
    }

    #[test]
    fn judging_a_node_and_its_parent_is_nested() {
        let m = manifest(json!({"rubrics": [rubric("sq", "Scorecard"), rubric("rq", "Rule")]}));
        assert_eq!(
            nested_rubrics(&m),
            ["rq on Rule, under sq on Scorecard (ruleOf)"]
        );
        let m = manifest(json!({"rubrics": [rubric("sq", "Scorecard")]}));
        assert!(nested_rubrics(&m).is_empty());
    }

    #[test]
    fn a_family_with_nodes_and_no_scorecard_is_unscored() {
        let m = manifest(json!({}));
        let records = vec![
            ("scorecard".to_owned(), "s".to_owned(), json!({})),
            ("rule".to_owned(), "r".to_owned(), json!({})),
        ];
        let root = portal_record(&m, &records, &Tallies::new(), None);
        assert_eq!(
            root["unscoredFamilies"],
            json!(["portal", "scorecard", "rule"])
        );
        assert_eq!(root["nodes"][4], "rule: 1");
    }

    /// The root's subject is the graph's shape: judging it, or any node under it, never makes it
    /// due again (D01M8Y571ZWW2ETYM027VJ8N5AX).
    #[test]
    fn assessments_and_rubric_text_leave_the_root_hash_alone() {
        let mut a = manifest(json!({"rubrics": [rubric("sq", "Scorecard")]}));
        let before = portal_record(&a, &[], &Tallies::new(), None)["hash"].clone();
        assert_eq!(
            portal_record(&a, &[], &[("sq".to_owned(), (42, 3))].into(), None)["hash"],
            before
        );
        a.rubrics[0].criteria[0].question = "Is it sound for its readers?".into();
        a.rubrics[0].description = Some("Another description.".into());
        assert_eq!(
            portal_record(&a, &[], &Tallies::new(), None)["hash"],
            before
        );
        // A waiver is an exception the root judges, so a new one makes it due.
        let mut w = manifest(json!({"rubrics": [rubric("sq", "Scorecard")]}));
        w.waivers.push(seikika_model::manifest::Waiver {
            entity: "rule:demo/s/r".into(),
            scorecard: "meta-rule".into(),
            rule: "tested".into(),
            decision: "D1".into(),
            reason: "r".into(),
            category: None,
            expires: Some("2027-01-31".into()),
            until: vec![],
            mitigations: vec![],
            lapsed: None,
        });
        assert_ne!(
            portal_record(&w, &[], &Tallies::new(), None)["hash"],
            before
        );
        let b = manifest(json!({"rubrics": [rubric("sq", "Scorecard"), rubric("rq", "Rule")]}));
        assert_ne!(
            portal_record(&b, &[], &Tallies::new(), None)["hash"],
            before
        );
    }
}
