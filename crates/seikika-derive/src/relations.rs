//! Resolve named relation edges against the kinds and identities established by the merge.

use crate::{Diagnostic, Entity, cardinality};
use seikika_model::manifest::{Kind, Relation};
use seikika_store::Record;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// All targets emitted by one mapping of a source record.
pub(crate) struct Observation<'a> {
    pub kind: &'a str,
    pub source: String,
    pub record: &'a Record,
    pub targets: Vec<(usize, String)>,
}

struct Contract<'a> {
    source_kind: &'a str,
    name: &'a str,
    spec: &'a Relation,
    targets: Vec<usize>,
}

/// Index relations by source kind and relation name for stable diagnostics and fast kind checks.
pub(crate) struct Plan<'a> {
    contracts: Vec<Contract<'a>>,
    pub by_kind: BTreeMap<&'a str, BTreeMap<&'a str, usize>>,
    kind_ids: BTreeMap<&'a str, usize>,
    kind_names: Vec<&'a str>,
}

impl<'a> Plan<'a> {
    pub(crate) fn new(kinds: &BTreeMap<&'a str, &'a Kind>) -> Self {
        let kind_names: Vec<_> = kinds.keys().copied().collect();
        let kind_ids: BTreeMap<_, _> = kind_names
            .iter()
            .enumerate()
            .map(|(index, &kind)| (kind, index))
            .collect();
        let mut contracts = Vec::new();
        let mut by_kind = BTreeMap::new();
        for (&source_kind, kind) in kinds {
            let mut slots = BTreeMap::new();
            for (name, spec) in &kind.relations {
                slots.insert(name.as_str(), contracts.len());
                contracts.push(Contract {
                    source_kind,
                    name,
                    spec,
                    targets: spec
                        .to
                        .iter()
                        .filter_map(|to| kind_ids.get(to).copied())
                        .collect(),
                });
            }
            by_kind.insert(source_kind, slots);
        }
        Self {
            contracts,
            by_kind,
            kind_ids,
            kind_names,
        }
    }
}

#[derive(Default)]
struct Problems {
    total: usize,
    missing: usize,
    missing_examples: BTreeSet<String>,
    wrong_kind: usize,
    wrong_examples: BTreeSet<String>,
}

impl Problems {
    fn missing(&mut self, target: &str, spec: &Relation) {
        if spec.unresolved.as_deref() != Some("ignore") {
            self.missing += 1;
            sample(&mut self.missing_examples, target.into());
        }
    }

    fn wrong_kind(&mut self, example: String) {
        self.wrong_kind += 1;
        sample(&mut self.wrong_examples, example);
    }

    fn report(self, kind: &str, name: &str, diagnostics: &mut Vec<Diagnostic>) {
        let location = format!("relation {kind}.{name}");
        if self.missing > 0 {
            diagnostics.push(Diagnostic {
                code: "relation.dropped",
                location: location.clone(),
                message: format!(
                    "{} of {} edges point at no entity and were dropped, e.g. {}",
                    self.missing,
                    self.total,
                    self.missing_examples
                        .into_iter()
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            });
        }
        if self.wrong_kind > 0 {
            diagnostics.push(Diagnostic {
                code: "relation.wrong-kind",
                location,
                message: format!(
                    "{} edges have an endpoint outside the declared kinds and were dropped, e.g. {}",
                    self.wrong_kind,
                    self.wrong_examples.into_iter().collect::<Vec<_>>().join(", ")
                ),
            });
        }
    }
}

/// Keep a bounded, stable sample even when connectors deliver their records in a different order.
fn sample(examples: &mut BTreeSet<String>, value: String) {
    if examples.len() < 3 || examples.last().is_some_and(|last| &value < last) {
        examples.insert(value);
        if examples.len() > 3 {
            examples.pop_last();
        }
    }
}

pub(crate) fn resolve<'a>(
    plan: &Plan<'a>,
    observations: &[Observation<'a>],
    entities: &BTreeMap<String, Entity>,
    index: &HashMap<&str, u32>,
    inbound: &mut [BTreeMap<&'a str, Vec<u32>>],
    diagnostics: &mut Vec<Diagnostic>,
) -> cardinality::Claims {
    let mut claims = cardinality::Claims::default();
    if observations.is_empty() {
        return claims;
    }
    // Entity ordinals index the same array for target validation and adjacency.
    let entity_kinds: Vec<usize> = entities
        .values()
        .map(|entity| plan.kind_ids[entity.kind.as_str()])
        .collect();
    let mut problems: Vec<Problems> = plan.contracts.iter().map(|_| Problems::default()).collect();
    for observation in observations {
        let source_index = index.get(observation.source.as_str()).copied();
        let actual_source = source_index.map(|s| entity_kinds[s as usize]);
        let source_matches =
            actual_source.is_some_and(|kind| plan.kind_names[kind] == observation.kind);
        for &(slot, ref target_id) in &observation.targets {
            let contract = &plan.contracts[slot];
            let entry = &mut problems[slot];
            entry.total += 1;
            let (Some(s), Some(&t)) = (source_index, index.get(target_id.as_str())) else {
                entry.missing(target_id, contract.spec);
                continue;
            };
            if !source_matches {
                let actual = plan.kind_names[entity_kinds[s as usize]];
                entry.wrong_kind(format!(
                    "source {} ({actual}, mapped as {}) → {}",
                    observation.source, observation.kind, target_id
                ));
                continue;
            }
            let actual = entity_kinds[t as usize];
            if !contract.targets.contains(&actual) {
                entry.wrong_kind(format!(
                    "{} → {} ({}, expected {})",
                    observation.source,
                    target_id,
                    plan.kind_names[actual],
                    contract.spec.to.label()
                ));
                continue;
            }
            inbound[t as usize]
                .entry(contract.name)
                .or_default()
                .push(s);
            if contract.spec.cardinality.is_some() {
                claims.observe(
                    contract.source_kind,
                    contract.name,
                    &observation.source,
                    target_id,
                    observation.record,
                );
            }
        }
    }
    for (contract, problems) in plan.contracts.iter().zip(problems) {
        if problems.missing > 0 || problems.wrong_kind > 0 {
            problems.report(contract.source_kind, contract.name, diagnostics);
        }
    }
    claims
}
