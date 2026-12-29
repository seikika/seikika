//! Diagnostic mutation testing of resolved portal rules. Each edit starts from the baseline.
use crate::{fixture_sets, portal::Local};
use seikika_derive::testing::mutations::{Expectations, Observation, replacement_scores};
use serde::Serialize;
use std::sync::Arc;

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
                });
            }
        }
    }
    Ok(trials)
}

pub(crate) fn run(local: &Local) -> Result<Vec<Trial>, String> {
    let mut trials = plan(local)?;
    let mut manifest = local.manifest.clone();
    fixture_sets::visit(local, |_, files, mut state| {
        let tests = Expectations::load(&local.root, files)?;
        for trial in &mut trials {
            if trial.status == Status::Killed || !tests.mentions(&trial.scorecard) {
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
    let killed = trials.iter().filter(|t| t.status == Status::Killed).count();
    println!(
        "{killed}/{} mutations killed by direct score assertions (advisory)",
        trials.len()
    );
}
