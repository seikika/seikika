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

/// What a connector and the last release's portal said to each other, step by step. A step holds one of
/// `ask` (someone wants a command run), `send` (from the connector), `wait` (milliseconds), and what
/// came of it: `welcome`, `deliver` and `status`.
fn session() -> Vec<Value> {
    fixture("released-session.ndjson")
        .lines()
        .map(|l| serde_json::from_str(l).expect("JSON"))
        .collect()
}

/// Plays the connector's part of `steps` and returns them with this portal's answers. Command ids
/// are `$1`, `$2` and so on in the steps, in the order that they were asked for.
fn play(steps: &[Value]) -> Vec<Value> {
    let mut p = Portal::new("deployer", &["deployment"]);
    let mut ids: Vec<String> = vec![];
    let swap = |v: &Value, ids: &[String], real: bool| -> Value {
        let mut text = v.to_string();
        for (i, id) in ids.iter().enumerate() {
            let (real_id, name) = (format!("\"{id}\""), format!("\"${}\"", i + 1));
            text = match real {
                true => text.replace(&name, &real_id),
                false => text.replace(&real_id, &name),
            };
        }
        serde_json::from_str(&text).unwrap()
    };
    let mut out = vec![];
    for step in steps {
        let mut now = step.clone();
        if let Some(ask) = step.get("ask") {
            let action = |ask: &Value, command: &'static str| {
                hub::Request::action("deployer", command, ask["body"].clone(), 60_000)
            };
            let request = match ask["command"].as_str().unwrap() {
                "resync" => p.resync(&["deployment"]),
                "refresh" => p.refresh("deployment", &["deployment:a", "deployment:b"]),
                "preview" => action(ask, "preview"),
                "run" => action(ask, "run"),
                other => panic!("no request for {other}"),
            };
            ids.push(p.enqueue(request));
        }
        if let Some(wait) = step["wait"].as_u64() {
            p.advance(wait);
        }
        if let Some(send) = step.get("send") {
            let batch = swap(send, &ids, true);
            for m in batch.as_array().unwrap() {
                let problems = check::problems(m, None);
                assert!(problems.is_empty(), "{m}: {problems:?}");
            }
            let welcome = p.ok(batch.as_array().unwrap().clone());
            now["welcome"] = json!(welcome);
        }
        now["deliver"] = swap(&json!(p.deliver()), &ids, false);
        let status: Vec<_> = ids.iter().map(|id| json!(p.status(id))).collect();
        now["status"] = json!(status);
        now["stored"] = json!(p.ids("deployment"));
        now["cursor"] = json!(p.hub.connector_state("deployer"));
        out.push(now);
    }
    out
}

/// Whether `now` still says everything that `was` said. It may say more, except in a command: new
/// fields go only to a connector that negotiated them, and the one in the session did not.
fn keeps(was: &Value, now: &Value, at: &str, lost: &mut Vec<String>) {
    match (was, now) {
        (Value::Object(was), Value::Object(now)) => {
            if at.contains("/deliver/") {
                let new = now.keys().filter(|key| !was.contains_key(*key));
                lost.extend(new.map(|key| format!("{at}/{key} is new and not negotiated")));
            }
            for (key, value) in was {
                let now = now.get(key).unwrap_or(&Value::Null);
                keeps(value, now, &format!("{at}/{key}"), lost);
            }
        }
        (Value::Array(was), Value::Array(now)) if at.ends_with("/features") => {
            let gone = was.iter().filter(|f| !now.contains(f));
            lost.extend(gone.map(|f| format!("{at}: {f} is gone")));
        }
        (Value::Array(was), Value::Array(now)) if was.len() == now.len() => {
            for (i, (was, now)) in was.iter().zip(now).enumerate() {
                keeps(was, now, &format!("{at}/{i}"), lost);
            }
        }
        _ if was == now => {}
        _ => lost.push(format!("{at}: {was} is now {now}")),
    }
}

/// A connector built for the last release gets the same features, commands and results.
#[test]
fn a_session_with_the_last_release_goes_the_same_way() {
    let steps = session();
    assert!(steps.len() > 8);
    let mut lost = vec![];
    for (i, (was, now)) in steps.iter().zip(play(&steps)).enumerate() {
        keeps(was, &now, &format!("step {i}"), &mut lost);
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

/// A connector that sends what one release allows may not fail with the next, so a limit never gets
/// lower. The session covers the number of deliveries and the deadlines.
#[test]
fn a_message_of_8_mib_still_fits() {
    let limit = seikika_connect_core::stdio::MAX_FRAME_BYTES;
    assert!(limit >= 8 * 1024 * 1024, "{limit}");
}

/// A message that a connector may send has to be in the session, or a change to it goes unnoticed.
#[test]
fn the_session_has_every_message_a_connector_sends() {
    let path = format!(
        "{}/../seikika-model/schema/connector-messages.schema.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let schema: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let sent: Vec<Value> = session()
        .iter()
        .flat_map(|s| s["send"].as_array().cloned().unwrap_or_default())
        .collect();
    let types = schema["$defs"].as_object().unwrap().values();
    let types = types.filter_map(|d| d["properties"]["type"]["const"].as_str());
    let missing: Vec<_> = types
        .filter(|t| !["command", "welcome"].contains(t)) // the portal sends these
        .filter(|t| !sent.iter().any(|m| m["type"] == *t))
        .collect();
    assert!(missing.is_empty(), "add to the session: {missing:?}");
}

/// Plays the steps again and writes down what this portal answers.
#[test]
#[ignore = "scripts/version-packages.sh runs this at release: rewrites the released session"]
fn write_released_session() {
    let lines: Vec<String> = play(&session()).iter().map(Value::to_string).collect();
    let path = "/tests/fixtures/released-session.ndjson";
    let path = format!("{}{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::write(path, lines.join("\n") + "\n").unwrap();
}

/// A connector that says nothing is written for one command at a time.
#[test]
fn a_connector_gets_no_more_commands_at_once_than_it_offers() {
    for (capabilities, at_once) in [(json!({}), 1), (json!({"max_concurrency": 2}), 2)] {
        let kinds: Vec<String> = (0..9).map(|n| format!("item{n}")).collect();
        let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
        let mut p = Portal::new("later", &kinds);
        let mut offered = capabilities;
        offered["resync"] = json!(kinds);
        p.ok(vec![register("later", "l-1", offered)]);
        for kind in &kinds {
            let asked = p.resync(&[kind]);
            p.enqueue(asked);
        }
        let first = p.deliver();
        assert_eq!(first.len(), at_once);
        assert_eq!(p.deliver().len(), 0, "none is done yet");
        // Each one that ends makes room for one more.
        p.ok(vec![
            ack(&id(&first[0])),
            complete(&id(&first[0]), "failed"),
        ]);
        assert_eq!(p.deliver().len(), 1);
    }
}

/// A connector never says what is gone. It relies on a complete read to remove it.
#[test]
fn a_complete_read_removes_what_it_left_out() {
    let mut p = Portal::new("later", &["item"]);
    p.ok(vec![register("later", "l-1", json!({"resync": ["item"]}))]);
    for (found, stored) in [
        (
            &["shop:item/a", "shop:item/b", "shop:item/c"][..],
            &["shop:item/a", "shop:item/b", "shop:item/c"][..],
        ),
        (
            &["shop:item/a", "shop:item/c"],
            &["shop:item/a", "shop:item/c"],
        ),
    ] {
        let asked = p.resync(&["item"]);
        p.enqueue(asked);
        let command = id(&p.deliver()[0]);
        let mut batch = vec![ack(&command)];
        batch.extend(found.iter().map(|n| record(&command, "item", n, json!({}))));
        batch.extend([done(&command, "item"), complete(&command, "succeeded")]);
        p.ok(batch);
        assert_eq!(p.ids("item"), stored);
    }
}
