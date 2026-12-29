//! Diagnostic mutation testing of resolved portal rules. Each edit starts from the baseline.
use crate::{fixture_sets, portal::Local};
use seikika_derive::testing::mutations::{Expectations, Observation, replacement_scores};
use serde::Serialize;
use std::sync::Arc;

/// One existing fixture whose rule result changes. This is a lead for
/// a new assertion, never a substitute for an independently written expectation.
#[derive(Serialize, Clone)]
struct Example {
    fixture_set: String,
    entity: String,
    before: String,
    after: String,
}

fn example(
    set: &str,
    trial: &Trial,
    state: &seikika_derive::Derived,
    rows: &std::collections::BTreeMap<String, seikika_derive::Score>,
) -> Option<Example> {
    let original = state.scores.get(&trial.scorecard)?;
    rows.iter().find_map(|(id, score)| {
        let before = original.get(id)?.rules.as_ref()?.get(&trial.rule)?;
        let after = score.rules.as_ref()?.get(&trial.rule)?;
        (before != after).then(|| Example {
            fixture_set: set.into(),
            entity: id.clone(),
            before: before.clone(),
            after: after.clone(),
        })
    })
}

#[derive(Serialize)]
struct Outcome {
    status: Status,
    witness: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    example: Option<Example>,
}

#[derive(Serialize)]
struct Package {
    name: String,
    scorecard: String,
    #[serde(flatten)]
    outcome: Outcome,
}

impl Trial {
    fn outcome(&self) -> Outcome {
        Outcome {
            status: self.status,
            witness: self.witness.clone(),
            example: self.example.clone(),
        }
    }

    fn include(&mut self, name: &str, other: &Trial) {
        self.package = Some(Package {
            name: name.to_owned(),
            scorecard: other.scorecard.clone(),
            outcome: other.outcome(),
        });
        if other.status > self.status {
            self.status = other.status;
            self.witness = other.witness.as_ref().map(|at| format!("{name} / {at}"));
        }
    }
}

fn uses_policy(card: &seikika_model::manifest::Scorecard) -> bool {
    let expressions = card.rules.iter().flat_map(|r| {
        [
            Some(r.check.as_str()),
            r.evidence.as_deref(),
            r.measure.as_deref(),
            r.value.as_deref(),
        ]
    });
    expressions
        .chain([card.applies_to.as_deref()])
        .flatten()
        .any(|src| {
            src.contains("policy")
                && seikika_expr::analysis::analyse(src)
                    .is_ok_and(|a| a.identifiers.contains("policy"))
        })
}

// Follow the same template position even when a package parameter renames
// the card. Never infer provenance by stripping a naming prefix.
fn matching_card<'a>(
    local: &Local,
    suite: &'a Local,
    index: usize,
    package: &std::path::Path,
) -> Option<&'a str> {
    let card = &local.manifest.scorecards[index];
    let origin = local.card_files.get(&card.name)?;
    if !origin.0.starts_with(package) {
        return None;
    }
    let other = suite
        .manifest
        .scorecards
        .iter()
        .find(|s| suite.card_files.get(&s.name) == Some(origin))?;
    use crate::package_evidence::card_scope;
    (card_scope(&local.manifest, card) == card_scope(&suite.manifest, other)
        && card.levels == other.levels
        && (!uses_policy(card) || local.manifest.policies == suite.manifest.policies)
        && serde_json::to_value(&card.rules).ok()? == serde_json::to_value(&other.rules).ok()?)
    .then_some(other.name.as_str())
}

fn include(
    local: &Local,
    suite: &Local,
    package: &std::path::Path,
    name: &str,
    trials: &mut [Trial],
) -> Result<(), String> {
    let (baseline, _) = fixture_sets::run(suite)?;
    if let Some(failure) = baseline.iter().find(|t| !t.passed) {
        return Err(format!(
            "{} / {} failed before mutation",
            failure.file, failure.name
        ));
    }
    let matches: Vec<_> = (0..local.manifest.scorecards.len())
        .map(|i| matching_card(local, suite, i, package))
        .collect();
    if matches.iter().all(Option::is_none) {
        return Ok(());
    }
    let edits = replay(suite)?;
    let by_key: std::collections::BTreeMap<_, _> = edits
        .iter()
        .map(|e| ((e.scorecard.as_str(), &e.rule, &e.id), e))
        .collect();
    for trial in trials.iter_mut() {
        if let Some(key) = matches[trial.card_index]
            && let Some(other) = by_key.get(&(key, &trial.rule, &trial.id))
            && trial.original == other.original
            && trial.replacement == other.replacement
        {
            trial.include(name, other);
        }
    }
    Ok(())
}

pub(crate) fn run(local: &Local) -> Result<Vec<Trial>, String> {
    let mut trials = replay(local)?;
    for trial in &mut trials {
        trial.portal = Some(trial.outcome());
    }
    let own = local.root.canonicalize().map_err(|e| e.to_string())?;
    let mut seen = std::collections::BTreeSet::new();
    for package in &local.packages {
        let Some(dir) = crate::package_evidence::test_portal(package) else {
            continue;
        };
        let dir = dir.canonicalize().map_err(|e| e.to_string())?;
        if dir == own || !seen.insert(dir.clone()) {
            continue;
        }
        let package = package.canonicalize().map_err(|e| e.to_string())?;
        let meta = std::fs::read_to_string(package.join("seikika-package.yaml"))
            .map_err(|e| e.to_string())?;
        let doc: serde_json::Value = serde_norway::from_str(&meta).map_err(|e| e.to_string())?;
        let name = doc["name"].as_str().ok_or("missing package name")?;
        if let Err(e) = crate::portal::load(&dir)
            .and_then(|suite| include(local, &suite, &package, name, &mut trials))
        {
            eprintln!("package {name} contributes no mutations: {e}");
        }
    }
    Ok(trials)
}

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Status {
    Untested,
    Survived,
    Error,
    Killed,
}

#[derive(Serialize)]
pub(crate) struct Trial {
    #[serde(skip)]
    card_index: usize,
    #[serde(skip)]
    rule_index: usize,
    scorecard: String,
    rule: String,
    id: String,
    original: String,
    replacement: String,
    status: Status,
    witness: Option<String>,
    #[serde(skip)]
    example: Option<Example>,
    portal: Option<Outcome>,
    package: Option<Package>,
}

fn plan(local: &Local) -> Result<Vec<Trial>, String> {
    let mut trials = Vec::new();
    for (card_index, card) in local.manifest.scorecards.iter().enumerate() {
        for (rule_index, rule) in card.rules.iter().enumerate() {
            let edits = seikika_expr::mutation::generate(&rule.check)
                .map_err(|e| format!("{}/{}: {e}", card.name, rule.name))?;
            for edit in edits {
                trials.push(Trial {
                    card_index,
                    rule_index,
                    scorecard: card.name.clone(),
                    rule: rule.name.clone(),
                    id: edit.id,
                    original: rule.check.clone(),
                    replacement: edit.source,
                    status: Status::Untested,
                    witness: None,
                    example: None,
                    portal: None,
                    package: None,
                });
            }
        }
    }
    Ok(trials)
}

fn replay(local: &Local) -> Result<Vec<Trial>, String> {
    let mut trials = plan(local)?;
    let mut manifest = local.manifest.clone();
    fixture_sets::visit(local, |set, files, mut state| {
        let tests = Expectations::load(&local.root, files)?;
        for trial in &mut trials {
            if trial.status == Status::Killed {
                continue;
            }
            let i = trial.card_index;
            let j = trial.rule_index;
            manifest.scorecards[i].rules[j]
                .check
                .clone_from(&trial.replacement);
            let rows = replacement_scores(&manifest, &manifest.scorecards[i], &state, |derived| {
                crate::report::coverage::evaluate(&local.root, &manifest, derived);
            });
            manifest.scorecards[i].rules[j]
                .check
                .clone_from(&trial.original);
            if trial.example.is_none() {
                trial.example = example(set, trial, &state, &rows);
            }
            if !tests.mentions(&trial.scorecard) {
                continue;
            }
            let before = Arc::make_mut(&mut state)
                .scores
                .insert(trial.scorecard.clone(), rows);
            let (status, witness) = match tests.observe(&trial.scorecard, state.clone()) {
                Some(Observation::Killed(at)) => (Status::Killed, Some(at)),
                Some(Observation::Error(at)) => (Status::Error, Some(at)),
                _ => (Status::Survived, None),
            };
            if status > trial.status {
                trial.status = status;
                if status == Status::Killed {
                    trial.example = None;
                }
                trial.witness = witness;
            }
            let scores = &mut Arc::make_mut(&mut state).scores;
            if let Some(rows) = before {
                scores.insert(trial.scorecard.clone(), rows);
            } else {
                scores.remove(&trial.scorecard);
            }
        }
        Ok(())
    })?;
    Ok(trials)
}

pub(crate) fn print(trials: &[Trial]) {
    for t in trials.iter().filter(|t| t.status != Status::Killed) {
        let label = match t.status {
            Status::Error => "ERROR",
            Status::Untested => "UNTESTED",
            _ => "SURVIVED",
        };
        println!(
            "{label}  {}/{} {}  {}  {}",
            t.scorecard,
            t.rule,
            t.id,
            t.replacement,
            t.witness.as_deref().unwrap_or("")
        );
    }
    let inherited = trials
        .iter()
        .filter(|t| {
            t.status == Status::Killed
                && t.portal
                    .as_ref()
                    .is_some_and(|p| p.status != Status::Killed)
        })
        .count();
    println!("{inherited} additional edits caught by package suites");
    let killed = trials.iter().filter(|t| t.status == Status::Killed).count();
    println!(
        "{killed}/{} mutations killed by direct score assertions (advisory)",
        trials.len()
    );
}
