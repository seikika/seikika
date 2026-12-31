//! What requests leave in the log. The writer does not run here: `Portal::events` does its work,
//! so what is asserted is exactly what it would store.

use super::*;
use axum::body::{Body, to_bytes};
use seikika_authz::Tuple;
use seikika_authz::graph::TupleGraph;
use serde_json::json;
use tower::ServiceExt;

/// Dave administers the portal, Alice owns payments-api, and nobody else may see it.
const HERS: &str = "repository:payments-api";
/// Alice may not see this one.
const HIDDEN: &str = "repository:platform-infra";

/// OpenFGA's model, answered from the tuples that were published last.
struct Rules(Value, Mutex<Vec<Value>>);

impl Rules {
    fn answer(&self, user: &str, relation: &str, object: &str) -> Result<bool, String> {
        let graph = TupleGraph::new(&self.0, &self.1.lock().unwrap());
        let answer = graph.check(user, relation, object);
        answer.map_err(|undecided| format!("{undecided:?}"))
    }
}

#[async_trait::async_trait]
impl seikika_authz::Authorizer for Rules {
    async fn check(&self, user: &str, relation: &str, object: &str) -> Result<bool, String> {
        self.answer(user, relation, object)
    }
    async fn batch_check(&self, checks: &[Tuple]) -> Result<Vec<bool>, String> {
        let checks = checks.iter();
        checks.map(|c| self.answer(&c.0, &c.1, &c.2)).collect()
    }
    async fn list_objects(&self, _: &str, _: &str, _: &str) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    fn model(&self) -> &Value {
        &self.0
    }
    fn graph(&self, tuples: &[Value]) -> Option<TupleGraph> {
        *self.1.lock().unwrap() = tuples.to_vec();
        Some(TupleGraph::new(&self.0, tuples))
    }
    async fn sync_tuples(&self, _: &[Tuple], _: &[Tuple]) -> Result<(), String> {
        Ok(())
    }
}

struct Portal(Arc<AppState>);

impl Drop for Portal {
    fn drop(&mut self) {
        let served = crate::actions::served_dir(&self.0.manifest.portal.name);
        let _ = std::fs::remove_dir_all(served);
    }
}

impl Portal {
    async fn start() -> Self {
        Self::start_on(None).await
    }

    async fn start_on(pg: Option<seikika_store::PgStore>) -> Self {
        let example = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let example = example.join("../../examples/reference-portal");
        let document = seikika_model::load::load(&example).unwrap().document;
        // Runs are kept on this machine under the portal's name, so each test has its own.
        let name = seikika_exec::run::new_id("audit").replace('_', "-");
        let document = document.to_string();
        let document = document.replace("portal:acme", &format!("portal:{name}"));
        let mut document: Value = serde_json::from_str(&document).unwrap();
        document["portal"]["name"] = json!(name);
        document["audit"] = json!({"readers": ["group:security"]});
        let touch = json!({"name": "touch", "kind": "Repository", "description": "Do nothing.",
            "inputs": {"type": "object", "properties": {"note": {"type": "string"}}},
            "permission": "can_install_apps", "unverified": true,
            "executor": {"type": "command", "run": ["true"]}});
        document["actions"].as_array_mut().unwrap().push(touch);
        let (manifest, problems) = seikika_model::validate_manifest(&document, "seikika.yaml");
        assert!(problems.is_empty(), "{problems:?}");
        let dsl = std::fs::read_to_string(example.join("authz/model.fga")).unwrap();
        let owners = dsl.replace(
            "define can_view: viewer from portal",
            "define can_view: member from owner or admin from portal",
        );
        assert_ne!(dsl, owners);
        let model = seikika_authz::fga_dsl::to_json(&owners).unwrap();
        let rules = Rules(model, Mutex::default());
        let store = seikika_store::load_fixtures(&example).unwrap();
        let config = seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev);
        let state = crate::app_state_with(
            manifest.unwrap(),
            &document,
            Arc::new(seikika_store::SharedMem(Mutex::new(store))),
            pg,
            crate::Config {
                debounce: Duration::from_millis(1),
                ..Default::default()
            },
            seikika_authz::authn::Authenticator::new(config, None),
            Some(Arc::new(rules)),
        );
        crate::actions::restore(&state).await.unwrap();
        tokio::spawn(state.clone().run_snapshot_loop());
        state.wait_for(1, Duration::from_secs(20)).await.unwrap();
        Self(state)
    }

    fn request(method: &str, uri: &str, who: &str, body: &Value) -> Request {
        let request = axum::http::Request::builder().method(method).uri(uri);
        let request = match who {
            "" => request,
            token if token.starts_with("tbx_") => {
                request.header("authorization", format!("Bearer {token}"))
            }
            user => request.header("x-seikika-user", user),
        };
        let request = request.header("content-type", "application/json");
        request.body(Body::from(body.to_string())).unwrap()
    }

    async fn send(&self, request: Request) -> (u16, Value) {
        let router = crate::routes::router(self.0.clone());
        let answer = router.oneshot(request).await.unwrap();
        let status = answer.status().as_u16();
        let body = to_bytes(answer.into_body(), 1 << 24).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap_or_default())
    }

    async fn ask(&self, method: &str, uri: &str, who: &str, body: Value) -> (u16, Value) {
        self.send(Self::request(method, uri, who, &body)).await
    }

    /// The events since the last call.
    async fn events(&self) -> Vec<Value> {
        let mut kept = self.0.audit.kept.lock().await;
        while let Ok(sent) = kept.receiver.try_recv() {
            if let Sent::Event {
                event,
                missing,
                always,
                apart,
                ..
            } = sent
            {
                kept.take(&self.0, *event, missing, always, apart, None);
            }
        }
        kept.settle();
        let events = kept.unstored.drain(..);
        events
            .map(|(e, _)| serde_json::to_value(e).unwrap())
            .collect()
    }

    /// The one event since the last call.
    async fn event(&self) -> Value {
        let events = self.events().await;
        assert_eq!(events.len(), 1, "{events:#?}");
        events.into_iter().next().unwrap()
    }
}

fn brief(event: &Value) -> [&str; 5] {
    let actor = &event["actor"];
    [
        &event["event"],
        &event["outcome"],
        &event["reason"],
        &actor["user"],
        &event["target"],
    ]
    .map(|v| v.as_str().unwrap_or("-"))
}

#[tokio::test]
async fn reads_leave_nothing_unless_they_are_refused() {
    let portal = Portal::start().await;
    for uri in ["/v1/entities", "/v1/me", &format!("/v1/entities/{HERS}")] {
        assert_eq!(portal.ask("GET", uri, "alice", json!(null)).await.0, 200);
    }
    // Before signing in, a page asks and is told to.
    assert_eq!(portal.ask("GET", "/v1/me", "", json!(null)).await.0, 401);
    assert_eq!(portal.events().await, Vec::<Value>::new());
    // No page asks for these.
    for (uri, name) in [("/mcp", "mcp"), ("/v1/ingest", "ingest")] {
        let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "get", "arguments": {"id": HERS}}});
        let (status, _) = portal.ask("POST", uri, "", call).await;
        assert_eq!(status, 401, "{uri}");
        assert_eq!(portal.event().await["event"], name);
    }
}

#[tokio::test]
async fn every_way_to_ask_for_a_hidden_entity_is_recorded_and_names_it() {
    let portal = Portal::start().await;
    for uri in [
        format!("/v1/scorecards/ownership?entity={HIDDEN}"),
        format!("/v1/actions?entity={HIDDEN}"),
        format!("/v1/actions/touch/options/note?entity={HIDDEN}"),
    ] {
        let (status, _) = portal.ask("GET", &uri, "alice", json!(null)).await;
        assert_eq!(status, 404, "{uri}");
        let event = portal.event().await;
        let refused = ["read", "refused", "hidden", "user:alice", HIDDEN];
        assert_eq!(brief(&event), refused, "{uri}");
    }
}

#[tokio::test]
async fn the_portals_own_reads_are_no_changes_and_their_refusals_are_recorded() {
    let portal = Portal::start().await;
    let ask = async |who: &str, body: Value| portal.ask("POST", "/v1/graphql", who, body).await;
    let of = |name: &str, id: &str| json!({"operationName": name, "variables": {"id": id}});
    let page = json!([of("PortalStatus", ""), of("EntityTools", HERS)]);
    assert_eq!(ask("alice", page).await.0, 200);
    // Before signing in, a page asks and is told to.
    assert_eq!(ask("", of("PortalStatus", "")).await.0, 401);
    // What is not there is not worth an event.
    let missing = "repository:nothing-here";
    assert_eq!(ask("alice", of("Ownership", missing)).await.0, 404);
    assert_eq!(portal.events().await, Vec::<Value>::new());

    // One of them answers null, one is refused by itself, and both are in a group that is not.
    let refused = ["read", "refused", "hidden", "user:alice", HIDDEN];
    for name in ["EntityTools", "Ownership"] {
        let alone = |id: &str| ask("alice", of(name, id));
        let (hidden, none) = (alone(HIDDEN).await, alone(missing).await);
        assert_eq!(hidden.0, none.0, "{name}");
        let same = hidden.1.to_string().replace(HIDDEN, missing);
        assert_eq!(same, none.1.to_string(), "{name}");
        let event = portal.event().await;
        assert_eq!(brief(&event), refused, "{name}");
        assert_eq!(event["detail"]["operation"], name);
    }
    let group = json!([
        of("PortalStatus", ""),
        of("Ownership", HIDDEN),
        of("EntityTools", HIDDEN)
    ]);
    let (status, answer) = ask("alice", group).await;
    assert_eq!(status, 200, "{answer}");
    let events = portal.events().await;
    assert!(!events.is_empty());
    assert!(events.iter().all(|e| brief(e) == refused), "{events:#?}");
    let named = events
        .iter()
        .any(|e| e["detail"]["operation"] == "Ownership");
    assert!(named, "{events:#?}");

    let (status, _) = ask("alice", of("PortalOperations", "")).await;
    assert_eq!(status, 403);
    let event = portal.event().await;
    assert_eq!(
        brief(&event)[..4],
        ["read", "refused", "forbidden", "user:alice"]
    );
    assert_eq!(event["detail"]["operation"], "PortalOperations");
}

#[tokio::test]
async fn what_may_have_happened_is_not_buried_by_a_flood() {
    let portal = Portal::start().await;
    for n in 0..100 {
        // Another header does not make another event.
        let uri = format!("/v1/entities/{HIDDEN}?n={}", n % 2);
        let mut request = Portal::request("GET", &uri, "alice", &json!(null));
        let from = format!("203.0.113.{n}").parse().unwrap();
        request.headers_mut().insert("x-forwarded-for", from);
        portal.send(request).await;
    }
    assert_eq!(portal.event().await["count"], 100);

    // She is over her limit, and leaves before the answer to a change.
    for n in 0..EACH + 5 {
        let uri = format!("/v1/entities/n{n}/refresh");
        portal.ask("POST", &uri, "alice", json!(null)).await;
    }
    let log = &portal.0.audit;
    for _ in 0..3 {
        let mut event = Event::new("run.decide", Outcome::Unknown);
        event.target = Some("run_1".into());
        event.actor = Some(Actor {
            user: Some("user:alice".into()),
            ..Actor::default()
        });
        assert!(known(&event));
        log.send(event, None, true, true, None);
    }
    let events = portal.events().await;
    let decided = events.iter().filter(|e| e["target"] == "run_1");
    assert_eq!(decided.count(), 3);
}

#[test]
fn only_addresses_are_kept_of_what_a_client_forwards() {
    let of = |lines: &[&str]| {
        let mut headers = HeaderMap::new();
        for line in lines {
            headers.append("x-forwarded-for", line.parse().unwrap());
        }
        forwarded(&headers)
    };
    assert_eq!(of(&[]), None);
    assert_eq!(
        of(&["Bearer hunter2, 6.6.6.6", "203.0.113.9:80, 2001:db8::1"]).unwrap(),
        "invalid, 6.6.6.6, 203.0.113.9:80, 2001:db8::1"
    );
    // What the nearest proxy added comes last.
    let many = vec!["10.0.0.1"; 60].join(",");
    let kept = of(&[&many, "203.0.113.9"]).unwrap();
    assert!(kept.ends_with("203.0.113.9") && kept.matches("10.0.0.1").count() == 4);
}

#[tokio::test]
async fn an_entity_that_is_hidden_is_recorded_and_answered_as_one_that_is_missing() {
    let portal = Portal::start().await;
    let missing = "repository:nothing-here";
    let ways = [
        ("GET", "", json!(null), "read"),
        ("GET", "/view", json!(null), "read"),
        ("GET", "/history", json!(null), "read"),
        ("GET", "/graph", json!(null), "read"),
        ("PUT", "/native/tier", json!({"value": "1"}), "field.write"),
        ("POST", "/refresh", json!(null), "entity.refresh"),
    ];
    for (method, rest, body, name) in ways {
        let ask = async |id: &str| {
            let uri = format!("/v1/entities/{id}{rest}");
            let (status, answer) = portal.ask(method, &uri, "alice", body.clone()).await;
            (status, answer.to_string().replace(id, "ID"))
        };
        assert_eq!(ask(HIDDEN).await, ask(missing).await, "{method} {rest}");
        let events = portal.events().await;
        if rest == "/history" {
            // Without a database there is no history, for anybody.
            continue;
        }
        let seen: Vec<_> = events.iter().map(brief).collect();
        let refused = [name, "refused", "hidden", "user:alice", HIDDEN];
        let mut wanted = vec![refused];
        if method != "GET" {
            wanted.push([name, "failed", "not-found", "user:alice", missing]);
        }
        assert_eq!(seen, wanted, "{method} {rest}");
    }
}

#[tokio::test]
async fn a_write_names_the_field_and_neither_its_value_nor_the_reason() {
    let portal = Portal::start().await;
    let uri = format!("/v1/entities/{HERS}/native/tier");
    let body = json!({"value": "s3cr3t-value", "reason": "a-private-reason"});
    let (status, _) = portal.ask("PUT", &uri, "alice", body.clone()).await;
    assert_eq!(status, 403);
    let event = portal.event().await;
    let refused = ["field.write", "refused", "forbidden", "user:alice", HERS];
    assert_eq!(brief(&event), refused);
    assert_eq!(event["detail"], json!({"field": "tier"}));

    let (status, answer) = portal.ask("PUT", &uri, "dave", body).await;
    assert_eq!(status, 202, "{answer}");
    let event = portal.event().await;
    let done = ["field.write", "success", "-", "user:dave", HERS];
    assert_eq!(brief(&event), done);
    let route = &event["request"]["route"];
    assert_eq!(route, "/v1/entities/{id}/native/{field}");
    let text = event.to_string();
    assert!(
        !text.contains("s3cr3t") && !text.contains("private"),
        "{text}"
    );
}

#[tokio::test]
async fn a_token_is_named_by_its_id_and_never_shown() {
    let portal = Portal::start().await;
    let token = "tbx_000000000000000000000000000000000000000000000000";
    let (status, _) = portal.ask("GET", "/v1/entities", token, json!(null)).await;
    assert_eq!(status, 401);
    let event = portal.event().await;
    assert_eq!(event["reason"], "invalid-credentials");
    let id = seikika_authz::authn::pat_id(token).unwrap();
    assert_eq!(event["actor"], json!({"method": "pat", "credential": id}));
    assert!(!event.to_string().contains(token));

    // Another credential could be a secret of any form, so nothing of it is kept.
    let mut request = Portal::request("GET", "/v1/entities", "", &json!(null));
    let bearer = "Bearer hunter2-hunter2".parse().unwrap();
    request.headers_mut().insert("authorization", bearer);
    assert_eq!(portal.send(request).await.0, 401);
    let event = portal.event().await;
    assert!(!event.to_string().contains("hunter2"), "{event}");
}

#[tokio::test]
async fn an_action_is_followed_from_its_request_to_its_end() {
    let portal = Portal::start().await;
    let inputs = json!({"note": "do-not-log-me"});
    let body = json!({"entity": HERS, "inputs": inputs});
    let (status, preview) = portal
        .ask("POST", "/v1/actions/touch/previews", "alice", body)
        .await;
    assert_eq!(status, 200, "{preview}");
    assert_eq!(portal.events().await, Vec::<Value>::new());

    let token = &preview["confirm_token"];
    let body = json!({"entity": HERS, "inputs": inputs, "confirm_token": token});
    let (status, run) = portal
        .ask("POST", "/v1/actions/touch/runs", "alice", body.clone())
        .await;
    assert_eq!(status, 202, "{run}");
    let mut events = Vec::new();
    for _ in 0..500 {
        events.extend(portal.events().await);
        if events.len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let id = run["id"].as_str().unwrap();
    let asked = ["action.run", "success", "-", "user:alice", HERS];
    let find = |name: &str| events.iter().find(|e| e["event"] == name).unwrap();
    let event = find("action.run");
    assert_eq!(brief(event), asked);
    assert_eq!(event["detail"]["action"], "touch");
    assert_eq!(event["detail"]["run"], id);
    let event = find("run.finish");
    assert_eq!(event["target"], id);
    assert_eq!(event["actor"]["method"], "portal");
    assert_eq!(event["detail"]["entity"], HERS);
    // Nothing checked what it did.
    assert_eq!(event["outcome"], "unknown");
    assert!(!json!(events).to_string().contains("do-not-log-me"));

    // The token admits one run.
    let (status, _) = portal
        .ask("POST", "/v1/actions/touch/runs", "alice", body)
        .await;
    assert_eq!(status, 409);
    assert_eq!(portal.event().await["reason"], "token-used");

    // On an entity that she may not see, and one that is not there.
    for (entity, outcome) in [(HIDDEN, "refused"), ("repository:nothing-here", "failed")] {
        let body = json!({"entity": entity, "inputs": {}, "confirm_token": "x"});
        portal
            .ask("POST", "/v1/actions/touch/runs", "alice", body)
            .await;
        let event = portal.event().await;
        assert_eq!(event["outcome"], outcome, "{event}");
        assert_eq!(event["target"], entity);
    }
    // Whose run it is, is hidden with its entity.
    let decide = format!("/v1/runs/{id}/approvals");
    let (status, _) = portal
        .ask("POST", &decide, "carol", json!({"decision": "approve"}))
        .await;
    assert_eq!(status, 404);
    let event = portal.event().await;
    assert_eq!(brief(&event)[..3], ["run.decide", "refused", "hidden"]);
}

#[tokio::test]
async fn a_tool_call_is_recorded_once_and_as_one() {
    let portal = Portal::start().await;
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "get", "arguments": {"id": HIDDEN}}});
    let mut request = Portal::request("POST", "/mcp", "alice", &call);
    let peer = Peer("192.0.2.7".parse().unwrap());
    request.extensions_mut().insert(peer);
    let forwarded = "203.0.113.9".parse().unwrap();
    request.headers_mut().insert("x-forwarded-for", forwarded);
    assert_eq!(portal.send(request).await.0, 200);
    let events = portal.events().await;
    assert!(!events.is_empty());
    for event in &events {
        assert_eq!(brief(event)[..3], ["read", "refused", "hidden"]);
        assert_eq!(event["request"]["via"], "mcp");
        assert_eq!(event["request"]["address"], "192.0.2.7");
        assert_eq!(event["request"]["forwarded_for"], "203.0.113.9");
    }
}

#[tokio::test]
async fn refusals_alike_are_one_event_and_a_flood_stays_small() {
    let portal = Portal::start().await;
    let read = async |name: &str| {
        let uri = format!("/v1/entities/{name}");
        portal.ask("GET", &uri, "tbx_unknown", json!(null)).await.0
    };
    for _ in 0..30 {
        assert_eq!(read("a").await, 401);
    }
    let event = portal.event().await;
    assert_eq!(event["count"], 30);
    assert!(event["last_at"].as_str() >= event["at"].as_str());

    for n in 0..500 {
        read(&format!("n{n}")).await;
    }
    let events = portal.events().await;
    assert_eq!(events.len(), EACH + 1);
    let counted: u64 = events.iter().map(|e| e["count"].as_u64().unwrap()).sum();
    assert_eq!(counted, 500);
    let rest = events.iter().find(|e| e["reason"] == MANY).unwrap();
    assert_eq!(rest["count"], 480);
    assert!(rest.get("target").is_none() && rest.get("actor").is_none());
}

#[tokio::test]
async fn one_who_floods_the_log_does_not_hide_another() {
    let portal = Portal::start().await;
    for n in 0..100 {
        let uri = format!("/v1/entities/n{n}");
        portal.ask("GET", &uri, "tbx_unknown", json!(null)).await;
    }
    let uri = format!("/v1/entities/{HIDDEN}");
    portal.ask("GET", &uri, "alice", json!(null)).await;
    let events = portal.events().await;
    let hers = events.iter().find(|e| e["actor"]["user"] == "user:alice");
    assert_eq!(hers.unwrap()["target"], HIDDEN);
}

#[tokio::test]
async fn a_caller_who_leaves_before_the_answer_leaves_an_event() {
    let portal = Portal::start().await;
    let uri = format!("/v1/entities/{HERS}/native/tier");
    let body = futures_util::stream::pending::<Result<axum::body::Bytes, std::io::Error>>();
    let request = axum::http::Request::put(&uri)
        .header("x-seikika-user", "dave")
        .header("content-type", "application/json")
        .body(Body::from_stream(body))
        .unwrap();
    let left = tokio::time::timeout(Duration::from_millis(200), portal.send(request));
    assert!(left.await.is_err());
    let event = portal.event().await;
    assert_eq!(event["event"], "field.write");
    assert_eq!(event["outcome"], "unknown");
    assert_eq!(event["target"], HERS);
}

#[tokio::test]
async fn text_from_outside_cannot_write_another_line_or_break_the_database() {
    let portal = Portal::start().await;
    let uri = format!("/v1/entities/{HERS}%0A%00x/native/tier");
    let body = json!({"value": "1"});
    portal.ask("PUT", &uri, "dave", body).await;
    let event = portal.event().await;
    let target = event["target"].as_str().unwrap();
    assert_eq!(target, format!("{HERS}\u{fffd}\u{fffd}x"));
}

#[tokio::test]
async fn an_administrator_who_acts_is_named() {
    let portal = Portal::start().await;
    let said = json!({"title": "Moving-house"});
    let (status, _) = portal
        .ask("POST", "/v1/announcements", "alice", said.clone())
        .await;
    assert_eq!(status, 403);
    let event = portal.event().await;
    let refused = [
        "announcement.send",
        "refused",
        "forbidden",
        "user:alice",
        "-",
    ];
    assert_eq!(brief(&event), refused);
    let (status, sent) = portal.ask("POST", "/v1/announcements", "dave", said).await;
    assert_eq!(status, 201, "{sent}");
    let event = portal.event().await;
    assert_eq!(event["target"], sent["id"]);
    assert!(!event.to_string().contains("Moving-house"));

    let resync = json!({"kind": "repository", "accept_removals": 7});
    portal
        .ask("POST", "/v1/connectors/github/resync", "dave", resync)
        .await;
    let event = portal.event().await;
    assert_eq!(event["event"], "connector.resync");
    assert_eq!(event["target"], "connector:github");
    let detail = json!({"kind": "repository", "accept_removals": 7});
    assert_eq!(event["detail"], detail);
}

#[tokio::test]
async fn without_a_database_there_is_no_log_to_read() {
    let portal = Portal::start().await;
    let (status, answer) = portal.ask("GET", "/v1/audit", "dave", json!(null)).await;
    assert_eq!((status, &answer["code"]), (404, &json!("no-audit-log")));
    let (_, me) = portal.ask("GET", "/v1/me", "dave", json!(null)).await;
    assert_eq!(me.get("audit"), None);
}

async fn database() -> seikika_store::PgStore {
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL").expect("M2 supplies its PostgreSQL URL");
    seikika_store::PgStore::connect(&url).await.unwrap()
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn the_log_is_kept_through_an_outage_and_read_by_those_who_may() {
    let pg = database().await;
    let portal = Portal::start_on(Some(pg.clone())).await;
    tokio::spawn(write_loop(portal.0.clone()));
    while !portal.0.audit.writes() {
        tokio::task::yield_now().await;
    }
    let tier = format!("/v1/entities/{HERS}/native/tier");
    let write = async |value: &str| {
        portal
            .ask("PUT", &tier, "dave", json!({"value": value}))
            .await
    };
    let read = async |who: &str, query: &str| {
        let uri = format!("/v1/audit?{query}");
        portal.ask("GET", &uri, who, json!(null)).await
    };
    // It is there as soon as the answer is.
    let (status, answer) = write("1").await;
    assert_eq!(status, 202, "{answer}");
    let (status, log) = read("dave", "event=field.write").await;
    assert_eq!(status, 200, "{log}");
    assert_eq!(log["events"].as_array().unwrap().len(), 1, "{log}");
    let place = log["events"][0]["seq"].as_i64().unwrap();
    assert_eq!(log["events"][0]["actor"]["user"], "user:dave");

    // The database refuses the log for a while. The portal goes on, and stores it after.
    let run = async |sql: &'static str| sqlx::raw_sql(sql).execute(&pg.pool).await.unwrap();
    run("ALTER TABLE seikika.audit RENAME TO audit_away").await;
    assert_eq!(write("2").await.0, 202);
    run("ALTER TABLE seikika.audit_away RENAME TO audit").await;
    assert_eq!(write("3").await.0, 202);
    let come = async |query: String, wanted: usize| {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let (_, log) = read("dave", &query).await;
            if log["events"].as_array().unwrap().len() >= wanted {
                return log;
            }
            assert!(Instant::now() < until, "{query}: {log}");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let log = come(format!("event=field.write&after={place}"), 2).await;
    let last = &log["events"][1]["seq"];
    assert_eq!(&log["next"], last);
    let (_, log) = read("dave", &format!("event=field.write&after={last}")).await;
    assert_eq!((&log["events"], &log["next"]), (&json!([]), last));

    // Refused for good, an event is missed and does not hold up the others. The log says so.
    run("ALTER TABLE seikika.audit ADD CONSTRAINT p CHECK (event <> 'field.write') NOT VALID")
        .await;
    assert_eq!(write("4").await.0, 202);
    run("ALTER TABLE seikika.audit DROP CONSTRAINT p").await;
    assert_eq!(write("5").await.0, 202);
    let log = come(format!("event=audit.gap&after={place}"), 1).await;
    assert_eq!(log["events"][0]["count"], 1);

    // Others may not read it, and that they tried is in it, once the server ends at the latest.
    let (status, answer) = read("alice", "").await;
    assert_eq!((status, &answer["code"]), (403, &json!("forbidden")));
    finish(&portal.0).await;
    let (_, log) = read("dave", "event=audit.read&actor=user:alice").await;
    assert_eq!(log["events"][0]["outcome"], "refused");
    // Reading is recorded, and not each page of it.
    let (_, log) = read("dave", "event=audit.read&actor=user:dave&outcome=success").await;
    assert_eq!(log["events"].as_array().unwrap().len(), 1, "{log}");

    for (who, may) in [("dave", true), ("alice", false)] {
        let (_, me) = portal.ask("GET", "/v1/me", who, json!(null)).await;
        assert_eq!(me["audit"] == json!(true), may, "{who}: {me}");
        let status = json!({"operationName": "PortalStatus"});
        let (_, status) = portal.ask("POST", "/v1/graphql", who, status).await;
        let offered = &status["data"]["portalStatus"]["audit"];
        assert_eq!(offered, &json!(may), "{who}: {status}");
    }
    for query in ["outcome=maybe", "since=yesterday", "actor=%00", "actors=x"] {
        assert_eq!(read("dave", query).await.0, 400, "{query}");
    }
}

#[test]
fn a_change_that_nobody_named_is_recorded_all_the_same() {
    let unnamed = rule(&Method::POST, "/v1/something/new");
    assert_eq!((unnamed.event, unnamed.always), ("change", true));
    let read = rule(&Method::GET, "/v1/something/new");
    assert_eq!((read.event, read.always), ("read", false));
}
