//! `cel.type`: `seikika validate` warns, without failing, about rules that cannot work with values
//! of the types their kind declares.

use seikika_model::validate_manifest;
use serde_json::json;

/// `(path, message)` of each warning for a `Service` whose scorecard has one rule per check.
fn warnings(applies_to: &str, computed: &str, checks: &[&str]) -> Vec<(String, String)> {
    let rules: Vec<_> = checks
        .iter()
        .enumerate()
        .map(|(i, c)| json!({"name": format!("r{i}"), "level": "ok", "check": c, "evidence": "entity.tags"}))
        .collect();
    let doc = json!({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "p", "owner": "group:a", "seikika": "0.1"},
        "policies": {"max": 3, "tiers": ["gold"]},
        "kinds": [{"name": "Service", "identityFrom": ["native"], "sources": {"default": ["native"]}, "fields": {
            "title": {"type": "string"}, "count": {"type": "integer"}, "share": {"type": "number"},
            "tier": {"type": "enum", "values": ["gold", "silver"]}, "tags": {"type": "list", "items": "string"},
            "team": {"type": "ref", "to": "Service"}, "extra": {"type": "object"}, "live": {"type": "boolean"},
            "label": {"type": "string", "computed": computed}}}],
        "kindExtensions": [{"kind": "Service", "namespace": "ci", "owner": "group:a", "fields": {"runs": {"type": "integer"}}}],
        "scorecards": [{"name": "card", "kind": "Service", "owner": "group:a", "levels": ["ok"],
            "appliesTo": applies_to, "rules": rules}]
    });
    let (manifest, errors) = validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    seikika_model::validate::impossible_types(&manifest.unwrap(), "seikika.yaml")
        .into_iter()
        .map(|d| {
            assert_eq!((d.code, d.file.as_str()), ("cel.type", "seikika.yaml"));
            (d.path, d.message)
        })
        .collect()
}

#[test]
fn rules_that_can_work_get_no_warning() {
    let fine = [
        "entity.tier in policy.tiers && entity.count <= policy.max",
        "entity.team == 'service:b' && entity.ci.runs > 1 && entity.live",
        "entity.share >= 80 && entity.extra.anything == 1",
        "has(entity.count) ? entity.count > 1 : null",
    ];
    assert_eq!(warnings("entity.live", "entity.title + '!'", &fine), []);
}

#[test]
fn each_rule_that_cannot_work_is_named_where_it_is() {
    let got = warnings(
        "entity.title",
        "entity.count + '!'",
        &[
            "entity.tier == 'bronze'",
            "entity.ci.runs == 'many'",
            "entity.count in policy.tiers",
        ],
    );
    let has = |path: &str, part: &str| {
        assert!(
            got.iter().any(|(p, m)| p == path && m.contains(part)),
            "{path}: {got:#?}"
        )
    };
    has("/scorecards/0/appliesTo", "answers a string");
    has(
        "/kinds/0/fields/label/computed",
        "does not take int and string",
    );
    has("/scorecards/0/rules/0/check", "'bronze'");
    has("/scorecards/0/rules/1/check", "a number with a string");
    has("/scorecards/0/rules/2/check", "a number with a string");
    assert_eq!(got.len(), 5, "{got:#?}");
}
