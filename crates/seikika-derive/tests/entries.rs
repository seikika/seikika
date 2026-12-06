//! One map rule over every entry of a connector (D01M96RQE7Z3Y49AQTJZNDGBAZ7): three Backstage
//! deployments, declared as three entries of one connector, merge into one catalog. The order the
//! entries are declared is the precedence, and a table in `policy` joins names across them.

use seikika_derive::{DerivedState, FullRecompute};
use seikika_model::validate_manifest;
use seikika_store::{InputSnapshot, Record};
use serde_json::{Value, json};

const PORTAL: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: acme-group, owner: "group:cto", seikika: "0.5"}
policies:
  aliases: {"initech/acme-identity": "acme/identity"}
connectors:
  - {name: acme, package: builtin:fixture, runtime: in-image, records: [backstage-entity]}
  - {name: globex, package: builtin:fixture, runtime: in-image, records: [backstage-entity]}
  - {name: initech, package: builtin:fixture, runtime: in-image, records: [backstage-entity]}
kinds:
  - name: Component
    owner: group:catalog
    identityFrom: ['connector:*']
    fields:
      owner: {type: string}
      lifecycle: {type: string}
      consumesApi: {type: list, items: string}
    sources: {default: ['connector:*']}
    map:
      - from: '*/backstage-entity'
        id: >-
          'component:' + ('slug' in record ? record.slug : record.deployment + '/' + record.name)
        set: "{'owner': record.owner, 'lifecycle': record.lifecycle, 'consumesApi': record.consumes.map(a, a in policy.aliases ? policy.aliases[a] : a)}"
"#;

fn record(connector: &str, id: &str, data: Value) -> Record {
    Record {
        connector: connector.into(),
        kind: "backstage-entity".into(),
        external_id: id.into(),
        data,
        observed_at: None,
    }
}

fn inputs() -> InputSnapshot {
    InputSnapshot {
        version: 1,
        records: vec![
            record(
                "acme",
                "1",
                json!({"deployment": "acme", "name": "design-system", "slug": "acme/design-system",
                       "owner": "group:acme/platform", "lifecycle": "production", "consumes": []}),
            ),
            record(
                "globex",
                "1",
                json!({"deployment": "globex", "name": "shared-ui", "slug": "acme/design-system",
                       "owner": "group:globex/web", "lifecycle": "experimental", "consumes": []}),
            ),
            record(
                "globex",
                "2",
                json!({"deployment": "globex", "name": "ledger", "owner": "group:globex/payments",
                       "lifecycle": "production", "consumes": []}),
            ),
            record(
                "initech",
                "1",
                json!({"deployment": "initech", "name": "tps-reports", "owner": "group:initech/tps",
                       "lifecycle": "deprecated", "consumes": ["initech/acme-identity"]}),
            ),
        ],
        native: vec![],
    }
}

#[test]
fn every_entry_feeds_one_kind_and_declaration_order_is_precedence() {
    let doc: Value = serde_norway::from_str(PORTAL).unwrap();
    let (m, errors) = validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    let m = m.unwrap();
    assert_eq!(m.kinds[0].map.len(), 3, "one rule per entry");
    assert_eq!(
        m.kinds[0].sources.default,
        ["connector:acme", "connector:globex", "connector:initech"]
    );

    let d = FullRecompute.recompute(&m, &inputs());
    assert!(d.diagnostics.is_empty(), "{:#?}", d.diagnostics);
    let ids: Vec<&str> = d.entities.keys().map(String::as_str).collect();
    assert_eq!(
        ids,
        [
            "component:acme/design-system",
            "component:globex/ledger",
            "component:initech/tps-reports"
        ]
    );
    // The same repository in two deployments: Acme is declared first, so its claims win.
    let ds = &d.entities["component:acme/design-system"];
    assert_eq!(ds.fields["owner"], "group:acme/platform");
    assert_eq!(ds.provenance["owner"], "connector:acme");
    // policy joins Initech's name for Acme's API.
    assert_eq!(
        d.entities["component:initech/tps-reports"].fields["consumesApi"],
        json!(["acme/identity"])
    );
}

#[test]
fn moving_an_entry_up_changes_who_wins() {
    let mut doc: Value = serde_norway::from_str(PORTAL).unwrap();
    doc["connectors"].as_array_mut().unwrap().swap(0, 1);
    let (m, errors) = validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    let d = FullRecompute.recompute(&m.unwrap(), &inputs());
    let ds = &d.entities["component:acme/design-system"];
    assert_eq!(ds.fields["owner"], "group:globex/web");
    assert_eq!(ds.provenance["owner"], "connector:globex");
}

#[test]
fn an_entry_without_records_leaves_the_others_whole() {
    let doc: Value = serde_norway::from_str(PORTAL).unwrap();
    let (m, _) = validate_manifest(&doc, "seikika.yaml");
    let mut inputs = inputs();
    inputs.records.retain(|r| r.connector != "globex");
    let d = FullRecompute.recompute(&m.unwrap(), &inputs);
    assert!(d.entities.contains_key("component:acme/design-system"));
    assert!(d.entities.contains_key("component:initech/tps-reports"));
    assert!(!d.entities.contains_key("component:globex/ledger"));
}

#[test]
fn a_rule_over_no_entry_fails_validation_and_says_why() {
    let mut doc: Value = serde_norway::from_str(PORTAL).unwrap();
    doc["kinds"][0]["map"][0]["from"] = json!("*/nowhere");
    let (_, errors) = validate_manifest(&doc, "seikika.yaml");
    let e = errors
        .iter()
        .find(|e| e.code == "xref.map-from")
        .expect("xref.map-from");
    assert!(e.message.contains("matches no connector"), "{}", e.message);
}

#[test]
fn an_extension_can_put_one_entry_before_the_rest() {
    let mut doc: Value = serde_norway::from_str(PORTAL).unwrap();
    doc["kindExtensions"] = json!([{
        "kind": "Component", "namespace": "risk", "owner": "group:risk",
        "fields": {"tier": {"type": "string"}},
        "sources": {"default": ["connector:initech", "connector:*"]},
        "map": [{"from": "*/backstage-entity",
                 "id": "'component:' + ('slug' in record ? record.slug : record.deployment + '/' + record.name)",
                 "set": "{'tier': record.deployment}"}],
    }]);
    let (m, errors) = validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    let m = m.unwrap();
    assert_eq!(
        m.kinds[0].sources.fields["risk.tier"],
        ["connector:initech", "connector:acme", "connector:globex"]
    );
}

#[test]
fn a_bad_expression_in_a_rule_over_every_entry_is_reported_once() {
    let mut doc: Value = serde_norway::from_str(PORTAL).unwrap();
    doc["kinds"][0]["map"][0]["set"] = json!("{'owner': record.owner");
    let (_, errors) = validate_manifest(&doc, "seikika.yaml");
    let syntax: Vec<&str> = errors
        .iter()
        .filter(|e| e.code == "cel.syntax")
        .map(|e| e.path.as_str())
        .collect();
    assert_eq!(syntax, ["/kinds/0/map/0/set"]);
}

#[test]
fn a_bad_expression_in_an_extensions_rule_over_every_entry_is_reported_once() {
    let mut doc: Value = serde_norway::from_str(PORTAL).unwrap();
    doc["kindExtensions"] = json!([{
        "kind": "Component", "namespace": "risk", "owner": "group:risk",
        "fields": {"tier": {"type": "string"}},
        "map": [{"from": "*/backstage-entity", "id": "'component:' + record.name",
                 "set": "{'tier': record.deployment"}],
    }]);
    let (_, errors) = validate_manifest(&doc, "seikika.yaml");
    let syntax = errors.iter().filter(|e| e.code == "cel.syntax").count();
    assert_eq!(syntax, 1, "{errors:#?}");
}

#[test]
fn two_extensions_of_one_namespace_each_have_their_rules_checked() {
    let mut doc: Value = serde_norway::from_str(PORTAL).unwrap();
    let ext = |set: &str| {
        json!({"kind": "Component", "namespace": "risk", "owner": "group:risk",
               "map": [{"from": "*/backstage-entity", "id": "'component:' + record.name",
                        "set": set}]})
    };
    doc["kindExtensions"] = json!([ext("{}"), ext("{'tier': record.deployment")]);
    let (_, errors) = validate_manifest(&doc, "seikika.yaml");
    let syntax = errors.iter().filter(|e| e.code == "cel.syntax").count();
    assert_eq!(syntax, 1, "{errors:#?}");
}
