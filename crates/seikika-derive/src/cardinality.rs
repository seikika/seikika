//! Check bilateral relation bounds on the resolved identity graph of one input snapshot.

use crate::{Diagnostic, Entity};
use seikika_model::Manifest;
use seikika_model::manifest::RelationBound;
use seikika_store::Record;
use std::collections::{BTreeMap, BTreeSet};

// Only opted-in relations allocate evidence. Independent records asserting the same edge are
// origins of one claim; they must never make an otherwise unique pairing fail.
type Origins = BTreeSet<String>;
type Edges = BTreeMap<(String, String), Origins>;

#[derive(Default)]
pub(crate) struct Claims {
    by_kind: BTreeMap<String, BTreeMap<String, Edges>>,
}

impl Claims {
    pub(crate) fn observe(
        &mut self,
        source_kind: &str,
        relation: &str,
        source: &str,
        target: &str,
        record: &Record,
    ) {
        self.by_kind
            .entry(source_kind.to_owned())
            .or_default()
            .entry(relation.to_owned())
            .or_default()
            .entry((source.to_owned(), target.to_owned()))
            .or_default()
            .insert(format!(
                "{}/{}:{:?}",
                record.connector, record.kind, record.external_id
            ));
    }

    pub(crate) fn diagnose(
        &self,
        manifest: &Manifest,
        entities: &BTreeMap<String, Entity>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for kind in &manifest.kinds {
            for (name, relation) in &kind.relations {
                let Some(bounds) = &relation.cardinality else {
                    continue;
                };
                let edges = self
                    .by_kind
                    .get(&kind.name)
                    .and_then(|by_name| by_name.get(name));
                let declaration = format!("relation {}.{name}", kind.name);
                if let Some(bound) = bounds.outgoing {
                    let candidates = entities.iter().filter(|(_, e)| e.kind == kind.name);
                    check_endpoint(
                        &declaration,
                        Direction::Outgoing,
                        bound,
                        edges,
                        entities,
                        candidates.map(|(id, _)| id.as_str()),
                        diagnostics,
                    );
                }
                if let Some(bound) = bounds.incoming {
                    let candidates = entities
                        .iter()
                        .filter(|(_, e)| relation.to.contains(&e.kind));
                    check_endpoint(
                        &declaration,
                        Direction::Incoming,
                        bound,
                        edges,
                        entities,
                        candidates.map(|(id, _)| id.as_str()),
                        diagnostics,
                    );
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Direction {
    Outgoing,
    Incoming,
}

impl Direction {
    fn label(self) -> &'static str {
        match self {
            Self::Outgoing => "outgoing",
            Self::Incoming => "incoming",
        }
    }
}

fn check_endpoint<'a>(
    declaration: &str,
    direction: Direction,
    bound: RelationBound,
    edges: Option<&Edges>,
    entities: &BTreeMap<String, Entity>,
    candidates: impl Iterator<Item = &'a str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut by_endpoint: BTreeMap<&str, BTreeMap<&str, &Origins>> = BTreeMap::new();
    for ((source, target), origins) in edges.into_iter().flatten() {
        let (entity, other) = match direction {
            Direction::Outgoing => (source, target),
            Direction::Incoming => (target, source),
        };
        by_endpoint
            .entry(entity)
            .or_default()
            .insert(other, origins);
    }
    let side = direction.label();
    if bound.at_most_one() {
        for (entity, peers) in by_endpoint.iter().filter(|(_, peers)| peers.len() > 1) {
            let evidence = sample(peers.iter().map(|(peer, origins)| {
                let witnesses = sample(origins.iter().map(String::as_str));
                match direction {
                    Direction::Outgoing => format!(
                        "{peer:?} claimed by {witnesses} ({})",
                        target_records(&entities[*peer])
                    ),
                    Direction::Incoming => format!("{peer:?} claimed by {witnesses}"),
                }
            }));
            let target = match direction {
                Direction::Outgoing => String::new(),
                Direction::Incoming => format!(". {}", target_records(&entities[*entity])),
            };
            diagnostics.push(Diagnostic {
                code: "relation.cardinality-conflict",
                location: format!("{declaration} {side} {entity}"),
                message: format!("Expected at most one counterpart. Observed {} distinct counterparts: {evidence}{target}. Reconcile the source claims.", peers.len()),
            });
        }
    }
    if bound.required() {
        // The snapshot has no global completeness or freshness watermark. Report the observation,
        // including unresolved and late inputs, without claiming that the real relationship is absent.
        let mut missing = candidates.filter(|id| !by_endpoint.contains_key(id));
        let examples: Vec<_> = (&mut missing).take(3).collect();
        if !examples.is_empty() {
            let count = examples.len() + missing.count();
            diagnostics.push(Diagnostic {
                code: "relation.cardinality-unobserved",
                location: format!("{declaration} {side}"),
                message: format!("{count} entities require a counterpart but have no resolved edge in this snapshot, e.g. {}; check source coverage and unresolved targets", examples.join(", ")),
            });
        }
    }
}

// Claims identify the exact records that asserted each edge. The target can come from a
// different connector and can have other contributing records. Label its provenance separately.
fn target_records(entity: &Entity) -> String {
    if entity.records.is_empty() {
        return "Target has no mapped source record in this snapshot".to_owned();
    }
    let records = entity.records.iter().collect::<BTreeSet<_>>();
    let sample = sample(
        records
            .into_iter()
            .map(|(connector, kind, id)| format!("{connector}/{kind}:{id:?}")),
    );
    format!("Target catalog records: {sample}")
}

// Diagnostics need enough witnesses to repair an exclusive pair without materializing an
// unbounded explanation. BTree traversal makes the sample stable across replays.
fn sample<T: std::fmt::Display>(items: impl ExactSizeIterator<Item = T>) -> String {
    let remaining = items.len().saturating_sub(3);
    let mut shown = items
        .take(3)
        .map(|item| item.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    if remaining > 0 {
        shown.push_str(&format!(" (+{remaining} more)"));
    }
    shown
}
