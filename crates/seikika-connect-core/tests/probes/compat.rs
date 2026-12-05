//! Compatibility both ways. Everything v0.5.0 accepted, this portal accepts. A connector built
//! for a later portal still registers here, and is told which features it may use.

use crate::harness::*;
use seikika_connect_core::{check, hub};
use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).expect("fixture")
}

/// v0.5.0's own transcript and wire examples, one message per line.
fn corpus() -> Vec<Value> {
    fixture("baseline-v0.5.0.ndjson")
        .lines()
        .map(|l| serde_json::from_str(l).expect("JSON"))
        .collect()
}

#[test]
fn the_frozen_corpus_is_what_v0_5_0_accepted() {
    let schema: Value =
        serde_json::from_str(&fixture("connector-messages.v0.5.0.schema.json")).unwrap();
    let released = jsonschema::validator_for(&schema).unwrap();
    let messages = corpus();
    assert!(messages.len() >= 20);
    for m in &messages {
        assert!(released.is_valid(m), "not valid for v0.5.0: {m}");
    }
}

#[test]
fn this_portal_accepts_everything_v0_5_0_accepted() {
    for m in corpus() {
        let problems = check::problems(&m, None);
        assert!(problems.is_empty(), "{m}: {problems:?}");
    }
}

#[test]
fn a_connector_from_a_later_release_registers_and_learns_what_it_may_use() {
    let mut p = Portal::new("later", &["item"]);
    let caps = json!({"resync": ["item"], "webhooks": {"item": ["created"]}, "max_concurency": 2});
    let mut reg = register("later", "l-1", caps);
    reg["protocol"] = json!("v1");
    reg["x_build"] = json!("2027.1");
    let warnings = check::capability_warnings(&reg);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(
        warnings.iter().any(|w| w.contains("max_concurrency")),
        "suggests the near miss"
    );
    let welcome = p.ok(vec![reg]).expect("a welcome");
    assert_eq!(welcome["protocol"], "v1");
    let listed: Vec<&str> = welcome["features"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(listed, hub::FEATURES);
    let schema = check::problems(&welcome, None);
    assert!(schema.is_empty(), "the welcome itself is valid: {schema:?}");
}

#[test]
fn a_connector_that_names_another_major_is_refused() {
    let mut reg = register("later", "l-1", json!({"resync": ["item"]}));
    reg["protocol"] = json!("v2");
    assert!(!check::problems(&reg, None).is_empty());
}

/// No message type, field or feature carries a credential or connector config: a connector that
/// rotates a credential stores it itself (D01M93GXHGQVMN7Q3B32YEERTHZ).
#[test]
fn the_protocol_carries_no_credentials() {
    fn names(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(o) => {
                if let Some(Value::Object(props)) = o.get("properties") {
                    out.extend(props.keys().cloned());
                }
                if let Some(Value::String(c)) = o.get("const") {
                    out.push(c.clone());
                }
                o.values().for_each(|x| names(x, out));
            }
            Value::Array(a) => a.iter().for_each(|x| names(x, out)),
            _ => {}
        }
    }
    let path = format!(
        "{}/../seikika-model/schema/connector-messages.schema.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let schema: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut all = Vec::new();
    names(&schema, &mut all);
    all.extend(hub::FEATURES.iter().map(|f| f.to_string()));
    assert!(
        all.iter().any(|n| n == "welcome"),
        "the walk reaches message types"
    );
    let terms = [
        "credential",
        "secret",
        "token",
        "password",
        "auth",
        "config",
    ];
    let carried: Vec<_> = all
        .iter()
        .filter(|n| terms.iter().any(|t| n.to_lowercase().contains(t)))
        .collect();
    assert!(
        carried.is_empty(),
        "the protocol would carry credentials: {carried:?}"
    );
}
