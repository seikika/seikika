//! Every organization scenario in `examples/enterprise-federation/orgs/` must build, pass its own
//! assertions and match its reviewed summary in `expected/`. Add a scenario by adding a file;
//! write its summary with `SEIKIKA_ORG_WRITE=1 cargo test -p seikika-org` and review the diff.

use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/enterprise-federation")
}

/// The organization shapes the gallery's finder offers (npm/site/src/lib/federation.ts).
const GROUPINGS: &[&str] = &[
    "platform",
    "product",
    "function",
    "matrix",
    "community",
    "hierarchy",
    "self-managed",
    "assurance",
    "portfolio",
    "acquisition",
    "region",
    "open-source",
    "code-structure",
    "rollout",
];

#[test]
fn every_scenario_holds() {
    let write = std::env::var_os("SEIKIKA_ORG_WRITE").is_some();
    let only = std::env::var("SEIKIKA_ORG").ok();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(root().join("orgs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "yaml"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    let mut failures = Vec::new();
    for path in paths {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        if only.as_ref().is_some_and(|o| o != &name) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let result = seikika_org::evaluate_text(&text);
        if result["name"] != name.as_str() {
            failures.push(format!("{name}: `name` must match the file name"));
        }
        // A real scenario is clean: warnings are for the failing corpus.
        for i in result["issues"].as_array().into_iter().flatten() {
            failures.push(format!(
                "{name}: {} {}: {}",
                i["severity"], i["code"], i["message"]
            ));
        }
        // The gallery finds a scenario by these, so every scenario needs them.
        if result["recognize"].as_str().is_none_or(str::is_empty) {
            failures.push(format!(
                "{name}: add `recognize`, one sentence for the gallery"
            ));
        }
        let groupings = result["grouping"].as_array().cloned().unwrap_or_default();
        if groupings.is_empty() {
            failures.push(format!("{name}: add at least one `grouping`"));
        }
        for g in groupings.iter().filter_map(|g| g.as_str()) {
            if !GROUPINGS.contains(&g) {
                failures.push(format!(
                    "{name}: unknown grouping {g}; use one of {GROUPINGS:?}"
                ));
            }
        }
        for e in result["scenarioErrors"].as_array().into_iter().flatten() {
            failures.push(format!("{name}: {e}"));
        }
        // An invalid portal must be on purpose: some assertion has to name it.
        let asserted: String = text
            .split("\nassert:")
            .nth(1)
            .unwrap_or_default()
            .to_owned();
        for (key, p) in result["portals"].as_object().into_iter().flatten() {
            if p["valid"] == false && !asserted.contains(key.as_str()) {
                failures.push(format!(
                    "{name}: portal {key} is invalid and no assertion names it: {}",
                    p["diagnostics"]
                ));
            }
        }
        // A record that fails to map is dropped silently from the catalog: never by accident.
        for (key, p) in result["portals"].as_object().into_iter().flatten() {
            let diagnostics = p["deriveDiagnostics"].as_array().map_or(0, Vec::len);
            if diagnostics > 0 && !asserted.contains("deriveDiagnostics") {
                failures.push(format!(
                    "{name}: portal {key} has derive diagnostics: {}",
                    p["deriveDiagnostics"]
                ));
            }
        }
        for a in result["assertions"].as_array().into_iter().flatten() {
            if a["passed"] != true {
                failures.push(format!("{name}: {}: {}", a["name"], a["error"]));
            }
        }
        let summary = serde_json::to_string_pretty(&seikika_org::summary(&result)).unwrap() + "\n";
        let expected = root().join("expected").join(format!("{name}.json"));
        if write {
            std::fs::create_dir_all(expected.parent().unwrap()).unwrap();
            std::fs::write(&expected, &summary).unwrap();
        } else {
            match std::fs::read_to_string(&expected) {
                Ok(have) if have == summary => {}
                Ok(_) => failures.push(format!(
                    "{name}: the summary changed; rerun with SEIKIKA_ORG_WRITE=1 and review the diff"
                )),
                Err(_) => failures.push(format!(
                    "{name}: no expected/{name}.json; write it with SEIKIKA_ORG_WRITE=1"
                )),
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

const TINY: &str = r#"
name: tiny
title: Tiny
pattern: Test
summary: One team, one portal.
teams: [{id: a, title: A, type: stream-aligned}]
packages:
  p:
    owner: a
    version: 1.0.0
    manifest:
      connectors: [{name: inv, package: builtin:git-files, runtime: remote, records: [svc]}]
      kinds:
        - {name: Service, identityFrom: [connector:inv], fields: {ok: {type: boolean}},
           sources: {default: [connector:inv]},
           map: [{from: inv/svc, id: "'s:' + record.name", set: "{'ok': record.ok}"}]}
      scorecards:
        - {name: ok, kind: Service, levels: [bronze], rules: [{name: ok, level: bronze, check: entity.ok}]}
world:
  inv/svc: [{name: x, ok: true}, {name: y, ok: false}]
portals:
  root: {owner: a, include: [p], scope: {inv: "record.name == 'x'"}}
assert:
  - {name: scoped, expect: "portals.root.scores.ok == {'s:x': 'bronze'}"}
  - {name: false on purpose, expect: "portals.root.scores.ok['s:x'] == 'none'"}
  - {name: broken on purpose, expect: "portals.root.nope.nope"}
"#;

#[test]
fn false_and_broken_assertions_fail_and_owners_default_to_the_team() {
    let r = seikika_org::evaluate_text(TINY);
    let passed: Vec<bool> = r["assertions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["passed"] == true)
        .collect();
    assert_eq!(passed, [true, false, false]);
    assert_eq!(r["ok"], false);
    assert_eq!(r["portals"]["root"]["scorecards"][0]["owner"], "group:a");
    assert_eq!(r["portals"]["root"]["scorecards"][0]["package"], "p");
}

#[test]
fn structural_mistakes_are_reported_before_anything_runs() {
    let broken = TINY.replace("owner: a, include: [p]", "owner: nobody, include: [q]");
    let r = seikika_org::evaluate_text(&broken);
    let errors = r["scenarioErrors"].to_string();
    assert!(
        errors.contains("unknown owner team nobody") && errors.contains("unknown package q"),
        "{errors}"
    );
}

fn scenarios() -> Vec<(String, seikika_org::scenario::Scenario)> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(root().join("orgs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "yaml"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            let s = seikika_org::scenario::Scenario::parse(&std::fs::read_to_string(&p).unwrap())
                .unwrap();
            (name, s)
        })
        .collect()
}

/// Every structure names a full-stack squad and still holds with N of them: copies validate and
/// score like the template, nobody else's score moves, no word starts to collide, and every
/// federated view grows by exactly one squad per squad.
#[test]
fn every_structure_scales_to_n_full_stack_squads() {
    let mut failures = Vec::new();
    for (name, s) in scenarios() {
        if s.squads.is_none() {
            failures.push(format!("{name}: declare `squads`: its full-stack squad"));
            continue;
        }
        for n in [2, 8, 32] {
            let mut scaled = s.clone();
            scaled.squads.as_mut().unwrap().count = n;
            let r = seikika_org::evaluate(&scaled);
            for a in r["assertions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|a| a["passed"] != true)
            {
                failures.push(format!("{name} × {n}: {}: {}", a["name"], a["error"]));
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// Sixty-four squads per structure, timed: the harness stays usable at a large organization's size.
#[test]
fn sixty_four_squads_stay_fast() {
    for (name, mut s) in scenarios() {
        s.squads.as_mut().unwrap().count = 64;
        let start = std::time::Instant::now();
        let r = seikika_org::evaluate(&s);
        let took = start.elapsed();
        assert_eq!(r["ok"], true, "{name}: {}", r["assertions"]);
        eprintln!(
            "{name:<24} 64 squads, {:>3} portals: {took:.2?}",
            r["portals"].as_object().unwrap().len()
        );
        assert!(took.as_secs() < 60, "{name}: {took:?}");
    }
}

/// A token that also names another team's things breaks the invariants, so a bad squad
/// declaration can't pass unnoticed.
#[test]
fn a_token_that_names_other_teams_things_is_caught() {
    let (_, mut s) = scenarios()
        .into_iter()
        .find(|(n, _)| n == "spotify")
        .unwrap();
    let q = s.squads.as_mut().unwrap();
    q.token = "play".into(); // also matches the playlists squad
    q.count = 3;
    let r = seikika_org::evaluate(&s);
    assert_eq!(r["ok"], false, "{}", r["assertions"]);
}
