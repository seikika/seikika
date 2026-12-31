//! What a caller of `/v1` can see beyond the shape of an answer: order, page sizes, limits,
//! defaults and what is ignored. `.seikika/contracts/behaviors-http-api.yaml` lists each with its
//! stance. A test here fails when one of them changes, promised or not, so that the change is
//! made on purpose.

use axum::body::Body;
use axum::http::Request;
use seikika_authz::authn::{AuthConfig, Authenticator, Mode, parse_static_pats};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt;

/// More things than any page holds.
const THINGS: usize = 1100;

struct Portal {
    state: Arc<seikika_api::AppState>,
    /// Where the portal keeps its runs.
    runs: PathBuf,
}

impl Drop for Portal {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.runs);
    }
}

impl Portal {
    async fn start() -> Self {
        let name = seikika_exec::run::new_id("behaviors").replace('_', "-");
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": name, "owner": "group:platform", "seikika": "0.21"},
            "connectors": [{"name": "things", "package": "builtin:git-files", "runtime": "remote",
                "records": ["thing"]}],
            "kinds": [{"name": "Thing", "identityFrom": ["connector:things"],
                "fields": {"title": {"type": "string"}, "size": {"type": "number"}},
                "sources": {"default": ["connector:things"]},
                "map": [{"from": "things/thing", "id": "'thing:' + record.name",
                    "set": "{'title': record.name, 'size': record.size}"}]}],
            "scorecards": [{"name": "small", "kind": "Thing", "owner": "group:platform",
                "levels": ["bronze"], "rules": [{"name": "fits", "level": "bronze",
                    "check": "entity.size < 3", "fix": "Make it smaller."}]}],
            "panels": [{"name": "twins", "title": "Twins", "kinds": ["Thing"], "from": "things/thing",
                "key": "record.name", "select": "'nobody'", "show": "{'title': record.name}"}],
            "actions": [{"name": "touch", "kind": "Thing", "description": "Does nothing at all.",
                "inputs": {"type": "object"}, "approval": "['user:bob']", "unverified": true,
                "executor": {"type": "command", "run": ["true"]}}],
        });
        let (manifest, problems) = seikika_model::validate_manifest(&document, "seikika.yaml");
        assert!(problems.is_empty(), "{problems:?}");
        let mut store = seikika_store::MemStore::new();
        let records: Vec<Value> = (0..THINGS)
            .rev()
            .map(|n| {
                json!({"type": "record", "kind": "thing", "externalId": format!("{n}"),
                    "data": {"name": format!("t{n}"), "size": n}})
            })
            .collect();
        store.ingest("things", &records);
        let mut auth = AuthConfig::from_env(Mode::Dev);
        (auth.static_pats, auth.pat_limits, _) =
            parse_static_pats("cyd=tbx_reads;scope=read, cyd=tbx_report;scope=report:read");
        let state = seikika_api::app_state_with(
            manifest.unwrap(),
            &document,
            Arc::new(seikika_store::SharedMem(Mutex::new(store))),
            None,
            seikika_api::Config {
                capabilities: seikika_serve::server::capabilities(),
                ..Default::default()
            },
            Authenticator::new(auth, None),
            None,
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        tokio::spawn(seikika_api::serve(state.clone(), listener));
        state.wait_for(1, Duration::from_secs(20)).await.unwrap();
        Self {
            state,
            runs: seikika_api::actions::served_dir(&name),
        }
    }

    async fn ask(&self, method: &str, path: &str, user: &str, body: &Value) -> (u16, Value) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("x-seikika-user", user)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let router = seikika_api::routes::router(self.state.clone());
        let answer = router.oneshot(request).await.unwrap();
        let status = answer.status().as_u16();
        let bytes = axum::body::to_bytes(answer.into_body(), usize::MAX).await;
        let value = serde_json::from_slice(&bytes.unwrap()).unwrap_or_default();
        (status, value)
    }

    /// A read that must succeed.
    async fn get(&self, path: &str) -> Value {
        let (status, value) = self.ask("GET", path, "ann", &Value::Null).await;
        assert_eq!(status, 200, "{path}: {value}");
        value
    }

    /// A run of `touch` that waits for approval.
    async fn waiting_run(&self) -> String {
        let mut body = json!({"entity": "thing:t1", "inputs": {}});
        let (_, preview) = self
            .ask("POST", "/v1/actions/touch/previews", "ann", &body)
            .await;
        body["confirm_token"] = preview["confirm_token"].clone();
        let (status, run) = self
            .ask("POST", "/v1/actions/touch/runs", "ann", &body)
            .await;
        assert_eq!(
            (status, &run["state"]),
            (202, &json!("awaiting_approval")),
            "{run}"
        );
        run["id"].as_str().unwrap().to_owned()
    }
}

fn ids(page: &Value) -> Vec<&str> {
    let items = page["items"].as_array().unwrap().iter();
    items.map(|e| e["id"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn entities_come_in_order_of_their_ids() {
    let portal = Portal::start().await;
    let (mut read, mut cursor) = (Vec::new(), String::new());
    loop {
        let page = portal
            .get(&format!("/v1/entities?kind=Thing&limit=400{cursor}"))
            .await;
        read.extend(ids(&page).into_iter().map(str::to_owned));
        match page["next_cursor"].as_str() {
            Some(next) => cursor = format!("&cursor={next}"),
            None => break,
        }
    }
    assert_eq!(read.len(), THINGS);
    // By code point: `t10` comes before `t2`.
    assert!(read.is_sorted(), "{read:?}");
}

#[tokio::test]
async fn an_entity_page_has_100_unless_asked_and_never_over_1000() {
    let portal = Portal::start().await;
    for (limit, items) in [("", 100), ("&limit=0", 1), ("&limit=5000", 1000)] {
        let page = portal.get(&format!("/v1/entities?kind=Thing{limit}")).await;
        assert_eq!(ids(&page).len(), items, "{limit}");
    }
}

#[tokio::test]
async fn any_text_is_taken_as_an_entity_cursor() {
    let portal = Portal::start().await;
    let page = portal
        .get("/v1/entities?kind=Thing&cursor=thing:t5&limit=1")
        .await;
    assert_eq!(ids(&page), ["thing:t50"]);
    let page = portal.get("/v1/entities?kind=Thing&cursor=zzz").await;
    assert_eq!((ids(&page).len(), &page["next_cursor"]), (0, &Value::Null));
}

#[tokio::test]
async fn an_unknown_parameter_is_ignored() {
    let portal = Portal::start().await;
    let misspelled = portal.get("/v1/entities?kindd=Nothing&limit=1000").await;
    let plain = portal.get("/v1/entities?limit=1000").await;
    assert_eq!(misspelled["items"], plain["items"]);
}

#[tokio::test]
async fn a_value_that_means_nothing_gives_an_empty_list() {
    let portal = Portal::start().await;
    assert!(ids(&portal.get("/v1/entities?kind=Nothing").await).is_empty());
    for query in ["level=platinum", "rule=fits&outcome=banana"] {
        let found = portal.get(&format!("/v1/scorecards/small?{query}")).await;
        assert_eq!(
            (&found["count"], &found["entities"]),
            (&json!(0), &json!([])),
            "{query}"
        );
    }
}

#[tokio::test]
async fn a_direction_that_means_nothing_is_both_and_depth_stays_within_three() {
    let portal = Portal::start().await;
    let sideways = portal
        .get("/v1/entities/thing:t1/graph?direction=sideways")
        .await;
    let both = portal
        .get("/v1/entities/thing:t1/graph?direction=both")
        .await;
    assert_eq!(sideways["edges"], both["edges"]);
    portal.get("/v1/entities/thing:t1/graph?depth=99").await;
}

#[tokio::test]
async fn a_filter_that_fails_on_an_entity_leaves_it_out() {
    let portal = Portal::start().await;
    let small = portal
        .get("/v1/entities?filter=entity.size%20%3C%202")
        .await;
    assert_eq!(ids(&small), ["thing:t0", "thing:t1"]);
    let none = portal
        .get("/v1/entities?filter=entity.nothing%20%3C%202")
        .await;
    assert!(ids(&none).is_empty());
}

#[tokio::test]
async fn an_unknown_field_name_is_left_out_without_a_word() {
    let portal = Portal::start().await;
    let thing = portal
        .get("/v1/entities/thing:t1?fields=nothing,size")
        .await;
    assert_eq!(thing["fields"], json!({"size": 1}));
    assert_eq!(thing["provenance"].as_object().unwrap().len(), 2, "not cut");
}

#[tokio::test]
async fn scorecard_results_come_whole_and_in_order_of_id() {
    let portal = Portal::start().await;
    let failing = portal.get("/v1/scorecards/small?rule=fits").await;
    let failing = failing["entities"].as_array().unwrap();
    assert_eq!(
        failing.len(),
        THINGS - 3,
        "`fail` is meant without `outcome`"
    );
    assert!(failing.is_sorted_by_key(|e| e["id"].as_str().unwrap().to_owned()));
}

#[tokio::test]
async fn search_gives_20_unless_asked_and_never_over_100() {
    let portal = Portal::start().await;
    for (limit, items) in [("", 20), ("&limit=0", 1), ("&limit=5000", 100)] {
        let found = portal.get(&format!("/v1/search?q=t1{limit}")).await;
        assert_eq!(found["items"].as_array().unwrap().len(), items, "{limit}");
        assert!(found["total"].as_u64() > Some(100), "the total isn't cut");
    }
}

#[tokio::test]
async fn runs_come_oldest_first_and_all_at_once() {
    let portal = Portal::start().await;
    let mut asked = Vec::new();
    for _ in 0..4 {
        asked.push(portal.waiting_run().await);
        // A run's time is in whole seconds.
        tokio::time::sleep(Duration::from_millis(1010)).await;
    }
    let runs = portal.get("/v1/runs").await;
    let listed = runs["runs"].as_array().unwrap().iter();
    let listed: Vec<_> = listed.map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(listed, asked);
}

#[tokio::test]
async fn an_approval_without_a_decision_approves() {
    let portal = Portal::start().await;
    let run = portal.waiting_run().await;
    let path = format!("/v1/runs/{run}/approvals");
    let (status, run) = portal
        .ask("POST", &path, "bob", &json!({"note": "?"}))
        .await;
    assert_eq!(status, 200, "{run}");
    assert_eq!(run["approval"]["approved_by"], json!(["user:bob"]));
}

#[tokio::test]
async fn each_answer_says_whom_it_is_for() {
    let portal = Portal::start().await;
    for (path, audience) in [
        ("/v1/entities", Some("public")),
        ("/v1/entities/thing:none", Some("public")),
        ("/v1/openapi.json", Some("public")),
        ("/v1/connectors", Some("preview")),
        ("/v1/views/home", Some("portal")),
        ("/healthz", None),
    ] {
        let request = Request::get(path).header("x-seikika-user", "ann");
        let router = seikika_api::routes::router(portal.state.clone());
        let answer = router
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let said = answer.headers().get(seikika_api::contract::AUDIENCE);
        assert_eq!(said.map(|v| v.to_str().unwrap()), audience, "{path}");
    }
}

#[tokio::test]
async fn a_path_of_no_api_version_is_a_problem_and_not_a_page() {
    let portal = Portal::start().await;
    for path in ["/v1", "/v1/nothing", "/v2/entities", "/v1/entities/a/b/c"] {
        let (status, problem) = portal.ask("GET", path, "ann", &Value::Null).await;
        assert_eq!(
            (status, &problem["code"]),
            (404, &json!("not-found")),
            "{path}"
        );
    }
}

/// Values that a caller might send for any parameter, sensible or not.
const VALUES: [&str; 16] = [
    "",
    "0",
    "1",
    "-1",
    "99999999999999999999",
    "true",
    "Thing",
    "thing:t1",
    "small",
    "small/fits",
    "fits",
    "size",
    "entity.size%20%3E%201",
    "((",
    "%00%F0%9F%8C%B1",
    "both",
];

/// Reads made up from the contract itself: every documented parameter with values that fit and
/// values that don't. A debug build answers 500 when an answer leaves the contract.
#[tokio::test]
async fn made_up_reads_are_answered_within_the_contract() {
    let portal = Portal::start().await;
    // A small generator with a fixed seed, so a failure repeats.
    let mut state = 0x2026_1231_u64;
    let mut pick = |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % n as u64).unwrap()
    };
    let paths = seikika_model::api::document()["paths"].as_object().unwrap();
    let mut asked = 0;
    let mut wrong = Vec::new();
    for (path, item) in paths {
        let Some(read) = item.get("get") else {
            continue;
        };
        for _ in 0..40 {
            let (mut uri, mut query) = (path.clone(), Vec::new());
            for p in read["parameters"].as_array().into_iter().flatten() {
                let name = p["name"].as_str().unwrap();
                let mut value = VALUES[pick(VALUES.len())];
                if p["in"] == "path" {
                    // Mostly something that exists, or nothing below is reached.
                    if pick(4) > 0 {
                        value = if path.starts_with("/v1/entities") {
                            "thing:t1"
                        } else {
                            "small"
                        };
                    }
                    let value = if value.is_empty() { "x" } else { value };
                    uri = uri.replace(&format!("{{{name}}}"), &value.replace('/', "%2F"));
                } else if name != "min_snapshot" && pick(3) == 0 {
                    // `min_snapshot` waits for a catalog that never comes.
                    query.push(format!("{name}={value}"));
                }
            }
            let uri = format!("{uri}?{}", query.join("&"));
            let (status, answer) = portal.ask("GET", &uri, "ann", &Value::Null).await;
            asked += 1;
            if status == 500 || !answer.is_object() {
                wrong.push(format!("{status} {uri}: {answer}"));
            }
        }
    }
    assert!(asked > 1000, "only {asked} reads");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A program tells an empty panel from an unread one by `sources[].state`.
#[tokio::test]
async fn a_panel_without_lines_names_no_problem() {
    let portal = Portal::start().await;
    let panel = portal.get("/v1/entities/thing:t1/panels/twins").await;
    assert_eq!(panel["items"], json!([]), "{panel}");
    assert_eq!(panel["sources"][0]["state"], "unread", "{panel}");
    assert!(panel.get("problem").is_none(), "{panel}");
}

/// The CLI's read commands call these tools, so a script that only reads needs no wider token.
/// An agent that stops at the first answer decides on what is in it.
#[tokio::test]
async fn an_agent_gets_200_entities_of_a_query_and_20_of_a_search_unless_asked() {
    let portal = Portal::start().await;
    for (tool, arguments, items) in [
        ("query", json!({"kind": "Thing"}), 200),
        ("query", json!({"kind": "Thing", "limit": 3}), 3),
        ("search", json!({"query": "t1"}), 20),
        ("search", json!({"query": "t1", "limit": 3}), 3),
    ] {
        let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments}});
        let (_, answer) = portal.ask("POST", "/mcp", "ann", &call).await;
        let page = &answer["result"]["structuredContent"];
        assert_eq!(ids(page).len(), items, "{tool} {arguments}");
    }
}

/// Each call is checked as the `/v1` request that it makes.
#[tokio::test]
async fn a_token_that_only_reads_uses_the_tools_that_only_read() {
    let portal = Portal::start().await;
    let call = async |token: &str, message: Value| {
        let request = Request::post("/mcp")
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(message.to_string()))
            .unwrap();
        let router = seikika_api::routes::router(portal.state.clone());
        let answer = router.oneshot(request).await.unwrap();
        let status = answer.status().as_u16();
        let bytes = axum::body::to_bytes(answer.into_body(), usize::MAX).await;
        let value: Value = serde_json::from_slice(&bytes.unwrap()).unwrap();
        (status, value)
    };
    let tool = |name: &str, arguments: Value| {
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": name, "arguments": arguments}})
    };
    for (name, arguments) in [
        ("get", json!({"id": "thing:t1"})),
        (
            "query",
            json!({"kind": "Thing", "filter": "entity.size == 1"}),
        ),
        ("search", json!({"query": "t1"})),
        ("scorecard_status", json!({"id": "thing:t1"})),
        ("list_actions", json!({"id": "thing:t1"})),
    ] {
        let (status, answer) = call("tbx_reads", tool(name, arguments)).await;
        assert_eq!(status, 200, "{name}: {answer}");
        assert_eq!(answer["result"]["isError"], false, "{name}: {answer}");
    }

    let run = portal.waiting_run().await;
    let everything = json!({"id": "thing:t1", "action": "touch", "inputs": {}, "run": run,
        "confirm_token": "x", "caseId": "x", "rubric": "x"});
    let decision = json!({"assignment": "x", "revision": "x", "caseId": "x", "eventId": "x",
        "action": "reject", "reason": "x"});
    let tools = seikika_api::mcp::builtin_tools(&seikika_serve::server::capabilities());
    let mut refused = Vec::new();
    for definition in tools.as_array().unwrap() {
        let name = definition["name"].as_str().unwrap();
        // This one reads its body before it asks who is calling.
        let arguments = match name {
            "record_standard_decision" => decision.clone(),
            _ => everything.clone(),
        };
        let (_, answer) = call("tbx_reads", tool(name, arguments)).await;
        let code = &answer["result"]["structuredContent"]["code"];
        if code == "insufficient-scope" {
            refused.push(name.to_owned());
        }
    }
    // Exactly those that make a `/v1` request which the scope refuses. A new tool that writes
    // belongs in this list.
    let writes = [
        "preview_action",
        "run_action",
        "get_run",
        "record_standard_decision",
    ];
    refused.sort_unstable();
    let mut writes = writes.map(str::to_owned);
    writes.sort_unstable();
    assert_eq!(refused, writes);

    let (status, answer) = call("tbx_report", tool("get", json!({"id": "thing:t1"}))).await;
    assert_eq!(
        (status, &answer["code"]),
        (403, &json!("insufficient-scope"))
    );
}
