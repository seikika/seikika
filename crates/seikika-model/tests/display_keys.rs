//! The light display keys (entity-pages.md §4, tier 1): each has a valid fixture here and an
//! invalid one in `tests/failing/display-*.yaml`, and each lands where `page::resolve` says.

use seikika_model::manifest::Manifest;
use seikika_model::page;
use serde_json::{Value, json};
use std::path::PathBuf;

fn base() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/failing/_base.yaml");
    serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The base portal with a self-relation on Service, so both sides of a relation can be labelled.
fn with_display(display: Value) -> Value {
    let mut doc = base();
    doc["kinds"][0]["relations"] = json!({"partOf": {"to": "Service"}});
    doc["kinds"][0]["display"] = display;
    doc
}

fn errors(doc: &Value) -> Vec<String> {
    let (_, errors) = seikika_model::validate_manifest(doc, "display.yaml");
    errors
        .iter()
        .map(|d| format!("{} {}: {}", d.code, d.path, d.message))
        .collect()
}

const VALID: &[(&str, &str)] = &[
    ("template", r#"{"template": "guide"}"#),
    (
        "about",
        r#"{"about": {"text": "A deployable service.", "link": "https://example.com/services"}}"#,
    ),
    (
        "relations",
        r#"{"relations": {"partOf": "Part of", "^partOf": "Parts"}}"#,
    ),
    (
        "through",
        r#"{"through": [{"path": ["^partOf", "^partOf"], "label": "Parts of parts", "direction": "in"}]}"#,
    ),
    ("relations hidden", r#"{"relations": {"^partOf": false}}"#),
    (
        "questions",
        r#"{"questions": {"what": "What does this service do?"}}"#,
    ),
    ("hide", r#"{"hide": ["fields", "act"]}"#),
    ("template improve", r#"{"template": "improve"}"#),
    ("template map", r#"{"template": "map"}"#),
    ("page", PAGE),
];

/// A tier 2 page: a new section after `good` with a table and a note, a patched section, a removed
/// one, and the light keys on top (`hide` may name the new section's neighbours, `questions` it).
const PAGE: &str = r#"{
  "questions": {"hotspots": "Which files need work?"},
  "page": {
    "extends": "guide",
    "sections": [
      {"id": "hotspots", "after": "good", "layout": "halves", "blocks": [
        {"note": {"text": "${entity.path} has ${num(size(entity.path))} characters", "when": "has(entity.path)"}},
        {"table": {"rows": "[{'at': entity.path + ':1'}]", "filter": "row.at != ''", "sort": "row.at",
          "columns": [{"label": "File", "value": "row.at", "link": "source(row.at)"}]}}
      ]},
      {"id": "good", "question": "Where does it stand?", "blocks": [{"standings": {"compact": true}}]},
      {"id": "fields", "remove": true}
    ]
  }
}"#;

#[test]
fn each_key_has_a_valid_fixture() {
    for (name, display) in VALID {
        let doc = with_display(serde_json::from_str(display).unwrap());
        assert_eq!(errors(&doc), Vec::<String>::new(), "{name}");
    }
}

#[test]
fn a_ref_field_to_a_kind_can_be_labelled_from_its_side() {
    let mut doc = with_display(json!({"relations": {"^leadOf": "Leads"}}));
    doc["kinds"][0]["fields"]["leadOf"] = json!({"type": "ref", "to": "Service"});
    assert_eq!(errors(&doc), Vec::<String>::new());
    doc["kinds"][0]["fields"]["leadOf"] = json!({"type": "string"});
    assert!(
        errors(&doc)
            .iter()
            .any(|e| e.contains("no kind relates to it as leadOf")),
        "a plain field links nothing: {:?}",
        errors(&doc)
    );
}

#[test]
fn each_key_has_an_invalid_fixture() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/failing");
    for key in [
        "template",
        "about",
        "relations",
        "through",
        "questions",
        "hide",
    ] {
        let found = std::fs::read_dir(&dir).unwrap().any(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(&format!("display-{key}-"))
        });
        assert!(found, "no tests/failing/display-{key}-*.yaml");
    }
}

fn kind(display: Value) -> seikika_model::manifest::Kind {
    let m: Manifest = serde_json::from_value(with_display(display)).unwrap();
    m.kinds.into_iter().next().unwrap()
}

#[test]
fn resolve_applies_each_key_where_its_block_reads_it() {
    let r = page::resolve(&kind(json!({
        "about": {"text": "A deployable service."},
        "relations": {"^partOf": "Parts"},
        "questions": {"what": "What does this service do?"},
        "hide": ["fields"],
    })));
    let ids: Vec<&str> = r.page["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert!(!ids.contains(&"fields"), "{ids:?}");
    assert_eq!(r.hidden, vec![("fields".to_owned(), "hide/0".to_owned())]);
    assert_eq!(r.page["template"], "guide");
    assert_eq!(
        r.page["sections"][0]["question"],
        "What does this service do?"
    );
    assert_eq!(
        r.page["sections"][0]["blocks"][0]["about"]["text"],
        "A deployable service."
    );
    let relate = ids.iter().position(|id| *id == "relate").unwrap();
    assert_eq!(
        r.page["sections"][relate]["blocks"][0]["relations"]["labels"]["^partOf"],
        "Parts"
    );
    assert_eq!(r.set_by["/sections/0/question"], "questions/what");
    assert_eq!(r.set_by["/sections/0/blocks/0/about"], "about");
    assert_eq!(
        r.set_by[&format!("/sections/{relate}/blocks/0/relations")],
        "relations"
    );
    assert!(
        !r.set_by.contains_key("/template"),
        "the template is the default"
    );
    assert_eq!(
        seikika_model::schema::errors(seikika_model::schema::page_spec(), &r.page),
        Vec::<(String, String)>::new()
    );
}

#[test]
fn a_kind_without_page_keys_gets_the_default_template() {
    let r = page::resolve(&kind(json!({"facts": ["path"]})));
    let guide = &page::templates()[page::DEFAULT_TEMPLATE];
    assert_eq!(r.page["sections"], guide["sections"]);
    assert!(r.set_by.is_empty() && r.hidden.is_empty());
}

#[test]
fn a_page_patches_sections_by_id_and_marks_each_change() {
    let r = page::resolve(&kind(serde_json::from_str(PAGE).unwrap()));
    let ids: Vec<&str> = r.page["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "what", "good", "hotspots", "better", "relate", "code", "act"
        ]
    );
    assert_eq!(r.page["sections"][1]["question"], "Where does it stand?");
    assert_eq!(
        r.page["sections"][1]["blocks"][0]["standings"]["compact"],
        true
    );
    let hotspots = &r.page["sections"][2];
    assert_eq!(hotspots["question"], "Which files need work?");
    assert!(
        hotspots.get("after").is_none(),
        "placement keys are not part of the page"
    );
    assert_eq!(r.set_by["/template"], "page/extends");
    assert_eq!(r.set_by["/sections/1/question"], "page/sections/1/question");
    assert_eq!(r.set_by["/sections/2"], "page/sections/0");
    assert_eq!(r.set_by["/sections/2/question"], "questions/hotspots");
    assert_eq!(
        r.hidden,
        vec![("fields".to_owned(), "page/sections/2/remove".to_owned())]
    );
    assert_eq!(
        seikika_model::schema::errors(seikika_model::schema::page_spec(), &r.page),
        Vec::<(String, String)>::new()
    );
    let dynamic: Vec<String> = page::dynamic_blocks(&r.page)
        .into_iter()
        .map(|(k, ..)| k)
        .collect();
    assert_eq!(dynamic, ["hotspots/0", "hotspots/1"]);
}

#[test]
fn explicit_block_parameters_win_over_light_keys() {
    let r = page::resolve(&kind(json!({
        "about": {"text": "From the light key."},
        "page": {"sections": [{"id": "what", "blocks": [{"about": {"text": "From the page."}}]}]},
    })));
    assert_eq!(
        r.page["sections"][0]["blocks"][0]["about"]["text"],
        "From the page."
    );
}

#[test]
fn text_splits_into_literals_and_expressions() {
    assert_eq!(
        page::split("a ${x} b ${ {'k': '}'}['k'] }"),
        vec![Ok("a "), Err("x"), Ok(" b "), Err("{'k': '}'}['k']")]
    );
    assert_eq!(page::split("no braces"), vec![Ok("no braces")]);
    assert_eq!(page::split("open ${x"), vec![Ok("open ${x")]);
}

/// A package can define the kind, so its file is not the operator's to edit.
#[test]
fn a_portal_places_sections_on_the_page_of_a_kind_it_did_not_define() {
    let mut doc = with_display(json!({"page": {"sections": [
        {"id": "theirs", "question": "What did the package add?", "blocks": [{"note": {"text": "Hi"}}]},
    ]}}));
    doc["display"] = json!({"pages": {"Service": {"sections": [
        {"id": "feedback", "after": "theirs", "question": "What do people say?",
         "blocks": [{"acme/feedback": {}}]},
        {"id": "theirs", "question": "What else?"},
        {"id": "fields", "remove": true},
    ]}}});
    assert_eq!(errors(&doc), Vec::<String>::new());
    let m: Manifest = serde_json::from_value(doc.clone()).unwrap();
    let r = page::resolve(&m.kinds[0]);
    let sections = r.page["sections"].as_array().unwrap();
    let at = |id: &str| sections.iter().position(|s| s["id"] == id);
    assert_eq!(at("feedback"), at("theirs").map(|i| i + 1));
    assert_eq!(sections[at("theirs").unwrap()]["question"], "What else?");
    assert_eq!(at("fields"), None);
    // A manifest that was read and written again does not place them twice.
    let again: Manifest = serde_json::from_value(serde_json::to_value(&m).unwrap()).unwrap();
    assert_eq!(page::resolve(&again.kinds[0]).page, r.page);

    doc["display"]["pages"]["Service"]["sections"][0]["after"] = json!("nowhere");
    let found = errors(&doc);
    assert!(
        found.len() == 1
            && found[0].starts_with("xref.display /display/pages/Service/sections/0/after"),
        "the message points at what the operator wrote: {found:?}"
    );
}

#[test]
fn a_portal_chooses_the_template_of_a_kind_without_a_page() {
    let mut doc = base();
    doc["kinds"][0].as_object_mut().unwrap().remove("display");
    let page = json!({"extends": "guide", "sections": [
        {"id": "feedback", "question": "What do people say?", "blocks": [{"acme/feedback": {}}]},
    ]});
    doc["display"] = json!({"pages": {"Service": page.clone()}});
    assert_eq!(errors(&doc), Vec::<String>::new());
    let m: Manifest = serde_json::from_value(doc.clone()).unwrap();
    let mut own = m.clone();
    own.kinds[0].display = serde_json::from_value(json!({"page": page.clone()})).unwrap();
    assert_eq!(
        page::resolve(&m.kinds[0]).page["sections"],
        page::resolve(&own.kinds[0]).page["sections"]
    );

    doc["display"]["pages"] = json!({"Nothing": page});
    let found = errors(&doc);
    assert!(
        found.len() == 1 && found[0].starts_with("xref.display /display/pages/Nothing"),
        "{found:?}"
    );
}
