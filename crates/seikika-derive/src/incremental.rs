//! Reuse deterministic CEL work between complete input snapshots.
//!
//! Keep an [`Incremental`] per portal and retain the same [`Arc<Manifest>`] for
//! its lifetime. Store versions are labels only. Every reuse decision depends
//! on the actual inputs visible to that operation.

use super::{
    ComputedFields, Derived, DerivedState, Entity, EntityOut, FullRecompute, Mapped, Pipeline,
};
use seikika_model::Manifest;
use seikika_store::{InputSnapshot, Record};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

#[cfg(test)]
mod tests;

/// Work in one stage of the candidate pipeline, excluding the verification run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Work {
    /// Number of evaluation groups requested this tick.
    pub total: usize,
    /// Groups served without running their CEL expressions.
    pub reused: usize,
}

impl Work {
    fn record(&mut self, reused: bool) {
        self.total += 1;
        self.reused += usize::from(reused);
    }
}

/// Per-refresh counts. Each group may run several expressions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Report {
    /// One group per matching record and mapping rule.
    pub mappings: Work,
    /// One group per entity with computed fields.
    pub computed: Work,
    /// Walks whose adjacency lists were checked or expanded.
    pub walks: Work,
    /// One group per entity with local scorecards, tuples or options.
    pub outputs: Work,
    /// Verification detected a difference and disabled reuse on this instance.
    pub mismatch: bool,
    /// This refresh bypassed the candidate altogether.
    pub bypassed: bool,
}

/// A one-generation, in-memory [`DerivedState`] engine scoped to an immutable manifest.
pub struct Incremental {
    manifest: Arc<Manifest>,
    verify: bool,
    // None quarantines a mismatch until the owner constructs a fresh engine.
    previous: Mutex<Option<Cache>>,
}

impl Incremental {
    /// Start with an empty cache and serve the incremental result directly.
    pub fn new(manifest: Arc<Manifest>) -> Self {
        Self {
            manifest,
            verify: false,
            previous: Mutex::new(Some(Cache::default())),
        }
    }

    /// Compare every candidate to [`FullRecompute`] and serve the reference result.
    pub fn verifying(manifest: Arc<Manifest>) -> Self {
        Self {
            verify: true,
            ..Self::new(manifest)
        }
    }

    /// Derive a complete snapshot and report the work saved in this refresh.
    /// A different manifest allocation always takes the reference path. Serialized
    /// manifests omit internal inputs such as whether a waiver has lapsed.
    pub fn evaluate(&self, manifest: &Manifest, inputs: &InputSnapshot) -> (Derived, Report) {
        // Share a single UTC date if either run needs the campaign clock.
        // A refresh may straddle midnight.
        self.evaluate_at(manifest, inputs, &OnceLock::new())
    }

    fn evaluate_at(
        &self,
        manifest: &Manifest,
        inputs: &InputSnapshot,
        as_of: &OnceLock<String>,
    ) -> (Derived, Report) {
        let previous = std::ptr::eq(manifest, self.manifest.as_ref())
            .then(|| self.previous.lock().ok()?.as_mut().map(std::mem::take))
            .flatten();
        let Some(previous) = previous else {
            return (
                FullRecompute.recompute_at(manifest, inputs, as_of),
                Report {
                    bypassed: true,
                    ..Report::default()
                },
            );
        };
        // No cache lock spans a Rayon operation. Concurrent calls can start cold.
        let pass = Pass {
            previous,
            next: Mutex::default(),
        };
        let candidate = Pipeline::new(manifest).run(inputs, Some(&pass), as_of);
        let next = pass.next.into_inner().unwrap_or_default();
        let mut report = next.report;
        let result = if self.verify {
            let reference = FullRecompute.recompute_at(manifest, inputs, as_of);
            // Structural equality covers inbound edges and record routing omitted
            // on the wire. Bytes also distinguish positive and negative zero.
            report.mismatch = candidate != reference
                || !matches!((serde_json::to_vec(&candidate), serde_json::to_vec(&reference)),
                    (Ok(a), Ok(b)) if a == b);
            reference
        } else {
            candidate
        };
        if let Ok(mut previous) = self.previous.lock()
            && previous.is_some()
        {
            *previous = (!report.mismatch).then_some(next);
        }
        (result, report)
    }
}

impl DerivedState for Incremental {
    fn recompute(&self, manifest: &Manifest, inputs: &InputSnapshot) -> Derived {
        self.evaluate(manifest, inputs).0
    }
}

type Inbound = BTreeMap<String, Vec<String>>;
type MappingKey = (usize, usize, Vec<u8>);

#[derive(Default)]
struct Cache {
    mappings: HashMap<MappingKey, Arc<Result<Mapped, String>>>,
    bases: HashSet<Vec<u8>>,
    computed: HashMap<String, (Inbound, Arc<ComputedFields>)>,
    outputs: HashMap<Vec<u8>, Arc<EntityOut>>,
    walks: HashMap<(u32, Vec<String>), Arc<super::traversal::Memo>>,
    report: Report,
}

// Exact JSON bytes preserve number representations including signed zeros.
// Failed encoding forces a miss. Inputs are local and never leave this engine.
fn entity_key(id: &str, entity: &Entity) -> Option<Vec<u8>> {
    serde_json::to_vec(&(id, &entity.kind, &entity.fields)).ok()
}

pub(super) struct Pass {
    previous: Cache,
    next: Mutex<Cache>,
}

impl Pass {
    pub(super) fn mapping(
        &self,
        kind: usize,
        rule: usize,
        record: &Record,
        evaluate: impl FnOnce() -> Result<Mapped, String>,
    ) -> Result<Mapped, String> {
        let key = serde_json::to_vec(record)
            .ok()
            .map(|data| (kind, rule, data));
        let hit = key.as_ref().and_then(|k| self.previous.mappings.get(k));
        let value = hit.cloned().unwrap_or_else(|| Arc::new(evaluate()));
        if let Ok(mut next) = self.next.lock() {
            next.report.mappings.record(hit.is_some());
            if let Some(key) = key {
                next.mappings.insert(key, value.clone());
            }
        }
        (*value).clone()
    }

    // CEL sees only pre-computation source fields. Check each source once,
    // even for a high fan-out graph. Missing sources change the inbound list.
    pub(super) fn changed_bases(&self, entities: &BTreeMap<String, Entity>) -> HashSet<String> {
        let mut bases = HashSet::with_capacity(entities.len());
        let mut changed = HashSet::new();
        for (id, entity) in entities {
            if let Some(key) = entity_key(id, entity) {
                let same = self.previous.bases.contains(&key);
                bases.insert(key);
                if same {
                    continue;
                }
            }
            changed.insert(id.clone());
        }
        if let Ok(mut next) = self.next.lock() {
            next.bases = bases;
        }
        changed
    }

    pub(super) fn routes(
        &self,
        graph: &super::traversal::Graph<'_>,
        root: u32,
        steps: &[String],
    ) -> super::traversal::Paths {
        let key = (root, steps.to_owned());
        let hit = self
            .previous
            .walks
            .get(&key)
            .filter(|m| m.unchanged(graph, steps));
        let memo = match hit {
            Some(prev) => prev.clone(),
            None => Arc::new(graph.fresh(root, steps)?),
        };
        if let Ok(mut next) = self.next.lock() {
            next.report.walks.record(hit.is_some());
            next.walks.insert(key, memo.clone());
        }
        Ok(memo.paths.clone())
    }

    pub(super) fn computed(
        &self,
        id: &str,
        inbound: &BTreeMap<&str, Vec<u32>>,
        ids: &[String],
        changed: &HashSet<String>,
        routes: &super::traversal::Routes<'_>,
        evaluate: impl FnOnce() -> ComputedFields,
    ) -> ComputedFields {
        // Numeric source ordinals are local to this snapshot.
        let mut named: Inbound = inbound
            .iter()
            .map(|(name, sources)| {
                let sources = sources.iter().map(|&i| ids[i as usize].clone()).collect();
                ((*name).to_owned(), sources)
            })
            .collect();
        // Each field has a fixed width. Ordered IDs capture paths and rewires,
        // including a change to an intermediate hop with unchanged endpoints.
        for (field, result) in routes {
            let key = format!("/traverse/{field}/{}", result.is_ok());
            let sources = result
                .iter()
                .flat_map(|paths| paths.iter())
                .flatten()
                .map(|&i| ids[i as usize].clone())
                .collect();
            named.insert(key, sources);
        }
        let hit = self.previous.computed.get(id).filter(|(old, _)| {
            !changed.contains(id)
                && *old == named
                && !named
                    .values()
                    .flatten()
                    .any(|source| changed.contains(source))
        });
        let value = hit
            .map(|(_, fields)| fields.clone())
            .unwrap_or_else(|| Arc::new(evaluate()));
        if let Ok(mut next) = self.next.lock() {
            next.report.computed.record(hit.is_some());
            next.computed.insert(id.to_owned(), (named, value.clone()));
        }
        (*value).clone()
    }

    pub(super) fn outputs(
        &self,
        id: &str,
        entity: &Entity,
        evaluate: impl FnOnce() -> EntityOut,
    ) -> EntityOut {
        let key = entity_key(id, entity);
        let hit = key.as_ref().and_then(|k| self.previous.outputs.get(k));
        let value = hit.cloned().unwrap_or_else(|| Arc::new(evaluate()));
        if let Ok(mut next) = self.next.lock() {
            next.report.outputs.record(hit.is_some());
            if let Some(key) = key {
                next.outputs.insert(key, value.clone());
            }
        }
        (*value).clone()
    }
}
