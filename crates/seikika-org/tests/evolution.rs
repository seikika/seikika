//! Change as a protocol (docs/design/federation-evolution.md §5), checked against the real
//! pipeline over every organization scenario: every reorganization the gallery allows, and
//! changes to a standard made in place or rolled out.

use seikika_org::evolve::{Change, plan, simulate};
use seikika_org::scenario::Scenario;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn scenarios() -> Vec<(String, Scenario)> {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/enterprise-federation/orgs");
    let mut out: Vec<(String, Scenario)> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "yaml"))
        .map(|p| {
            let text = std::fs::read_to_string(&p).unwrap();
            (
                p.file_stem().unwrap().to_string_lossy().into_owned(),
                Scenario::parse(&text).unwrap(),
            )
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Every move of a non-root portal under a portal that is not its parent and not below it.
fn moves(s: &Scenario) -> Vec<(String, String)> {
    let below = |a: &str, b: &str| {
        let mut at = Some(b.to_owned());
        while let Some(k) = at {
            if k == a {
                return true;
            }
            at = s.portals[&k].parent.clone();
        }
        false
    };
    let mut out = Vec::new();
    for (p, spec) in &s.portals {
        for q in s.portals.keys() {
            if spec.parent.is_some() && p != q && spec.parent.as_deref() != Some(q) && !below(p, q)
            {
                out.push((p.clone(), q.clone()));
            }
        }
    }
    out
}

fn run(s: &Scenario, change: &Change, planned: bool) -> Value {
    simulate(s, &plan(s, change, planned).unwrap()).unwrap()
}

/// A reorganization made by two owners on their own (the old parent drops the portal, the new
/// one picks it up) passes through states that break the federation; the same move made as a
/// joint-then-commit protocol either never leaves a valid state or stops, before it would,
/// on a conflict only people can decide.
#[test]
fn a_planned_reorganization_never_passes_through_an_invalid_state() {
    let (mut total, mut naive_broken, mut done, mut blocked) = (0, 0, 0, 0);
    let mut why_naive: BTreeMap<String, usize> = BTreeMap::new();
    let mut why_blocked: BTreeMap<String, usize> = BTreeMap::new();
    // Every fourth move by default (a debug build evaluates each state in full);
    // SEIKIKA_EVOLUTION_ALL=1 runs all of them.
    let stride = if std::env::var_os("SEIKIKA_EVOLUTION_ALL").is_some() {
        1
    } else {
        4
    };
    for (name, s) in scenarios() {
        for (p, q) in moves(&s).into_iter().step_by(stride) {
            total += 1;
            let change = Change::Reorg {
                portal: p.clone(),
                to: q.clone(),
            };
            let naive = run(&s, &change, false);
            if naive["ok"] != true {
                naive_broken += 1;
                for (inv, v) in naive["invariants"].as_object().unwrap() {
                    if v["held"] == false {
                        *why_naive.entry(inv.clone()).or_default() += 1;
                    }
                }
                // What is still wrong once both owners have acted.
                let last = naive["states"].as_array().unwrap().last().unwrap();
                let codes: BTreeSet<&str> = last["errors"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|e| e["code"].as_str())
                    .collect();
                if !codes.is_empty() {
                    *why_naive.entry("final".into()).or_default() += 1;
                }
                for code in codes {
                    *why_naive.entry(format!("final: {code}")).or_default() += 1;
                }
            }
            let planned = run(&s, &change, true);
            for (inv, v) in planned["invariants"].as_object().unwrap() {
                assert_eq!(
                    v["held"], true,
                    "{name}: {p} under {q}: planned broke {inv}: {planned}"
                );
            }
            match &planned["blocked"] {
                Value::Null => done += 1,
                b => {
                    blocked += 1;
                    for e in b["errors"].as_array().unwrap() {
                        *why_blocked
                            .entry(e["code"].as_str().unwrap().to_owned())
                            .or_default() += 1;
                    }
                }
            }
        }
    }
    eprintln!(
        "{total} moves: naive broke {naive_broken} ({why_naive:?}); planned finished {done}, stopped {blocked} ({why_blocked:?})"
    );
    assert!(
        naive_broken > 0,
        "the naive way should show what goes wrong"
    );
    // What stops a planned move is a decision only people can make: a vocabulary conflict in
    // the new parent, or a parent the move would leave with nothing (`schema`: no kinds). A path
    // is never the reason: the commit rewrites them.
    for code in why_blocked.keys() {
        assert!(
            code.starts_with("namespace.") || code.starts_with("term.") || code == "schema",
            "{code}"
        );
        assert_ne!(code, "term.alias", "a path should have been rewritten");
    }
    assert_eq!(done + blocked, total);
}

fn version_skew() -> Scenario {
    scenarios()
        .into_iter()
        .find(|(n, _)| n == "version-skew")
        .unwrap()
        .1
}

/// Changing a published field's type, rolled out portal by portal, would put two types of one
/// field in use under one parent; the planned rollout stops before that state.
#[test]
fn a_breaking_field_change_stops_before_portals_disagree() {
    let s = version_skew();
    let change = Change::Evolve {
        package: "ci@1".into(),
        versions: vec![
            json!({"/kindExtensions/0/fields/minutes": {"type": "string"}})
                .as_object()
                .unwrap()
                .clone(),
        ],
    };
    let planned = run(&s, &change, true);
    let blocked = &planned["blocked"];
    assert!(blocked.is_object(), "{planned}");
    assert!(
        blocked["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "namespace.breaking"),
        "{blocked}"
    );
    assert_eq!(
        planned["ok"], true,
        "every state it entered held: {planned}"
    );
}

/// A rename as expand then contract: add the field under its new name and move its readers,
/// adopt that portal by portal, then drop the old field. Every state holds every invariant.
#[test]
fn expand_then_contract_keeps_every_state_valid() {
    let s = version_skew();
    // Rename `minutes` to `durationMinutes`. Expand: add the new field, fill both, and move the
    // rule that reads it. Contract: stop filling the old one and drop it.
    let expand = json!({
        "/kindExtensions/0/fields/durationMinutes": {"type": "integer"},
        "/kindExtensions/0/map/0/set": "{'signed': record.signed, 'minutes': record.minutes, 'durationMinutes': record.minutes}",
        "/scorecards/0/rules/1/check": "has(entity.ci.durationMinutes) && entity.ci.durationMinutes <= 10",
    });
    let contract = json!({
        "/kindExtensions/0/fields/minutes": null,
        "/kindExtensions/0/map/0/set": "{'signed': record.signed, 'durationMinutes': record.minutes}",
    });
    let change = Change::Evolve {
        package: "ci@1".into(),
        versions: vec![
            expand.as_object().unwrap().clone(),
            contract.as_object().unwrap().clone(),
        ],
    };
    let planned = run(&s, &change, true);
    assert_eq!(planned["blocked"], Value::Null, "{planned}");
    assert_eq!(planned["ok"], true, "{}", planned["invariants"]);
}

/// Tightening a rule in place drops levels in every portal at once, and nobody accepted them;
/// rolled out, each portal's owner accepts their own drop when they adopt.
#[test]
fn a_tighter_rule_regresses_everyone_at_once_in_place_but_each_owner_accepts_their_own_when_rolled_out()
 {
    let s = version_skew();
    let tighter =
        json!({"/scorecards/0/rules/1/check": "has(entity.ci.minutes) && entity.ci.minutes <= 1"});
    let change = Change::Evolve {
        package: "ci@1".into(),
        versions: vec![tighter.as_object().unwrap().clone()],
    };
    let naive = run(&s, &change, false);
    assert_eq!(naive["invariants"]["valid"]["held"], true);
    assert_eq!(naive["invariants"]["accepted"]["held"], false, "{naive}");
    let planned = run(&s, &change, true);
    assert_eq!(planned["ok"], true, "{}", planned["invariants"]);
    let drops: usize = planned["states"]
        .as_array()
        .unwrap()
        .iter()
        .map(|st| st["regressions"].as_array().unwrap().len())
        .sum();
    assert!(drops > 0, "the tighter rule should cost someone a level");
}

/// Removing a field that a rule still reads is stopped: readers move before the field goes.
#[test]
fn a_field_is_not_removed_while_a_rule_still_reads_it() {
    let s = version_skew();
    let contract = json!({"/kindExtensions/0/fields/minutes": null});
    let change = Change::Evolve {
        package: "ci@1".into(),
        versions: vec![contract.as_object().unwrap().clone()],
    };
    let planned = run(&s, &change, true);
    let codes: Vec<&str> = planned["blocked"]["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"cel.field"), "{codes:?}");
}

/// What a kind means survives the move: a declaration about the moved subtree goes with it, so
/// the root still reads settlement's Book as the shared Ledger.
#[test]
fn a_term_keeps_its_meaning_at_the_root_after_a_reorganization() {
    let s = scenarios()
        .into_iter()
        .find(|(n, _)| n == "deep-hierarchy")
        .unwrap()
        .1;
    let meaning =
        |s: &Scenario| seikika_org::evaluate(s)["views"]["company"]["terms"]["Ledger"].clone();
    let before = meaning(&s);
    let p = plan(
        &s,
        &Change::Reorg {
            portal: "settlement".into(),
            to: "company".into(),
        },
        true,
    )
    .unwrap();
    assert!(p.blocked.is_none());
    let mut after = s.clone();
    for step in &p.steps {
        for e in &step.edits {
            seikika_org::evolve::apply(&mut after, e).unwrap();
        }
    }
    let now = meaning(&after);
    eprintln!("before {before}\nafter  {now}");
    let sources = |v: &Value| v["sources"].to_string();
    assert!(
        sources(&before).contains("settlement") && sources(&now).contains("settlement"),
        "{before} → {now}"
    );
    assert_eq!(before["meaning"], now["meaning"]);
}

/// The simulator's presets (examples/enterprise-federation/changes.yaml) do what their stories
/// say: the site shows them, so a preset whose outcome moves is a broken page.
#[test]
fn every_preset_behaves_as_its_story_says() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/enterprise-federation/changes.yaml");
    let presets: Value = serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let by_name: BTreeMap<String, Scenario> = scenarios().into_iter().collect();
    for p in presets["changes"].as_array().unwrap() {
        let s = &by_name[p["scenario"].as_str().unwrap()];
        let change: Change = serde_json::from_value(p["change"].clone()).unwrap();
        let name = p["name"].as_str().unwrap();
        let naive = run(s, &change, false);
        assert_eq!(
            naive["ok"], p["expect"]["naive"],
            "{name}: naive {}",
            naive["invariants"]
        );
        let planned = run(s, &change, true);
        assert_eq!(
            planned["ok"], true,
            "{name}: every state a plan enters holds: {}",
            planned["invariants"]
        );
        let blocked = !planned["blocked"].is_null();
        assert_eq!(
            blocked,
            p["expect"]["planned"] == "blocked",
            "{name}: blocked {}",
            planned["blocked"]
        );
    }
    for p in presets["peers"].as_array().unwrap() {
        let s = &by_name[p["scenario"].as_str().unwrap()];
        let without: Vec<String> = serde_json::from_value(p["without"].clone()).unwrap_or_default();
        let events: Vec<seikika_org::peers::Scheduled> =
            serde_json::from_value(p["events"].clone()).unwrap();
        let trace =
            seikika_org::peers::simulate(s, &without, &events, p["rounds"].as_u64().unwrap())
                .unwrap();
        let last = trace["rounds"].as_array().unwrap().last().unwrap();
        for (node, want) in p["expect"]["federated"].as_object().unwrap() {
            assert_eq!(
                last["nodes"][node]["federated"], *want,
                "{}: {node}",
                p["name"]
            );
        }
    }
}
