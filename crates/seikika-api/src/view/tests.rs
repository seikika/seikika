use super::*;
use seikika_derive::{Entity, Score};

fn manifest(policies: Value) -> Manifest {
    serde_json::from_value(json!({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "p", "owner": "group:operators", "seikika": "0.2"},
        "policies": policies,
        "kinds": [
            {"name": "Repository", "title": "Repository", "owner": "group:platform", "identityFrom": ["c"],
             "sources": {"default": ["c"]}, "fields": {"path": {"type": "string"}},
             "display": {"facts": [{"field": "path", "label": "Path"}]}},
            {"name": "Team", "identityFrom": ["c"], "sources": {"default": ["c"]}, "fields": {}}
        ],
        "scorecards": [{"name": "health", "kind": "Repository", "owner": "group:platform",
            "levels": ["bronze", "silver"],
            "rules": [{"name": "readme", "level": "bronze", "check": "true", "fix": "Add a README."},
                      {"name": "ci", "level": "silver", "check": "true", "fix": "Add CI."}]}],
    }))
    .unwrap()
}

fn fields(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

#[test]
fn owner_prefers_ownership_then_kind_then_portal() {
    let m = manifest(json!({}));
    let repo = m.kinds.iter().find(|k| k.name == "Repository");
    let team = m.kinds.iter().find(|k| k.name == "Team");
    let claimed = fields(json!({"ownership": {"owner": "group:payments", "status": "verified"}}));
    assert_eq!(
        owner(&m, repo, &claimed),
        json!({"owner": "group:payments", "status": "verified", "source": "ownership"})
    );
    // A free-form `owner` field (a GitHub Action's publisher) is not the entity's owner.
    let action = fields(json!({"owner": "Swatinem"}));
    assert_eq!(
        owner(&m, repo, &action),
        json!({"owner": "group:platform", "source": "kind"})
    );
    assert_eq!(
        owner(&m, team, &action),
        json!({"owner": "group:operators", "source": "portal"})
    );
    // One that holds a group or user id is, as in a catalog imported from Backstage.
    let imported = fields(json!({"owner": "group:default/payments"}));
    assert_eq!(
        owner(&m, repo, &imported),
        json!({"owner": "group:default/payments", "source": "owner"})
    );
    let blank = fields(json!({"owner": "group:"}));
    assert_eq!(owner(&m, repo, &blank)["source"], "kind");
    let unseen = fields(json!({"owner": {"redacted": true, "requires": "admin"}}));
    let unseen = owner(&m, repo, &unseen);
    assert_eq!(unseen["source"], "owner");
    assert!(unseen.get("owner").is_none());
    let hidden = fields(json!({"ownership": {"redacted": true, "requires": "admin"}}));
    assert_eq!(owner(&m, repo, &hidden)["source"], "ownership");
    assert!(owner(&m, repo, &hidden).get("owner").is_none());
}

#[test]
fn location_uses_fields_then_the_repository_policy() {
    let none = manifest(json!({}));
    let m =
        manifest(json!({"repository": {"url": "https://github.com/acme/app/", "branch": "main"}}));
    let at_path = fields(json!({"path": "./crates/core"}));
    assert_eq!(location(&none, &at_path), None);
    assert_eq!(
        location(&m, &at_path).unwrap(),
        json!({"url": "https://github.com/acme/app/blob/main/crates/core", "repository": "https://github.com/acme/app/",
               "path": "./crates/core", "from": "policy"})
    );
    let own = fields(json!({"sourceUrl": "https://gitlab.example/x", "path": "a"}));
    assert_eq!(location(&m, &own).unwrap()["from"], "sourceUrl");
    let repo = fields(
        json!({"repositoryUrl": "https://github.com/acme/lib", "branch": "dev", "path": "src"}),
    );
    assert_eq!(
        location(&m, &repo).unwrap()["url"],
        "https://github.com/acme/lib/blob/dev/src"
    );
    // Never a script link.
    let bad = fields(json!({"sourceUrl": "javascript:alert(1)"}));
    assert_eq!(location(&none, &bad), None);
}

#[test]
fn report_views_carry_owner_location_and_next_steps() {
    let m =
        manifest(json!({"repository": {"url": "https://github.com/acme/app", "branch": "main"}}));
    let mut d = Derived::default();
    d.entities.insert(
        "repository:app".into(),
        Entity {
            kind: "Repository".into(),
            fields: fields(json!({"path": "app"})),
            provenance: BTreeMap::new(),
            inbound: BTreeMap::new(),
            records: Vec::new(),
        },
    );
    let rules = [
        ("readme".to_owned(), "pass".to_owned()),
        ("ci".to_owned(), "fail".to_owned()),
    ];
    d.scores.entry("health".into()).or_default().insert(
        "repository:app".into(),
        Score {
            scope_unknown: false,
            failed: Default::default(),
            level: "bronze".into(),
            rules: Some(rules.into_iter().collect()),
            evidence: BTreeMap::new(),
            measures: BTreeMap::new(),
            values: BTreeMap::new(),
        },
    );
    let views = report_views(&m, &d);
    assert_eq!(
        views["repository:app"],
        json!({
            "owner": {"owner": "group:platform", "source": "kind"},
            "location": {"url": "https://github.com/acme/app/blob/main/app", "from": "policy"},
            "next": {"health": {"state": "blocked", "level": "silver", "rules": ["ci"]}}
        })
    );
}

#[test]
fn entity_view_uses_the_shaped_scores() {
    let m = manifest(json!({}));
    let entity = json!({"id": "repository:app", "kind": "Repository", "fields": {"name": "app", "path": "app"}});
    let scores = fields(json!({"health": {"level": "none", "rules": {
        "readme": {"outcome": "fail", "fix": "Add a README."}, "ci": {"outcome": "fail", "fix": "Add CI."}}}}));
    let v = entity_view(&m, &entity, &scores, json!({"in": [], "out": []}));
    assert_eq!(v["apiVersion"], API_VERSION);
    assert_eq!(v["page"]["sections"][0]["id"], "what");
    assert_eq!(v["name"], "app");
    assert_eq!(
        v["facts"],
        json!([{"field": "path", "label": "Path", "unit": null, "value": "app"}])
    );
    let st = &v["standings"][0];
    assert_eq!(
        st["next"],
        json!({"state": "blocked", "level": "bronze", "rules": ["readme"]})
    );
    assert_eq!(st["rules"][1]["fix"], "Add a README.");
    let md = markdown(&v);
    assert!(md.contains("next bronze needs readme"), "{md}");
    assert!(md.contains("readme (fail): Add a README."), "{md}");
    // A caller who may not see the level gets no next step.
    let hidden = fields(json!({"health": {"level": {"redacted": true}}}));
    let v = entity_view(&m, &entity, &hidden, json!({}));
    assert!(v["standings"][0].get("next").is_none());
    // Hidden rules stay one marker. They don't turn into rules named after its members.
    let marker = json!({"redacted": true, "requires": "owner", "visible_to": "owners"});
    let hidden = fields(json!({"health": {"level": "bronze", "rules": marker}}));
    let v = entity_view(&m, &entity, &hidden, json!({}));
    assert_eq!(v["standings"][0]["rules"], marker);
}

#[test]
fn views_match_the_published_schema() {
    use seikika_model::schema;
    let m =
        manifest(json!({"repository": {"url": "https://github.com/acme/app", "branch": "main"}}));
    let entity = json!({"id": "repository:app", "kind": "Repository", "fields": {"path": "app",
        "ownership": {"owner": "group:a", "status": "verified"}}});
    let scores = fields(json!({"health": {"level": "bronze", "rules": {
        "readme": {"outcome": "pass", "fix": null}, "ci": {"outcome": "unknown", "fix": "Add CI."}}}}));
    let v = entity_view(&m, &entity, &scores, json!({"in": [], "out": []}));
    assert_eq!(
        schema::errors(schema::entity_view(), &v),
        Vec::<(String, String)>::new(),
        "{v}"
    );
    let facts = json!({"owner": v["owner"], "location": v["location"], "next": {"health": v["standings"][0]["next"]}});
    assert!(schema::entity_view_facts().is_valid(&facts), "{facts}");
    // A near miss: an unknown next state is rejected.
    let bad = json!({"owner": v["owner"], "next": {"health": {"state": "maybe"}}});
    assert!(!schema::entity_view_facts().is_valid(&bad));
}

#[test]
fn an_extension_block_reads_as_its_text_param() {
    let v = json!({"name": "renovate", "kind": {"title": "GitHub App"}, "id": "githubapp:renovate",
        "owner": {"owner": "group:a", "source": "kind"},
        "page": {"sections": [{"id": "permissions", "question": "What may it touch?",
            "blocks": [{"example/permission-list": {}}, {"example/chart": {}}]}]},
        "blocks": {"permissions/0": {"params": {"text": "renovate asks for these permissions."}}}});
    let md = markdown(&v);
    assert!(
        md.contains("## What may it touch?\n\nrenovate asks for these permissions."),
        "{md}"
    );
    // Without a text param an agent still learns the block is there.
    assert!(
        md.contains("_example/chart: shown on the page, with no text form_"),
        "{md}"
    );
}

/// A kind with no `display` and a scorecard whose rules read several kinds of field.
fn undisplayed() -> Manifest {
    serde_json::from_value(json!({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "p", "owner": "group:operators", "seikika": "0.2"},
        "kinds": [{"name": "Lib", "identityFrom": ["c"], "sources": {"default": ["c"]}, "fields": {
            "name": {"type": "string"}, "notes": {"type": "string"},
            "status": {"type": "string", "values": ["active", "retired"]},
            "lines": {"type": "integer"}, "tests": {"type": "list", "items": "string"},
            "shape": {"type": "object"}, "budget": {"type": "integer", "facet": "owner"},
            "covered": {"type": "boolean"}, "warnings": {"type": "integer"}, "mentions": {"type": "ref", "to": "Lib"}}}],
        "scorecards": [{"name": "health", "kind": "Lib", "owner": "group:operators", "levels": ["bronze", "silver", "gold"],
            "rules": [
                {"name": "small", "level": "gold", "check": "entity.warnings == 0"},
                {"name": "tested", "level": "silver", "check": "entity.covered && size(entity.tests) > 0",
                 "measure": "entity.lines"},
                {"name": "named", "level": "bronze",
                 "check": "entity.name != '' && entity.notes != '' && entity.status == 'active' && has(entity.shape.x) && entity.budget > 0"}]}],
    }))
    .unwrap()
}

#[test]
fn a_kind_without_display_facts_features_what_its_rules_read() {
    let m = undisplayed();
    let lib = &m.kinds[0];
    // Lowest level first, a rule's measure before its check; identity, free text, objects and
    // restricted fields are left out, and four at most are featured.
    assert_eq!(
        seikika_model::page::inferred_facts(&m, lib),
        ["status", "lines", "covered", "tests"]
    );
    let mut with_facts = m.clone();
    with_facts.kinds[0].display = serde_json::from_value(json!({"facts": ["warnings"]})).unwrap();
    assert!(seikika_model::page::inferred_facts(&with_facts, &with_facts.kinds[0]).is_empty());
}

#[test]
fn an_undisplayed_kind_reads_as_text_in_words() {
    let m = undisplayed();
    let entity = json!({"id": "lib:a", "kind": "Lib", "fields": {"name": "a", "status": "active",
        "lines": 120, "covered": true}});
    let mut v = entity_view(
        &m,
        &entity,
        &Map::new(),
        json!({
        "in": [{"relation": "dependsOnLib", "from": "lib:b"}],
        "out": [{"relation": "mentionsCommand", "to": "command:x"}]}),
    );
    v["blocks"] = json!({});
    let md = markdown(&v);
    assert!(md.contains("- Lines: 120"), "{md}");
    // A featured fact the entity has no value for is named once, not printed as null.
    assert!(md.contains("Not recorded in this snapshot: Tests."), "{md}");
    assert!(
        md.contains("- Mentions command (`mentionsCommand`) (1): `command:x`"),
        "{md}"
    );
    assert!(
        md.contains("- Depends on lib, inbound (`dependsOnLib`) (1): `lib:b`"),
        "{md}"
    );
    // Nothing says where it lives, so the page leaves the question out.
    assert!(!md.contains("Where does it live"), "{md}");
    assert!(!md.contains("No source reports"), "{md}");
}

#[test]
fn names_read_as_words_by_the_same_rule_as_the_ui() {
    use super::markdown::words;
    for (name, said) in [
        ("testsPerKloc", "Tests per kloc"),
        ("ci.coverage", "Ci coverage"),
        ("HTTPServer", "Http server"),
        ("deploys_per-week", "Deploys per week"),
        ("p95Latency", "P95 latency"),
        ("a..b", "A b"),
    ] {
        assert_eq!(words(name), said, "{name}");
    }
}
