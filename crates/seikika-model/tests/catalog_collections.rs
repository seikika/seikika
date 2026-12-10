//! Named collections combine independently typed, potentially unscored subjects.

use seikika_model::validate_manifest;
use serde_json::{Value, json};

fn portal() -> Value {
    let kind = |name: &str| {
        json!({
            "name":name, "fields":{"stage":{"type":"string"}, "count":{"type":"integer"}},
            "identityFrom":["native"], "sources":{"default":["native"]}
        })
    };
    json!({"apiVersion":"seikika.com/v1alpha1", "portal":{"name":"catalog", "owner":"group:maintainers","seikika":"0.10"},
        "kinds":[kind("Service"),kind("Library")],
        "collections":[{"name":"assets","kinds":["Service","Library"],"columns":["count"],
            "where":{"field":"stage","equals":"released"},
            "cards":{"Service":{"discriminator":"stage","variants":{"released":["count"]}}}},
            {"name":"libraries","kinds":["Library"]}]})
}

#[test]
fn permits_overlapping_unscored_assets_and_validates_both_members() {
    let original = portal();
    assert!(validate_manifest(&original, "portal.yaml").1.is_empty());
    for (pointer, value) in [
        ("/collections/0/kinds/0", json!("Unknown")),
        ("/collections/1/name", json!("assets")),
        ("/kinds/1/fields/count/type", json!("boolean")),
        ("/collections/0/columns/0", json!("absent")),
        ("/collections/0/where/equals", json!(true)),
        ("/collections/0/cards/Service/discriminator", json!("count")),
        (
            "/collections/0/cards/Service/variants/released/0",
            json!("missing"),
        ),
    ] {
        let mut broken = original.clone();
        *broken.pointer_mut(pointer).unwrap() = value;
        assert!(
            !validate_manifest(&broken, "portal.yaml").1.is_empty(),
            "{pointer}"
        );
    }
}

#[test]
fn trait_memberships_are_explicit_and_fields_stay_within_the_contract() {
    let mut doc = portal();
    doc["traits"] = json!([{"name":"Published","fields":{"stage":{"type":"string"}}}]);
    for k in doc["kinds"].as_array_mut().unwrap() {
        k["implements"] = json!(["Published"]);
    }
    doc["collections"][0] = json!({"name":"published","trait":"Published","columns":["stage"]});
    let (m, errors) = validate_manifest(&doc, "catalog.yaml");
    assert!(errors.is_empty(), "{errors:?}");
    let m = m.unwrap();
    assert_eq!(
        m.collections[0].member_kinds(&m),
        vec!["Service", "Library"]
    );
    let mut outside = doc.clone();
    outside["collections"][0]["columns"] = json!(["count"]);
    assert!(!validate_manifest(&outside, "bad.yaml").1.is_empty());
    let mut ambiguous = doc.clone();
    ambiguous["collections"][0]["kinds"] = json!(["Library"]);
    assert!(!validate_manifest(&ambiguous, "bad.yaml").1.is_empty());
    for k in doc["kinds"].as_array_mut().unwrap() {
        k.as_object_mut().unwrap().remove("implements");
    }
    assert!(
        validate_manifest(&doc, "bad.yaml")
            .1
            .iter()
            .any(|e| e.code == "trait.no-implementers")
    );
}

#[test]
fn predicates_are_typed_for_each_member_and_require_declared_enum_choices() {
    for (ty, value, invalid) in [
        (json!({"type":"integer"}), json!(42), json!(0.25)),
        (json!({"type":"number"}), json!(0.25), json!(false)),
        (
            json!({"type":"ref","to":"Library"}),
            json!("library:client"),
            json!(0),
        ),
        (json!({"type":"boolean"}), json!(true), json!("true")),
        (
            json!({"type":"enum","values":["alpha","stable"]}),
            json!("stable"),
            json!("unknown"),
        ),
    ] {
        let mut doc = portal();
        for kind in doc["kinds"].as_array_mut().unwrap() {
            kind["fields"]["filter"] = ty.clone();
        }
        doc["collections"][0]["where"] = json!({"field":"filter","equals":value});
        let (_, errors) = validate_manifest(&doc, "catalog.yaml");
        assert!(errors.is_empty(), "{errors:#?}");

        doc["collections"][0]["where"]["equals"] = invalid;
        let (_, errors) = validate_manifest(&doc, "catalog.yaml");
        assert_eq!(errors.len(), 2, "{errors:#?}");
        assert!(
            errors
                .iter()
                .all(|e| e.path == "/collections/0/where" && e.code == "xref.collection")
        );
    }
}

#[test]
fn a_collection_rejects_unknown_traits_and_cards_outside_its_member_kinds() {
    let mut doc = portal();
    doc["collections"][1] = json!({"name":"missing","trait":"Unknown"});
    doc["collections"][0]["kinds"] = json!(["Library"]);
    let (_, errors) = validate_manifest(&doc, "catalog.yaml");
    assert!(
        errors
            .iter()
            .any(|e| e.code == "xref.trait" && e.path == "/collections/1/trait")
    );
    assert!(
        errors
            .iter()
            .any(|e| e.path == "/collections/0/cards/Service"
                && e.message.contains("outside this collection"))
    );
}

#[test]
fn card_facts_and_shared_columns_do_not_silently_accept_object_fields() {
    let mut doc = portal();
    doc["kinds"][0]["fields"]["stage"] = json!({"type":"enum","values":["draft","released"]});
    doc["kinds"][1]["fields"]["stage"] = doc["kinds"][0]["fields"]["stage"].clone();
    doc["kinds"][0]["fields"]["stats"] = json!({"type":"object"});
    doc["kinds"][1]["fields"]["stats"] = json!({"type":"object"});
    doc["collections"][0]["cards"]["Service"]["variants"] = json!({"pending":["stats"]});
    doc["collections"][0]["columns"] = json!(["stats"]);
    doc["collections"][0]["where"] = json!({"field":"stats","equals":true});
    let (_, errors) = validate_manifest(&doc, "catalog.yaml");
    for detail in [
        "unknown stage variant pending",
        "requires a scalar field Service.stats",
        "stats must have one common scalar type",
        "value true does not match Library.stats",
    ] {
        assert!(
            errors.iter().any(|e| e.message.contains(detail)),
            "{detail}: {errors:#?}"
        );
    }
}
