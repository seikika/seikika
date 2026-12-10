//! Cardinality belongs to a specific relation declaration and applies after identity reconciliation.

use seikika_derive::{Derived, DerivedState, Diagnostic, FullRecompute};
use seikika_model::{Manifest, validate_manifest};
use seikika_store::MemStore;
use serde_json::{Value, json};

fn mapped_kind(name: &str, record: &str) -> Value {
    json!({
        "name": name, "identityFrom": ["connector:inventory"],
        "fields": {"title": {"type":"string"}}, "sources":{"default":["connector:inventory"]},
        "map":[{"from":format!("inventory/{record}"),"id":"record.id","set":"{'title':record.id}"}]
    })
}

fn portal(bounds: Option<Value>) -> Value {
    let mut asset = mapped_kind("Asset", "asset");
    let mut relation = json!({"to": ["Registration", "Plan"]});
    if let Some(bounds) = bounds {
        relation["cardinality"] = bounds;
    }
    asset["relations"] = json!({"registration":relation});
    asset["map"][0]["relations"] = json!({"registration":"record.targets"});
    let mut job = mapped_kind("Job", "job");
    job["relations"] = json!({"registration":{"to":"Registration"}});
    job["map"][0]["relations"] = json!({"registration":"record.targets"});
    json!({
        "apiVersion":"seikika.com/v1alpha1","portal":{"name":"acme","owner":"group:platform","seikika":"0.10"},
        "connectors":[{"name":"inventory","package":"builtin:fixture","runtime":"in-image","records":["asset","registration","plan","job"]}],
        "kinds":[asset, mapped_kind("Registration", "registration"), mapped_kind("Plan", "plan"), job]
    })
}

fn manifest(bounds: Option<Value>) -> Manifest {
    let (model, errors) = validate_manifest(&portal(bounds), "seikika.yaml");
    assert!(errors.is_empty(), "{errors:?}");
    model.unwrap()
}

fn record(kind: &str, external_id: &str, id: &str, target_ids: &[&str]) -> Value {
    json!({"type":"record","kind":kind,"externalId":external_id,
        "data":{"id":id,"targets":target_ids}})
}

fn derive(manifest: &Manifest, inputs: &[Value]) -> Derived {
    let mut store = MemStore::new();
    store.ingest("inventory", inputs);
    FullRecompute.recompute(manifest, &store.snapshot())
}

fn diagnostics(d: &Derived) -> Vec<&Diagnostic> {
    d.diagnostics
        .iter()
        .filter(|item| item.code.starts_with("relation.cardinality-"))
        .collect()
}

#[test]
fn distinct_counterparts_count_across_target_kinds_and_report_exact_origins() {
    let m = manifest(Some(json!({"outgoing":"0..1","incoming":"0..1"})));
    let mut records = vec![
        record(
            "asset",
            "deployment-a",
            "asset:a",
            &["registration:prod", "registration:prod", "plan:gold"],
        ),
        record("asset", "mirror-a", "asset:a", &["registration:prod"]),
        record("asset", "metadata-only", "asset:a", &[]),
        record("asset", "deployment-b", "asset:b", &["registration:prod"]),
        record("plan", "gold", "plan:gold", &[]),
        record("registration", "prod", "registration:prod", &[]),
        record("job", "deploy", "job:deploy", &["registration:prod"]),
    ];
    let d = derive(&m, &records);
    let findings = diagnostics(&d);
    assert_eq!(findings.len(), 2, "{findings:?}");
    let out = findings
        .iter()
        .find(|f| f.location.ends_with("outgoing asset:a"))
        .unwrap();
    assert!(
        out.message.contains("2 distinct counterparts")
            && out.message.contains("plan:gold")
            && out.message.contains("registration:prod")
    );
    let incoming = findings
        .iter()
        .find(|f| f.location.ends_with("incoming registration:prod"))
        .unwrap();
    assert!(
        incoming.message.contains("2 distinct counterparts")
            && incoming.message.contains("asset:a")
            && incoming.message.contains("asset:b")
    );
    assert!(
        incoming.message.contains("deployment-a")
            && incoming.message.contains("deployment-b")
            && incoming.message.contains("mirror-a")
    );
    assert!(incoming.message.contains("inventory/registration:\"prod\""));
    assert!(
        out.message.contains("inventory/registration:\"prod\"")
            && out.message.contains("inventory/plan:\"gold\"")
    );
    assert!(
        !incoming.message.contains("metadata-only") && !incoming.message.contains("job:deploy")
    );
    assert_eq!(
        d.entities["registration:prod"].inbound["registration"],
        ["asset:a", "asset:b", "job:deploy"]
    );
    assert_eq!(d.entities["plan:gold"].inbound["registration"], ["asset:a"]);
    records.reverse();
    let replay = derive(&m, &records);
    assert_eq!(diagnostics(&d), diagnostics(&replay));
}

#[test]
fn minima_follow_observed_snapshots_including_late_and_deleted_targets() {
    let required = manifest(Some(json!({"outgoing":"1..1","incoming":"1..*"})));
    let optional = manifest(Some(json!({"outgoing":"0..1","incoming":"0..1"})));
    let mut store = MemStore::new();
    store.ingest(
        "inventory",
        &[
            record("asset", "a", "asset:a", &["registration:prod"]),
            record("plan", "unused", "plan:unused", &[]),
        ],
    );
    let pending = FullRecompute.recompute(&required, &store.snapshot());
    let findings = diagnostics(&pending);
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(
        findings
            .iter()
            .all(|f| f.code == "relation.cardinality-unobserved")
    );
    assert!(
        findings
            .iter()
            .any(|f| f.location.ends_with("outgoing") && f.message.contains("asset:a"))
    );
    assert!(
        findings
            .iter()
            .any(|f| f.location.ends_with("incoming") && f.message.contains("plan:unused"))
    );
    assert!(
        pending
            .diagnostics
            .iter()
            .any(|f| f.code == "relation.dropped")
    );
    assert!(diagnostics(&FullRecompute.recompute(&optional, &store.snapshot())).is_empty());

    store.ingest(
        "inventory",
        &[
            record("registration", "prod", "registration:prod", &[]),
            json!({"type":"delete","kind":"plan","externalId":"unused"}),
        ],
    );
    let complete = FullRecompute.recompute(&required, &store.snapshot());
    assert!(diagnostics(&complete).is_empty());
    store.ingest(
        "inventory",
        &[json!({"type":"delete","kind":"registration","externalId":"prod"})],
    );
    let removed = FullRecompute.recompute(&required, &store.snapshot());
    assert_eq!(diagnostics(&removed).len(), 1);
    assert!(diagnostics(&removed)[0].message.contains("asset:a"));
}

#[test]
fn evidence_upserts_clear_conflicts_and_legacy_many_false_stays_unchanged() {
    let inputs = [
        record("asset", "a", "asset:a", &["registration:prod"]),
        record("asset", "b", "asset:b", &["registration:prod"]),
        record("registration", "prod", "registration:prod", &[]),
    ];
    let legacy = manifest(None);
    assert!(diagnostics(&derive(&legacy, &inputs)).is_empty());
    let model = manifest(Some(json!({"incoming":"0..1"})));
    let mut store = MemStore::new();
    store.ingest("inventory", &inputs);
    assert_eq!(
        diagnostics(&FullRecompute.recompute(&model, &store.snapshot())).len(),
        1
    );
    store.ingest("inventory", &[record("asset", "b", "asset:b", &[])]);
    let updated = FullRecompute.recompute(&model, &store.snapshot());
    assert!(diagnostics(&updated).is_empty());
    assert_eq!(
        updated.entities["registration:prod"].inbound["registration"],
        ["asset:a"]
    );
}

#[test]
fn empty_unknown_and_misspelled_bounds_are_rejected() {
    for bad in [
        json!({}),
        json!({"both":"0..1"}),
        json!({"outgoing":"1..0"}),
        json!({"incoming":true}),
        Value::Null,
    ] {
        let (_, errors) = validate_manifest(&portal(Some(bad.clone())), "seikika.yaml");
        assert!(!errors.is_empty(), "accepted invalid bound {bad}");
    }
    let model = manifest(Some(json!({"outgoing":"1..*"})));
    assert!(
        model
            .kinds
            .iter()
            .find(|k| k.name == "Asset")
            .unwrap()
            .relations["registration"]
            .is_many()
    );
}
