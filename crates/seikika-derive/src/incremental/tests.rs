use super::*;
use seikika_store::NativeValue;
use serde_json::{Value, json};

const PORTAL: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: demo, owner: "group:cto", seikika: "0.5"}
connectors:
  - {name: x, package: builtin:fixture, runtime: in-image, records: [svc]}
  - {name: y, package: builtin:fixture, runtime: in-image, records: [svc]}
kinds:
  - name: Service
    owner: group:catalog
    identityFrom: [connector:x, connector:y]
    fields:
      active: {type: boolean}
      seen: {type: string}
      weight: {type: number}
      watch: {type: list, items: string}
      needed: {type: boolean, computed: "inbound.dependsOn.exists(s, s.active)"}
    relations: {dependsOn: {to: Service, many: true}}
    sources:
      default: [connector:x, connector:y]
      fields: {active: [native, connector:x, connector:y]}
    map:
      - from: x/svc
        id: record.id
        set: "{'active': record.active, 'seen': observedAt, 'watch': ['health'], 'weight': record.weight}"
        relations: {dependsOn: record.deps}
      - from: y/svc
        id: record.id
        set: "{'active': record.active}"
scorecards:
  - name: health
    kind: Service
    owner: group:catalog
    levels: [bronze]
    rules:
      - {name: live, level: bronze, check: "entity.active"}
  - name: fleet
    kind: Service
    owner: group:catalog
    levels: [bronze]
    rules:
      - {name: ready, level: bronze, check: "cards.all(c, c.rank >= 1)"}
campaigns:
  - name: rollout
    owner: group:catalog
    includes: [{scorecard: health, atLeast: bronze}]
authz:
  model: authz/model.fga
  tuples:
    - kind: Service
      emit: "entity.active ? [{'user':'user:ops', 'relation':'viewer', 'object':entity.id}] : []"
actions:
  - name: deploy
    kind: Service
    description: Deploy to the selected environment
    inputs:
      type: object
      properties:
        region: {type: string, enumFrom: "entity.active ? ['us'] : []"}
    executor: {type: connector, connector: x, identity: user}
    unverified: true
"#;

fn manifest() -> Arc<Manifest> {
    let doc: Value = serde_norway::from_str(PORTAL).unwrap();
    let (manifest, errors) = seikika_model::validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    Arc::new(manifest.unwrap())
}

fn record(name: &str, deps: &[&str]) -> Record {
    Record {
        connector: "x".into(),
        kind: "svc".into(),
        external_id: name.into(),
        data: json!({"id":format!("service:{name}"),"active":true,"deps":deps,"weight":0.0}),
        observed_at: Some("2026-01-01T00:00:00Z".into()),
    }
}

fn inputs() -> InputSnapshot {
    InputSnapshot {
        version: 42,
        records: vec![
            record("b", &["service:c"]),
            record("c", &[]),
            record("d", &[]),
        ],
        native: vec![],
    }
}

// Exercise the serving path directly. Verifying mode alone could hide a miss.
fn check(engine: &Incremental, inputs: &InputSnapshot) -> (Derived, Report) {
    let (actual, report) = engine.evaluate(&engine.manifest, inputs);
    let expected = FullRecompute.recompute(&engine.manifest, inputs);
    assert_eq!(actual, expected);
    assert_eq!(
        serde_json::to_vec(&actual).unwrap(),
        serde_json::to_vec(&expected).unwrap()
    );
    assert!(!report.mismatch && !report.bypassed);
    (actual, report)
}

#[test]
fn sparse_native_edit_revokes_access_and_updates_dependents_and_fleet() {
    let engine = Incremental::new(manifest());
    let mut input = inputs();
    let (first, cold) = check(&engine, &input);
    assert_eq!(
        cold.mappings,
        Work {
            total: 3,
            reused: 0
        }
    );
    assert_eq!(first.tuples.len(), 3);
    assert_eq!(first.entities["service:c"].fields["needed"], true);
    assert_eq!(first.campaigns["rollout"].meeting, 3);
    input.native.push(NativeValue {
        entity: "service:b".into(),
        field: "active".into(),
        value: json!(false),
        revision: 1,
        author: None,
        at: None,
        reason: None,
    });
    let (next, warm) = check(&engine, &input);
    assert_eq!(
        warm.mappings,
        Work {
            total: 3,
            reused: 3
        }
    );
    assert_eq!(
        warm.computed,
        Work {
            total: 3,
            reused: 1
        }
    );
    assert_eq!(
        warm.outputs,
        Work {
            total: 3,
            reused: 1
        }
    );
    assert_eq!(next.entities["service:c"].fields["needed"], false);
    assert_eq!(next.tuples.len(), 2);
    assert!(next.options["deploy"]["region"]["service:b"].is_empty());
    assert_eq!(next.campaigns["rollout"].meeting, 2);
    assert_ne!(
        first.scores["fleet"]["service:d"],
        next.scores["fleet"]["service:d"]
    );
    assert_eq!(
        next.scores["health"]["service:d"],
        first.scores["health"]["service:d"]
    );
}

#[test]
fn inbound_uses_named_sources_after_shift_rewire_and_target_removal() {
    let engine = Incremental::new(manifest());
    let mut input = inputs();
    check(&engine, &input);
    input.records.insert(0, record("a", &[]));
    let (_, shifted) = check(&engine, &input);
    assert_eq!(
        shifted.computed,
        Work {
            total: 4,
            reused: 3
        }
    );
    // A relation change alone does not change the source's own CEL fields.
    input.records[1].data["deps"] = json!(["service:d"]);
    let (rerouted, work) = check(&engine, &input);
    assert_eq!(work.computed.reused, 2);
    assert_eq!(rerouted.entities["service:c"].fields["needed"], false);
    assert_eq!(rerouted.entities["service:d"].fields["needed"], true);
    let removed = input.records.remove(3);
    let (missing, _) = check(&engine, &input);
    assert!(!missing.entities.contains_key("service:d"));
    assert!(!missing.diagnostics.is_empty());
    input.records.push(removed);
    let (restored, work) = check(&engine, &input);
    assert_eq!(restored, rerouted);
    assert_eq!(work.outputs.reused, 3);
    input.records.remove(1);
    let (deleted, _) = check(&engine, &input);
    assert_eq!(deleted.entities["service:d"].fields["needed"], false);
    assert!(deleted.entities["service:d"].inbound["dependsOn"].is_empty());
}

#[test]
fn mapping_uses_full_records_even_when_version_is_reused_or_rolls_back() {
    let engine = Incremental::new(manifest());
    let mut input = inputs();
    check(&engine, &input);
    input.version = 1;
    let (_, same) = check(&engine, &input);
    assert_eq!(
        same.outputs,
        Work {
            total: 3,
            reused: 3
        }
    );
    input.records[0].observed_at = None;
    let (new, changed) = check(&engine, &input);
    assert_eq!(changed.mappings.reused, 2);
    assert!(!new.entities["service:b"].fields.contains_key("seen"));
    input.records[1].data["weight"] = json!(-0.0);
    let (_, signed) = check(&engine, &input);
    assert_eq!(signed.mappings.reused, 2);
    let mut alternate = record("c", &[]);
    alternate.connector = "y".into();
    alternate.data["active"] = json!(false);
    input.records.push(alternate);
    let (both, _) = check(&engine, &input);
    assert_eq!(both.entities["service:c"].records.len(), 2);
    assert_eq!(both.entities["service:c"].fields["active"], true);
    input.records.remove(1);
    let (remaining, _) = check(&engine, &input);
    assert_eq!(remaining.entities["service:c"].fields["active"], false);
    assert_eq!(remaining.entities["service:c"].records.len(), 1);
}

#[test]
fn diagnostics_follow_current_order_and_disappear_when_fixed() {
    let mut manifest = manifest();
    Arc::make_mut(&mut manifest)
        .kinds
        .iter_mut()
        .find(|k| k.name == "Service")
        .unwrap()
        .fields
        .get_mut("needed")
        .unwrap()
        .computed = Some("entity.missing".into());
    let engine = Incremental::new(manifest);
    let mut input = inputs();
    input.records[0].data["id"] = json!(0);
    input.records[1].data["id"] = json!(1);
    let (broken, _) = check(&engine, &input);
    assert!(
        broken
            .diagnostics
            .iter()
            .any(|d| d.code == "computed.error")
    );
    assert_eq!(
        broken
            .diagnostics
            .iter()
            .filter(|d| d.code == "map.error")
            .count(),
        2
    );
    input.records.swap(0, 1);
    let (reordered, work) = check(&engine, &input);
    assert_eq!(work.mappings.reused, 3);
    assert_eq!(work.computed.reused, 1);
    assert_ne!(reordered.diagnostics, broken.diagnostics);
    let (repaired, _) = check(&engine, &inputs());
    assert!(!repaired.diagnostics.iter().any(|d| d.code == "map.error"));
    let (empty, _) = check(&engine, &InputSnapshot::default());
    assert!(empty.diagnostics.is_empty());
    let (_, fresh) = check(&engine, &inputs());
    assert_eq!(fresh.mappings.reused, 0);
}

#[test]
fn a_new_manifest_bypasses_even_when_its_serialized_form_is_identical() {
    let mut manifest = manifest();
    Arc::make_mut(&mut manifest).waivers.push(
        serde_json::from_value(json!({
            "scorecard":"health","rule":"live","entity":"service:b",
            "reason":"maintenance", "decision":"D37"
        }))
        .unwrap(),
    );
    let mut input = inputs();
    input.records[0].data["active"] = json!(false);
    let engine = Incremental::new(manifest.clone());
    let waived = engine.recompute(&manifest, &input);
    let mut revised = (*manifest).clone();
    revised.waivers[0].lapsed = Some("expired".into());
    assert_eq!(
        serde_json::to_vec(&manifest.as_ref()).unwrap(),
        serde_json::to_vec(&revised).unwrap()
    );
    let (actual, report) = engine.evaluate(&revised, &input);
    assert!(report.bypassed);
    assert_eq!(actual, FullRecompute.recompute(&revised, &input));
    assert_ne!(actual.scores, waived.scores);
}

#[test]
fn verification_serves_reference_and_quarantines_divergence() {
    let engine = Incremental::verifying(manifest());
    let input = inputs();
    let (expected, _) = check(&engine, &input);
    let (_, warm) = check(&engine, &input);
    assert_eq!(warm.outputs.reused, 3);
    {
        let mut previous = engine.previous.lock().unwrap();
        let corrupted = previous
            .as_mut()
            .unwrap()
            .outputs
            .values_mut()
            .next()
            .unwrap();
        Arc::make_mut(corrupted).tuples.clear();
    }
    let (result, report) = engine.evaluate(&engine.manifest, &input);
    assert!(report.mismatch);
    assert_eq!(result, expected);
    let (next, after) = engine.evaluate(&engine.manifest, &input);
    assert_eq!(next, expected);
    assert!(after.bypassed);
}

fn federation(
    m: &Manifest,
    parent: &InputSnapshot,
    child: &InputSnapshot,
    engines: [&dyn DerivedState; 2],
) -> Value {
    use crate::compose::{Built, Place, compose};
    let order = [String::from("root"), String::from("team")];
    let mut places = BTreeMap::new();
    let mut built = BTreeMap::new();
    for ((key, inputs), engine) in order.iter().zip([parent, child]).zip(engines) {
        places.insert(
            key.clone(),
            Place {
                key: key.clone(),
                segment: key.clone(),
                parent: (key == "team").then(|| "root".into()),
                title: key.clone(),
                owner: "group:cto".into(),
                team: key.clone(),
                includes: vec![],
                terms: BTreeMap::new(),
                strict_terms: false,
                aliases: vec![],
            },
        );
        built.insert(
            key.clone(),
            Built {
                key: key.clone(),
                document: serde_json::to_value(m).unwrap(),
                manifest: Some(m.clone()),
                derived: Some(engine.recompute(m, inputs)),
                diagnostics: vec![],
                inputs: inputs.clone(),
                contributions: vec![],
            },
        );
    }
    compose(&order, &places, &built)
}

#[test]
fn parent_recomposes_after_a_child_change_with_overlapping_ids_and_versions() {
    let m = manifest();
    let root = Incremental::new(m.clone());
    let team = Incremental::new(m.clone());
    let parent = inputs();
    let mut child = inputs();
    let before = federation(&m, &parent, &child, [&root, &team]);
    child.records[0].data["active"] = json!(false);
    let after = federation(&m, &parent, &child, [&root, &team]);
    let expected = federation(&m, &parent, &child, [&FullRecompute, &FullRecompute]);
    assert_eq!(after, expected);
    assert_ne!(before["views"]["root"], after["views"]["root"]);
    assert_eq!(before["portals"]["root"], after["portals"]["root"]);
}

#[test]
fn verification_uses_one_campaign_date_per_refresh_even_with_warm_outputs() {
    let mut m = manifest();
    Arc::make_mut(&mut m).campaigns[0].start = Some("2028-04-01".into());
    let engine = Incremental::verifying(m.clone());
    let input = inputs();
    let (before, first) = engine.evaluate_at(&m, &input, &OnceLock::from("2028-03-31".to_owned()));
    let (after, next) = engine.evaluate_at(&m, &input, &OnceLock::from("2028-04-01".to_owned()));
    assert!(!first.mismatch && !next.mismatch && !next.bypassed);
    assert_eq!(before.campaigns["rollout"].status, "scheduled");
    assert_eq!(after.campaigns["rollout"].status, "active");
    assert_eq!(next.outputs.reused, 3);
}

#[test]
fn dependency_walk_reuses_only_unchanged_paths() {
    let mut doc: Value = serde_norway::from_str(PORTAL).unwrap();
    doc["kinds"][0]["fields"]["downstream"] = json!({
        "type":"list","items":"string","traverse":["dependsOn","dependsOn"],
        "computed":"paths.filter(p,p[1].active).map(p,p[0].id + '/' + p[1].id)"
    });
    doc["kinds"][0]["fields"]["peers"] = json!({
        "type":"list","items":"string","traverse":["dependsOn","^dependsOn"],
        "computed":"paths.map(p,p[1].id)"
    });
    let (m, errors) = seikika_model::validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:?}");
    let engine = Incremental::new(Arc::new(m.unwrap()));
    let mut s = inputs();
    s.records.push(record("a", &["service:b", "service:b"]));
    let (d, _) = check(&engine, &s);
    assert_eq!(
        d.entities["service:a"].fields["downstream"],
        json!(["service:b/service:c"])
    );
    assert_eq!(
        d.entities["service:a"].fields["peers"],
        json!(["service:a"])
    );
    assert_eq!(check(&engine, &s).1.computed.reused, 4);
    s.records[1].data["active"] = json!(false);
    let (d, r) = check(&engine, &s);
    assert_eq!(d.entities["service:a"].fields["downstream"], json!([]));
    assert!(r.computed.reused > 0);
    assert_eq!(
        r.walks,
        Work {
            total: 8,
            reused: 8
        }
    );
    s.records[0] = record("b", &["service:d"]);
    let (d, rewired) = check(&engine, &s);
    assert!(rewired.walks.reused > 0 && rewired.walks.reused < rewired.walks.total);
    assert_eq!(
        d.entities["service:a"].fields["downstream"],
        json!(["service:b/service:d"])
    );
    s.records.remove(2);
    let (d, _) = check(&engine, &s);
    assert_eq!(d.entities["service:a"].fields["downstream"], json!([]));
    doc["kinds"][0]["fields"]["downstream"]["traverse"] = json!(["dependsOn", "missing"]);
    assert!(
        !seikika_model::validate_manifest(&doc, "seikika.yaml")
            .1
            .is_empty()
    );
}

#[test]
fn six_hops_recover_after_overflow_and_ordinal_changes() {
    let mut doc: Value = serde_norway::from_str(PORTAL).unwrap();
    doc["kinds"][0]["fields"]["six"] = json!({
        "type":"number","traverse":vec!["dependsOn"; 6],"computed":"size(paths)"
    });
    let (model, errors) = seikika_model::validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:?}");
    let engine = Incremental::new(Arc::new(model.unwrap()));
    let mut snapshot = inputs();
    // 5^1 + ... + 5^6 exceeds the budget. An error must not become a cached zero.
    let targets = [
        "service:a",
        "service:b",
        "service:c",
        "service:d",
        "service:e",
    ];
    snapshot.records = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|name| record(name, &targets))
        .collect();
    for _ in 0..2 {
        let (state, _) = check(&engine, &snapshot);
        assert!(!state.entities["service:a"].fields.contains_key("six"));
        assert!(
            state
                .diagnostics
                .iter()
                .any(|d| d.code == "computed.error" && d.location == "service:a.six")
        );
    }
    snapshot.records = vec![record("a", &["service:b"]), record("b", &["service:a"])];
    let (state, _) = check(&engine, &snapshot);
    assert_eq!(state.entities["service:a"].fields["six"], json!(1));
    snapshot.records.push(record("0", &[]));
    snapshot.records.reverse();
    assert_eq!(
        check(&engine, &snapshot).0.entities["service:a"].fields["six"],
        json!(1)
    );
    snapshot.records[1] = record("b", &[]);
    assert_eq!(
        check(&engine, &snapshot).0.entities["service:a"].fields["six"],
        json!(0)
    );
    snapshot.records[1] = record("b", &["service:a"]);
    assert_eq!(
        check(&engine, &snapshot).0.entities["service:a"].fields["six"],
        json!(1)
    );
}

#[test]
fn traversal_requires_a_computed_field_and_a_reachable_bounded_route() {
    let base: Value = serde_norway::from_str(PORTAL).unwrap();
    for field in [
        json!({"type":"number","computed":"size(paths)"}),
        json!({"type":"number","traverse":["dependsOn"]}),
        json!({"type":"number","computed":"size(paths)","traverse":[]}),
        json!({"type":"number","computed":"size(paths)","traverse":vec!["dependsOn";7]}),
        json!({"type":"number","computed":"size(paths)","traverse":["^missing"]}),
        json!({"type":"number","computed":"size(paths)","traverse":["dependsOn","^"]}),
    ] {
        let mut doc = base.clone();
        doc["kinds"][0]["fields"]["test"] = field.clone();
        assert!(
            !seikika_model::validate_manifest(&doc, "seikika.yaml")
                .1
                .is_empty(),
            "{field}"
        );
    }
}
