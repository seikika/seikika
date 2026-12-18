//! Property tests over generated portals (docs/design/verification.md, v1-spec §11.3).
//!
//! One manifest, many generated worlds: up to eight services, each seen by up to three connectors
//! with fields present or null and `dependsOn` edges that may dangle. Three properties:
//!
//! - **P3 precedence** (with existence and relations): every derived value matches an oracle
//!   computed from the generated records alone, not from the pipeline.
//! - **P1 determinism**: ingesting the same records in any order and batching gives byte-identical
//!   derived output.
//! - **E1 equivalence**: incremental refresh matches full recomputation across edits and deletions.
//!
//! CI runs a bounded case count from a fixed seed; set `PROPTEST_CASES` and `PROPTEST_RNG_SEED`
//! to explore further.

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::select;
use proptest::test_runner::RngSeed;
use seikika_derive::incremental::Incremental;
use seikika_derive::{Derived, DerivedState, FullRecompute};
use seikika_model::{Manifest, validate_manifest};
use seikika_store::{InputSnapshot, MemStore, Record};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

/// `x` and `y` establish a service; `z` only decorates one. `a` takes the default precedence
/// (x, y, z); `b` reverses it, so the two orders disagree whenever two connectors both set a value.
const PORTAL: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: generated, owner: "group:cto", seikika: "0.5"}
connectors:
  - {name: x, package: builtin:fixture, runtime: in-image, records: [svc]}
  - {name: y, package: builtin:fixture, runtime: in-image, records: [svc]}
  - {name: z, package: builtin:fixture, runtime: in-image, records: [svc]}
kinds:
  - name: Service
    owner: group:catalog
    identityFrom: [connector:x, connector:y]
    fields:
      a: {type: number}
      b: {type: string}
      dependents: {type: number, computed: "size(inbound.dependsOn)"}
    relations: {dependsOn: {to: Service, many: true}}
    sources:
      default: [connector:x, connector:y, connector:z]
      fields: {b: [connector:z, connector:y, connector:x]}
    map:
      - {from: x/svc, id: "'service:' + record.name", set: "{'a': record.a, 'b': record.b}", relations: {dependsOn: record.deps}}
      - {from: y/svc, id: "'service:' + record.name", set: "{'a': record.a, 'b': record.b}", relations: {dependsOn: record.deps}}
      - {from: z/svc, id: "'service:' + record.name", set: "{'a': record.a, 'b': record.b}", relations: {dependsOn: record.deps}}
scorecards:
  - name: basics
    kind: Service
    owner: group:catalog
    levels: [bronze, silver]
    rules:
      - {name: has-a, level: bronze, check: "has(entity.a)"}
      - {name: depended-on, level: silver, check: "entity.dependents > 0"}
"#;

const CONNECTORS: [&str; 3] = ["x", "y", "z"];
const IDENTITY: [usize; 2] = [0, 1];
const ORDER_A: [usize; 3] = [0, 1, 2];
const ORDER_B: [usize; 3] = [2, 1, 0];
const MAX_SERVICES: usize = 8;
/// Edge targets range past the services generated, so some edges always dangle.
const TARGETS: usize = MAX_SERVICES + 2;

/// One connector's record for one service.
#[derive(Debug, Clone)]
struct Rec {
    a: Option<i64>,
    b: Option<String>,
    deps: Vec<usize>,
}

/// Per service, the record each connector (x, y, z) sent, if any.
type World = Vec<[Option<Rec>; 3]>;

fn rec() -> impl Strategy<Value = Rec> {
    (
        proptest::option::of(-2i64..3),
        proptest::option::of(select(vec!["", "alpha", "beta"]).prop_map(String::from)),
        vec(0..TARGETS, 0..4),
    )
        .prop_map(|(a, b, deps)| Rec { a, b, deps })
}

fn world() -> impl Strategy<Value = World> {
    let seen = || proptest::option::weighted(0.6, rec());
    vec([seen(), seen(), seen()], 0..=MAX_SERVICES)
}

fn id(i: usize) -> String {
    format!("service:s{i}")
}

fn manifest() -> &'static Manifest {
    static M: OnceLock<Manifest> = OnceLock::new();
    M.get_or_init(|| {
        let doc: Value = serde_norway::from_str(PORTAL).unwrap();
        let (m, errors) = validate_manifest(&doc, "seikika.yaml");
        assert!(errors.is_empty(), "{errors:#?}");
        m.unwrap()
    })
}

/// The world's records as (connector, external id, data), service by service.
fn records(w: &World) -> Vec<(&'static str, String, Value)> {
    let mut out = Vec::new();
    for (i, seen) in w.iter().enumerate() {
        for (c, r) in seen.iter().enumerate() {
            if let Some(r) = r {
                let deps: Vec<String> = r.deps.iter().map(|&t| id(t)).collect();
                out.push((
                    CONNECTORS[c],
                    i.to_string(),
                    json!({"name": format!("s{i}"), "a": r.a, "b": r.b, "deps": deps}),
                ));
            }
        }
    }
    out
}

/// The snapshot a store would hand the pipeline: records in (connector, kind, external id) order.
fn snapshot(w: &World) -> InputSnapshot {
    let mut records: Vec<Record> = records(w)
        .into_iter()
        .map(|(c, ext, data)| Record {
            connector: c.into(),
            kind: "svc".into(),
            external_id: ext,
            data,
            observed_at: None,
        })
        .collect();
    records.sort_by(|p, q| (&p.connector, &p.external_id).cmp(&(&q.connector, &q.external_id)));
    InputSnapshot {
        version: 1,
        records,
        native: vec![],
    }
}

fn first<T>(
    seen: &[Option<Rec>; 3],
    order: [usize; 3],
    get: impl Fn(&Rec) -> Option<T>,
) -> Option<(T, String)> {
    order.iter().find_map(|&c| {
        let v = get(seen[c].as_ref()?)?;
        Some((v, format!("connector:{}", CONNECTORS[c])))
    })
}

/// P3 and its neighbours, checked against an oracle that reads only the generated world.
fn check_against_oracle(w: &World, d: &Derived) -> Result<(), TestCaseError> {
    let exists = |i: usize| i < w.len() && IDENTITY.iter().any(|&c| w[i][c].is_some());

    // Existence: an identity source creates the entity; a decorator alone leaves an orphan.
    let expected: BTreeSet<String> = (0..w.len()).filter(|&i| exists(i)).map(id).collect();
    let actual: BTreeSet<String> = d.entities.keys().cloned().collect();
    prop_assert_eq!(&actual, &expected);
    let orphans: Vec<String> = (0..w.len())
        .filter(|&i| !exists(i) && w[i][2].is_some())
        .map(id)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    prop_assert_eq!(&d.orphans, &orphans);

    // Relations: an edge counts when both ends are entities; duplicates collapse.
    let mut inbound: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let (mut total, mut dropped) = (0usize, 0usize);
    for (i, seen) in w.iter().enumerate() {
        for r in seen.iter().flatten() {
            for &t in &r.deps {
                total += 1;
                if exists(i) && exists(t) {
                    inbound.entry(id(t)).or_default().insert(id(i));
                } else {
                    dropped += 1;
                }
            }
        }
    }

    for (i, seen) in w.iter().enumerate().filter(|&(i, _)| exists(i)) {
        let e = &d.entities[&id(i)];
        let sources: Vec<String> = inbound
            .remove(&id(i))
            .unwrap_or_default()
            .into_iter()
            .collect();

        // P3: each field comes from the first listed source that has a value, and provenance names it.
        let mut fields = Map::new();
        let mut provenance = BTreeMap::new();
        if let Some((v, src)) = first(seen, ORDER_A, |r| r.a) {
            fields.insert("a".into(), v.into());
            provenance.insert("a".to_string(), src);
        }
        if let Some((v, src)) = first(seen, ORDER_B, |r| r.b.clone()) {
            fields.insert("b".into(), v.into());
            provenance.insert("b".to_string(), src);
        }
        fields.insert("dependents".into(), sources.len().into());
        provenance.insert("dependents".to_string(), "computed".into());
        prop_assert_eq!(&e.fields, &fields, "fields of {}", id(i));
        prop_assert_eq!(&e.provenance, &provenance, "provenance of {}", id(i));
        prop_assert_eq!(
            e.inbound.get("dependsOn"),
            Some(&sources),
            "inbound of {}",
            id(i)
        );

        let contributed: Vec<(String, String, String)> = (0..3)
            .filter(|&c| seen[c].is_some())
            .map(|c| (CONNECTORS[c].to_string(), "svc".to_string(), i.to_string()))
            .collect();
        prop_assert_eq!(&e.records, &contributed, "records of {}", id(i));

        // The scorecard over the merged and computed fields.
        let has_a = fields.contains_key("a");
        let depended_on = !sources.is_empty();
        let outcome = |ok: bool| if ok { "pass" } else { "fail" }.to_string();
        let level = match (has_a, depended_on) {
            (false, _) => "none",
            (true, false) => "bronze",
            (true, true) => "silver",
        };
        let score = &d.scores["basics"][&id(i)];
        prop_assert_eq!(&score.level, level, "level of {}", id(i));
        let rules = BTreeMap::from([
            ("has-a".to_string(), outcome(has_a)),
            ("depended-on".to_string(), outcome(depended_on)),
        ]);
        prop_assert_eq!(score.rules.as_ref(), Some(&rules), "rules of {}", id(i));
    }
    // A scorecard with no entities in scope has no entry at all.
    prop_assert_eq!(
        d.scores.get("basics").map_or(0, BTreeMap::len),
        expected.len()
    );

    // Dropped edges are reported once, with their count; nothing else is diagnosed.
    let codes: Vec<&str> = d.diagnostics.iter().map(|g| g.code).collect();
    if dropped == 0 {
        prop_assert!(codes.is_empty(), "{:#?}", d.diagnostics);
    } else {
        prop_assert_eq!(codes, vec!["relation.dropped"]);
        let prefix = format!("{dropped} of {total} edges point at no entity");
        prop_assert!(
            d.diagnostics[0].message.starts_with(&prefix),
            "{} does not start with {prefix}",
            d.diagnostics[0].message
        );
    }
    Ok(())
}

/// A world plus an arrival order for its records and where batches break.
fn arrivals() -> impl Strategy<Value = (World, Vec<usize>, Vec<bool>)> {
    world().prop_flat_map(|w| {
        let n = records(&w).len();
        (
            Just(w),
            Just((0..n).collect::<Vec<_>>()).prop_shuffle(),
            vec(any::<bool>(), n),
        )
    })
}

/// Ingest the records one connector batch at a time, in the given order.
fn ingest(w: &World, order: &[usize], breaks: &[bool]) -> InputSnapshot {
    let all = records(w);
    let mut store = MemStore::new();
    let mut batch: Vec<Value> = Vec::new();
    let mut connector = "";
    for (k, &i) in order.iter().enumerate() {
        let (c, ext, data) = &all[i];
        if (*c != connector || breaks[k]) && !batch.is_empty() {
            store.ingest(connector, &std::mem::take(&mut batch));
        }
        connector = c;
        batch.push(json!({"type": "record", "kind": "svc", "externalId": ext, "data": data}));
    }
    if !batch.is_empty() {
        store.ingest(connector, &batch);
    }
    store.snapshot()
}

fn config() -> ProptestConfig {
    let mut c = ProptestConfig::default();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        c.cases = 128;
    }
    if std::env::var_os("PROPTEST_RNG_SEED").is_none() {
        c.rng_seed = RngSeed::Fixed(488);
    }
    c
}

proptest! {
    #![proptest_config(config())]

    /// E1: preserve half the previous records, replace the rest, then undo the edit.
    #[test]
    fn incremental_matches_full_across_changes(before in world(), after in world()) {
        let manifest = Arc::new(manifest().clone());
        let engine = Incremental::new(manifest.clone());
        let mut edited = after;
        for (i, item) in edited.iter_mut().enumerate().step_by(2) {
            if let Some(original) = before.get(i) {
                item.clone_from(original);
            }
        }
        for w in [&before, &edited, &before] {
            let inputs = snapshot(w);
            let expected = FullRecompute.recompute(&manifest, &inputs);
            let (actual, report) = engine.evaluate(&manifest, &inputs);
            prop_assert!(!report.bypassed);
            prop_assert_eq!(actual.reference_files(), expected.reference_files());
            prop_assert_eq!(actual, expected);
        }
    }

    /// P3: a field's value comes from the first listed source that has one; provenance names it.
    #[test]
    fn derived_state_matches_the_precedence_oracle(w in world()) {
        let d = FullRecompute.recompute(manifest(), &snapshot(&w));
        check_against_oracle(&w, &d)?;
    }

    /// P1: the same inputs give byte-identical output, whatever order they arrived in.
    #[test]
    fn arrival_order_does_not_change_derived_state((w, order, breaks) in arrivals()) {
        let canonical = FullRecompute.recompute(manifest(), &snapshot(&w));
        let mut arrived = FullRecompute.recompute(manifest(), &ingest(&w, &order, &breaks));
        // The store numbers its own versions; only the derived content must agree.
        arrived.snapshot.clone_from(&canonical.snapshot);
        prop_assert_eq!(arrived.reference_files(), canonical.reference_files());
        prop_assert_eq!(&arrived, &canonical);
        // And twice over the same snapshot.
        prop_assert_eq!(&FullRecompute.recompute(manifest(), &snapshot(&w)), &canonical);
    }
}
