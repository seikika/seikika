//! What the CEL contract (`docs/design/cel-contract.md` §4) promises about an expression without an
//! answer: what a rule scores, what that does to a level, and when the portal's owner is told.

use seikika_derive::{Derived, DerivedState, FullRecompute};
use seikika_model::validate_manifest;
use seikika_store::{InputSnapshot, Record};
use serde_json::{Value, json};

/// Two services, `service:a` with all fields and `service:b` with only an id, and one scorecard.
fn derive(applies_to: Option<&str>, rules: &[(&str, &str, &str)]) -> Derived {
    let rules: Vec<Value> = rules
        .iter()
        .map(|(name, level, check)| json!({"name": name, "level": level, "check": check}))
        .collect();
    let mut card = json!({"name": "card", "kind": "Service", "owner": "group:a",
        "levels": ["bronze", "silver"], "rules": rules});
    if let Some(applies_to) = applies_to {
        card["appliesTo"] = json!(applies_to);
    }
    let doc = json!({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "p", "owner": "group:a", "seikika": "0.1"},
        "policies": {"order": {"e": 1, "d": 1, "c": 1, "b": 1, "a": 1}},
        "connectors": [{"name": "inv", "package": "builtin:workspace", "runtime": "in-image", "records": ["service"]}],
        "kinds": [{"name": "Service", "identityFrom": ["connector:inv"], "sources": {"default": ["connector:inv"]},
            "fields": {
                "title": {"type": "string"}, "count": {"type": "integer"}, "empty": {"type": "string"},
                "keys": {"type": "list", "items": "string", "computed": "policy.order.map(k, k)"},
                "none": {"type": "string", "computed": "null"},
                "size": {"type": "integer", "computed": "entity.title.size()"}},
            "map": [{"from": "inv/service", "id": "record.id", "set": "record"}]}],
        "scorecards": [card]
    });
    let (manifest, errors) = validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    let record = |data: Value| Record {
        connector: "inv".into(),
        kind: "service".into(),
        external_id: data["id"].as_str().unwrap().into(),
        data,
        observed_at: None,
    };
    let inputs = InputSnapshot {
        records: vec![
            record(json!({"id": "service:a", "title": "A", "count": 3, "empty": null})),
            record(json!({"id": "service:b"})),
        ],
        ..Default::default()
    };
    FullRecompute.recompute(&manifest.unwrap(), &inputs)
}

/// The outcome of one rule for `service:a` and `service:b`, and what the owner is told of it.
fn outcomes(check: &str) -> (String, String, Vec<String>) {
    let d = derive(None, &[("r", "bronze", check)]);
    let of = |id: &str| d.scores["card"][id].rules.as_ref().unwrap()["r"].clone();
    (of("service:a"), of("service:b"), told(&d))
}

fn told(d: &Derived) -> Vec<String> {
    let rule = d.diagnostics.iter().filter(|d| d.code == "rule.error");
    rule.map(|d| format!("{} {}", d.location, d.message))
        .collect()
}

#[test]
fn a_rule_without_its_data_is_unknown_and_nobody_is_told() {
    for (check, a, b) in [
        ("entity.count > 2", "pass", "unknown"),
        ("entity.count > 5", "fail", "unknown"),
        // `null` says that the rule cannot tell.
        (
            "has(entity.count) ? entity.count > 2 : null",
            "pass",
            "unknown",
        ),
        ("null", "unknown", "unknown"),
        // `||` and `&&` need only the side that decides.
        (
            "entity.count > 2 || entity.id == 'service:b'",
            "pass",
            "pass",
        ),
        (
            "entity.count > 2 && entity.id == 'service:a'",
            "pass",
            "fail",
        ),
        ("has(entity.count) && entity.count > 2", "pass", "fail"),
        // A null in a record leaves the field unset. A computed null is a value.
        ("has(entity.empty)", "fail", "fail"),
        ("has(entity.none) && entity.none == null", "pass", "pass"),
        // A computed field that has no answer is unset.
        ("has(entity.size)", "pass", "fail"),
    ] {
        let got = outcomes(check);
        assert_eq!(got, (a.into(), b.into(), vec![]), "{check}");
    }
}

#[test]
fn a_rule_that_cannot_work_is_unknown_and_its_owner_is_told_once() {
    for (check, a, b, said) in [
        (
            "entity.title > 2",
            "unknown",
            "unknown",
            "card.r unknown for service:a: found no matching overload for '_>_' applied to '(string, int)'",
        ),
        (
            "entity.id",
            "unknown",
            "unknown",
            "card.r unknown for service:a and 1 other: it does not answer true or false",
        ),
        (
            "1 / (entity.count - 3) > 0",
            "unknown",
            "unknown",
            "card.r unknown for service:a: Division by zero",
        ),
        // A comparison of two types is false, not an error. `seikika validate` warns (`cel.type`).
        ("entity.title == 2", "fail", "unknown", ""),
    ] {
        let said: Vec<String> = Some(said)
            .filter(|s| !s.is_empty())
            .map(Into::into)
            .into_iter()
            .collect();
        assert_eq!(outcomes(check), (a.into(), b.into(), said), "{check}");
    }
}

#[test]
fn an_unknown_rule_does_not_hold_a_level_back_unless_its_whole_level_is_unknown() {
    let level = |rules: &[(&str, &str, &str)]| {
        derive(None, rules).scores["card"]["service:b"]
            .level
            .clone()
    };
    let (known, unknown, fails) = ("true", "entity.count > 2", "false");
    assert_eq!(
        level(&[("x", "bronze", known), ("y", "bronze", unknown)]),
        "bronze"
    );
    assert_eq!(
        level(&[("x", "bronze", fails), ("y", "bronze", unknown)]),
        "none"
    );
    assert_eq!(
        level(&[("x", "bronze", unknown), ("y", "silver", known)]),
        "none"
    );
    assert_eq!(
        level(&[("x", "bronze", known), ("y", "silver", unknown)]),
        "bronze"
    );
    assert_eq!(level(&[("x", "bronze", unknown)]), "none");
}

#[test]
fn an_applicability_without_an_answer_leaves_every_rule_unknown() {
    let missing = derive(Some("entity.count > 2"), &[("r", "bronze", "true")]);
    let b = &missing.scores["card"]["service:b"];
    assert!(b.scope_unknown && b.level == "none" && b.rules.as_ref().unwrap()["r"] == "unknown");
    assert_eq!(told(&missing), [""; 0]);
    let broken = derive(Some("entity.id"), &[("r", "bronze", "true")]);
    assert_eq!(
        told(&broken),
        ["card.appliesTo unknown for service:a and 1 other: it does not answer true or false"]
    );
}

#[test]
fn a_field_made_from_a_map_has_the_same_value_each_time() {
    for _ in 0..10 {
        let d = derive(None, &[("r", "bronze", "true")]);
        assert_eq!(
            d.entities["service:a"].fields["keys"],
            json!(["a", "b", "c", "d", "e"])
        );
    }
}
