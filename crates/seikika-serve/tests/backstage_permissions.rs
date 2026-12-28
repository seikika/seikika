//! examples/backstage-permissions over HTTP: what the moved Backstage policy means for the API's
//! reads and actions, and that what it hides is named nowhere. Needs the `openfga` binary
//! (SEIKIKA_OPENFGA_BIN or PATH); skips otherwise, but in CI, which sets SEIKIKA_REQUIRE_OPENFGA.

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt;

const ADA: &str = "ada@acme.example"; // platform, whose members are administrators
const JUN: &str = "jun@acme.example"; // payments, a team inside engineering
const SAM: &str = "sam@acme.example"; // no team; may create components; owns sandbox
const RESTRICTED: &str = "component:acme/fraud-rules";
const RESOURCE: &str = "resource:acme/payments-db";
const COMPONENT: &str = "component:acme/payments";
const SYSTEM: &str = "system:acme/commerce";
const API: &str = "api:acme/payments"; // which the restricted component provides

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/backstage-permissions")
}

async fn start() -> Option<Arc<seikika_api::AppState>> {
    start_with(|_| {}).await
}

async fn start_with(edit: impl FnOnce(&mut Value)) -> Option<Arc<seikika_api::AppState>> {
    let openfga = std::process::Command::new(seikika_authz::openfga::binary())
        .arg("version")
        .output();
    if openfga.is_err() {
        assert!(
            std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none(),
            "openfga binary not found and SEIKIKA_REQUIRE_OPENFGA is set"
        );
        eprintln!("skipping: openfga binary not found");
        return None;
    }
    let mut src = seikika_model::load::load(&example()).unwrap();
    edit(&mut src.document);
    let (manifest, problems) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    assert!(problems.is_empty());
    let dsl = std::fs::read_to_string(example().join("authz/model.fga")).unwrap();
    let fga = seikika_authz::OpenFga::start(
        seikika_authz::Datastore::Memory,
        "seikika-acme",
        seikika_authz::fga_dsl::to_json(&dsl).unwrap(),
    )
    .await
    .unwrap();
    let store = seikika_store::load_fixtures(&example()).unwrap();
    let config = seikika_api::Config {
        capabilities: seikika_serve::server::capabilities(),
        debounce: Duration::from_millis(1),
        ..Default::default()
    };
    let authn = seikika_authz::authn::Authenticator::new(
        seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
        None,
    );
    let state = seikika_api::app_state_with(
        manifest.unwrap(),
        &src.document,
        Arc::new(seikika_store::SharedMem(Mutex::new(store))),
        None,
        config,
        authn,
        Some(Arc::new(fga)),
    );
    tokio::spawn(state.clone().run_snapshot_loop());
    state.wait_for(1, Duration::from_secs(20)).await.unwrap();
    Some(state)
}

async fn call(
    state: &Arc<seikika_api::AppState>,
    user: &str,
    method: Method,
    uri: &str,
    body: &Value,
) -> (u16, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("x-seikika-user", user)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let r = seikika_api::routes::router(state.clone())
        .oneshot(request)
        .await
        .unwrap();
    let status = r.status().as_u16();
    let bytes = to_bytes(r.into_body(), 1 << 24).await.unwrap();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn get(state: &Arc<seikika_api::AppState>, user: &str, uri: &str) -> (u16, String) {
    call(state, user, Method::GET, uri, &Value::Null).await
}

fn refresh_of(id: &str) -> seikika_connect::hub::Request {
    seikika_connect::hub::Request {
        connector: "acme".into(),
        command: "refresh",
        kind: Some("backstage-component".into()),
        kinds: vec![],
        external_ids: vec![id.into()],
        reason: format!("refresh {id}"),
        priority: "interactive",
        timeout_ms: 60_000,
        selector: None,
        since: None,
        requested_by: format!("user:{JUN}"),
        body: None,
        idempotent: false,
        keep_records: false,
        accept_removals: None,
    }
}

async fn listed(state: &Arc<seikika_api::AppState>, user: &str, kind: &str) -> Vec<String> {
    let (status, body) = get(state, user, &format!("/v1/entities?kind={kind}")).await;
    assert_eq!(status, 200, "{body}");
    let body: Value = serde_json::from_str(&body).unwrap();
    let ids = body["items"].as_array().unwrap().iter();
    ids.map(|e| e["id"].as_str().unwrap().to_owned()).collect()
}

/// The Backstage package keeps the owner in `owner`, not in `ownership`.
#[tokio::test]
async fn a_message_to_the_owners_reaches_the_team_of_an_imported_component() {
    let portal = seikika_exec::run::new_id("owners").replace('_', "-");
    let served = seikika_api::actions::served_dir(&portal);
    let state_root = served.parent().unwrap();
    std::fs::create_dir_all(state_root).unwrap();
    let _state_directory = tempfile::Builder::new()
        .prefix(&portal)
        .rand_bytes(0)
        .tempdir_in(state_root)
        .unwrap();
    let started = start_with(|doc| {
        let text = doc.to_string();
        *doc = serde_json::from_str(&text.replace("portal:acme", &format!("portal:{portal}")))
            .unwrap();
        doc["portal"]["name"] = json!(portal);
        doc["connectors"][0]["notify"] = json!(true);
    });
    let Some(s) = started.await else { return };
    let connector = s.manifest.connectors[0].name.clone();
    let messages = json!([{"type": "notification", "id": "outage", "title": "Payments is down",
        "entity": COMPONENT}]);
    let request = Request::builder()
        .method(Method::POST)
        .uri("/v1/ingest")
        .header("x-seikika-connector", connector)
        .header("content-type", "application/json")
        .body(Body::from(messages.to_string()))
        .unwrap();
    let sent = seikika_api::routes::router(s.clone())
        .oneshot(request)
        .await
        .unwrap();
    assert_eq!(sent.status().as_u16(), 202);
    let (_, inbox) = get(&s, JUN, "/v1/notifications").await;
    assert!(inbox.contains("Payments is down"), "{inbox}");
    // Sam may see the component too, but is not in the team that owns it.
    let (status, inbox) = get(&s, SAM, "/v1/notifications").await;
    assert_eq!(status, 200, "{inbox}");
    assert!(!inbox.contains("Payments is down"), "{inbox}");
}

#[tokio::test]
async fn the_moved_policy_decides_what_each_person_reads_and_runs() {
    let Some(s) = start().await else { return };
    let all = [
        "component:acme/build-tools",
        RESTRICTED,
        COMPONENT,
        "component:acme/sandbox",
    ];
    assert_eq!(listed(&s, ADA, "Component").await, all);
    assert_eq!(listed(&s, JUN, "Component").await, all);
    assert_eq!(listed(&s, SAM, "Component").await, [all[0], all[2], all[3]]);
    assert_eq!(listed(&s, JUN, "Resource").await, [RESOURCE]);
    assert!(listed(&s, SAM, "Resource").await.is_empty());
    // A kind the model has no type for is visible to everyone signed in.
    assert_eq!(listed(&s, SAM, "Domain").await, ["domain:acme/retail"]);

    let create = json!({"entity": SYSTEM, "inputs": {"name": "ledger", "network": "internal"}});
    let retire = json!({"entity": COMPONENT, "inputs": {}});
    for (user, action, body, refused) in [
        (SAM, "create-component", &create, false),
        (JUN, "create-component", &create, true),
        (JUN, "retire-component", &retire, false),
        (SAM, "retire-component", &retire, true),
    ] {
        let uri = format!("/v1/actions/{action}/previews");
        let (status, answer) = call(&s, user, Method::POST, &uri, body).await;
        assert_eq!(status == 403, refused, "{user} {action}: {status} {answer}");
        let entity = body["entity"].as_str().unwrap();
        let (_, offers) = get(&s, user, &format!("/v1/actions?entity={entity}")).await;
        let offers: Value = serde_json::from_str(&offers).unwrap();
        let offers = offers["actions"].as_array().unwrap();
        let offer = offers.iter().find(|a| a["name"] == action).unwrap();
        assert_eq!(offer["allowed"], !refused, "{user} {action}");
    }
}

#[tokio::test]
async fn what_the_policy_hides_is_named_nowhere() {
    let Some(s) = start().await else { return };
    let enc = |id: &str| id.replace('/', "%2F");
    for hidden in [RESTRICTED, RESOURCE] {
        let missing = hidden.replace("acme/", "acme/no-");
        for uri in [
            "/v1/entities/{}",
            "/v1/entities/{}/view",
            "/v1/entities/{}/scorecards",
            "/v1/entities/{}/graph",
            "/v1/entities/{}/explain?field=owner",
            "/v1/entities/{}/docs",
            "/v1/views/entity/{}",
            "/v1/actions?entity={}",
            "/e/{}",
        ] {
            // The same answer as for an entity that does not exist, so asking tells nothing.
            let (status, body) = get(&s, SAM, &uri.replace("{}", &enc(hidden))).await;
            let (none, nobody) = get(&s, SAM, &uri.replace("{}", &enc(&missing))).await;
            assert_eq!(status, none, "{uri}: {body}");
            assert_eq!(body.replace(hidden, &missing), nobody, "{uri}");
            let (owner, _) = get(&s, JUN, &uri.replace("{}", &enc(hidden))).await;
            assert_eq!(owner, 200, "{uri} for its owner");
        }
        for (method, uri, body) in [
            (
                Method::POST,
                format!("/v1/entities/{}/refresh", enc(hidden)),
                Value::Null,
            ),
            (
                Method::POST,
                "/v1/actions/retire-component/previews".into(),
                json!({"entity": hidden, "inputs": {}}),
            ),
        ] {
            let (status, answer) = call(&s, SAM, method.clone(), &uri, &body).await;
            let missing_uri = uri.replace(&enc(hidden), &enc(&missing));
            let mut missing_body = body.clone();
            if missing_body.is_object() {
                missing_body["entity"] = json!(missing);
            }
            let (none, nobody) = call(&s, SAM, method, &missing_uri, &missing_body).await;
            assert_eq!(
                (status, answer.replace(hidden, &missing)),
                (none, nobody),
                "{uri}"
            );
        }
    }
    // A native field's write, which answers before it looks at the field for a missing entity.
    let body = json!({"value": "x"});
    for hidden in [RESTRICTED, RESOURCE] {
        let uri = format!("/v1/entities/{}/native/title", enc(hidden));
        assert_eq!(call(&s, SAM, Method::PUT, &uri, &body).await.0, 404);
        assert_ne!(call(&s, JUN, Method::PUT, &uri, &body).await.0, 404);
    }
    // Another person's command, whose id can be guessed, says how it went and not what it read.
    let id = s.hub.enqueue(refresh_of(RESTRICTED));
    let (status, told) = get(&s, SAM, &format!("/v1/commands/{id}")).await;
    assert_eq!(status, 200, "{told}");
    assert!(told.contains("\"status\"") && !told.contains("fraud") && !told.contains(JUN));
    let (_, told) = get(&s, ADA, &format!("/v1/commands/{id}")).await;
    assert!(told.contains("fraud"), "{told}");
    // The lookup in a preview: the action's own command sees all four, Sam the three they may.
    let body = json!({"entity": SYSTEM, "inputs": {"name": "ledger", "network": "internal"}});
    let uri = "/v1/actions/create-component/previews";
    let (status, answer) = call(&s, SAM, Method::POST, uri, &body).await;
    assert_eq!(status, 200, "{answer}");
    assert!(!answer.contains("fraud"), "{answer}");
    let answer: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(answer["related"]["siblings"].as_array().unwrap().len(), 3);
    // A mistyped or missing target is refused without a list of what exists.
    for body in [json!({}), json!({"entity": "component:acme/none"})] {
        let uri = "/v1/actions/retire-component/previews";
        let (status, answer) = call(&s, SAM, Method::POST, uri, &body).await;
        assert_eq!(status, 422, "{answer}");
        assert!(answer.contains("component:acme/sandbox") && !answer.contains("fraud"));
    }
    for uri in [
        "/v1/actions".to_owned(),
        format!("/v1/actions?entity={}", enc(COMPONENT)),
        "/v1/entities?include=relations".to_owned(),
        "/v1/entities?q=fraud".to_owned(),
        "/v1/entities?filter=entity.owner%20%3D%3D%20'group:acme%2Fpayments'".to_owned(),
        format!("/v1/entities/{}", enc(SYSTEM)),
        format!("/v1/entities/{}/graph", enc(SYSTEM)),
        format!("/v1/entities/{}/graph", enc("group:acme/payments")),
        format!("/v1/views/entity/{}", enc(SYSTEM)),
        format!("/v1/entities/{}", enc(API)),
        format!("/v1/entities/{}/view", enc(API)),
        format!("/v1/entities/{}/graph", enc(API)),
        format!("/v1/views/entity/{}", enc(API)),
        "/v1/views/home".to_owned(),
        "/v1/views/report".to_owned(),
        "/v1/docs".to_owned(),
        "/v1/search?q=ledger".to_owned(),
        "/v1/snapshot".to_owned(),
    ] {
        let (status, body) = get(&s, SAM, &uri).await;
        assert_eq!(status, 200, "{uri}: {body}");
        for name in ["fraud", "payments-db"] {
            assert!(!body.to_lowercase().contains(name), "{uri} names {name}");
        }
    }
    // An API's own lists hold the ids of components whatever the reader may see, so only an
    // administrator reads them. The relations name those that the reader may see.
    let uri = format!("/v1/entities/{}", enc(API));
    let (_, body) = get(&s, SAM, &uri).await;
    let api: Value = serde_json::from_str(&body).unwrap();
    for field in ["providers", "consumers"] {
        assert_eq!(api["fields"][field]["redacted"], true, "{field}: {body}");
    }
    let (_, body) = get(&s, ADA, &uri).await;
    let api: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(api["fields"]["providers"], json!([RESTRICTED]), "{body}");
}

#[test]
fn the_tuples_its_model_tests_use_are_the_ones_it_derives() {
    let src = seikika_model::load::load(&example()).unwrap();
    let (manifest, _) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    let inputs = seikika_store::load_fixtures(&example()).unwrap().snapshot();
    use seikika_derive::DerivedState as _;
    let derived = seikika_derive::FullRecompute.recompute(&manifest.unwrap(), &inputs);
    let kept = std::fs::read(example().join("authz/tuples.expected.json")).unwrap();
    let kept: Vec<Value> = serde_json::from_slice(&kept).unwrap();
    assert_eq!(derived.tuples, kept);
}
