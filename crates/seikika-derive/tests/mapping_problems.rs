//! A mapping that loses a value says so, and one that loses nothing stays quiet.
use seikika_derive::{DerivedState, FullRecompute};
use seikika_model::validate_manifest;
use seikika_store::{InputSnapshot, Record};
use serde_json::{Value, json};

/// The `map.*` problems of a portal whose `extra` connector adds a tier to the services of `git`.
fn problems(sources: &Value, records: &[(&str, &str, Value)]) -> Vec<(String, String)> {
    let manifest = json!({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "maps", "owner": "group:x", "seikika": "0.1"},
        "connectors": [
            {"name": "git", "package": "builtin:git-files", "runtime": "remote", "records": ["service"]},
            {"name": "extra", "package": "builtin:scim", "runtime": "remote", "records": ["tier"]}
        ],
        "kinds": [{
            "name": "Service", "identityFrom": ["connector:git"], "sources": sources,
            "fields": {"title": {"type": "string"}, "tier": {"type": "string"}},
            "map": [
                {"from": "git/service", "id": "'service:' + record.name", "set": "{'title': record.title}"},
                {"from": "extra/tier", "id": "'service:' + record.name", "set": "{'tier': record.tier}"}
            ]
        }]
    });
    let (manifest, errors) = validate_manifest(&manifest, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:#?}");
    let inputs = InputSnapshot {
        records: (records.iter().enumerate())
            .map(|(n, (connector, kind, data))| Record {
                connector: (*connector).into(),
                kind: (*kind).into(),
                external_id: format!("{kind}:{n}"),
                observed_at: None,
                data: data.clone(),
            })
            .collect(),
        ..Default::default()
    };
    let derived = FullRecompute.recompute(&manifest.unwrap(), &inputs);
    let found = derived.diagnostics.iter();
    found
        .filter(|d| d.code.starts_with("map."))
        .map(|d| (format!("{} {}", d.code, d.location), d.message.clone()))
        .collect()
}

fn service(title: &str) -> (&'static str, &'static str, Value) {
    ("git", "service", json!({"name": "web", "title": title}))
}

fn tier() -> (&'static str, &'static str, Value) {
    ("extra", "tier", json!({"name": "web", "tier": "gold"}))
}

#[test]
fn a_value_from_a_connector_that_sources_leaves_out_is_reported_once() {
    let only_git = json!({"default": ["connector:git"]});
    let found = problems(&only_git, &[service("Web"), tier(), tier()]);
    let [(at, message)] = found.as_slice() else {
        panic!("{found:?}")
    };
    assert_eq!(at, "map.unlisted-source kinds[Service].map[1]");
    assert!(
        message.contains("sets tier") && message.contains("connector:extra"),
        "{message}"
    );

    for listed in [
        json!({"default": ["connector:git", "connector:extra"]}),
        json!({"default": ["connector:git"], "fields": {"tier": ["connector:extra"]}}),
    ] {
        assert_eq!(problems(&listed, &[service("Web"), tier()]), [], "{listed}");
    }
}

#[test]
fn records_that_overwrite_each_other_are_reported_when_they_differ() {
    let git = json!({"default": ["connector:git"]});
    assert_eq!(problems(&git, &[service("Web"), service("Web")]), []);
    let found = problems(&git, &[service("Web"), service("Shop")]);
    let [(at, message)] = found.as_slice() else {
        panic!("{found:?}")
    };
    assert_eq!(at, "map.same-id kinds[Service].map[0]");
    let example = "service:web comes from service:0 and service:1, which differ in title";
    assert!(message.contains(example), "{message}");
}
