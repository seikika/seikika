//! Replay direct score expectations on one isolated fixture inventory.
//! Only the target score changes. Campaign and downstream results remain controls.
use super::{env, read_suite};
use crate::{Derived, Pipeline, entity_value, reads_cards};
use seikika_expr::{Expr, analysis::referenced_scorecards, with_vars};
use seikika_model::Manifest;
use std::{collections::BTreeMap, path::Path, sync::Arc};

struct Assertion {
    label: String,
    expr: Expr,
}

/// Compiled expectations indexed by literal scorecard name for one fixture set.
pub struct Expectations(BTreeMap<String, Vec<Assertion>>);

/// First observation of an edit in a set. A false assertion outranks evaluation errors.
pub enum Observation {
    /// A previously true expectation returned false.
    Killed(String),
    /// An expectation errored or no longer returned a Boolean.
    Error(String),
    /// Direct expectations all remained true.
    Survived,
}

impl Expectations {
    /// Read the same files as the passing baseline, retaining only direct score assertions.
    pub fn load(root: &Path, files: &[String]) -> Result<Self, String> {
        let mut index = BTreeMap::<String, Vec<Assertion>>::new();
        for file in files {
            for case in read_suite(root, file)?.cases {
                for card in referenced_scorecards(&case.expect)? {
                    index.entry(card).or_default().push(Assertion {
                        label: format!("{file} / {}", case.name),
                        expr: Expr::compile(&case.expect)?,
                    });
                }
            }
        }
        Ok(Self(index))
    }

    /// Whether any expectation in this set names the card.
    pub fn mentions(&self, card: &str) -> bool {
        self.0.contains_key(card)
    }

    /// Evaluate the named card's assertions with its replacement scores.
    /// Returns None if no assertion names this card.
    pub fn observe(&self, name: &str, state: Arc<Derived>) -> Option<Observation> {
        let cases = self.0.get(name)?;
        let environment = env(state, None);
        let mut result = Observation::Survived;
        for case in cases {
            match case.expr.eval_in(&environment.scope()).map(|v| v.as_bool()) {
                Ok(Some(false)) => return Some(Observation::Killed(case.label.clone())),
                Ok(Some(true)) => {}
                other if matches!(result, Observation::Survived) => {
                    result = Observation::Error(format!("{} ({other:?})", case.label));
                }
                _ => {}
            }
        }
        Some(result)
    }
}

/// Re-evaluate one card from a manifest with one check edited. The baseline must
/// come from the same manifest before that edit. Targets and scopes must match.
/// For aggregate rules, reapply external inventory coverage on a private copy.
pub fn replacement_scores(
    manifest: &Manifest,
    card: &seikika_model::manifest::Scorecard,
    state: &Derived,
    coverage: impl FnOnce(&mut Derived),
) -> BTreeMap<String, crate::Score> {
    let pipeline = Pipeline::new(manifest);
    if reads_cards(card) {
        let mut scratch = state.clone();
        pipeline.score_aggregates(&mut scratch, None);
        if card.reads_execution_gaps() {
            coverage(&mut scratch);
        }
        return scratch.scores.remove(&card.name).unwrap_or_default();
    }
    let mut rows = BTreeMap::new();
    for id in state
        .scores
        .get(&card.name)
        .into_iter()
        .flat_map(|r| r.keys())
    {
        let entity = &state.entities[id];
        let value = entity_value(id, entity);
        let score = with_vars(&[("entity", &value), ("policy", &pipeline.policy)], |ctx| {
            pipeline.score_entity(card, id, entity, ctx)
        });
        rows.insert(id.clone(), score);
    }
    rows
}
