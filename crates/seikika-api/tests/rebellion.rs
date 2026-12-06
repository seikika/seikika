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
    let src = seikika_model::load::load(&source).unwrap();
    let (m, errors) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    assert!(errors.is_empty());
    let m = m.unwrap();
    let card = m
        .scorecards
        .iter()
        .find(|card| card.name == "ownership")
        .unwrap();
    let rule = card
        .rules
        .iter()
        .find(|rule| rule.name == "has-owner")
        .unwrap();
    let binding = json!({"id":"adoption","issuer":"release-team","standard":"acceptance","revision":"r1",
        "scope":"repository:ledger","scorecard":card.name,"rule":rule.name,"delegates":["adopter"],
        "ruleDigest":seikika_model::rebellion::rule_digest(card, rule), "gateOwners":["gate-owner"],
        "filers":["reporter"],"stewards":["steward"],"appealOwners":["reviewer"]});
    let set_assignments = |assignments: &[&Value]| {
        fs::write(
            root.join("rebellion-policy.json"),
            json!({"adopter":"ledger","assignments":assignments}).to_string(),
        )
        .unwrap();
    };
    set_assignments(&[&binding]);
    let store = Arc::new(SharedMem(Mutex::new(
        seikika_store::load_fixtures(&source).unwrap(),
    )));
    let state = seikika_api::app_state(
        m,
        &src.document,
        store,
        None,
        seikika_api::Config {
            report_root: Some(root.clone()),
            ..Default::default()
        },
    );
    tokio::spawn(state.clone().run_snapshot_loop());
    state
        .wait_for(0, std::time::Duration::from_secs(10))
        .await
        .expect("first publication");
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
    // A live hold is effective until a second obligation keeps the same target enforcing.
    let mut hold = declaration.clone();
    hold["action"] = json!("hold");
    hold["eventId"] = json!("recorded-hold");
    hold["previous"] = json!("first");
    hold["until"] = json!(4_102_444_800_u64);
    let (status, held) = request(&router, "/v1/rebellion", Some("gate-owner"), Some(hold)).await;
    assert_eq!(status, StatusCode::OK, "{held}");
    let (_, view) = request(&router, "/v1/rebellion", Some("reporter"), None).await;
    assert_eq!(view["cases"][0]["effectiveGate"], "held");
    let mut reserved = binding.clone();
    reserved["id"] = json!("reserved");
    reserved["gateOwners"] = json!([]);
    set_assignments(&[&binding, &reserved]);
    let (_, view) = request(&router, "/v1/rebellion", Some("reporter"), None).await;
    assert_eq!(view["cases"][0]["gate"], "held");
    assert_eq!(view["cases"][0]["effectiveGate"], "enforcing");
    let rpc = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"standard_decisions","arguments":{}}});
    let (_, response) = request(&router, "/mcp", Some("reporter"), Some(rpc)).await;
    assert_eq!(
        response["result"]["structuredContent"]["cases"],
        view["cases"]
    );
    let mut uphold = declaration.clone();
    uphold["action"] = json!("uphold");
    uphold["eventId"] = json!("ruling");
    uphold["previous"] = json!("recorded-hold");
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
    set_assignments(&[&successor]);
    let (_, view) = request(&router, "/v1/rebellion", Some("reporter"), None).await;
    assert_eq!(view["cases"][0].get("effectiveGate"), Some(&Value::Null));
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
    set_assignments(&[&successor]);
    let (status, _) = request(&router, history, Some("steward"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, view) = request(&router, "/v1/rebellion", Some("steward"), None).await;
    assert!(view["cases"].as_array().unwrap().is_empty());
    let pin = "a".repeat(40);
    let subject_pin = "b".repeat(40);
    let meta = json!({"id":"framework","issuer":"project","standard":"validator/layout","revision":pin,
        "scope":"repository:ledger","metaStandard":{"stewardRole":"maintainer","subjectRevision":subject_pin},
        "hearingRoute":"private:maintainer-queue","delegates":["adopter"]});
    set_assignments(&[&meta]);
    let (_, discovery) = request(&router, "/v1/rebellion", Some("adopter"), None).await;
    assert_eq!(
        discovery["assignments"][0]["hearingRoute"],
        "private:maintainer-queue"
    );
    let (_, outsider) = request(&router, "/v1/rebellion", Some("observer"), None).await;
    assert!(!outsider.to_string().contains("private:maintainer-queue"));
    let mut cmd = json!({"assignment":"framework","revision":pin,"caseId":"meta","eventId":"open","action":"reject","reason":"equivalent definition rejected"});
    let (status, _) = request(&router, "/v1/rebellion", Some("adopter"), Some(cmd.clone())).await;
    assert_eq!(status, StatusCode::CONFLICT);
    cmd["subjectRevision"] = json!(subject_pin);
    let rpc = json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"record_standard_decision","arguments":cmd}});
    let (_, result) = request(&router, "/mcp", Some("adopter"), Some(rpc)).await;
    assert_eq!(
        result["result"]["structuredContent"]["head"], "open",
        "{result}"
    );
    let (_, view) = request(&router, "/v1/rebellion", Some("adopter"), None).await;
    assert_eq!(view["cases"][0].get("effectiveGate"), Some(&Value::Null));
    fs::remove_dir_all(root).unwrap();
}
