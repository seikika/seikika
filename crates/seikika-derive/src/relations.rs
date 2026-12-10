//! Resolve named relation edges against the kinds and identities established by the merge.

use crate::{Diagnostic, Entity, cardinality};
use seikika_model::manifest::Kind;
use seikika_store::Record;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// All targets emitted by one mapping of a source record.
pub(crate) struct Observation<'a> {
    pub kind: &'a Kind,
    pub source: String,
    pub record: &'a Record,
    pub targets: Vec<(&'a str, String)>,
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
    observations: &[Observation<'a>],
    entities: &BTreeMap<String, Entity>,
    index: &HashMap<&str, u32>,
    inbound: &mut [BTreeMap<&'a str, Vec<u32>>],
    diagnostics: &mut Vec<Diagnostic>,
) -> cardinality::Claims {
    // Use the same ordinal for target kind checks and adjacency as for the entity identity lookup.
    let entity_kinds: Vec<&str> = entities
        .values()
        .map(|entity| entity.kind.as_str())
        .collect();
    let mut problems: BTreeMap<(&str, &str), Problems> = BTreeMap::new();
    let mut claims = cardinality::Claims::default();
    for observation in observations {
        let source_index = index.get(observation.source.as_str());
        for (name, target_id) in &observation.targets {
            // Validation diagnoses unknown map relation names. Only declared edges have a contract.
            let Some(spec) = observation.kind.relations.get(*name) else {
                continue;
            };
            let entry = problems.entry((&observation.kind.name, name)).or_default();
            entry.total += 1;
            let (Some(&s), Some(&t)) = (source_index, index.get(target_id.as_str())) else {
                if spec.unresolved.as_deref() != Some("ignore") {
                    entry.missing += 1;
                    sample(&mut entry.missing_examples, target_id.clone());
                }
                continue;
            };
            let actual_source = entity_kinds[s as usize];
            if actual_source != observation.kind.name {
                entry.wrong_kind += 1;
                sample(
                    &mut entry.wrong_examples,
                    format!(
                        "source {} ({actual_source}, mapped as {}) → {}",
                        observation.source, observation.kind.name, target_id
                    ),
                );
                continue;
            }
            let actual = entity_kinds[t as usize];
            if !spec.to.contains(actual) {
                entry.wrong_kind += 1;
                sample(
                    &mut entry.wrong_examples,
                    format!(
                        "{} → {} ({actual}, expected {})",
                        observation.source,
                        target_id,
                        spec.to.label()
                    ),
                );
                continue;
            }
            inbound[t as usize].entry(name).or_default().push(s);
            if spec.cardinality.is_some() {
                claims.observe(
                    &observation.kind.name,
                    name,
                    &observation.source,
                    target_id,
                    observation.record,
                );
            }
        }
    }
    for ((kind, name), problems) in problems {
        problems.report(kind, name, diagnostics);
    }
    claims
}
