//! Every scorecard rule in the example federations says how to fix it: an entity page can't say
//! how to improve without it. This is meta-rule's `explains-fix` (at least five words naming what
//! to change and where) for the examples, which no portal scores.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// The fewest words a fix can have, as `explains-fix` counts them
/// (packages/meta-scoring/fragments/catalog.yaml).
const MIN_WORDS: usize = 5;

fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

/// Add a failure for each rule under `manifest.scorecards` whose fix is missing or too short.
fn check_rules(place: &str, manifest: &Value, failures: &mut Vec<String>) {
    for card in manifest["scorecards"].as_array().into_iter().flatten() {
        for rule in card["rules"].as_array().into_iter().flatten() {
            let words = rule["fix"]
                .as_str()
                .map_or(0, |f| f.split_whitespace().count());
            if words < MIN_WORDS {
                failures.push(format!(
                    "{place}: scorecard {} rule {} has a fix of {words} words; write at least \
                     {MIN_WORDS} naming what to change and where",
                    card["name"], rule["name"]
                ));
            }
        }
    }
}

#[test]
fn every_scenario_rule_says_how_to_fix_it() {
    let dir = examples().join("enterprise-federation/orgs");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "yaml"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no scenarios in {}", dir.display());
    let mut failures = Vec::new();
    let mut rules = 0;
    for path in paths {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let s = seikika_org::scenario::Scenario::parse(&std::fs::read_to_string(&path).unwrap())
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let manifests = s
            .packages
            .iter()
            .map(|(k, p)| (format!("{name}: package {k}"), &p.manifest))
            .chain(
                s.portals
                    .iter()
                    .map(|(k, p)| (format!("{name}: portal {k}"), &p.manifest)),
            );
        for (place, manifest) in manifests {
            rules += count_rules(manifest);
            check_rules(&place, manifest, &mut failures);
        }
    }
    assert!(
        rules > 0,
        "found no scorecard rules: is the walk reading the right place?"
    );
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// The federated-storage example's portals, loaded with their includes the way `seikika` loads
/// them, so a rule in `shared/catalog.yaml` is checked once per portal that includes it.
#[test]
fn every_federated_storage_rule_says_how_to_fix_it() {
    let dir = examples().join("federated-storage");
    let mut portals: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("seikika.yaml").is_file())
        .collect();
    portals.sort();
    assert!(!portals.is_empty(), "no portals in {}", dir.display());
    let mut failures = Vec::new();
    let mut rules = 0;
    for portal in portals {
        let place = relative(&portal, &dir);
        let source = seikika_model::load::load(&portal).unwrap_or_else(|e| panic!("{place}: {e}"));
        rules += count_rules(&source.document);
        check_rules(&place, &source.document, &mut failures);
    }
    assert!(
        rules > 0,
        "found no scorecard rules: is the walk reading the right place?"
    );
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn count_rules(manifest: &Value) -> usize {
    manifest["scorecards"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| c["rules"].as_array().map_or(0, Vec::len))
        .sum()
}

fn relative(path: &Path, base: &Path) -> String {
    path.strip_prefix(base)
        .unwrap_or(path)
        .display()
        .to_string()
}

/// The check fails on a rule without a fix and on one with too few words, and names both.
#[test]
fn a_rule_without_a_usable_fix_is_named() {
    let manifest = serde_json::json!({"scorecards": [{"name": "ci", "rules": [
        {"name": "none", "level": "bronze", "check": "true"},
        {"name": "short", "level": "bronze", "check": "true", "fix": "Make it faster."},
        {"name": "good", "level": "bronze", "check": "true",
         "fix": "Cut the pipeline to ten minutes in its CI file."}
    ]}]});
    let mut failures = Vec::new();
    check_rules("tiny", &manifest, &mut failures);
    assert_eq!(failures.len(), 2, "{failures:?}");
    assert!(failures[0].contains("\"none\"") && failures[0].contains("0 words"));
    assert!(failures[1].contains("\"short\"") && failures[1].contains("3 words"));
}
