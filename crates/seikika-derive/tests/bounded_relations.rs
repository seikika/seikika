//! Cross-kind references resolve against the reconciled catalog and preserve the source's ID list.
use seikika_derive::{DerivedState, FullRecompute};
use seikika_model::{load::load, validate_manifest};
use seikika_store::{Record, load_fixtures};
use serde_json::json;
use std::path::Path;

#[test]
fn backstage_dependencies_resolve_two_kinds_with_aliases_and_reject_wrong_kind() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/backstage/tests");
    let doc = load(&root).unwrap().document;
    let (manifest, errors) = validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    let manifest = manifest.unwrap();
    let mut inputs = load_fixtures(&root).unwrap().snapshot();
    let component = inputs
        .records
        .iter_mut()
        .find(|r| r.kind == "backstage-component" && r.data["slug"] == "acme/payments")
        .unwrap();
    for (kind, slug) in [
        ("component", "globex/shared-ui"),
        ("resource", "acme/db"),
        ("resource", "acme/db"),
        ("group", "acme/payments"),
        ("resource", "acme/dangling"),
    ] {
        component.data["relations"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type": "dependsOn", "target": {"kind":kind, "slug":slug}}));
    }
    inputs.records.push(Record {
        connector: "acme".into(), kind: "backstage-resource".into(), external_id: "db".into(), observed_at: None,
        data: json!({"name":"db","slug":"acme/db","ref":"resource:default/db","deployment":"acme",
        "link":"https://catalog.example/db","metadata":{"name":"db"}, "spec":{"type":"database"},"relations":[{"type":"dependsOn","target":{"kind":"component","slug":"acme/payments"}}]}),
    });
    let first = FullRecompute.recompute(&manifest, &inputs);
    let source_id = "component:acme/payments";
    for target in ["component:acme/design-system", "resource:acme/db"] {
        assert_eq!(
            first.entities[target].inbound["dependsOn"],
            [source_id],
            "{target}"
        );
    }
    assert_eq!(
        first.entities[source_id].inbound["dependsOn"],
        ["resource:acme/db"]
    );
    assert!(
        !first.entities["group:acme/payments"]
            .inbound
            .contains_key("dependsOn")
    );
    // Field consumers retain the upstream observations including duplicates and invalid targets.
    assert_eq!(
        first.entities[source_id].fields["dependsOn"],
        json!([
            "component:acme/design-system",
            "resource:acme/db",
            "resource:acme/db",
            "group:acme/payments",
            "resource:acme/dangling"
        ])
    );
    let messages: Vec<_> = first
        .diagnostics
        .iter()
        .filter(|d| d.location == "relation Component.dependsOn")
        .collect();
    assert_eq!(messages.len(), 2, "{messages:#?}");
    assert!(
        messages
            .iter()
            .any(|d| d.code == "relation.wrong-kind" && d.message.contains("group:acme/payments"))
    );
    assert!(
        messages
            .iter()
            .any(|d| d.code == "relation.dropped" && d.message.contains("resource:acme/dangling"))
    );
    inputs.records.reverse();
    let replay = FullRecompute.recompute(&manifest, &inputs);
    assert_eq!(first.entities, replay.entities);
    assert_eq!(first.diagnostics, replay.diagnostics);
}

#[test]
fn target_sets_reject_missing_duplicates_and_unknown_kinds() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/backstage/tests");
    let original = load(&root).unwrap().document;
    for invalid in [
        json!([]),
        json!(["Component", "Component"]),
        json!(["Component", "Absent"]),
    ] {
        let mut doc = original.clone();
        let component = doc["kinds"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|k| k["name"] == "Component")
            .unwrap();
        component["relations"]["dependsOn"]["to"] = invalid.clone();
        let (_, errors) = validate_manifest(&doc, "seikika.yaml");
        assert!(!errors.is_empty(), "accepted {invalid}");
        if invalid == json!(["Component", "Absent"]) {
            assert!(
                errors
                    .iter()
                    .any(|e| e.code == "xref.kind" && e.message.contains("Absent")),
                "{errors:#?}"
            );
        }
    }
}

#[test]
fn a_mapping_cannot_attach_edges_to_another_kinds_identity() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/backstage/tests");
    let mut doc = load(&root).unwrap().document;
    let api = doc["kinds"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|kind| kind["name"] == "API")
        .unwrap();
    // This API mapper runs after the Component mapper and deliberately reuses a component ID.
    api["map"][0]["id"] = json!("'component:acme/payments'");
    let (manifest, errors) = validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    let mut inputs = load_fixtures(&root).unwrap().snapshot();
    let component = inputs
        .records
        .iter_mut()
        .find(|record| {
            record.data["slug"] == "acme/payments" && record.kind == "backstage-component"
        })
        .unwrap();
    component.data["relations"].as_array_mut().unwrap().push(
        json!({"type": "dependsOn", "target": {"kind":"component","slug":"acme/design-system"}}),
    );
    let d = FullRecompute.recompute(&manifest.unwrap(), &inputs);
    assert_eq!(d.entities["component:acme/payments"].kind, "API");
    assert!(
        !d.entities["component:acme/design-system"].inbound["dependsOn"]
            .contains(&"component:acme/payments".into())
    );
    assert!(
        d.diagnostics
            .iter()
            .any(|e| e.code == "relation.wrong-kind" && e.message.contains("mapped as Component"))
    );
}
