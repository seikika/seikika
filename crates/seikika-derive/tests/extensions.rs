//! Kind extensions end to end (D01M8W1HS7H5R80QYAAWY2MXASE): two teams add fields to one kind
//! under their own namespaces, and each scores its own fields.

use seikika_derive::{DerivedState, FullRecompute};
use seikika_model::validate_manifest;
use seikika_store::{InputSnapshot, Record};
use serde_json::{Value, json};

const PORTAL: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: acme, owner: "group:cto", seikika: "0.5"}
connectors:
  - {name: inv, package: builtin:fixture, runtime: in-image, records: [service]}
  - {name: ci, package: builtin:fixture, runtime: in-image, records: [pipeline]}
  - {name: ds, package: builtin:fixture, runtime: in-image, records: [bundle]}
kinds:
  - name: Service
    owner: group:catalog
    identityFrom: [connector:inv]
    fields: {title: {type: string}}
    sources: {default: [connector:inv]}
    map:
      - {from: inv/service, id: "'service:' + record.name", set: "{'title': record.name}"}
kindExtensions:
  - kind: Service
    namespace: ci
    owner: group:ci-platform
    fields:
      coverage: {type: number}
      signed: {type: boolean}
      green: {type: boolean, computed: "has(entity.ci.coverage) && entity.ci.coverage >= 0.8 && entity.ci.signed"}
    map:
      - {from: ci/pipeline, id: "'service:' + record.service", set: "{'coverage': record.coverage, 'signed': record.signed}"}
  - kind: Service
    namespace: design
    owner: group:design-system
    fields:
      coverage: {type: number}
    map:
      - {from: ds/bundle, id: "'service:' + record.service", set: "{'coverage': record.tokens}"}
scorecards:
  - name: ci-baseline
    kind: Service
    owner: group:ci-platform
    levels: [bronze]
    rules:
      - {name: green, level: bronze, check: "entity.ci.green"}
  - name: design-tokens
    kind: Service
    owner: group:design-system
    levels: [bronze]
    appliesTo: "has(entity.design.coverage)"
    rules:
      - {name: tokens, level: bronze, check: "entity.design.coverage >= 0.5"}
"#;

fn record(connector: &str, kind: &str, id: &str, data: Value) -> Record {
    Record {
        connector: connector.into(),
        kind: kind.into(),
        external_id: id.into(),
        data,
        observed_at: None,
    }
}

#[test]
fn namespaces_keep_two_teams_coverage_apart() {
    let doc: Value = serde_norway::from_str(PORTAL).unwrap();
    let (m, errors) = validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    let m = m.unwrap();
    assert_eq!(
        m.kinds[0].fields["ci.coverage"].owner.as_deref(),
        Some("group:ci-platform")
    );

    let inputs = InputSnapshot {
        version: 1,
        records: vec![
            record(
                "ci",
                "pipeline",
                "1",
                json!({"service": "checkout", "coverage": 0.9, "signed": true}),
            ),
            record(
                "ci",
                "pipeline",
                "2",
                json!({"service": "ghost", "coverage": 1.0, "signed": true}),
            ),
            record(
                "ds",
                "bundle",
                "1",
                json!({"service": "checkout", "tokens": 0.2}),
            ),
            record("inv", "service", "1", json!({"name": "checkout"})),
            record("inv", "service", "2", json!({"name": "ledger"})),
        ],
        native: vec![],
    };
    let d = FullRecompute.recompute(&m, &inputs);
    assert!(d.diagnostics.is_empty(), "{:#?}", d.diagnostics);
    let checkout = &d.entities["service:checkout"];
    assert_eq!(
        Value::Object(checkout.fields.clone()),
        json!({"title": "checkout", "ci": {"coverage": 0.9, "signed": true, "green": true},
               "design": {"coverage": 0.2}})
    );
    assert_eq!(checkout.provenance["ci.coverage"], "connector:ci");
    assert_eq!(checkout.provenance["ci.green"], "computed");
    // An extension decorates; it never creates an entity.
    assert!(!d.entities.contains_key("service:ghost"));
    assert_eq!(d.scores["ci-baseline"]["service:checkout"].level, "bronze");
    assert_eq!(d.scores["design-tokens"]["service:checkout"].level, "none");
    // ledger has no design fields, so the design team's scorecard leaves it out.
    assert_eq!(d.scores["design-tokens"]["service:ledger"].level, "skipped");
    // Without data, a namespace is an empty object, never a missing key.
    assert_eq!(d.entities["service:ledger"].fields["design"], json!({}));
    assert_eq!(d.scores["ci-baseline"]["service:ledger"].level, "none");
}

#[test]
fn a_second_owner_of_a_namespace_fails_validation() {
    let mut doc: Value = serde_norway::from_str(PORTAL).unwrap();
    doc["kindExtensions"].as_array_mut().unwrap().push(json!({
        "kind": "Service", "namespace": "ci", "owner": "group:startup-build",
        "fields": {"provider": {"type": "string"}}
    }));
    let (_, errors) = validate_manifest(&doc, "seikika.yaml");
    let e = errors
        .iter()
        .find(|e| e.code == "extension.namespace")
        .expect("conflict");
    assert!(e.message.contains("group:ci-platform") && e.message.contains("group:startup-build"));
    assert_eq!(e.path, "/kindExtensions/2/namespace");
}

#[test]
fn duplicate_kinds_name_both_owners() {
    let mut doc: Value = serde_norway::from_str(PORTAL).unwrap();
    let mut other = doc["kinds"][0].clone();
    other["owner"] = json!("group:web-monorepo");
    doc["kinds"].as_array_mut().unwrap().push(other);
    let (_, errors) = validate_manifest(&doc, "seikika.yaml");
    let e = errors
        .iter()
        .find(|e| e.code == "xref.duplicate")
        .expect("collision");
    assert!(e.message.contains("group:catalog") && e.message.contains("group:web-monorepo"));
}

#[test]
fn an_extension_reading_the_identity_connector_still_creates_nothing() {
    let mut doc: Value = serde_norway::from_str(PORTAL).unwrap();
    doc["connectors"][0]["records"] = json!(["service", "annotation"]);
    doc["kindExtensions"].as_array_mut().unwrap().push(json!({
        "kind": "Service", "namespace": "notes", "owner": "group:docs",
        "fields": {"text": {"type": "string"}},
        "map": [{"from": "inv/annotation", "id": "'service:' + record.service", "set": "{'text': record.text}"}]
    }));
    let (m, errors) = validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    let inputs = InputSnapshot {
        version: 1,
        records: vec![
            record(
                "inv",
                "annotation",
                "1",
                json!({"service": "checkout", "text": "hi"}),
            ),
            record(
                "inv",
                "annotation",
                "2",
                json!({"service": "ghost", "text": "boo"}),
            ),
            record("inv", "service", "1", json!({"name": "checkout"})),
        ],
        native: vec![],
    };
    let d = FullRecompute.recompute(&m.unwrap(), &inputs);
    assert_eq!(
        d.entities["service:checkout"].fields["notes"],
        json!({"text": "hi"})
    );
    assert!(
        !d.entities.contains_key("service:ghost"),
        "an extension created an entity"
    );
}

fn codes(d: &seikika_derive::Derived) -> Vec<&'static str> {
    d.diagnostics.iter().map(|x| x.code).collect()
}

#[test]
fn a_set_key_the_kind_does_not_declare_is_reported_once_per_rule() {
    let mut doc: Value = serde_norway::from_str(PORTAL).unwrap();
    doc["kindExtensions"][0]["map"][0]["set"] =
        json!("{'coverge': record.coverage, 'signed': record.signed}");
    let (m, errors) = validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    let inputs = InputSnapshot {
        version: 1,
        records: vec![
            record(
                "ci",
                "pipeline",
                "1",
                json!({"service": "a", "coverage": 0.9, "signed": true}),
            ),
            record(
                "ci",
                "pipeline",
                "2",
                json!({"service": "b", "coverage": 0.9, "signed": true}),
            ),
            record("inv", "service", "1", json!({"name": "a"})),
            record("inv", "service", "2", json!({"name": "b"})),
        ],
        native: vec![],
    };
    let d = FullRecompute.recompute(&m.unwrap(), &inputs);
    assert_eq!(
        codes(&d)
            .iter()
            .filter(|c| **c == "map.unknown-field")
            .count(),
        1
    );
    let note = d
        .diagnostics
        .iter()
        .find(|x| x.code == "map.unknown-field")
        .unwrap();
    assert!(
        note.message.contains("ci.coverge") && note.message.contains("Service"),
        "{}",
        note.message
    );
    // The misspelt value is dropped; the declared one still lands.
    let ci = &d.entities["service:a"].fields["ci"];
    assert_eq!(ci["signed"], json!(true));
    assert!(
        ci.get("coverage").is_none() && ci.get("coverge").is_none(),
        "{ci}"
    );
}

#[test]
fn an_extension_rule_whose_ids_match_nothing_is_reported() {
    let mut doc: Value = serde_norway::from_str(PORTAL).unwrap();
    doc["kindExtensions"][0]["map"][0]["id"] = json!("'servce:' + record.service");
    let (m, errors) = validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    let inputs = InputSnapshot {
        version: 1,
        records: vec![
            record(
                "ci",
                "pipeline",
                "1",
                json!({"service": "a", "coverage": 0.9, "signed": true}),
            ),
            record("inv", "service", "1", json!({"name": "a"})),
        ],
        native: vec![],
    };
    let d = FullRecompute.recompute(&m.unwrap(), &inputs);
    assert_eq!(codes(&d), ["map.no-match"]);
    // A rule that matches at least one entity is fine, even if others are orphans.
    let (m, _) = validate_manifest(&serde_norway::from_str(PORTAL).unwrap(), "seikika.yaml");
    let inputs = InputSnapshot {
        version: 1,
        records: vec![
            record(
                "ci",
                "pipeline",
                "1",
                json!({"service": "a", "coverage": 0.9, "signed": true}),
            ),
            record(
                "ci",
                "pipeline",
                "2",
                json!({"service": "ghost", "coverage": 0.9, "signed": true}),
            ),
            record("inv", "service", "1", json!({"name": "a"})),
        ],
        native: vec![],
    };
    assert!(codes(&FullRecompute.recompute(&m.unwrap(), &inputs)).is_empty());
}
