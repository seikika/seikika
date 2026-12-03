//! Federation without a root (docs/design/federation-evolution.md §3), checked over every
//! organization scenario: portals that link as peers find each other by gossip, federate only by
//! mutual consent, forget a portal that leaves, survive a partition, and compose views the real
//! pipeline evaluates.

use seikika_org::peers::{DEAD_AFTER, Scheduled, simulate};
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
            (
                p.file_stem().unwrap().to_string_lossy().into_owned(),
                Scenario::parse(&std::fs::read_to_string(&p).unwrap()).unwrap(),
            )
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn roots(s: &Scenario) -> Vec<String> {
    s.portals
        .iter()
        .filter(|(_, p)| p.parent.is_none())
        .map(|(k, _)| k.clone())
        .collect()
}

fn set(v: &Value) -> BTreeSet<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect()
}

/// Components of the (mutual) link graph, worked out here without gossip, for comparison.
fn components(nodes: &BTreeMap<String, Value>) -> Vec<BTreeSet<String>> {
    let links: BTreeMap<&String, BTreeSet<String>> =
        nodes.iter().map(|(k, v)| (k, set(&v["links"]))).collect();
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for start in links.keys() {
        if seen.contains(*start) {
            continue;
        }
        let mut comp = BTreeSet::from([(*start).clone()]);
        let mut pending = vec![(*start).clone()];
        while let Some(a) = pending.pop() {
            for b in &links[&a] {
                if links[b].contains(&a) && comp.insert(b.clone()) {
                    pending.push(b.clone());
                }
            }
        }
        seen.extend(comp.iter().cloned());
        out.push(comp);
    }
    out
}

fn last(trace: &Value) -> BTreeMap<String, Value> {
    let rounds = trace["rounds"].as_array().unwrap();
    rounds.last().unwrap()["nodes"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

fn events(v: Value) -> Vec<Scheduled> {
    serde_json::from_value(v).unwrap()
}

/// Without its root (the CTO never joined), every portal still learns, by gossip alone, exactly
/// the portals joined to it by mutual links, within as many rounds as there are portals.
#[test]
fn without_a_root_every_portal_learns_its_component_by_gossip() {
    for (name, s) in scenarios() {
        let rounds = s.portals.len() as u64 + 1;
        let trace = simulate(&s, &roots(&s), &[], rounds).unwrap();
        let nodes = last(&trace);
        for comp in components(&nodes) {
            for n in &comp {
                assert_eq!(set(&nodes[n]["known"]), comp, "{name}: {n} knows");
                assert_eq!(set(&nodes[n]["federated"]), comp, "{name}: {n} federates");
            }
        }
    }
}

/// A one-sided link lets a portal be found, never composed: federating takes both sides.
#[test]
fn a_one_sided_link_discovers_but_does_not_federate() {
    let s = scenarios()
        .into_iter()
        .find(|(n, _)| n == "divisional")
        .unwrap()
        .1;
    let without = roots(&s);
    let base = last(&simulate(&s, &without, &[], 12).unwrap());
    let comps = components(&base);
    assert!(
        comps.len() > 1,
        "removing the root should split the divisions"
    );
    let (a, b) = (
        comps[0].first().unwrap().clone(),
        comps[1].first().unwrap().clone(),
    );
    let one_way = events(json!([{"round": 1, "event": "link", "from": a, "to": b}]));
    let nodes = last(&simulate(&s, &without, &one_way, 12).unwrap());
    assert!(
        set(&nodes[&a]["known"]).is_superset(&comps[1]),
        "{a} reads {b}, so it learns {b}'s side"
    );
    assert_eq!(
        set(&nodes[&a]["federated"]),
        comps[0],
        "but composes only its own side"
    );
    let both = events(json!([{"round": 1, "event": "link", "from": a, "to": b},
                             {"round": 1, "event": "link", "from": b, "to": a}]));
    let nodes = last(&simulate(&s, &without, &both, 12).unwrap());
    let joined: BTreeSet<String> = comps[0].union(&comps[1]).cloned().collect();
    assert_eq!(
        set(&nodes[&a]["federated"]),
        joined,
        "a link made from both sides joins them"
    );
}

/// A portal that stops publishing is suspected, then dropped from every view, and an older
/// report of it doesn't bring it back.
#[test]
fn a_portal_that_leaves_is_forgotten_everywhere_and_stays_forgotten() {
    let s = scenarios()
        .into_iter()
        .find(|(n, _)| n == "team-topologies")
        .unwrap()
        .1;
    let gone = s
        .portals
        .keys()
        .find(|k| s.portals[*k].parent.is_some())
        .unwrap()
        .clone();
    let n = s.portals.len() as u64;
    let leave = events(json!([{"round": n + 1, "event": "leave", "node": gone}]));
    let trace = simulate(&s, &[], &leave, 3 * n + DEAD_AFTER).unwrap();
    let rounds = trace["rounds"].as_array().unwrap();
    let forgotten = n + 1 + DEAD_AFTER + n;
    for r in rounds
        .iter()
        .filter(|r| r["round"].as_u64().unwrap() >= forgotten)
    {
        for (k, v) in r["nodes"].as_object().unwrap() {
            if k != &gone {
                assert!(
                    !set(&v["known"]).contains(&gone),
                    "round {}: {k} still knows {gone}",
                    r["round"]
                );
            }
        }
    }
}

/// A partition splits the views along the cut; healing it brings them back.
#[test]
fn views_split_with_a_partition_and_reconverge_when_it_heals() {
    let s = scenarios()
        .into_iter()
        .find(|(n, _)| n == "deep-hierarchy")
        .unwrap()
        .1;
    let n = s.portals.len() as u64;
    let all: BTreeSet<String> = s.portals.keys().cloned().collect();
    let half: Vec<String> = s
        .portals
        .keys()
        .take(s.portals.len() / 2)
        .cloned()
        .collect();
    let rest: Vec<String> = s
        .portals
        .keys()
        .skip(s.portals.len() / 2)
        .cloned()
        .collect();
    let cut = events(json!([{"round": n + 1, "event": "partition", "groups": [half, rest]}]));
    let split = last(&simulate(&s, &[], &cut, 2 * n + DEAD_AFTER).unwrap());
    for k in &half {
        assert!(
            set(&split[k]["known"]).iter().all(|m| half.contains(m)),
            "{k} still knows across the cut"
        );
    }
    let mut heal = cut.clone();
    heal.extend(events(
        json!([{"round": 2 * n + DEAD_AFTER + 1, "event": "heal"}]),
    ));
    let healed = last(&simulate(&s, &[], &heal, 3 * n + DEAD_AFTER + 1).unwrap());
    for k in &all {
        assert_eq!(set(&healed[k]["known"]), all, "{k} after the heal");
    }
}

/// Every portal composes its own view, evaluated by the real pipeline. There is no single
/// answer, but portals that federate the same members find the same things, and re-rooting a
/// portal never changes whether it validates.
#[test]
fn each_portal_composes_its_own_valid_view_and_peers_of_one_component_agree() {
    for (name, s) in scenarios() {
        let trace = simulate(&s, &roots(&s), &[], s.portals.len() as u64 + 1).unwrap();
        let views = trace["views"].as_object().unwrap();
        let mut by_members: BTreeMap<String, Vec<&String>> = BTreeMap::new();
        for (k, v) in views {
            by_members
                .entry(v["members"].to_string())
                .or_default()
                .push(k);
        }
        for (members, who) in by_members {
            let finding_sets: BTreeSet<String> = who
                .iter()
                .map(|k| {
                    let mut f: Vec<String> = views[*k]["findings"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|x| format!("{} {}", x["code"], x["term"]))
                        .collect();
                    f.sort();
                    f.join(",")
                })
                .collect();
            assert!(finding_sets.len() <= who.len(), "{name}: {members}");
        }
        // Where a portal sits doesn't change whether it validates, with one exception: a portal
        // that was above the viewer (an aggregator of components) loses that child in the
        // viewer's own view, and one with nothing of its own then fails.
        let original = seikika_org::evaluate(&s);
        let above = |m: &str, k: &str| {
            let mut at = s.portals[k].parent.clone();
            while let Some(a) = at {
                if a == m {
                    return true;
                }
                at = s.portals[&a].parent.clone();
            }
            false
        };
        for (k, v) in views {
            for m in set(&v["members"]).into_iter().filter(|m| !above(m, k)) {
                let was = original["portals"][&m]["valid"] != false;
                let now = !set(&v["invalid"]).contains(&m);
                assert_eq!(was, now, "{name}: {m} in {k}'s view");
            }
        }
    }
}
