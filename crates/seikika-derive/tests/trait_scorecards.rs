//! One shared obligation across two entity kinds. The workflow is deliberately unscored.
use seikika_derive::{DerivedState, FullRecompute};
use seikika_model::{Manifest, validate_manifest};
use seikika_store::{InputSnapshot, Record};
use serde_json::{Value, json};

fn portal() -> Value {
    let kind = |name: &str, record: &str| {
        json!({"name":name, "implements":["SourceLocated"], "identityFrom":["connector:inv"],
            "fields":{"path":{"type":"string"},"eligible":{"type":"boolean"},"other":{"type":"string"}},
            "sources":{"default":["connector:inv"]},
            "map":[{"from":format!("inv/{record}"),"id":"record.id","set":"record"}]})
    };
    let mut workflow = kind("Workflow", "workflow");
    workflow.as_object_mut().unwrap().remove("implements");
    json!({
        "apiVersion":"seikika.com/v1alpha1","portal":{"name":"demo","owner":"group:platform","seikika":"0.10"},
        "connectors":[{"name":"inv","package":"builtin:workspace","runtime":"in-image","records":["service","library","workflow"]}],
        "traits":[{"name":"SourceLocated","fields":{"path":{"type":"string"},"eligible":{"type":"boolean"}}}],
        "kinds":[kind("Service","service"),kind("Library","library"),workflow],
        "scorecards":[{"name":"source-link","trait":"SourceLocated","owner":"group:platform","levels":["bronze"],
            "appliesTo":"entity.eligible","rules":[{"name":"path-set","level":"bronze","check":"entity.path != ''"}]}],
        "campaigns":[{"name":"locations","owner":"group:platform","includes":[{"scorecard":"source-link","atLeast":"bronze"}]}],
        "waivers":[{"entity":"library:old","scorecard":"source-link","rule":"path-set","expires":"2099-12-31",
            "decision":"D00000000000000000000000000","reason":"Migration is tracked in the release review."}]
    })
}

fn validated(doc: &Value) -> Manifest {
    let (m, errors) = validate_manifest(doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    m.unwrap()
}

fn record(kind: &str, id: &str, eligible: bool, path: Option<&str>) -> Record {
    let mut data = json!({"id":id, "eligible":eligible});
    if let Some(path) = path {
        data["path"] = path.into();
    }
    Record {
        connector: "inv".into(),
        kind: kind.into(),
        external_id: id.into(),
        data,
        observed_at: None,
    }
}

#[test]
fn one_standard_scores_only_implementers_and_preserves_individual_evidence_and_waiver() {
    let manifest = validated(&portal());
    let mut inputs = InputSnapshot {
        records: vec![
            record("service", "service:one", true, Some("api")),
            record("library", "library:old", true, Some("")),
            record("library", "library:missing", true, None),
            record("service", "service:paused", false, None),
            record("workflow", "workflow:release", true, Some("ci.yml")),
        ],
        ..Default::default()
    };
    let result = FullRecompute.recompute(&manifest, &inputs);
    let scores = &result.scores["source-link"];
    assert_eq!(scores.len(), 4);
    assert_eq!(
        scores["service:one"].rules.as_ref().unwrap()["path-set"],
        "pass"
    );
    assert_eq!(
        scores["library:old"].rules.as_ref().unwrap()["path-set"],
        "waived"
    );
    assert_eq!(
        scores["library:missing"].rules.as_ref().unwrap()["path-set"],
        "unknown"
    );
    assert!(!scores["library:missing"].scope_unknown);
    assert_eq!(scores["service:paused"].level, "skipped");
    assert!(!scores.contains_key("workflow:release"));
    assert_eq!(result.entities["service:one"].kind, "Service");
    assert_eq!(
        result.entities["library:old"].provenance["path"],
        "connector:inv"
    );
    assert_eq!(result.campaigns["locations"].in_scope, 3);
    inputs.records.reverse();
    assert_eq!(
        FullRecompute.recompute(&manifest, &inputs).scores,
        result.scores
    );
}

#[test]
fn scorecard_target_is_exclusive_and_survives_round_trip() {
    let m = validated(&portal());
    let card = &m.scorecards[0];
    let json = serde_json::to_value(card).unwrap();
    assert_eq!(json["trait"], "SourceLocated");
    assert!(json.get("kind").is_none());
    assert_eq!(card.target_label(), "SourceLocated");

    let mut legacy = portal();
    legacy["scorecards"][0]
        .as_object_mut()
        .unwrap()
        .remove("trait");
    legacy["scorecards"][0]["kind"] = "Service".into();
    let legacy = validated(&legacy);
    assert_eq!(legacy.scorecards[0].target_label(), "Service");
    assert!(legacy.scorecards[0].targets_kind(&legacy.kinds[0]));
    assert!(!legacy.scorecards[0].targets_kind(&legacy.kinds[1]));
    assert!(
        serde_json::to_value(&legacy.scorecards[0])
            .unwrap()
            .get("trait")
            .is_none()
    );

    let mut both = portal();
    both["scorecards"][0]["kind"] = "Service".into();
    assert!(
        validate_manifest(&both, "both")
            .1
            .iter()
            .any(|e| e.code == "schema")
    );
    let mut neither = portal();
    neither["scorecards"][0]
        .as_object_mut()
        .unwrap()
        .remove("trait");
    assert!(
        validate_manifest(&neither, "neither")
            .1
            .iter()
            .any(|e| e.code == "schema")
    );
}

#[test]
fn invalid_implementation_and_out_of_contract_rule_report_the_exact_source() {
    for (pointer, value, code) in [
        ("/scorecards/0/trait", json!("Missing"), "xref.trait"),
        ("/kinds/0/implements/0", json!("Missing"), "xref.trait"),
        ("/kinds/0/fields/path/type", json!("integer"), "trait.type"),
        (
            "/scorecards/0/rules/0/check",
            json!("has(entity.other)"),
            "cel.field",
        ),
    ] {
        let mut doc = portal();
        *doc.pointer_mut(pointer).unwrap() = value;
        let errors = validate_manifest(&doc, "seikika.yaml").1;
        assert!(
            errors
                .iter()
                .any(|e| e.code == code && (pointer.starts_with(&e.path) || e.path == pointer)),
            "{pointer}: {errors:?}"
        );
    }
    let mut doc = portal();
    doc["kinds"][1]["fields"]
        .as_object_mut()
        .unwrap()
        .remove("path");
    assert!(
        validate_manifest(&doc, "fixture")
            .1
            .iter()
            .any(|e| e.code == "trait.field" && e.message.contains("Library"))
    );
}

#[test]
fn explicit_numeric_units_and_enum_choices_are_part_of_the_contract() {
    let mut doc = portal();
    let field = json!({"type":"integer","unit":"ms"});
    doc["traits"][0]["fields"]["latency"] = field.clone();
    for kind in doc["kinds"].as_array_mut().unwrap() {
        kind["fields"]["latency"] = field.clone();
    }
    let choices = json!({"type":"enum","values":["internal","public"]});
    doc["traits"][0]["fields"]["access"] = choices;
    for kind in doc["kinds"].as_array_mut().unwrap() {
        kind["fields"]["access"] = json!({"type":"enum","values":["public","internal"]});
    }
    validated(&doc);
    doc["kinds"][1]["fields"]["latency"]["unit"] = "seconds".into();
    doc["kinds"][1]["fields"]["access"]["values"] = json!(["public", "unknown"]);
    let errors = validate_manifest(&doc, "fixture").1;
    assert_eq!(
        errors.iter().filter(|e| e.code == "trait.type").count(),
        2,
        "{errors:?}"
    );
}

#[test]
fn trait_evidence_and_dynamic_checks_cannot_see_extra_concrete_fields() {
    let mut doc = portal();
    let rule = &mut doc["scorecards"][0]["rules"][0];
    rule["check"] = json!("'other' in entity");
    rule["evidence"] = json!("entity");
    let m = validated(&doc);
    let mut record = record("service", "service:api", true, Some("src"));
    record.data["other"] = json!("implementation detail");
    let inputs = InputSnapshot {
        records: vec![record],
        ..Default::default()
    };
    let result = FullRecompute.recompute(&m, &inputs);
    let score = &result.scores["source-link"]["service:api"];
    assert_eq!(score.rules.as_ref().unwrap()["path-set"], "fail");
    assert_eq!(
        score.evidence["path-set"],
        json!({"id":"service:api","path":"src","eligible":true})
    );
}

#[test]
fn shared_score_visibility_checks_every_kind_and_dynamic_field_access() {
    let mut doc = portal();
    doc["kinds"][1]["fields"]["eligible"]["facet"] = json!("operator");
    let errors = validate_manifest(&doc, "fixture").1;
    assert!(
        errors.iter().any(|error| {
            error.code == "trait.facet"
                && error.path == "/scorecards/0/appliesTo"
                && error.message.contains("Library.eligible")
        }),
        "{errors:?}"
    );

    doc["scorecards"][0]["facets"] = json!({"summary":"operator","details":"operator"});
    validated(&doc);

    let card = doc["scorecards"][0].as_object_mut().unwrap();
    card.remove("appliesTo");
    card.remove("facets");
    validated(&doc);

    doc["scorecards"][0]["rules"][0]["evidence"] = json!("entity");
    let errors = validate_manifest(&doc, "fixture").1;
    assert!(
        errors.iter().any(|error| {
            error.code == "trait.facet"
                && error.path == "/scorecards/0/rules/0/evidence"
                && error.message.contains("facets.details")
        }),
        "{errors:?}"
    );

    doc["scorecards"][0]["facets"] = json!({"details":"operator"});
    validated(&doc);
}

#[test]
fn computed_trait_observations_keep_the_facets_of_their_inputs() {
    let mut doc = portal();
    doc["kinds"][1]["fields"]["path"]["computed"] = json!("entity.other");
    doc["kinds"][1]["fields"]["other"]["facet"] = json!("owner");
    let errors = validate_manifest(&doc, "fixture").1;
    assert!(
        errors.iter().any(|error| {
            error.code == "trait.facet"
                && error.path == "/scorecards/0/rules/0/check"
                && error.message.contains("Library.path")
        }),
        "{errors:?}"
    );
    doc["scorecards"][0]["facets"] = json!({"summary":"owner","details":"owner"});
    validated(&doc);
}

#[test]
fn a_trait_comparison_value_can_read_constituent_scores() {
    let mut doc = portal();
    let watch = json!({"type":"list","items":"string"});
    doc["traits"][0]["fields"]["watch"] = watch.clone();
    for kind in &mut doc["kinds"].as_array_mut().unwrap()[..2] {
        kind["fields"]["watch"] = watch.clone();
    }
    doc["scorecards"].as_array_mut().unwrap().push(json!({
        "name":"source-comparison","trait":"SourceLocated","owner":"group:platform","levels":["bronze"],
        "facets":{"summary":"operator","details":"operator"},
        "rules":[{"name":"constituents","level":"bronze","check":"true","value":"cards.size()","better":"higher"}],
        "compare":{"subject":"service:subject","peers":["library:peer"]}
    }));
    let m = validated(&doc);
    let mut subject = record("service", "service:subject", true, Some("src"));
    subject.data["watch"] = json!(["source-link"]);
    let mut peer = record("library", "library:peer", true, Some("lib"));
    peer.data["watch"] = json!([]);
    let inputs = InputSnapshot {
        records: vec![subject, peer],
        ..Default::default()
    };
    let result = FullRecompute.recompute(&m, &inputs);
    let scores = &result.scores["source-comparison"];
    assert_eq!(scores["service:subject"].values["constituents"], 1.0);
    assert_eq!(scores["library:peer"].values["constituents"], 0.0);
    assert_eq!(
        result.comparisons["source-comparison"].verdict["library:peer"],
        "ahead"
    );
}

#[test]
fn failing_applicability_is_distinct_from_missing_rule_evidence() {
    let m = validated(&portal());
    let mut item = record("service", "service:unknown", true, Some("src"));
    item.data.as_object_mut().unwrap().remove("eligible");
    let inputs = InputSnapshot {
        records: vec![item],
        ..Default::default()
    };
    let result = FullRecompute.recompute(&m, &inputs);
    let score = &result.scores["source-link"]["service:unknown"];
    assert!(score.scope_unknown);
    assert_eq!(score.rules.as_ref().unwrap()["path-set"], "unknown");
    assert_eq!(serde_json::to_value(score).unwrap()["scopeUnknown"], true);
}

#[test]
fn contract_reference_and_list_dimensions_bind_to_the_concrete_shape() {
    let mut doc = portal();
    for (field, definition) in [
        ("home", json!({"type":"ref","to":"Service"})),
        ("tags", json!({"type":"list","items":"string"})),
    ] {
        doc["traits"][0]["fields"][field] = definition.clone();
        for kind in doc["kinds"].as_array_mut().unwrap() {
            kind["fields"][field] = definition.clone();
        }
    }
    validated(&doc);
    doc["kinds"][0]["fields"]["home"]["to"] = "Library".into();
    doc["kinds"][1]["fields"]["tags"]["items"] = "integer".into();
    let errors = validate_manifest(&doc, "fixture").1;
    assert_eq!(
        errors.iter().filter(|e| e.code == "trait.type").count(),
        2,
        "{errors:?}"
    );
    let mut invalid = portal();
    invalid["traits"][0]["fields"]["id"] = json!({"type":"boolean"});
    assert!(
        validate_manifest(&invalid, "fixture")
            .1
            .iter()
            .any(|e| e.code == "schema")
    );
}

#[test]
fn unused_template_contracts_can_be_packaged_but_a_standard_requires_an_implementer() {
    let mut doc = portal();
    for kind in doc["kinds"].as_array_mut().unwrap() {
        kind.as_object_mut().unwrap().remove("implements");
    }
    assert!(
        validate_manifest(&doc, "fixture")
            .1
            .iter()
            .any(|e| e.code == "trait.no-implementers")
    );
    for key in ["scorecards", "campaigns", "waivers"] {
        doc.as_object_mut().unwrap().remove(key);
    }
    validated(&doc);
}

#[test]
fn execution_observer_needs_evidence_and_refreshes_without_changing_source_scores() {
    let inputs = InputSnapshot {
        records: vec![record("service", "service:one", true, Some("api"))],
        ..Default::default()
    };
    let mut doc = portal();
    let source = validated(&doc);
    let mut plain = FullRecompute.recompute(&source, &inputs);
    FullRecompute.apply_execution_gaps(&source, &mut plain, &[]);
    let mut observer = doc["scorecards"][0].clone();
    observer["name"] = json!("observations");
    observer["facets"] = json!({"summary":"operator","details":"operator"});
    observer["rules"][0]["check"] = json!("executionGaps.size() == 0");
    observer["rules"][0]["evidence"] = json!("executionGaps");
    doc["scorecards"].as_array_mut().unwrap().push(observer);
    let manifest = validated(&doc);
    let mut state = FullRecompute.recompute(&manifest, &inputs);
    let id = "service:one";
    assert_eq!(state.scores["observations"][id].level, "none");
    FullRecompute.apply_execution_gaps(&manifest, &mut state, &[]);
    assert_eq!(state.scores["observations"][id].level, "bronze");
    let gap = "source-link: 1 missing";
    FullRecompute.apply_execution_gaps(&manifest, &mut state, &[gap.into()]);
    assert_eq!(
        state.scores["observations"][id].evidence["path-set"],
        json!([gap])
    );
    assert_eq!(state.scores["source-link"], plain.scores["source-link"]);
}

#[test]
fn isolated_trait_replay_matches_full_scoring_and_prefers_a_false_assertion() {
    use seikika_derive::testing::mutations::{Expectations, Observation, replacement_scores};
    use std::{path::Path, sync::Arc};
    let mut manifest = validated(&portal());
    let card = "source-link";
    manifest.scorecards[0].rules[0].evidence = Some("['empty']".into());
    let inputs = InputSnapshot {
        records: vec![
            record("service", "service:empty", true, Some("")),
            record("service", "service:paused", false, None),
            record("library", "library:old", true, Some("")),
        ],
        ..Default::default()
    };
    let mut state = Arc::new(FullRecompute.recompute(&manifest, &inputs));
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files = ["tests/mutation.test.yaml".into()];
    let tests = Expectations::load(root, &files).unwrap();
    let coverage = seikika_derive::testing::verified_coverage(root, &files, state.clone()).unwrap();
    assert!(coverage.entities.contains("service:empty"));
    assert!(!coverage.scores.is_empty());
    assert!(tests.mentions(card));
    assert!(!tests.mentions("other"));
    assert!(matches!(
        tests.observe(card, state.clone()),
        Some(Observation::Survived)
    ));
    let rule = &mut manifest.scorecards[0].rules[0];
    rule.check = "entity.path == ''".into();
    let scores = replacement_scores(&manifest, &manifest.scorecards[0], &state, |_| {
        panic!("ordinary card")
    });
    assert_eq!(
        scores,
        FullRecompute.recompute(&manifest, &inputs).scores[card]
    );
    Arc::make_mut(&mut state).scores.insert(card.into(), scores);
    let changed = seikika_derive::testing::verified_coverage(root, &files, state.clone()).unwrap();
    assert!(changed.scores.is_empty());
    assert!(changed.entities.is_empty());
    assert!(
        matches!(tests.observe(card,state),Some(Observation::Killed(at)) if at.ends_with("explicit rule"))
    );
}

#[test]
fn aggregate_edit_reuses_inventory_gaps_without_changing_the_control() {
    use seikika_derive::testing::mutations::replacement_scores;
    let mut manifest = validated(&portal());
    let mut observer = manifest.scorecards[0].clone();
    observer.name = "observer".into();
    observer.target_trait = None;
    observer.kind = "Service".into();
    observer.rules[0].check = "executionGaps.size() == 0".into();
    manifest.scorecards.push(observer);
    let inputs = InputSnapshot {
        records: vec![record("service", "service:one", true, Some("src"))],
        ..Default::default()
    };
    let mut state = FullRecompute.recompute(&manifest, &inputs);
    FullRecompute.apply_execution_gaps(&manifest, &mut state, &[]);
    manifest.scorecards[1].rules[0].check = "executionGaps.size() == 1".into();
    let result = replacement_scores(&manifest, &manifest.scorecards[1], &state, |d| {
        FullRecompute.apply_execution_gaps(&manifest, d, &[])
    });
    assert_eq!(result["service:one"].level, "none");
    assert_eq!(state.scores["observer"]["service:one"].level, "bronze");
}
