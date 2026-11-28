//! REST and MCP use the authenticated principal and expose the same case after a replay.
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use seikika_store::SharedMem;
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    sync::{Arc, Mutex},
};
use tower::ServiceExt;

async fn request(
    router: &Router,
    path: &str,
    actor: Option<&str>,
    payload: Option<Value>,
) -> (StatusCode, Value) {
    let mut req = Request::builder().uri(path);
    if let Some(actor) = actor {
        req = req.header("x-seikika-user", actor);
    }
    let req = if let Some(body) = payload {
        req.method("POST")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
    } else {
        req.body(Body::empty())
    }
    .unwrap();
    let res = router.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn authenticated_decisions_are_scoped_private_and_replayable_over_both_transports() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal");
    let root = std::env::temp_dir().join(format!("seikika-api-rebellion-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let binding = json!({"id":"adoption","issuer":"release-team","standard":"acceptance","revision":"r1",
        "scope":"repository:ledger","scorecard":"release","rule":"test","delegates":["adopter"],
        "filers":["reporter"],"stewards":["steward"],"appealOwners":["reviewer"]});
    fs::write(
        root.join("rebellion-policy.json"),
        json!({"adopter":"ledger","assignments":[binding]}).to_string(),
    )
    .unwrap();
    let src = seikika_model::load::load(&source).unwrap();
    let (m, errors) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    assert!(errors.is_empty());
    let store = Arc::new(SharedMem(Mutex::new(
        seikika_store::load_fixtures(&source).unwrap(),
    )));
    let state = seikika_api::app_state(
        m.unwrap(),
        &src.document,
        store,
        None,
        seikika_api::Config {
            report_root: Some(root.clone()),
            ..Default::default()
        },
    );
    let router = seikika_api::routes::router(state);
    let (status, _) = request(&router, "/v1/rebellion", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let declaration = json!({"assignment":"adoption","revision":"r1","caseId":"case-1","eventId":"first","action":"reject",
        "reason":"The test discards the required output.","evidence":"private://evidence/one"});
    let (status, _) = request(
        &router,
        "/v1/rebellion",
        Some("reporter"),
        Some(declaration.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, case) = request(
        &router,
        "/v1/rebellion",
        Some("adopter"),
        Some(declaration.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{case}");
    assert_eq!(case["head"], "first");
    let rpc = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"record_standard_decision","arguments":declaration}});
    let (_, rpc) = request(&router, "/mcp", Some("adopter"), Some(rpc)).await;
    assert_ne!(rpc["result"]["isError"], true, "{rpc}");
    assert_eq!(rpc["result"]["structuredContent"]["head"], "first");
    let (status, view) = request(&router, "/v1/rebellion", Some("reporter"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["cases"].as_array().unwrap().len(), 1);
    let summary = view.to_string();
    for private in ["private://", "discards the", "steward", "appealOwners"] {
        assert!(!summary.contains(private), "{summary}");
    }
    let history = "/v1/rebellion/case-1/history";
    let (status, _) = request(&router, history, Some("reporter"), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, events) = request(&router, history, Some("steward"), None).await;
    assert_eq!(status, StatusCode::OK, "{events}");
    assert_eq!(events["events"].as_array().unwrap().len(), 1);
    assert_eq!(
        events["events"][0]["command"]["evidence"],
        "private://evidence/one"
    );
    let mut uphold = declaration.clone();
    uphold["action"] = json!("uphold");
    uphold["eventId"] = json!("ruling");
    uphold["previous"] = json!("first");
    uphold["reason"] = json!("The control still applies because regeneration is optional.");
    uphold["evidence"] = json!("private://reviewer");
    let (status, _) = request(&router, "/v1/rebellion", Some("steward"), Some(uphold)).await;
    assert_eq!(status, StatusCode::OK);
    let (status, participant) = request(&router, history, Some("adopter"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(participant.to_string().contains("regeneration is optional"));
    assert!(!participant.to_string().contains("private://reviewer"));
    let mut successor = binding.clone();
    successor["revision"] = json!("r2");
    let policy = |b: &Value| {
        fs::write(
            root.join("rebellion-policy.json"),
            json!({"adopter":"ledger","assignments":[b]}).to_string(),
        )
        .unwrap();
    };
    policy(&successor);
    let mut close = declaration.clone();
    close["eventId"] = json!("withdrawal");
    close["action"] = json!("withdraw");
    close["previous"] = json!("outdated");
    let (status, _) = request(
        &router,
        "/v1/rebellion",
        Some("adopter"),
        Some(close.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    close["previous"] = json!("ruling");
    let (status, case) = request(&router, "/v1/rebellion", Some("adopter"), Some(close)).await;
    assert_eq!(status, StatusCode::OK, "{case}");
    assert_eq!(case["stance"], "withdrawn");
    successor["issuer"] = json!("different-team");
    policy(&successor);
    let (status, _) = request(&router, history, Some("steward"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, view) = request(&router, "/v1/rebellion", Some("steward"), None).await;
    assert!(view["cases"].as_array().unwrap().is_empty());
    fs::remove_dir_all(root).unwrap();
}
