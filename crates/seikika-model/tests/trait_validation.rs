//! Shared field contracts must be valid on every kind before a scorecard uses them.

use seikika_model::{Manifest, validate_manifest};
use serde_json::{Value, json};

fn portal() -> Value {
    let fields = json!({
        "path":{"type":"string"},
        "duration":{"type":"number","unit":"ms"},
        "phase":{"type":"enum","values":["alpha","stable"]},
        "inputs":{"type":"list","items":"string"},
        "repository":{"type":"ref","to":"Repository"}
    });
    let kind = |name: &str| {
        json!({
            "name":name,"identityFrom":["native"],"sources":{"default":["native"]},
            "implements":["SourceLocated"],"fields":fields
        })
    };
    json!({
        "apiVersion":"seikika.com/v1alpha1","portal":{"name":"demo","owner":"group:platform","seikika":"0.10"},
        "traits":[{"name":"SourceLocated","fields":fields}],
        "kinds":[
            kind("Service"),kind("Library"),
            {"name":"Repository","identityFrom":["native"],"sources":{"default":["native"]},"fields":{}}
        ],
        "scorecards":[{"name":"source-link","trait":"SourceLocated","owner":"group:platform","levels":["bronze"],
            "rules":[{"name":"path-set","level":"bronze","check":"entity.path != ''"}]}]
    })
}

fn valid(doc: &Value) -> Manifest {
    let (manifest, errors) = validate_manifest(doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    manifest.unwrap()
}

fn issue(doc: &Value, code: &str, path: &str, detail: &str) {
    let (_, errors) = validate_manifest(doc, "seikika.yaml");
    assert!(
        errors.iter().any(|error| error.code == code
            && error.path == path
            && error.message.contains(detail)),
        "expected {code} at {path} containing {detail:?}, got {errors:#?}"
    );
}

#[test]
fn trait_name_implementers_and_rubric_scope_must_be_unambiguous() {
    let mut doc = portal();
    doc["traits"][0]["name"] = json!("Service");
    issue(&doc, "trait.name", "/traits/0/name", "concrete kind");
    issue(
        &doc,
        "xref.trait",
        "/kinds/0/implements/0",
        "unknown trait SourceLocated",
    );
    issue(
        &doc,
        "xref.trait",
        "/scorecards/0/trait",
        "unknown trait SourceLocated",
    );

    let mut doc = portal();
    for kind in doc["kinds"].as_array_mut().unwrap() {
        kind.as_object_mut().unwrap().remove("implements");
    }
    issue(
        &doc,
        "trait.no-implementers",
        "/scorecards/0/trait",
        "SourceLocated",
    );

    let mut doc = portal();
    doc["traits"][0]["fields"]["repository"]["to"] = json!("Unknown");
    issue(
        &doc,
        "xref.kind",
        "/traits/0/fields/repository/to",
        "Unknown",
    );

    let mut doc = portal();
    doc["scorecards"][0]["guidance"] = json!({
        "id":"source/check","description":"Check shared source paths.",
        "procedure":"Confirm the path exists.","rubric":"maintained"
    });
    issue(
        &doc,
        "xref.guidance.rubric",
        "/scorecards/0/guidance/rubric",
        "kind-specific",
    );
}

#[test]
fn a_trait_implementation_matches_schema_signatures_and_can_reorder_choices() {
    let mut doc = portal();
    doc["kinds"][1]["fields"]["phase"]["values"] = json!(["stable", "alpha"]);
    let m = valid(&doc);
    let score = &m.scorecards[0];
    assert_eq!(score.target_label(), "SourceLocated");
    assert!(score.targets_kind(&m.kinds[0]));
    assert!(!score.targets_kind(&m.kinds[2]));
    assert_eq!(score.facet("summary"), "public");
    assert_eq!(score.facet("details"), "owner");
    assert_eq!(
        serde_json::to_value(score).unwrap()["trait"],
        "SourceLocated"
    );

    let fields = doc["kinds"][1]["fields"].as_object_mut().unwrap();
    fields.remove("path");
    fields.get_mut("phase").unwrap()["values"] = json!(["stable", "retired"]);
    fields.get_mut("duration").unwrap()["unit"] = json!("s");
    fields.get_mut("repository").unwrap()["to"] = json!("Service");
    fields.get_mut("inputs").unwrap()["items"] = json!("integer");
    issue(
        &doc,
        "trait.field",
        "/kinds/1/implements/0",
        "declared field path",
    );
    for (name, detail) in [
        ("phase", "choices"),
        ("duration", "number in ms"),
        ("repository", "ref to Repository"),
        ("inputs", "list of string"),
    ] {
        issue(
            &doc,
            "trait.type",
            &format!("/kinds/1/fields/{name}"),
            detail,
        );
    }
}

#[test]
fn a_shared_rule_uses_contract_fields_and_the_most_restricted_implementation() {
    let mut doc = portal();
    doc["kinds"][1]["fields"]["path"]["facet"] = json!("operator");
    issue(
        &doc,
        "trait.facet",
        "/scorecards/0/rules/0/check",
        "Library.path",
    );

    doc["scorecards"][0]["rules"][0]["check"] = json!("entity.id != ''");
    doc["scorecards"][0]["rules"][0]["evidence"] = json!("entity");
    issue(
        &doc,
        "trait.facet",
        "/scorecards/0/rules/0/evidence",
        "facets.details",
    );
    doc["scorecards"][0]["facets"] = json!({"details":"operator"});
    valid(&doc);

    doc["kinds"][0]["fields"]["extra"] = json!({"type":"string"});
    doc["scorecards"][0]["rules"][0]["check"] = json!("has(entity.extra)");
    issue(
        &doc,
        "cel.field",
        "/scorecards/0/rules/0/check",
        "trait SourceLocated declares no field extra",
    );

    doc["scorecards"][0]["rules"][0]["check"] = json!("cards.size() > 0");
    issue(
        &doc,
        "trait.facet",
        "/scorecards/0/rules/0/check",
        "cross-entity score summaries",
    );
    doc["scorecards"][0]["facets"] = json!({"summary":"operator","details":"operator"});
    valid(&doc);
}

#[test]
fn privacy_of_computed_and_authority_observations_follows_their_sources() {
    let mut doc = portal();
    doc["kindExtensions"] = json!([{"kind":"Library","namespace":"ci","fields":{
        "secret":{"type":"string","facet":"owner"}
    }}]);
    doc["kinds"][1]["fields"]["path"]["computed"] = json!("entity.ci.secret");
    issue(
        &doc,
        "trait.facet",
        "/scorecards/0/rules/0/check",
        "requires owner access",
    );

    doc["kinds"][1]["fields"]["claim"] = json!({"type":"string","facet":"operator"});
    doc["kinds"][1]["fields"]["rules"] = json!({"type":"string"});
    doc["kinds"][1]["fields"]["authorityResult"] = json!({"type":"object", "authority":{
        "type":"codeowners","claim":"claim","rules":"rules","path":"library/src"
    }});
    doc["kinds"][1]["fields"]["path"]["computed"] = json!("entity.authorityResult.owner");
    issue(
        &doc,
        "trait.facet",
        "/scorecards/0/rules/0/check",
        "requires operator access",
    );

    doc["kinds"][1]["fields"]["path"]["computed"] = json!("string(inbound.size())");
    issue(
        &doc,
        "trait.facet",
        "/scorecards/0/rules/0/check",
        "requires operator access",
    );
    doc["scorecards"][0]["facets"] = json!({"summary":"operator","details":"operator"});
    valid(&doc);
}

#[test]
fn a_trait_scorecard_can_trigger_the_language_inventory_requirement() {
    let mut doc = portal();
    doc["kinds"][0]["name"] = json!("Language");
    doc["scorecards"][0]["ratchet"] = json!({"newEntitiesAtLeast":"bronze"});
    let m: Manifest = serde_json::from_value(doc.clone()).unwrap();
    assert!(m.requires_language_inventory());

    doc["scorecards"][0]["ratchet"]["advisory"] = json!(true);
    let m: Manifest = serde_json::from_value(doc).unwrap();
    assert!(!m.requires_language_inventory());
}

#[test]
fn bounded_relation_targets_round_trip_without_changing_legacy_multiplicity() {
    let mut doc = portal();
    doc["kinds"][0]["relations"] = json!({
        "legacy":{"to":"Repository","many":true},
        "assignment":{"to":["Repository","Library"],"many":true,
            "cardinality":{"incoming":"1..1","outgoing":"0..1"}},
        "dependencies":{"to":["Service","Repository"],"cardinality":{"outgoing":"1..*"}}
    });
    doc["kinds"][1]["display"] = json!({"relations":{"^assignment":"used by"}});
    let m = valid(&doc);
    let relations = &m.kinds[0].relations;
    assert!(relations["legacy"].is_many());
    assert!(relations["dependencies"].is_many());
    let assignment = &relations["assignment"];
    assert!(!assignment.is_many());
    assert!(assignment.to.contains("Library"));
    assert!(!assignment.to.contains("Service"));
    assert_eq!(assignment.to.label(), "Repository or Library");
    let bounds = assignment.cardinality.as_ref().unwrap();
    assert!(bounds.incoming.unwrap().required());
    assert!(bounds.incoming.unwrap().at_most_one());
    assert!(!bounds.outgoing.unwrap().required());
    assert!(
        relations["dependencies"]
            .cardinality
            .as_ref()
            .unwrap()
            .outgoing
            .unwrap()
            .required()
    );
    assert_eq!(
        serde_json::to_value(&relations["legacy"]).unwrap()["to"],
        "Repository"
    );
    assert_eq!(
        serde_json::to_value(assignment).unwrap()["to"],
        json!(["Repository", "Library"])
    );

    doc["kinds"][0]["relations"]["assignment"]["to"][0] = json!("Unknown");
    issue(
        &doc,
        "xref.kind",
        "/kinds/0/relations/assignment",
        "Unknown",
    );
}

#[test]
fn independent_inventory_has_one_resolved_target_and_no_observer_cycle() {
    let mut doc = portal();
    let path = "/portal/expectedInventories/source-link";
    doc["portal"]["expectedInventories"] = json!({"source-link":""});
    issue(&doc, "schema", path, "");
    doc["portal"]["expectedInventories"] = json!({"typo":"ids.json"});
    issue(
        &doc,
        "xref.inventory",
        "/portal/expectedInventories/typo",
        "unknown scorecard",
    );
    doc["portal"]["expectedInventories"] = json!({"source-link":"ids.json"});
    doc["scorecards"][0]["rules"][0]["check"] = json!("entity.path != 'executionGaps'");
    assert_eq!(
        valid(&doc).portal.expected_inventories["source-link"],
        "ids.json"
    );
    doc["scorecards"][0]["expectedInventory"] = json!("other.json");
    issue(&doc, "xref.inventory", path, "already declares");
    doc["portal"]["expectedInventories"] = json!({});
    doc["scorecards"][0]["rules"][0]["evidence"] = json!("executionGaps");
    issue(&doc, "xref.inventory", "/scorecards/0", "cannot observe");
    issue(
        &doc,
        "trait.facet",
        "/scorecards/0/rules/0/evidence",
        "execution coverage",
    );
}

/// A group that `authz.readers` names for a shared score must be one that reads what it is made of.
#[test]
fn a_shared_score_opens_only_to_groups_that_read_its_inputs() {
    let mut doc = portal();
    doc["kinds"][1]["fields"]["path"]["facet"] = json!("operator");
    doc["scorecards"][0]["facets"] = json!({"summary":"operator","details":"operator"});
    let grant = |fields: Value| {
        json!({"model":"m.fga","tuples":[],"readers":[
            {"groups":["group:oncall"],"fields":fields,
             "scorecards":{"source-link":["summary","details"]}}]})
    };
    doc["authz"] = grant(json!({"Library":["path"]}));
    valid(&doc);

    doc["kinds"][1]["fields"]["phase"]["facet"] = json!("operator");
    doc["authz"] = grant(json!({"Library":["phase"]}));
    issue(
        &doc,
        "trait.facet",
        "/scorecards/0/rules/0/check",
        "reads Library.path, which a group that authz.readers names for its summary may not read",
    );

    // Two kinds restrict the field differently. Only a group that reads both reads the score.
    doc["kinds"][0]["fields"]["path"]["facet"] = json!("contact");
    doc["authz"] = grant(json!({"Service":["path"],"Library":["path"]}));
    let readers = doc["authz"]["readers"].as_array_mut().unwrap();
    readers.push(json!({"groups":["group:audit"],"fields":{"Library":["path"]}}));
    valid(&doc);
    doc["authz"]["readers"][1]["scorecards"] = json!({"source-link":["summary","details"]});
    issue(
        &doc,
        "trait.facet",
        "/scorecards/0/rules/0/check",
        "authz.readers names for its details may not read",
    );
}

#[test]
fn readers_are_named_for_restricted_parts_that_exist() {
    let named = |readers: Value| {
        let mut doc = portal();
        doc["kinds"][0]["fields"]["path"]["facet"] = json!("contact");
        doc["scorecards"][0] = json!({"name":"tidy","kind":"Repository","owner":"group:platform",
            "levels":["bronze"],"facets":{"summary":"owner"},
            "rules":[{"name":"any","level":"bronze","check":"true"}]});
        let mut open = doc["scorecards"][0].clone();
        open["name"] = json!("open");
        open["facets"] = json!({"details":"public"});
        doc["scorecards"].as_array_mut().unwrap().push(open);
        doc["authz"] = json!({"model":"m.fga","tuples":[],"readers":[readers]});
        doc
    };
    let oncall = ["group:oncall"];
    let doc = named(json!({"groups":oncall,"fields":{"Service":["path"]},
        "scorecards":{"tidy":["summary","details"]}}));
    let manifest = valid(&doc);
    assert_eq!(manifest.kinds[0].fields["path"].readers, oncall);
    assert!(manifest.kinds[1].fields["path"].readers.is_empty());
    assert_eq!(manifest.scorecards[0].readers["details"], oncall);

    for (readers, code, path, detail) in [
        (
            json!({"groups":oncall,"fields":{"Servise":["path"]}}),
            "xref.kind",
            "/authz/readers/0/fields/Servise",
            "unknown kind",
        ),
        (
            json!({"groups":oncall,"fields":{"Service":["pathh"]}}),
            "authz.readers",
            "/authz/readers/0/fields/Service/0",
            "Service has no field pathh",
        ),
        (
            json!({"groups":oncall,"fields":{"Service":["phase"]}}),
            "authz.readers",
            "/authz/readers/0/fields/Service/0",
            "give the field a facet",
        ),
        (
            json!({"groups":oncall,"scorecards":{"neat":["details"]}}),
            "xref.scorecard",
            "/authz/readers/0/scorecards/neat",
            "unknown scorecard",
        ),
        (
            json!({"groups":oncall,"scorecards":{"open":["details"]}}),
            "authz.readers",
            "/authz/readers/0/scorecards/open/0",
            "reads the details of open; give it a facet",
        ),
        (
            json!({"groups":oncall,"scorecards":{"tidy":["details"]}}),
            "authz.readers",
            "/authz/readers/0/scorecards/tidy",
            "name summary too",
        ),
        (
            json!({"groups":["user:ada"],"fields":{"Service":["path"]}}),
            "schema",
            "/authz/readers/0/groups/0",
            "",
        ),
        (json!({"groups":oncall}), "schema", "/authz/readers/0", ""),
    ] {
        issue(&named(readers), code, path, detail);
    }
}
