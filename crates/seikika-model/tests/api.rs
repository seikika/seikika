//! The contract of `/v1` and the MCP tools (docs/design/api-contract.md §5): it describes what
//! v0.20.0 answered, and the comparison with a release catches each way to break a caller.
//! `seikika-serve/tests/contract.rs` compares it with the server and the last release.

use seikika_model::api;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Two tools as the server defines them.
fn tools() -> Value {
    let text = json!({"type": "string"});
    json!([
        {"name": "search", "inputSchema": {"type": "object", "required": ["query"],
            "properties": {"query": text, "kind": text}}},
        {"name": "get", "inputSchema": {"type": "object", "required": ["id"],
            "properties": {"id": text}}},
    ])
}

/// Real answers of the published v0.20.0 on its own reference portal, recorded before the contract
/// was written down. They show that the contract describes what was released, not only what the
/// code does today (docs/research-log/2026-12-31-what-the-v1-api-and-the-agent-tools-let-callers-see.md).
#[test]
fn what_v0_20_0_answered_still_fits() {
    let recorded = include_str!("fixtures/answers-v0.20.0.ndjson");
    let mut routes = BTreeSet::new();
    for line in recorded.lines() {
        let a: Value = serde_json::from_str(line).unwrap();
        let status = u16::try_from(a["status"].as_u64().unwrap()).unwrap();
        let (method, route) = (a["method"].as_str().unwrap(), a["route"].as_str().unwrap());
        let wrong = api::disagreement(method, route, status, &a["answer"]);
        assert_eq!(wrong, None, "{method} {} as {}", a["asked"], a["as"]);
        routes.insert((method.to_owned(), route.to_owned()));
    }
    assert!(routes.len() >= 30, "only {} routes", routes.len());
}

// Seeded violations. The guard is worth what it catches.

fn after(edit: impl FnOnce(&mut Value)) -> Vec<String> {
    let old = json!({"api": api::document(), "tools": tools()});
    let mut new = old.clone();
    edit(&mut new);
    api::breaking(&old, &new)
}

fn at<'a>(doc: &'a mut Value, pointer: &str) -> &'a mut Value {
    doc.pointer_mut(pointer)
        .unwrap_or_else(|| panic!("no {pointer}"))
}

fn remove(doc: &mut Value, pointer: &str, name: &str) {
    let removed = at(doc, pointer).as_object_mut().unwrap().remove(name);
    assert!(removed.is_some(), "no {pointer}/{name}");
}

const LIST: &str = "/api/paths/~1v1~1entities/get";
const ENTITY: &str = "/api/components/schemas/Entity";

#[test]
fn each_way_to_break_a_caller_is_caught() {
    type Edit = fn(&mut Value);
    let breaks: [(&str, Edit); 14] = [
        ("GET /v1/entities: removed", |d| {
            remove(d, "/api/paths/~1v1~1entities", "get");
        }),
        ("GET /v1/entities: no longer public", |d| {
            *at(d, &format!("{LIST}/x-seikika-audience")) = json!("portal");
        }),
        ("GET /v1/entities ?kind: removed", |d| {
            at(d, &format!("{LIST}/parameters"))
                .as_array_mut()
                .unwrap()
                .retain(|p| p["name"] != "kind");
        }),
        ("GET /v1/entities: now requires", |d| {
            at(d, &format!("{LIST}/parameters"))
                .as_array_mut()
                .unwrap()
                .push(json!({"name": "new", "in": "query", "required": true}));
        }),
        ("?limit: has another default", |d| {
            let list = at(d, &format!("{LIST}/parameters"));
            let mut all = list.as_array_mut().unwrap().iter_mut();
            let limit = all.find(|p| p["name"] == "limit").unwrap();
            limit["schema"]["default"] = json!(20);
        }),
        ("no longer answers 202", |d| {
            let responses = at(d, "/api/paths/~1v1~1entities~1{id}~1refresh/post/responses");
            let accepted = responses.as_object_mut().unwrap().remove("202").unwrap();
            responses["200"] = accepted;
        }),
        (".snapshot: removed", |d| {
            remove(d, "/api/components/schemas/Graph/properties", "snapshot");
        }),
        (".count: type was", |d| {
            *at(
                d,
                "/api/components/schemas/CollectionList/properties/collections/items/properties/count/type",
            ) = json!("string");
        }),
        (".user: is no longer always there", |d| {
            *at(d, "/api/components/schemas/Me/required") = json!(["subject", "method", "admin"]);
        }),
        ("can now look in a way", |d| {
            at(d, "/api/components/schemas/EntityPage/anyOf")
                .as_array_mut()
                .unwrap()
                .push(json!({"type": "array"}));
        }),
        (".confirm_token: now required", |d| {
            let path = "/api/paths/~1v1~1actions~1{name}~1previews/post/requestBody/content/application~1json/schema";
            let body = at(d, path);
            body["properties"]["confirm_token"] = json!({"type": "string"});
            body["required"] = json!(["entity", "inputs", "confirm_token"]);
        }),
        ("problem code snapshot-changed", |d| {
            *at(d, "/api/x-seikika-problem-codes/snapshot-changed") = json!([410]);
        }),
        ("tool get: removed", |d| {
            at(d, "/tools")
                .as_array_mut()
                .unwrap()
                .retain(|t| t["name"] != "get");
        }),
        ("tool search.query: removed", |d| {
            let tools = at(d, "/tools").as_array_mut().unwrap();
            let search = tools.iter_mut().find(|t| t["name"] == "search").unwrap();
            let inputs = search["inputSchema"]["properties"].as_object_mut();
            inputs.unwrap().remove("query").unwrap();
        }),
    ];
    for (says, edit) in breaks {
        let found = after(edit);
        assert!(
            found.iter().any(|f| f.contains(says)),
            "{says:?} was not caught: {found:#?}"
        );
    }
}

#[test]
fn what_only_adds_passes() {
    type Edit = fn(&mut Value);
    let additions: [Edit; 6] = [
        |_| {},
        |d| at(d, &format!("{ENTITY}/properties"))["added"] = json!({"type": "string"}),
        |d| {
            at(d, &format!("{LIST}/parameters"))
                .as_array_mut()
                .unwrap()
                .push(json!({"name": "added", "in": "query", "schema": {"type": "string"}}));
        },
        |d| at(d, "/api/x-seikika-problem-codes")["added"] = json!([400]),
        // What was never promised can go.
        |d| remove(d, "/api/paths", "/v1/connectors"),
        |d| {
            remove(
                d,
                "/api/components/schemas/Snapshot/properties",
                "manifest_hash",
            );
        },
    ];
    for (i, edit) in additions.into_iter().enumerate() {
        let found = after(edit);
        assert!(found.is_empty(), "addition {i}: {found:#?}");
    }
}

#[test]
fn an_answer_outside_the_contract_is_named() {
    let me = json!({"user": "user:ann", "subject": "ann", "method": "dev", "admin": false});
    let wrong = |answer: &Value, status| api::disagreement("GET", "/v1/me", status, answer);
    assert_eq!(wrong(&me, 200), None);
    assert!(wrong(&me, 201).unwrap().contains("status 201"));
    let mut more = me.clone();
    more["shoeSize"] = json!(43);
    assert!(wrong(&more, 200).unwrap().contains("shoeSize"));
    let mut problem = json!({"type": "https://seikika.com/problems/x", "title": "x",
        "status": 401, "code": "unauthenticated", "detail": "sign in"});
    assert_eq!(wrong(&problem, 401), None);
    assert!(wrong(&problem, 418).unwrap().contains("not documented"));
    problem["code"] = json!("made-up");
    assert!(wrong(&problem, 401).unwrap().contains("made-up"));
    assert_eq!(
        api::tool_disagreement("list_runs", &json!({"runs": []})),
        None
    );
    assert!(api::tool_disagreement("list_runs", &json!({"runs": 1})).is_some());
    assert!(api::tool_disagreement("no_tool", &json!({})).is_some());
}

#[test]
fn a_route_says_whom_it_is_for() {
    for (method, route, audience) in [
        ("GET", "/v1/entities/{id}/docs/{*path}", Some("public")),
        ("HEAD", "/v1/entities", Some("public")),
        ("GET", "/v1/views/home", Some("portal")),
        ("POST", "/v1/ingest", Some("connector")),
        ("DELETE", "/v1/entities", None),
    ] {
        assert_eq!(api::audience(method, route), audience, "{method} {route}");
    }
}

#[test]
fn only_words_for_people_are_left_out_of_the_copy() {
    let schema = json!({"description": "x", "anyOf": [{"title": "x", "type": "null"}],
        "properties": {"title": {"title": "x", "type": "string"}}});
    let copy = json!({"anyOf": [{"type": "null"}], "properties": {"title": {"type": "string"}}});
    assert_eq!(api::without_prose(&schema), copy);
}

/// A contract with one operation, for changes that the real one has no example of.
fn small(input: &Value, answer: &Value) -> Value {
    json!({
        "tools": [{"name": "t", "inputSchema": input}],
        "api": {
            "paths": {"/v1/x": {"post": {
                "x-seikika-audience": "public",
                "parameters": [{"name": "p", "in": "query", "schema": input}],
                "responses": {"200": {"content": {"application/json": {"schema": answer}}}},
            }}},
            "components": {"schemas": {"T": answer}},
            "x-seikika-mcp-tools": {"t": ["#/components/schemas/T"]},
            "x-seikika-problem-codes": {},
        },
    })
}

#[test]
fn a_request_may_only_accept_more_and_an_answer_only_say_more() {
    let any = json!({});
    let text = json!({"type": "string"});
    let number = json!({"type": "integer"});
    let either = json!({"anyOf": [text, number]});
    let date = json!({"type": "string", "format": "date-time"});
    let to_100 = json!({"type": "integer", "minimum": 1, "maximum": 100});
    let to_50 = json!({"type": "integer", "minimum": 1, "maximum": 50});
    let unpromised = json!({"type": "string", "x-seikika-promise": "none"});
    let texts = json!({"type": "array", "items": text});
    let numbers = json!({"type": "array", "items": number});
    // What was, what is now, and what each side says: None when no caller breaks.
    for (was, now, request, answer) in [
        (&text, &text, None, None),
        (&text, &any, None, Some("type was")),
        (&any, &text, Some("type was"), None),
        (&either, &text, Some("no longer accepts one"), None),
        (&text, &either, None, Some("can now look in a way")),
        (&date, &text, None, Some("has another format")),
        (&text, &date, Some("now asks for a format"), None),
        (&to_100, &to_50, Some("accepts a smaller range"), None),
        (&to_50, &to_100, None, None),
        (
            &text,
            &unpromised,
            Some("no longer promised"),
            Some("no longer promised"),
        ),
        (&unpromised, &number, None, None),
        (&texts, &numbers, Some("[]: type was"), Some("[]: type was")),
    ] {
        let of_request = api::breaking(&small(was, &any), &small(now, &any));
        let of_answer = api::breaking(&small(&any, was), &small(&any, now));
        for (found, says) in [(of_request, request), (of_answer, answer)] {
            let told = says.is_none_or(|says| found.iter().any(|f| f.contains(says)));
            assert!(
                told && found.is_empty() == says.is_none(),
                "{was} to {now}: expected {says:?}, found {found:#?}"
            );
        }
    }
}

#[test]
fn a_new_demand_on_a_caller_is_caught() {
    type Edit = fn(&mut Value);
    const POST: &str = "/api/paths/~1v1~1x/post";
    let demands: [(&str, Edit); 3] = [
        ("?p: now required", |d| {
            at(d, &format!("{POST}/parameters/0"))["required"] = json!(true);
        }),
        ("now requires a body", |d| {
            at(d, POST)["requestBody"] = json!({"required": true,
                "content": {"application/json": {"schema": {"type": "object"}}}});
        }),
        ("no longer answers T", |d| {
            *at(d, "/api/x-seikika-mcp-tools/t") = json!([]);
        }),
    ];
    let old = small(&json!({}), &json!({}));
    for (says, edit) in demands {
        let mut new = old.clone();
        edit(&mut new);
        let found = api::breaking(&old, &new);
        assert!(found.iter().any(|f| f.contains(says)), "{says}: {found:#?}");
    }
}

#[test]
fn the_routes_that_are_not_for_callers_are_named_too() {
    let routes = api::routes();
    assert!(routes.contains(&("GET".to_owned(), "/v1/entities".to_owned())));
    assert!(routes.contains(&("*".to_owned(), "/v1/ingest".to_owned())));
}

/// A schema that refers to itself is compared once, and a break inside it is still found.
#[test]
fn a_schema_that_holds_itself_is_compared_to_the_end() {
    let node = |size: &str| {
        json!({"type": "object", "properties": {
            "size": {"type": size},
            "next": {"$ref": "#/components/schemas/T"},
        }})
    };
    let contract = |size: &str| {
        let refers = json!({"$ref": "#/components/schemas/T"});
        let mut doc = small(&json!({}), &refers);
        *at(&mut doc, "/api/components/schemas/T") = node(size);
        doc
    };
    let old = contract("integer");
    assert_eq!(api::breaking(&old, &old), Vec::<String>::new());
    let found = api::breaking(&old, &contract("string"));
    assert!(
        found.iter().any(|f| f.contains(".size: type was")),
        "{found:#?}"
    );
}
