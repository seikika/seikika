//! What Seikika's CEL answers to the official conformance cases of cel-spec
//! (`tests/cel-spec/cases.ndjson`, see the README beside it), compared with a recorded ledger
//! (`tests/cel-spec/ledger.tsv`). Each case that does not give the answer of the specification is a
//! line in the ledger, with what Seikika answers. So a new version of the `cel` crate that answers
//! any case differently fails here, also when the new answer is the right one: the answer may be a
//! customer's score.

use crate::{ExprValue, NoAnswer};
use cel::Value;
use cel::objects::Key;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cel-spec");

/// A typed value of a case file as a CEL value. `None` for a type that no JSON value has.
fn typed(v: &Json) -> Option<Value> {
    let (kind, v) = v.as_object()?.iter().next()?;
    let text = || v.as_str().unwrap_or_default();
    Some(match kind.as_str() {
        "null" => Value::Null,
        "bool" => Value::Bool(v.as_bool()?),
        "int" => Value::Int(text().parse().ok()?),
        "uint" => Value::UInt(text().parse().ok()?),
        "double" => Value::Float(text().parse().ok()?),
        "string" => Value::String(Arc::new(text().to_owned())),
        "list" => Value::List(Arc::new(
            v.as_array()?.iter().map(typed).collect::<Option<_>>()?,
        )),
        "map" => {
            let entries = v
                .as_array()?
                .iter()
                .map(|e| Some((Key::from(e[0]["string"].as_str()?), typed(&e[1])?)));
            Value::Map(cel::objects::Map {
                map: Arc::new(entries.collect::<Option<_>>()?),
            })
        }
        _ => return None,
    })
}

/// The same form for a value that Seikika answered, with map entries in one order.
fn described(v: &Value) -> Json {
    match v {
        Value::Null => json!({"null": true}),
        Value::Bool(b) => json!({"bool": b}),
        Value::Int(i) => json!({"int": i.to_string()}),
        Value::UInt(u) => json!({"uint": u.to_string()}),
        Value::Float(f) => json!({"double": f.to_string()}),
        Value::String(s) => json!({"string": s.as_str()}),
        Value::List(items) => json!({"list": items.iter().map(described).collect::<Vec<_>>()}),
        Value::Map(m) => {
            let mut entries: Vec<_> = m
                .map
                .iter()
                .map(|(k, v)| {
                    let key = match k {
                        Key::Int(i) => Value::Int(*i),
                        Key::Uint(u) => Value::UInt(*u),
                        Key::Bool(b) => Value::Bool(*b),
                        Key::String(s) => Value::String(s.clone()),
                    };
                    json!([described(&key), described(v)])
                })
                .collect();
            entries.sort_by_key(Json::to_string);
            json!({"map": entries})
        }
        Value::Bytes(b) => {
            json!({"bytes": b.iter().map(|b| format!("{b:02x}")).collect::<String>()})
        }
        Value::Duration(d) => json!({"google.protobuf.Duration":
            format!("{}s {}ns", d.num_seconds(), d.subsec_nanos())}),
        Value::Timestamp(t) => json!({"google.protobuf.Timestamp":
            format!("{}s {}ns", t.timestamp(), t.timestamp_subsec_nanos())}),
        other => json!({"other": format!("{other:?}")}),
    }
}

/// A value of a case file as [`described`] writes it.
fn ordered(want: &Json) -> Json {
    let mut out = want.clone();
    if let Some(list) = out.get_mut("list").and_then(Json::as_array_mut) {
        list.iter_mut().for_each(|v| *v = ordered(v));
    }
    if let Some(map) = out.get_mut("map").and_then(Json::as_array_mut) {
        for entry in map.iter_mut() {
            *entry = json!([ordered(&entry[0]), ordered(&entry[1])]);
        }
        map.sort_by_key(Json::to_string);
    }
    if let Some(d) = want["double"].as_str() {
        out = json!({"double": d.parse::<f64>().unwrap().to_string()});
    }
    out
}

/// Why a case asks nothing of Seikika, whose values all come from JSON.
fn outside(case: &Json) -> Option<&'static str> {
    let id = case["id"].as_str().unwrap_or_default();
    let expr = case["expr"].as_str().unwrap_or_default();
    let container = case["container"].as_str().unwrap_or_default();
    let protobuf = [
        "cel.expr.conformance",
        "google.protobuf",
        "TestAllTypes",
        "proto.",
    ];
    if case["needs"] == "protobuf"
        || protobuf
            .iter()
            .any(|p| container.starts_with(p) || expr.contains(p))
    {
        Some("protobuf")
    } else if case["checkOnly"] == true {
        Some("type checker")
    } else if !container.is_empty() {
        Some("container")
    } else if id.starts_with("block_ext/") {
        Some("test-only macros")
    } else if case["vars"]
        .as_object()
        .is_some_and(|v| v.values().any(|v| typed(v).is_none()))
    {
        Some("a variable JSON cannot hold")
    } else {
        None
    }
}

fn answer(case: &Json) -> (String, String) {
    if let Some(why) = outside(case) {
        return ("outside".into(), why.into());
    }
    let expr = case["expr"].as_str().unwrap();
    let vars: Vec<(&String, ExprValue)> = case["vars"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| (k, ExprValue(typed(v).unwrap())))
        .collect();
    let names: Vec<&str> = vars.iter().map(|(k, _)| k.as_str()).collect();
    match crate::check_variables(expr, &names) {
        Ok(()) => {}
        // An expression that has to fail also does so when it is refused before it runs.
        Err(_) if case["error"] == true => return ("agrees".into(), String::new()),
        Err(crate::CelIssue::UndeclaredFunctions(f)) => {
            return ("refused".into(), format!("function {}", f.join(", ")));
        }
        Err(crate::CelIssue::UnknownVariables { found, .. }) => {
            return ("refused".into(), format!("variable {}", found.join(", ")));
        }
        Err(e) => return ("refused".into(), e.to_string()),
    }
    let bound: Vec<_> = vars.iter().map(|(k, v)| (k.as_str(), v)).collect();
    let got = {
        let compiled = crate::Expr::compile(expr).unwrap();
        crate::with_vars(&bound, |scope| compiled.answer_in(scope))
    };
    match got {
        Err(_) if case["error"] == true => ("agrees".into(), String::new()),
        Err(NoAnswer::Missing) => ("differs".into(), "error: missing".into()),
        Err(NoAnswer::Failed(e)) => ("differs".into(), format!("error: {e}")),
        Ok(ExprValue(v)) if case["error"] != true && ordered(&case["want"]) == described(&v) => {
            ("agrees".into(), String::new())
        }
        Ok(ExprValue(v)) => ("differs".into(), described(&v).to_string()),
    }
}

#[test]
fn answers_to_the_cel_spec_cases_are_the_recorded_ones() {
    // The parser recurses, and an unoptimised build needs more than a test's thread has.
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(compare)
        .unwrap()
        .join()
        .unwrap();
}

fn compare() {
    let cases = std::fs::read_to_string(Path::new(DIR).join("cases.ndjson")).unwrap();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut lines = String::new();
    for line in cases.lines() {
        let case: Json = serde_json::from_str(line).unwrap();
        let (status, detail) = answer(&case);
        *counts.entry(status.clone()).or_default() += 1;
        if status != "agrees" {
            let detail = detail.replace(['\n', '\t'], " ");
            lines += &format!("{status}\t{}\t{detail}\n", case["id"].as_str().unwrap());
        }
    }
    let ledger = format!("# {}\n{lines}", serde_json::to_string(&counts).unwrap());
    let path = Path::new(DIR).join("ledger.tsv");
    if std::env::var_os("SEIKIKA_WRITE_CEL_LEDGER").is_some() {
        std::fs::write(&path, &ledger).unwrap();
    }
    let recorded = std::fs::read_to_string(&path).unwrap_or_default();
    let changed: Vec<_> = ledger
        .lines()
        .filter(|l| !recorded.lines().any(|r| r == *l))
        .chain(
            recorded
                .lines()
                .filter(|r| !ledger.lines().any(|l| l == *r)),
        )
        .take(20)
        .collect();
    assert!(
        changed.is_empty(),
        "CEL answers changed:\n{}",
        changed.join("\n")
    );
}
