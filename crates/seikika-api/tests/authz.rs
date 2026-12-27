//! M3 exit criteria with an in-memory OpenFGA (tuples synced from each snapshot): A3/A4 facet
//! shaping, A10 action authorization, admin-only operator endpoints, and revocation within 60 s.
//! Needs the `openfga` binary (SEIKIKA_OPENFGA_BIN or PATH); skips otherwise.

use seikika_store::SharedMem;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tower::ServiceExt;

fn portal() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal")
}

async fn start() -> Option<String> {
    start_with(None, |_| {}).await
}

async fn start_with(root: Option<PathBuf>, edit: impl FnOnce(&mut Value)) -> Option<String> {
    start_with_state(root, edit).await.map(|(url, _)| url)
}

async fn build_state(
    root: Option<PathBuf>,
    edit: impl FnOnce(&mut Value),
    configure: impl FnOnce(&mut seikika_authz::OpenFga),
) -> Option<Arc<seikika_api::AppState>> {
    build_state_with_model(root, edit, configure, |dsl| dsl).await
}

/// [`build_state`] with the reference portal's OpenFGA model rewritten by `model`.
async fn build_state_with_model(
    root: Option<PathBuf>,
    edit: impl FnOnce(&mut Value),
    configure: impl FnOnce(&mut seikika_authz::OpenFga),
    model: impl FnOnce(String) -> String,
) -> Option<Arc<seikika_api::AppState>> {
    if std::process::Command::new(seikika_authz::openfga::binary())
        .arg("version")
        .output()
        .is_err()
    {
        // CI sets SEIKIKA_REQUIRE_OPENFGA, so a missing binary fails there instead of passing.
        assert!(
            std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none(),
            "openfga binary not found and SEIKIKA_REQUIRE_OPENFGA is set"
        );
        eprintln!("skipping: openfga binary not found");
        return None;
    }
    let mut src = seikika_model::load::load(&portal()).unwrap();
    edit(&mut src.document);
    let (m, _) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    let m = m.unwrap();
    let dsl = model(std::fs::read_to_string(portal().join("authz/model.fga")).unwrap());
    let mut fga = seikika_authz::OpenFga::start(
        seikika_authz::Datastore::Memory,
        "seikika-acme",
        seikika_authz::fga_dsl::to_json(&dsl).unwrap(),
    )
    .await
    .unwrap();
    configure(&mut fga);
    let store = Arc::new(SharedMem(Mutex::new(
        seikika_store::load_fixtures(&portal()).unwrap(),
    )));
    let config = seikika_api::Config {
        debounce: Duration::from_millis(50),
        report_root: root,
        ..Default::default()
    };
    let authn = seikika_authz::authn::Authenticator::new(
        seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
        None,
    );
    Some(seikika_api::app_state_with(
        m,
        &src.document,
        store,
        None,
        config,
        authn,
        Some(Arc::new(fga)),
    ))
}

async fn start_with_state(
    root: Option<PathBuf>,
    edit: impl FnOnce(&mut Value),
) -> Option<(String, Arc<seikika_api::AppState>)> {
    let state = build_state(root, edit, |_| {}).await?;
    Some((listen(state.clone()).await, state))
}

async fn listen(state: Arc<seikika_api::AppState>) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(seikika_api::serve(state, listener));
    let c = reqwest::Client::new();
    for _ in 0..100 {
        if c.get(format!("{url}/readyz"))
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false)
        {
            return url;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("server not ready");
}

async fn get(url: &str, user: &str) -> (u16, Value) {
    let r = reqwest::Client::new()
        .get(url)
        .header("x-seikika-user", user)
        .send()
        .await
        .unwrap();
    (r.status().as_u16(), r.json().await.unwrap_or(Value::Null))
}

/// Start only the publisher. The fixture and the test write supply every input revision.
async fn start_publication_test() -> Option<Arc<seikika_api::AppState>> {
    let state = build_state(None, |_| {}, |_| {}).await?;
    let version = state.store.input_version().await.unwrap();
    tokio::spawn(state.clone().run_snapshot_loop());
    state
        .wait_for(version, Duration::from_secs(10))
        .await
        .unwrap_or_else(|| {
            panic!("fixture snapshot for input revision {version} was not published")
        });
    Some(state)
}

/// Send `request`, park it inside its handler, publish a new snapshot, then let it finish.
/// Returns its response and the ids of the snapshots before and after.
async fn request_across_publication(
    state: &Arc<seikika_api::AppState>,
    request: axum::extract::Request,
) -> (axum::response::Response, String, String) {
    use std::task::{Context, Waker};

    let before = state.snapshot().unwrap();
    let mut read = Box::pin(seikika_api::routes::router(state.clone()).oneshot(request));
    // On this single-thread runtime, the uncached OpenFGA check yields inside the
    // handler. Park the request until a new publication has completely replaced it.
    assert!(
        read.as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending(),
        "request completed before we published its replacement snapshot"
    );
    let version = state.store.ingest("publication-test", &[]).await.unwrap();
    state.changed.notify_one();
    let after = state
        .wait_for(version, Duration::from_secs(10))
        .await
        .unwrap_or_else(|| {
            panic!(
                "input revision {version} did not replace {}",
                before.snapshot_id
            )
        });
    assert_eq!(after.input_version, version);
    assert_ne!(before.snapshot_id, after.snapshot_id);
    (
        read.await.unwrap(),
        before.snapshot_id.clone(),
        after.snapshot_id.clone(),
    )
}

/// Preview `action` as `user`. `serve` runs background loops (freshness, in-image connectors)
/// that may publish while a test runs, and a preview a publication overtakes answers 503
/// `snapshot-not-ready` by design (`stale_preview_preparation_error_is_discarded`), which a
/// client retries. Any other answer is returned as it came.
async fn preview(
    url: &str,
    action: &str,
    user: &str,
    body: &Value,
) -> (u16, reqwest::header::HeaderMap, Value) {
    let started = Instant::now();
    loop {
        let r = reqwest::Client::new()
            .post(format!("{url}/v1/actions/{action}/previews"))
            .header("x-seikika-user", user)
            .json(body)
            .send()
            .await
            .unwrap();
        let (status, headers) = (r.status().as_u16(), r.headers().clone());
        let doc: Value = r.json().await.unwrap_or(Value::Null);
        if status != 503
            || doc["code"] != "snapshot-not-ready"
            || started.elapsed() > Duration::from_secs(10)
        {
            return (status, headers, doc);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn response_json(response: axum::response::Response) -> Value {
    let bytes = axum::body::to_bytes(response.into_body(), 8192)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn protected_read_straddling_publication_is_answered_from_the_new_snapshot() {
    let Some(state) = start_publication_test().await else {
        return;
    };
    let request = axum::http::Request::builder()
        .uri("/v1/entities")
        .header("x-seikika-user", "reader")
        .body(axum::body::Body::empty())
        .unwrap();
    // A read that a publication overtakes is answered from the snapshot that replaced it, rather
    // than refused with 503. (That an answer built on the old snapshot is never served is tested
    // in `routes::coherent_read_tests`, with a handler that holds the old snapshot.)
    let (response, before, after) = request_across_publication(&state, request).await;
    let status = response.status();
    if status != 200 {
        let bytes = axum::body::to_bytes(response.into_body(), 8192)
            .await
            .unwrap();
        panic!(
            "protected read returned {status} across {before} → {after}: {}",
            String::from_utf8_lossy(&bytes)
        );
    }
    let served = response.headers().get("x-seikika-snapshot");
    assert_eq!(
        served.and_then(|value| value.to_str().ok()),
        Some(after.as_str()),
        "expected the replacement of {before}"
    );
    let me = axum::http::Request::get("/v1/me")
        .header("x-seikika-user", "reader")
        .body(axum::body::Body::empty())
        .unwrap();
    let response = seikika_api::routes::router(state)
        .oneshot(me)
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response_json(response).await["user"], "user:reader");
}

#[tokio::test]
async fn entity_read_retries_on_the_replacement_snapshot() {
    let Some(state) = start_publication_test().await else {
        return;
    };
    let request = axum::http::Request::get("/v1/entities/repository:payments-api")
        .header("x-seikika-user", "alice")
        .body(axum::body::Body::empty())
        .unwrap();
    let (response, _, after) = request_across_publication(&state, request).await;
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["x-seikika-snapshot"], after);
    assert_eq!(response_json(response).await["snapshot"], after);
}

#[tokio::test]
async fn stale_preview_preparation_error_is_discarded() {
    let Some(state) = start_publication_test().await else {
        return;
    };
    let path = "/v1/actions/absent-action/previews";
    let body = json!({"entity":"repository:checkout-web", "inputs":{}});
    let request = || {
        axum::http::Request::post(path)
            .header("content-type", "application/json")
            .header("x-seikika-user", "previewer")
            .body(axum::body::Body::from(body.to_string()))
            .unwrap()
    };
    // action_context captures the snapshot before the uncached caller check
    // yields. On resume, prepared returns Err because the action is absent.
    let (stale, before, after) = request_across_publication(&state, request()).await;
    let status = stale.status();
    let problem = response_json(stale).await;
    assert_eq!(status, 503, "preview across {before} → {after}: {problem}");
    assert_eq!(problem["code"], "snapshot-not-ready");
    let fresh = seikika_api::routes::router(state)
        .oneshot(request())
        .await
        .unwrap();
    assert_eq!(fresh.status(), 404);
    assert_eq!(response_json(fresh).await["code"], "not-offered");
}

#[tokio::test]
async fn transient_write_and_inventory_failures_retry_without_an_input_change() {
    use axum::{Json, Router, extract::Path, http::StatusCode, routing::post};
    let calls = Arc::new(Mutex::new(Vec::new()));
    let log = calls.clone();
    let endpoint = Router::new().route(
        "/stores/{id}/{method}",
        post(move |Path((_id, method)): Path<(String, String)>| {
            let mut calls = log.lock().unwrap();
            let first = !calls.contains(&method);
            calls.push(method.clone());
            async move {
                let status = if first {
                    StatusCode::SERVICE_UNAVAILABLE
                } else {
                    StatusCode::OK
                };
                let body = if method == "read" {
                    json!({"tuples": []})
                } else {
                    json!({})
                };
                (status, Json(body))
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, endpoint).await.unwrap() });
    let Some(state) = build_state(None, |_| {}, |fga| fga.base = base).await else {
        return;
    };
    let version = state.store.input_version().await.unwrap();
    let publisher = tokio::spawn(state.clone().run_snapshot_loop());
    let snapshot = state
        .wait_for(version, Duration::from_secs(8))
        .await
        .unwrap();
    assert_eq!(snapshot.input_version, version);
    assert_eq!(
        calls.lock().unwrap().as_slice(),
        ["write", "read", "read", "write"]
    );
    publisher.abort();
}

#[tokio::test]
async fn corrected_input_recovers_a_partially_installed_permission_set() {
    let Some((url, state)) = start_with_state(None, |_| {}).await else {
        return;
    };
    let record = |members: Vec<String>| {
        json!({
            "type": "record", "kind": "group", "externalId": "idp:group/payments",
            "data": {"slug":"payments","displayName":"Payments","parent":"engineering",
                     "githubTeam":"acme/payments","members":members}
        })
    };
    // The first chunk is valid. The last tuple in the next chunk uses a
    // userset relation absent from the user type and OpenFGA rejects the chunk.
    let mut members: Vec<_> = (0..105).map(|i| format!("fixture{i:03}")).collect();
    members.push("zzz#missing".into());
    state.store.ingest("idp", &[record(members)]).await.unwrap();
    state.changed.notify_one();
    let fga = state.authz.as_ref().unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while !fga
            .check("user:fixture000", "member", "group:payments")
            .await
            .unwrap()
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("first chunk must be installed");
    assert_eq!(get(&format!("{url}/v1/me"), "alice").await.0, 503);
    let version = state
        .store
        .ingest("idp", &[record(vec!["alice".into()])])
        .await
        .unwrap();
    state.changed.notify_one();
    state
        .wait_for(version, Duration::from_secs(5))
        .await
        .expect("corrected publication must recover");
    assert!(
        fga.check("user:alice", "member", "group:payments")
            .await
            .unwrap()
    );
    assert!(
        !fga.check("user:fixture000", "member", "group:payments")
            .await
            .unwrap()
    );
    assert!(
        !fga.check("user:fixture099", "member", "group:payments")
            .await
            .unwrap()
    );
    assert_eq!(get(&format!("{url}/v1/me"), "alice").await.0, 200);
}

#[tokio::test]
async fn facets_actions_and_revocation() {
    let Some(url) = start().await else { return };

    let snapshot_url = format!("{url}/v1/snapshot");
    assert_eq!(reqwest::get(&snapshot_url).await.unwrap().status(), 401);
    let (code, basic) = get(&snapshot_url, "erin").await;
    assert_eq!(code, 200);
    let (code, admin) = get(&snapshot_url, "dave").await;
    assert_eq!(code, 200);
    for field in ["snapshot", "input_version", "manifest_hash"] {
        assert!(basic.get(field).is_some());
    }
    for field in [
        "diagnostics",
        "orphans",
        "entities",
        "tuples",
        "recompute_ms",
    ] {
        assert!(basic.get(field).is_none());
        assert!(admin.get(field).is_some());
    }

    // A3: erin (no team) sees levels, not rule details, with a marker naming who can.
    let (_, r) = get(
        &format!("{url}/v1/entities/repository:checkout-web/scorecards"),
        "erin",
    )
    .await;
    assert_eq!(r["scorecards"]["ownership"]["level"], "bronze");
    assert_eq!(r["scorecards"]["github-app-hygiene"]["level"], "none");
    assert_eq!(r["scorecards"]["ownership"]["rules"]["redacted"], true);
    assert_eq!(
        r["scorecards"]["ownership"]["rules"]["requires"],
        "can_view_details"
    );
    assert_eq!(
        r["scorecards"]["ownership"]["rules"]["visible_to"],
        "members of group:checkout and portal admins"
    );

    // A4: bob (checkout) sees the failing rules and their fixes.
    let (_, r) = get(
        &format!("{url}/v1/entities/repository:checkout-web/scorecards"),
        "bob",
    )
    .await;
    assert_eq!(
        r["scorecards"]["ownership"]["rules"]["branch-protected"]["outcome"],
        "fail"
    );
    assert!(
        r["scorecards"]["ownership"]["rules"]["branch-protected"]["fix"]
            .as_str()
            .unwrap()
            .contains("ruleset")
    );
    assert_eq!(
        r["scorecards"]["github-app-hygiene"]["rules"]["only-approved-apps"]["outcome"],
        "fail"
    );

    // Contact facet (User.email) is owner-only: hidden from erin for other users, but admins see it.
    let (_, r) = get(&format!("{url}/v1/entities/user:alice"), "erin").await;
    assert_eq!(r["fields"]["email"]["redacted"], true);
    assert_eq!(r["fields"]["name"], "Alice Ng");
    let (_, r) = get(&format!("{url}/v1/entities/user:alice"), "dave").await;
    assert_eq!(r["fields"]["email"], "alice@acme.example");

    // Unverified ownership confers nothing: alice can't see ledger's details; dave (admin) can.
    let (_, r) = get(
        &format!("{url}/v1/entities/repository:ledger/scorecards"),
        "alice",
    )
    .await;
    assert_eq!(r["scorecards"]["ownership"]["rules"]["redacted"], true);
    assert_eq!(
        r["scorecards"]["ownership"]["rules"]["visible_to"],
        "portal admins"
    );
    let (_, r) = get(
        &format!("{url}/v1/entities/repository:ledger/scorecards"),
        "dave",
    )
    .await;
    assert_eq!(
        r["scorecards"]["ownership"]["rules"]["has-owner"]["outcome"],
        "fail"
    );

    // A10: erin can't preview install-approved-app; the 403 names the missing relation.
    let c = reqwest::Client::new();
    let action = "install-approved-app";
    let body = json!({"entity": "repository:checkout-web", "inputs": {"app": "snyk-security", "justification": "Need scanning before the audit"}});
    let (status, headers, refused) = preview(&url, action, "erin", &body).await;
    assert_eq!(status, 403, "{refused}");
    assert_eq!(headers["x-seikika-missing-relation"], "can_install_apps");
    assert!(
        refused.to_string().contains("can_install_apps"),
        "{refused}"
    );
    // bob administers checkout-web in GitHub: the Seikika preview passes validation.
    let (status, _, p) = preview(&url, action, "bob", &body).await;
    assert_eq!(status, 200, "{p}");
    assert_eq!(p["approval"]["required"], false);
    assert_eq!(p["related"]["installation"][0]["id"], "installation:4413");
    // An option not offered for this repository is rejected.
    let bad = json!({"entity": "repository:checkout-web", "inputs": {"app": "renovate", "justification": "Already there, but try"}});
    let (status, _, rejected) = preview(&url, action, "bob", &bad).await;
    assert_eq!(status, 422, "{rejected}");
    let (_, actions) = get(
        &format!("{url}/v1/actions?entity=repository:checkout-web"),
        "erin",
    )
    .await;
    assert_eq!(actions["actions"][0]["allowed"], false);

    // Operator export is admin-only.
    assert_eq!(get(&format!("{url}/v1/ops/derived"), "erin").await.0, 403);
    assert_eq!(get(&format!("{url}/v1/ops/derived"), "dave").await.0, 200);

    // Revocation: remove alice from payments through the IdP feed; details disappear within 60 s.
    let (_, r) = get(
        &format!("{url}/v1/entities/repository:payments-api/scorecards"),
        "alice",
    )
    .await;
    assert_eq!(
        r["scorecards"]["ownership"]["rules"]["claim-verified"]["outcome"],
        "pass"
    );
    let group = json!({"type": "record", "kind": "group", "externalId": "idp:group/payments",
        "data": {"slug": "payments", "displayName": "Payments", "parent": "engineering", "githubTeam": "acme/payments", "members": []}});
    let started = Instant::now();
    let r = c
        .post(format!("{url}/v1/ingest"))
        .header("x-seikika-connector", "idp")
        .json(&vec![group])
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 202);
    loop {
        let (_, r) = get(
            &format!("{url}/v1/entities/repository:payments-api/scorecards"),
            "alice",
        )
        .await;
        if r["scorecards"]["ownership"]["rules"]["redacted"] == true {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "revocation took longer than 60 s"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    eprintln!("revocation enforced after {:?}", started.elapsed());
}

/// The portable entity view has the same relations over REST and MCP.
async fn entity_view_relations(url: &str, id: &str, user: &str) -> Value {
    let (status, view) = get(&format!("{url}/v1/entities/{id}/view"), user).await;
    assert_eq!(status, 200, "{view}");
    let rpc: Value = reqwest::Client::new()
        .post(format!("{url}/mcp"))
        .header("x-seikika-user", user)
        .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "entity_view", "arguments": {"id": id}}}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let relations = &view["relations"];
    assert!(relations["in"].is_array() && relations["out"].is_array());
    assert_eq!(
        &rpc["result"]["structuredContent"]["relations"], relations,
        "{user}: {rpc}"
    );
    relations.clone()
}

async fn owner_only_repositories() -> Option<Arc<seikika_api::AppState>> {
    build_state_with_model(
        None,
        |_| {},
        |_| {},
        |dsl| {
            let open = "define can_view: viewer from portal";
            assert!(dsl.contains(open));
            dsl.replace(
                open,
                "define can_view: member from owner or admin from portal",
            )
        },
    )
    .await
}

fn entity_paths(id: &str) -> [String; 7] {
    let base = format!("/v1/entities/{id}");
    [
        base.clone(),
        format!("{base}/scorecards"),
        format!("{base}/view"),
        format!("{base}/graph"),
        format!("{base}/explain?field=title"),
        format!("/v1/views/entity/{id}"),
        format!("/e/{id}"),
    ]
}

#[tokio::test]
async fn entity_reads_distinguish_visible_from_hidden_but_not_hidden_from_missing() {
    let Some(state) = owner_only_repositories().await else {
        return;
    };
    let url = listen(state).await;
    let id = "repository:payments-api";
    for (path, absent) in entity_paths(id)
        .iter()
        .zip(entity_paths("repository:absent"))
    {
        let (status, body) = get(&format!("{url}{path}"), "alice").await;
        assert_eq!(status, 200, "{path}: {body}");
        for (route, name) in [(path, id), (&absent, "repository:absent")] {
            let (status, error) = get(&format!("{url}{route}"), "erin").await;
            assert_eq!(status, 404, "{route}: {error}");
            assert_eq!(error["code"], "not-found", "{route}");
            let detail = if route.starts_with("/e/") {
                "no entity".into()
            } else {
                format!("no entity {name}")
            };
            assert_eq!(error["detail"], detail, "{route}");
        }
    }
    for suffix in ["", "/scorecards", "/view"] {
        let path = format!("{url}/v1/entities/{id}{suffix}?min_snapshot=bad");
        let (status, error) = get(&path, "alice").await;
        assert_eq!(status, 400, "{path}");
        assert_eq!(error["code"], "bad-min-snapshot");
    }
}

#[tokio::test]
async fn entity_reads_report_unavailable_permissions_instead_of_denial() {
    use axum::{Json, Router, http::StatusCode, routing::post};
    // Publication works, but read-time permission checks fail.
    let endpoint = Router::new()
        .route(
            "/stores/{id}/read",
            post(async || Json(json!({"tuples":[]}))),
        )
        .route("/stores/{id}/write", post(async || Json(json!({}))))
        .route(
            "/stores/{id}/batch-check",
            post(async || StatusCode::SERVICE_UNAVAILABLE),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, endpoint).await.unwrap() });
    let Some(state) = build_state(None, |_| {}, |fga| fga.base = base).await else {
        return;
    };
    let url = listen(state).await;
    for path in ["repository:payments-api", "repository:absent"]
        .into_iter()
        .flat_map(entity_paths)
    {
        let (status, error) = get(&format!("{url}{path}"), "alice").await;
        assert_eq!(status, 502, "{path}: {error}");
        assert_eq!(error["code"], "authz-unavailable", "{path}");
    }
}

#[tokio::test]
async fn hidden_destinations_do_not_consume_the_entity_page_limit() {
    let Some(state) = owner_only_repositories().await else {
        return;
    };
    // All 51 unowned repositories sort before the one Alice can read.
    let mut names = Vec::new();
    let mut records = Vec::new();
    for id in 7000..7051 {
        let name = format!("hidden-{id}");
        records.push(json!({
            "type":"record", "kind":"repository", "externalId":format!("github:repo/{id}"),
            "data":{"id":id, "name":name, "archived":false, "default_branch_protected":true, "admins":[]}
        }));
        names.push(name);
    }
    names.push("payments-api".into());
    records.push(json!({
        "type":"record", "kind":"installation", "externalId":"github:installation/8800",
        "data":{"id":8800, "app_slug":"wide", "repository_selection":"selected", "repositories":names}
    }));
    state.store.ingest("github", &records).await.unwrap();
    let url = listen(state).await;
    let id = "installation:8800";
    let payments = json!({"relation":"installedOn", "to":"repository:payments-api"});
    for user in ["dave", "alice", "erin"] {
        let (code, page) = get(&format!("{url}/v1/views/entity/{id}"), user).await;
        assert_eq!(code, 200, "{page}");
        let full = entity_view_relations(&url, id, user).await;
        let links = full["out"].as_array().unwrap();
        match user {
            "dave" => {
                assert_eq!(links.len(), 52);
                assert_eq!(links[51], payments);
            }
            "alice" => assert_eq!(links, std::slice::from_ref(&payments)),
            _ => assert!(links.is_empty()),
        }
        assert_eq!(
            page["relations"]["out"].as_array().unwrap(),
            &links[..links.len().min(50)],
            "{user}"
        );
    }
}

/// `include=relations` (D01M96X8TGAM7WXTFXRARRX1PCQ) names only entities the caller may view, so
/// a relation never reveals what a direct read refuses. Here repositories are visible to their
/// owners and portal admins only.
#[tokio::test]
async fn listed_relations_name_only_what_the_caller_may_view() {
    let Some(state) = owner_only_repositories().await else {
        return;
    };
    let url = listen(state).await;
    let list = |user: &'static str, kind: &'static str| {
        let url = url.clone();
        async move {
            get(
                &format!("{url}/v1/entities?kind={kind}&include=relations&limit=200"),
                user,
            )
            .await
        }
    };
    let (status, dave) = list("dave", "GitHubAppInstallation").await;
    assert_eq!(status, 200, "{dave}");
    let installed = |page: &Value| -> Vec<String> {
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|i| {
                i["outbound"]["installedOn"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
            })
            .map(|t| t.as_str().unwrap().to_owned())
            .collect()
    };
    let everything = installed(&dave);
    assert!(
        everything.contains(&"repository:checkout-web".to_owned()),
        "{dave}"
    );
    // erin owns nothing: every installation is listed, and no repository it names.
    let (_, erin) = list("erin", "GitHubAppInstallation").await;
    assert_eq!(
        erin["items"].as_array().unwrap().len(),
        dave["items"].as_array().unwrap().len()
    );
    assert!(installed(&erin).is_empty(), "{erin}");
    // alice sees her team's repositories and no others.
    let (_, alice) = list("alice", "GitHubAppInstallation").await;
    let hers = installed(&alice);
    assert!(
        hers.contains(&"repository:payments-api".to_owned()),
        "{alice}"
    );
    assert!(
        !hers.contains(&"repository:checkout-web".to_owned()),
        "{alice}"
    );
    assert!(hers.len() < everything.len());
    // Inbound is filtered the same way: a repository's installations are visible to its owner.
    let (_, repos) = list("alice", "Repository").await;
    let payments = repos["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == "repository:payments-api")
        .unwrap();
    assert!(
        payments["inbound"]["installedOn"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        "{payments}"
    );
    assert!(payments["outbound"].is_object());
    // A direct read of one installation is filtered the same way.
    let both = dave["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| {
            let on = i["outbound"]["installedOn"].as_array();
            on.is_some_and(|a| a.contains(&json!("repository:checkout-web")))
                && on.is_some_and(|a| a.contains(&json!("repository:payments-api")))
        })
        .expect("an installation on both repositories");
    let (status, one) = get(
        &format!("{url}/v1/entities/{}", both["id"].as_str().unwrap()),
        "alice",
    )
    .await;
    assert_eq!(status, 200, "{one}");
    assert_eq!(
        one["outbound"]["installedOn"],
        json!(["repository:payments-api"]),
        "{one}"
    );

    let id = both["id"].as_str().unwrap();
    let relations = entity_view_relations(&url, id, "alice").await;
    assert_eq!(
        relations["out"],
        json!([{"relation":"installedOn","to":"repository:payments-api"}])
    );
    assert_eq!(
        entity_view_relations(&url, id, "erin").await["out"],
        json!([])
    );

    let (status, bad) = get(&format!("{url}/v1/entities?include=everything"), "dave").await;
    assert_eq!((status, bad["code"].as_str()), (400, Some("bad-include")));
}

#[tokio::test]
async fn hidden_sources_leave_declared_inbound_relations_empty() {
    // The same repository stays visible as installation access changes.
    let id = "repository:payments-api";
    for restricted in [false, true] {
        let Some(state) = build_state_with_model(
            None,
            |_| {},
            |_| {},
            |mut dsl| {
                if restricted {
                    dsl.push_str("\ntype installation\n  relations\n    define can_view: [user]\n");
                }
                dsl
            },
        )
        .await
        else {
            return;
        };
        let url = listen(state).await;
        let (status, entity) = get(&format!("{url}/v1/entities/{id}"), "alice").await;
        assert_eq!(status, 200);
        let incoming = entity["inbound"]["installedOn"].as_array().unwrap();
        assert_eq!(incoming.is_empty(), restricted);
        let view = entity_view_relations(&url, id, "alice").await;
        let sources: Vec<_> = view["in"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["relation"] == "installedOn")
            .map(|e| e["from"].clone())
            .collect();
        assert_eq!(&sources, incoming);
    }
}

#[tokio::test]
async fn a_ref_named_owned_by_has_its_own_facet() {
    let Some(url) = start_with(None, |doc| {
        let repo = doc["kinds"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|k| k["name"] == "Repository")
            .unwrap();
        // Two links share the wire name. Only the applied owner is public.
        repo["fields"]["ownedBy"] = json!({"type":"ref", "to":"Group", "facet":"operator"});
        let mapping = &mut repo["map"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|m| m["from"] == "github/repository")
            .unwrap()["set"];
        *mapping = json!(mapping.as_str().unwrap().replacen(
            '{',
            "{'ownedBy': 'group:checkout', ",
            1
        ));
    })
    .await
    else {
        return;
    };
    let id = "repository:payments-api";
    for (user, expected) in [
        ("erin", json!(["group:payments"])),
        ("dave", json!(["group:checkout", "group:payments"])),
    ] {
        let (status, entity) = get(&format!("{url}/v1/entities/{id}"), user).await;
        assert_eq!(status, 200);
        assert_eq!(entity["outbound"]["ownedBy"], expected, "{user}");
        let view = entity_view_relations(&url, id, user).await;
        let (status, graph) = get(
            &format!("{url}/v1/entities/{id}/graph?direction=out&relation=ownedBy"),
            user,
        )
        .await;
        assert_eq!(status, 200);
        let (status, incoming) = get(
            &format!("{url}/v1/entities/group:checkout/graph?direction=in&relation=ownedBy"),
            user,
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(
            incoming["edges"]
                .as_array()
                .unwrap()
                .iter()
                .any(|edge| edge["from"] == id),
            user == "dave",
            "{user}"
        );
        for edges in [&view["out"], &graph["edges"]] {
            let targets: Vec<_> = edges
                .as_array()
                .unwrap()
                .iter()
                .filter(|edge| edge["relation"] == "ownedBy")
                .map(|edge| &edge["to"])
                .collect();
            assert_eq!(json!(targets), expected, "{user}");
        }
    }
}

#[tokio::test]
async fn a_relation_read_from_a_hidden_field_is_not_listed() {
    // Repository.ownerClaim and ownership become owner-only: their relations must hide too.
    let Some(state) = build_state_with_model(
        None,
        |doc| {
            let kinds = doc["kinds"].as_array_mut().unwrap();
            let repo = kinds
                .iter_mut()
                .find(|k| k["name"] == "Repository")
                .unwrap();
            repo["fields"]["ownerClaim"]["facet"] = json!("owner");
            repo["fields"]["ownership"]["facet"] = json!("owner");
        },
        |_| {},
        |dsl| dsl,
    )
    .await
    else {
        return;
    };
    let url = listen(state).await;
    let read = |user: &'static str| {
        let url = url.clone();
        async move {
            let (status, one) =
                get(&format!("{url}/v1/entities/repository:payments-api"), user).await;
            assert_eq!(status, 200, "{one}");
            let (status, list) = get(
                &format!("{url}/v1/entities?kind=Repository&include=relations&limit=200"),
                user,
            )
            .await;
            assert_eq!(status, 200, "{list}");
            let listed = list["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|i| i["id"] == "repository:payments-api")
                .cloned()
                .unwrap();
            (one, listed)
        }
    };
    // alice is in the owning team, so she reads the field and its relation.
    let (one, listed) = read("alice").await;
    for e in [&one, &listed] {
        assert_eq!(
            e["outbound"]["ownerClaim"],
            json!(["group:payments"]),
            "{e}"
        );
    }
    // erin may view the repository but not its owner-only fields, nor the relations they name.
    let (one, listed) = read("erin").await;
    for e in [&one, &listed] {
        assert!(e["outbound"].get("ownerClaim").is_none(), "{e}");
        assert!(e["outbound"].get("ownedBy").is_none(), "{e}");
    }
    // The graph and the entity view hide them too.
    let id = "repository:payments-api";
    for (user, shown) in [("alice", true), ("erin", false)] {
        let (status, graph) =
            get(&format!("{url}/v1/entities/{id}/graph?direction=out"), user).await;
        assert_eq!(status, 200, "{graph}");
        let (status, page) = get(&format!("{url}/v1/views/entity/{id}"), user).await;
        assert_eq!(status, 200, "{page}");
        let view = entity_view_relations(&url, id, user).await;
        for edges in [&graph["edges"], &page["relations"]["out"], &view["out"]] {
            for name in ["ownerClaim", "ownedBy"] {
                let targets: Vec<_> = edges
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|e| e["relation"] == name)
                    .map(|e| e["to"].as_str().unwrap())
                    .collect();
                let expected: &[&str] = if shown { &["group:payments"] } else { &[] };
                assert_eq!(targets, expected, "{user} {name}: {edges}");
            }
        }
    }
}

#[tokio::test]
async fn a_filter_cannot_probe_a_hidden_facet() {
    let Some(url) = start().await else { return };
    let list = |user: &'static str| {
        let url = url.clone();
        async move {
            let r = reqwest::Client::new()
                .get(format!("{url}/v1/entities"))
                .query(&[
                    ("kind", "User"),
                    ("filter", "entity.email == 'alice@acme.example'"),
                ])
                .header("x-seikika-user", user)
                .send()
                .await
                .unwrap();
            let v: Value = r.json().await.unwrap();
            v["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i["id"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        }
    };
    // User.email is owner-only: erin can't see alice's, so her filter on it matches nothing.
    assert!(list("erin").await.is_empty());
    // A portal admin sees the facet, so the same filter finds alice.
    assert_eq!(list("dave").await, vec!["user:alice".to_owned()]);
}

#[tokio::test]
async fn collection_rosters_and_eligibility_respect_visibility() {
    let Some(url) = start_with(None, |doc| {
        doc["collections"] = json!([
            {"name":"repositories","kinds":["Repository"],"columns":["title"]},
            {"name":"alice-contact","kinds":["User"],
             "where":{"field":"email","equals":"alice@acme.example"}}
        ]);
        let tuple = doc["authz"]["tuples"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|tuple| tuple["kind"] == "Repository")
            .unwrap();
        let original = tuple["emit"].as_str().unwrap();
        tuple["emit"] = json!(format!(
            "entity.id == 'repository:ledger' ? [] : ({original})"
        ));
        let card = doc["scorecards"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|card| card["name"] == "ownership")
            .unwrap();
        card["facets"] = json!({"summary": "operator", "details": "operator"});
    })
    .await
    else {
        return;
    };

    for (user, expected_contacts, eligibility) in
        [("erin", 0, "restricted"), ("dave", 1, "eligible")]
    {
        let (code, list) = get(&format!("{url}/v1/collections"), user).await;
        assert_eq!(code, 200, "{list}");
        let (code, report) = get(&format!("{url}/v1/views/report?partial=true"), user).await;
        assert_eq!(code, 200, "{report}");
        for collection in list["collections"].as_array().unwrap() {
            let name = collection["name"].as_str().unwrap();
            let (code, detail) = get(&format!("{url}/v1/collections/{name}"), user).await;
            assert_eq!(code, 200, "{detail}");
            let offline_shape = report["collections"]
                .as_array()
                .unwrap()
                .iter()
                .find(|view| view["name"] == name)
                .unwrap();
            let members = detail["collection"]["members"].as_array().unwrap();
            assert_eq!(members, offline_shape["members"].as_array().unwrap());
            assert_eq!(collection["count"], members.len());
            assert!(!members.contains(&json!("repository:ledger")), "{detail}");
            if name == "alice-contact" {
                assert_eq!(members.len(), expected_contacts, "{detail}");
            }
        }
        let (status, detail) = get(
            &format!("{url}/v1/scorecards/ownership?entity=repository:checkout-web"),
            user,
        )
        .await;
        assert_eq!(status, 200, "{detail}");
        assert_eq!(detail["eligibility"], eligibility, "{detail}");
        let (status, denied) = get(
            &format!("{url}/v1/scorecards/ownership?entity=repository:ledger"),
            user,
        )
        .await;
        assert_eq!(status, 404, "{denied}");
    }
}

#[tokio::test]
async fn a_decision_never_outlives_its_snapshot() {
    let Some(url) = start().await else { return };
    let c = reqwest::Client::new();
    let members = |m: &[&str]| {
        json!([{"type": "record", "kind": "group", "externalId": "idp:group/payments",
            "data": {"slug": "payments", "displayName": "Payments", "parent": "engineering",
                     "githubTeam": "acme/payments", "members": m}}])
    };
    let details = |version: u64| {
        let url = url.clone();
        async move {
            let (_, r) = get(
                &format!(
                    "{url}/v1/entities/repository:payments-api/scorecards?min_snapshot={version}"
                ),
                "alice",
            )
            .await;
            r["scorecards"]["ownership"]["rules"]["redacted"] != true
        }
    };
    let ingest = |body: Value| {
        let (c, url) = (c.clone(), url.clone());
        async move {
            let r = c
                .post(format!("{url}/v1/ingest"))
                .header("x-seikika-connector", "idp")
                .json(&body)
                .send()
                .await
                .unwrap();
            r.json::<Value>().await.unwrap()["input_version"]
                .as_u64()
                .unwrap()
        }
    };
    // Read twice so the second answer can come from a kept decision.
    assert!(details(0).await && details(0).await);
    // The first read at the next snapshot already reflects each change: no TTL to wait out.
    let v = ingest(members(&[])).await;
    assert!(!details(v).await, "revoked membership still allowed");
    let v = ingest(members(&["alice"])).await;
    assert!(details(v).await, "restored membership still denied");
}

async fn assert_decision_projections(url: &str, actor: &str) -> Value {
    let (_, decisions) = get(&format!("{url}/v1/rebellion"), actor).await;
    let rpc: Value = reqwest::Client::new().post(format!("{url}/mcp")).header("x-seikika-user", actor)
        .json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"standard_decisions","arguments":{}}}))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(rpc["result"]["structuredContent"], decisions);
    let (status, report) = get(&format!("{url}/v1/views/report?partial=true"), actor).await;
    assert_eq!(status, 200, "{report}");
    let rows = report["rebellion"]["assignments"].as_array().unwrap();
    let historical = report["rebellion"]["historicalAssignments"]
        .as_array()
        .unwrap();
    let ids = |rows: &[Value], path: &str| -> std::collections::BTreeSet<String> {
        rows.iter()
            .map(|r| r.pointer(path).unwrap().as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        ids(rows, "/id"),
        ids(decisions["assignments"].as_array().unwrap(), "/binding/id")
    );
    let cases: Vec<_> = rows
        .iter()
        .chain(historical)
        .flat_map(|r| r["cases"].as_array().unwrap().iter().cloned())
        .collect();
    assert_eq!(
        ids(&cases, "/caseId"),
        ids(decisions["cases"].as_array().unwrap(), "/caseId")
    );
    report
}

#[tokio::test]
async fn dissent_requires_both_score_facets_or_an_explicit_grant() {
    let root = std::env::temp_dir().join(format!("seikika-fga-decisions-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let binding = |id: &str| {
        json!({"id":id,"issuer":"org","standard":"release","revision":"r1",
        "scope":"repository:checkout-web","scorecard":id,"rule":"has-owner","publish":true,"delegates":["alice"]})
    };
    let mut bindings = [
        "ownership",
        "private-summary",
        "public-control",
        "missing-card",
        "missing-rule",
        "stale-pin",
    ]
    .map(binding);
    bindings[4]["scorecard"] = json!("public-control");
    bindings[4]["rule"] = json!("missing");
    bindings[5]["scorecard"] = json!("public-control");
    bindings[5]["ruleDigest"] = json!(format!("sha256:{}", "0".repeat(64)));
    let write_policy = |bindings: &[Value]| {
        std::fs::write(
            root.join("rebellion-policy.json"),
            json!({"adopter":"checkout","assignments":bindings}).to_string(),
        )
        .unwrap()
    };
    write_policy(&bindings);
    let configure = |doc: &mut Value, publish_successor: bool| {
        let cards = doc["scorecards"].as_array_mut().unwrap();
        let index = cards
            .iter()
            .position(|card| card["name"] == "ownership")
            .unwrap();
        let mut restricted = cards[index].clone();
        restricted["name"] = json!("private-summary");
        restricted["facets"] =
            json!({"summary":if publish_successor {"public"} else {"operator"},"details":"public"});
        let mut public = cards[index].clone();
        public["name"] = json!("public-control");
        public["facets"] = json!({"summary":"public","details":"public"});
        cards[index]["facets"] = json!({"summary":"public","details":"operator"});
        cards.extend([restricted, public]);
    };
    let Some(url) = start_with(Some(root.clone()), |doc| configure(doc, false)).await else {
        std::fs::remove_dir_all(root).unwrap();
        return;
    };
    let client = reqwest::Client::new();
    for b in &bindings {
        let id = b["id"].as_str().unwrap();
        let response = client
            .post(format!("{url}/v1/rebellion"))
            .header("x-seikika-user", "alice")
            .json(
                &json!({"assignment":id,"revision":"r1","caseId":id,"eventId":"initial",
            "action":"reject","reason":"Incorrect applicability"}),
            )
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200, "{id}");
    }
    let endpoint = format!("{url}/v1/rebellion");
    let (_, owner) = get(&endpoint, "bob").await;
    assert_eq!(owner["assignments"].as_array().unwrap().len(), 1, "{owner}");
    assert_eq!(owner["cases"][0]["caseId"], "public-control");
    let (_, observer) = get(&endpoint, "erin").await;
    assert_eq!(observer["assignments"], owner["assignments"]);
    let (_, admin) = get(&endpoint, "dave").await;
    assert_eq!(admin["assignments"].as_array().unwrap().len(), 3);
    let (_, delegate) = get(&endpoint, "alice").await;
    assert_eq!(delegate["cases"].as_array().unwrap().len(), bindings.len());
    let (status, _) = get(&format!("{endpoint}/ownership/history"), "bob").await;
    assert_eq!(status, 404);
    let report = assert_decision_projections(&url, "bob").await;
    assert_eq!(report["rebellionSummary"]["activeRejections"], 1);
    assert_decision_projections(&url, "alice").await;
    bindings[1]["revision"] = json!("r2");
    bindings[2]["revision"] = json!("r2");
    write_policy(&bindings);
    let (_, observer) = get(&endpoint, "bob").await;
    assert_eq!(observer["assignments"].as_array().unwrap().len(), 1);
    assert_eq!(observer["cases"], json!([]));
    let (status, _) = get(&format!("{endpoint}/public-control/history"), "bob").await;
    assert_eq!(status, 404);
    let (_, delegate) = get(&endpoint, "alice").await;
    assert_eq!(delegate["cases"].as_array().unwrap().len(), bindings.len());
    let successor_url = start_with(Some(root.clone()), |doc| configure(doc, true))
        .await
        .unwrap();
    let report = assert_decision_projections(&successor_url, "bob").await;
    assert_eq!(
        report["rebellion"]["assignments"].as_array().unwrap().len(),
        2
    );
    assert_eq!(report["rebellion"]["historicalAssignments"], json!([]));
    assert_eq!(report["rebellionSummary"]["activeRejections"], 0);
    assert_eq!(report["rebellionSummary"]["everRejectedAssignments"], 0);
    let delegated = assert_decision_projections(&successor_url, "alice").await;
    assert_eq!(
        delegated["rebellion"]["historicalAssignments"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let operator = assert_decision_projections(&successor_url, "dave").await;
    assert_eq!(
        operator["rebellion"]["historicalAssignments"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    // An operator explicitly publishing this charter can still export both historical revisions.
    let mut src = seikika_model::load::load(&portal()).unwrap();
    configure(&mut src.document, true);
    let (manifest, _) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    let decisions = seikika_api::report::rebellion::LocalDecisions::load(&root, 1).unwrap();
    let offline = decisions
        .publication(&Default::default(), &manifest.unwrap(), |_, _| true)
        .unwrap();
    assert_eq!(
        offline["historicalAssignments"],
        delegated["rebellion"]["historicalAssignments"]
    );
    std::fs::remove_dir_all(root).unwrap();
}

/// Add a catalog user and return the input version that holds it.
async fn add_user(url: &str, login: &str, email: &str) -> u64 {
    let user = json!({"type": "record", "kind": "user", "externalId": format!("idp:user/{login}"),
        "data": {"login": login, "name": login, "email": email}});
    let response = reqwest::Client::new()
        .post(format!("{url}/v1/ingest"))
        .header("x-seikika-connector", "idp")
        .json(&vec![user])
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 202);
    response.json::<Value>().await.unwrap()["input_version"]
        .as_u64()
        .unwrap()
}

#[tokio::test]
async fn email_identity_requires_one_exact_catalog_mapping() {
    let Some(url) = start().await else { return };
    let me = format!("{url}/v1/me");
    let (status, dev) = get(&me, "user:alice").await;
    assert_eq!(status, 200);
    assert_eq!(dev["user"], "user:alice");
    let (status, caller) = get(&me, "alice@acme.example").await;
    assert_eq!(status, 200);
    assert_eq!(caller["user"], "user:alice");
    assert_eq!(get(&me, "nobody@unmapped.example").await.0, 403);
    // A provider may return the email as the person typed it (#839).
    let (status, caller) = get(&me, "Alice@ACME.example").await;
    assert_eq!(status, 200);
    assert_eq!(caller["user"], "user:alice");
    // Policies and hearings tell people apart by the subject, so it has one spelling.
    assert_eq!(caller["subject"], "alice@acme.example");
    // A user added later is found the same way.
    let kim = add_user(&url, "kim", "kim@acme.example").await;
    let kim = format!("{me}?min_snapshot={kim}");
    assert_eq!(get(&kim, "KIM@acme.example").await.1["user"], "user:kim");

    // Two people whose emails differ only in case each need their exact spelling.
    let version = add_user(&url, "upper", "Alice@acme.example").await;
    let me = format!("{url}/v1/me?min_snapshot={version}");
    for (email, user) in [
        ("alice@acme.example", "user:alice"),
        ("Alice@acme.example", "user:upper"),
    ] {
        let (status, caller) = get(&me, email).await;
        assert_eq!((status, &caller["user"]), (200, &json!(user)));
        assert_eq!(caller["subject"], email);
    }
    assert_eq!(get(&me, "ALICE@acme.example").await.0, 403);

    let version = add_user(&url, "alias", "alice@acme.example").await;
    let me = format!("{url}/v1/me?min_snapshot={version}");
    assert_eq!(get(&me, "alice@acme.example").await.0, 403);
}

#[tokio::test]
async fn signed_login_claim_and_email_use_distinct_namespaces() {
    use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
    use seikika_authz::authn::{AuthConfig, Authenticator, Mode};
    let keys = Path::new(env!("CARGO_MANIFEST_DIR")).join("../seikika-authz/tests/fixtures");
    let mut signer = Header::new(Algorithm::RS256);
    signer.kid = Some("test-rsa".into());
    let key =
        EncodingKey::from_rsa_pem(&std::fs::read(keys.join("test-rsa.pem")).unwrap()).unwrap();
    for (unrestricted, claim) in [(false, "sub"), (true, "sub"), (true, "email")] {
        let src = seikika_model::load::load(&portal()).unwrap();
        let (manifest, _) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
        let config = seikika_api::Config {
            auth_mode: "oidc".into(),
            allow_unrestricted: unrestricted,
            debounce: Duration::from_millis(1),
            ..Default::default()
        };
        let authn = Authenticator::new(
            AuthConfig {
                mode: Mode::Oidc,
                jwks: Some(format!("file://{}", keys.join("test-jwks.json").display())),
                issuer: Some("https://issuer.example".into()),
                audience: Some("portal".into()),
                subject_claim: claim.into(),
                static_pats: [(
                    seikika_authz::authn::pat_hash("tbx_fixture"),
                    "user:alice".into(),
                )]
                .into(),
                pat_limits: Default::default(),
                pat_errors: Vec::new(),
            },
            None,
        );
        let mut store = seikika_store::load_fixtures(&portal()).unwrap();
        store.ingest(
            "idp",
            &[
                json!({"type": "record", "kind": "user", "externalId": "idp:user/kim",
                    "data": {"login": "kim", "name": "Kim", "email": "kim@acme.example"}}),
            ],
        );
        let state = seikika_api::app_state_with(
            manifest.unwrap(),
            &src.document,
            Arc::new(SharedMem(Mutex::new(store))),
            None,
            config,
            authn,
            None,
        );
        let task = tokio::spawn(state.clone().run_snapshot_loop());
        state.wait_for(0, Duration::from_secs(5)).await.unwrap();
        // The Kelvin sign lowercases to an ASCII k, but the address that holds it is another one.
        for login in [
            "alice",
            "alice@acme.example",
            "Alice@ACME.example",
            "\u{212a}im@acme.example",
            "user:alice",
            "org:alice",
        ] {
            let claims = json!({(claim):login, "iss":"https://issuer.example", "aud":"portal", "exp":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()+300});
            let jwt = encode(&signer, &claims, &key).unwrap();
            let mut headers = axum::http::HeaderMap::new();
            headers.insert("authorization", format!("Bearer {jwt}").parse().unwrap());
            let caller = state.caller(&headers).await;
            if claim == "email" && login.eq_ignore_ascii_case("alice@acme.example") {
                let caller = caller.unwrap();
                assert_eq!(caller.user, "user:alice");
                assert_eq!(caller.subject, "alice@acme.example");
                continue;
            }
            match (unrestricted && claim == "sub", login) {
                (false, _) if unrestricted => assert_eq!(caller.err().unwrap().status(), 403),
                (false, _) => assert_eq!(caller.err().unwrap().status(), 503),
                (true, "alice") => assert_eq!(caller.unwrap().user, "user:alice"),
                _ => assert_eq!(caller.err().unwrap().status(), 403),
            }
        }
        if unrestricted {
            let mut headers = axum::http::HeaderMap::new();
            headers.insert("authorization", "Bearer tbx_fixture".parse().unwrap());
            let pat = state.caller(&headers).await.unwrap();
            assert_eq!(pat.method, "pat");
            assert_eq!(pat.user, "user:alice");
        }
        task.abort();
    }
}

#[tokio::test]
async fn run_fields_follow_the_same_role_boundary_on_rest_and_mcp() {
    let portal = seikika_exec::run::new_id("visibility").replace('_', "-");
    let served = seikika_api::actions::served_dir(&portal);
    let parent = served.parent().unwrap();
    std::fs::create_dir_all(parent).unwrap();
    let temp = tempfile::Builder::new()
        .prefix(&portal)
        .rand_bytes(0)
        .tempdir_in(parent)
        .unwrap();
    let Some(url) = start_with(None, |doc| {
        doc["portal"]["name"] = json!(portal);
        // The reference tuples use the portal name in both static grants and CEL.
        let tuples = doc["authz"]["tuples"]
            .to_string()
            .replace("portal:acme", &format!("portal:{portal}"));
        doc["authz"]["tuples"] = serde_json::from_str(&tuples).unwrap();
        doc["authz"]["tuples"][0]["static"]
            .as_array_mut()
            .unwrap()
            .push(json!({"user": "user:dave", "relation": "member", "object": "group:security"}));
    })
    .await
    else {
        return;
    };
    let client = reqwest::Client::new();
    let marker = seikika_exec::run::new_id("review");
    let id = seikika_exec::run::new_id("run");
    let directory = temp.path().join("runs");
    let path = directory.join(format!("{id}.json"));
    // Publish a complete stored run. This test exercises access to existing records.
    let mut fixture = tempfile::NamedTempFile::new_in(directory).unwrap();
    serde_json::to_writer(
        fixture.as_file_mut(),
        &json!({
            "id": id, "action": "install-approved-app", "action_version": "v1",
            "entity": "repository:checkout-web", "inputs": {"justification": marker},
            "requested_by": "user:bob", "via": "api", "portal": portal, "executor": "command",
            "snapshot": "", "effects": [], "state": "awaiting_approval", "events": [], "outputs": {},
            "approval": {"required": true, "approvers": ["group:security"]}
        }),
    )
    .unwrap();
    fixture.persist_noclobber(&path).unwrap();
    let endpoint = format!("{url}/v1/runs/{id}");
    for (user, detail) in [("erin", false), ("bob", true), ("dave", true)] {
        let (code, record) = get(&endpoint, user).await;
        assert_eq!(code, 200);
        if detail {
            assert_eq!(record["can_review"], user == "dave");
            assert_eq!(record["can_cancel"], true);
        } else {
            assert!(record.get("can_review").is_none());
            assert!(record.get("can_cancel").is_none());
        }
        let verified: Value = client
            .post(format!("{endpoint}/verify"))
            .header("x-seikika-user", user)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let rpc: Value = client.post(format!("{url}/mcp")).header("x-seikika-user",user)
            .json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_run","arguments":{"run":id}}}))
            .send().await.unwrap().json().await.unwrap();
        for doc in [&record, &verified, &rpc["result"]["structuredContent"]] {
            assert_eq!(doc["id"], id, "{doc}");
            assert_eq!(doc.get("inputs").is_some(), detail);
            assert_eq!(doc.get("pending_approvers").is_some(), detail);
            assert_eq!(doc.to_string().contains(&marker), detail);
        }
        let (_, list) = get(
            &format!("{url}/v1/runs?entity=repository:checkout-web"),
            user,
        )
        .await;
        let item = list["runs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap();
        assert_eq!(item.get("pending_approvers").is_some(), detail);
        assert!(item.get("can_review").is_none());
        assert!(item.get("can_cancel").is_none());
    }
    let refused = client
        .post(format!("{endpoint}/approvals"))
        .header("x-seikika-user", "erin")
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status(), 403);
    assert!(!refused.text().await.unwrap().contains("group:security"));
}

/// Relation conflict evidence can contain private connector record IDs. The operator can trace
/// both claims, while a caller with ordinary catalog access cannot read the diagnostic.
#[tokio::test]
async fn relation_conflict_evidence_is_limited_to_operators() {
    let Some(state) = build_state(
        None,
        |manifest| {
            let installation = manifest["kinds"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|kind| kind["name"] == "GitHubAppInstallation")
                .unwrap();
            installation["relations"]["installedOn"]["cardinality"] = json!({"incoming": "0..1"});
        },
        |_| {},
    )
    .await
    else {
        return;
    };
    let marker = "private-import-ticket-1742";
    state
        .store
        .ingest(
            "github",
            &[json!({
                "type": "record", "kind": "installation", "externalId": marker,
                "data": {"id": 4414, "app_slug": "sketchy-bot", "repository_selection": "selected",
                    "repositories": ["checkout-web"]}
            })],
        )
        .await
        .unwrap();
    let url = listen(state).await;
    let (code, ops) = get(&format!("{url}/v1/views/ops"), "dave").await;
    assert_eq!(code, 200, "{ops}");
    let diagnostic = ops["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| {
            item["code"] == "relation.cardinality-conflict"
                && item["location"]
                    .as_str()
                    .unwrap()
                    .contains("repository:checkout-web")
        })
        .expect("two installations claim checkout-web");
    let evidence = diagnostic["message"].as_str().unwrap();
    for witness in [
        "installation:4412",
        "installation:4414",
        "github:installation/4412",
        marker,
    ] {
        assert!(evidence.contains(witness), "{evidence}");
    }
    let (code, forbidden) = get(&format!("{url}/v1/views/ops"), "erin").await;
    assert_eq!(code, 403, "{forbidden}");
    assert!(!forbidden.to_string().contains(marker));
    for route in ["/v1/snapshot", "/v1/views/report?partial=true"] {
        let (code, limited) = get(&format!("{url}{route}"), "erin").await;
        assert_eq!(code, 200, "{route}: {limited}");
        assert!(limited.get("diagnostics").is_none());
        assert!(
            !limited.to_string().contains(marker),
            "exposed private origin at {route}"
        );
    }
}

#[tokio::test]
async fn single_scorecard_reads_agree_with_the_entity_and_respect_rule_access() {
    let Some(url) = start_with(None, |manifest| {
        for card in manifest["scorecards"].as_array_mut().unwrap() {
            for rule in card["rules"].as_array_mut().unwrap() {
                rule["evidence"] = json!(format!(
                    "'{} evidence for ' + entity.title",
                    rule["name"].as_str().unwrap()
                ));
            }
        }
    })
    .await
    else {
        return;
    };
    let id = "repository:checkout-web";
    let levels = json!({"bronze": 2, "none": 1, "silver": 1, "skipped": 1});
    for (user, can_read) in [("erin", false), ("bob", true)] {
        let (status, entity) = get(&format!("{url}/v1/entities/{id}/scorecards"), user).await;
        assert_eq!(status, 200, "{entity}");
        let (status, list) = get(&format!("{url}/v1/scorecards"), user).await;
        assert_eq!(status, 200, "{list}");
        let cards = list["scorecards"].as_array().unwrap();
        let ownership = cards.iter().find(|c| c["name"] == "ownership").unwrap();
        assert_eq!(ownership["by_level"], levels);

        // Both cards score the same entity but disagree about its level and failing rule.
        for (name, level, rule) in [
            ("ownership", "bronze", "branch-protected"),
            ("github-app-hygiene", "none", "only-approved-apps"),
        ] {
            let card = &entity["scorecards"][name];
            assert_eq!(card["level"], level);
            let path = format!("{url}/v1/scorecards/{name}");
            let (status, detail) = get(&format!("{path}?entity={id}"), user).await;
            assert_eq!(status, 200, "{detail}");
            assert_eq!(detail["score"], *card);
            let (status, filtered) = get(&format!("{path}?rule={rule}"), user).await;
            assert_eq!(status, 200, "{filtered}");
            let (status, view) = get(&format!("{url}/v1/views/scorecard/{name}"), user).await;
            assert_eq!(status, 200, "{view}");
            assert_eq!(
                view["by_level"]["skipped"],
                json!(["repository:legacy-tool"])
            );
            let evidence = format!("{rule} evidence for Checkout web app");
            if can_read {
                assert_eq!(filtered["count"], 1);
                let row = &filtered["entities"][0];
                assert_eq!(row["id"], id);
                assert_eq!(row["failing"][rule], card["rules"][rule]);
                assert_eq!(row["failing"][rule]["evidence"], evidence);
                assert_eq!(view["failing_rules"][rule], 1);
            } else {
                assert_eq!(card["rules"]["redacted"], true);
                let (status, results) = get(&path, user).await;
                assert_eq!(status, 200, "{results}");
                for response in [&detail, &results, &view] {
                    assert!(!response.to_string().contains(&evidence));
                }
                assert_eq!(filtered["entities"], json!([]));
                assert_eq!(view["failing_rules"], json!({}));
            }
        }
    }
}

#[tokio::test]
async fn private_trait_applicability_stays_private_across_score_and_campaign_reads() {
    let Some(url) = start_with(None, |manifest| {
        let repos = manifest["kinds"].as_array_mut().unwrap().iter_mut()
            .find(|kind| kind["name"] == "Repository").unwrap();
        repos["implements"] = json!(["ArchiveStatus"]);
        repos["fields"]["archived"]["facet"] = json!("operator");
        manifest["traits"] = json!([{"name":"ArchiveStatus","fields":{"archived":{"type":"boolean"}}}]);
        manifest["scorecards"].as_array_mut().unwrap().push(json!({
            "name":"archive-status","trait":"ArchiveStatus","owner":"group:platform","levels":["ready"],
            "appliesTo":"!entity.archived",
            "facets":{"summary":"operator","details":"operator"},
            "rules":[{"name":"active","level":"ready","check":"!entity.archived"}],
        }));
        manifest["campaigns"] = json!([{
            "name":"archive-campaign","owner":"group:platform","milestones":[{"name":"done","targetPercent":100}],
            "includes":[{"scorecard":"archive-status","atLeast":"ready"}]
        }]);
    })
    .await
    else {
        return;
    };
    for (id, state) in [
        ("repository:payments-api", "eligible"),
        ("repository:legacy-tool", "excluded"),
    ] {
        let (code, limited) = get(&format!("{url}/v1/entities/{id}/scorecards"), "erin").await;
        assert_eq!(code, 200, "{limited}");
        let score = &limited["scorecards"]["archive-status"];
        assert_eq!(score["level"]["redacted"], true);
        assert!(score.get("rules").is_none());
        let route = format!("{url}/v1/scorecards/archive-status?entity={id}");
        let (_, restricted) = get(&route, "erin").await;
        assert_eq!(restricted["eligibility"], "restricted");
        assert_eq!(restricted["score"], *score);
        let (_, operator) = get(&route, "dave").await;
        assert_eq!(operator["eligibility"], state);
    }
    let (code, list) = get(&format!("{url}/v1/scorecards"), "erin").await;
    assert_eq!(code, 200, "{list}");
    let cards = list["scorecards"].as_array().unwrap();
    let archive = cards
        .iter()
        .find(|c| c["name"] == "archive-status")
        .unwrap();
    assert_eq!(archive["by_level"], json!({"hidden": 5}));
    let route = format!("{url}/v1/scorecards/archive-status?level=skipped");
    let (code, limited) = get(&route, "erin").await;
    assert_eq!(code, 200, "{limited}");
    assert_eq!(limited["entities"], json!([]));
    let (_, operator) = get(&route, "dave").await;
    assert_eq!(operator["count"], 1);
    let route = format!("{url}/v1/campaigns/archive-campaign");
    let (code, limited) = get(&route, "erin").await;
    assert_eq!(code, 200, "{limited}");
    assert_eq!(limited["campaign"]["inScope"], 0);
    assert_eq!(limited["campaign"]["entities"], json!([]));
    assert_eq!(limited["campaign"]["milestones"][0]["met"], false);
    let (_, operator) = get(&route, "dave").await;
    assert_eq!(operator["campaign"]["inScope"], 4);
    assert_eq!(operator["campaign"]["milestones"][0]["met"], true);
}

#[tokio::test]
async fn graph_prunes_readable_edges_beyond_a_hidden_hop_in_both_directions() {
    // payments --private--> checkout --public--> ledger --private--> platform
    let Some(url) = start_with(None, |manifest| {
        manifest["kindExtensions"] = json!([{
            "kind":"Repository", "namespace":"internal",
            "fields":{
                "peer":{"type":"ref", "to":"Repository", "facet":"operator"},
                "next":{"type":"ref", "to":"Repository"}
            },
            "map":[{"from":"github/repository", "id":"'repository:' + record.name",
                "set":concat!(
                    "record.name == 'payments-api' ? {'peer':'repository:checkout-web'} : ",
                    "record.name == 'checkout-web' ? {'next':'repository:ledger'} : ",
                    "record.name == 'ledger' ? {'peer':'repository:platform-infra'} : {}"
                )}]
        }]);
    })
    .await
    else {
        return;
    };
    let payments = "repository:payments-api";
    let checkout = "repository:checkout-web";
    let ledger = "repository:ledger";
    let platform = "repository:platform-infra";
    let all = [checkout, ledger, payments, platform];
    let public = [checkout, ledger];
    for (direction, root, middle) in [("out", payments, checkout), ("in", platform, ledger)] {
        for (user, start, expected) in [
            ("dave", root, &all[..]),
            ("erin", root, std::slice::from_ref(&root)),
            ("erin", middle, &public[..]),
        ] {
            let route = format!("{url}/v1/entities/{start}/graph?direction={direction}&depth=3");
            let (code, graph) = get(&route, user).await;
            assert_eq!(code, 200, "{graph}");
            // Ignore unrelated installation and ownership edges in the reference portal.
            let repos: Vec<_> = graph["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|node| node["kind"] == "Repository")
                .map(|node| node["id"].as_str().unwrap())
                .collect();
            assert_eq!(repos, expected, "{user} {route}");
            let edges = graph["edges"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|edge| edge["relation"].as_str().unwrap().starts_with("internal."))
                .count();
            assert_eq!(edges, expected.len() - 1, "{user} {route}: {graph}");
        }
    }
}

#[tokio::test]
async fn graph_hides_endpoints_reached_only_by_a_protected_namespace_reference() {
    let Some(url) = start_with(None, |manifest| {
        manifest["kindExtensions"] = json!([{
            "kind":"Repository","namespace":"internal","fields":{"peer":{"type":"ref","to":"Repository","facet":"operator"}},
            "map":[{"from":"github/repository","id":"'repository:' + record.name",
                "set":"record.name == 'payments-api' ? {'peer': 'repository:checkout-web'} : {}"}]
        }]);
    }).await else { return; };
    for (root, direction) in [("payments-api", "out"), ("checkout-web", "in")] {
        let route = format!(
            "{url}/v1/entities/repository:{root}/graph?relation=internal.peer&direction={direction}&depth=3"
        );
        let (code, limited) = get(&route, "erin").await;
        assert_eq!(code, 200, "{limited}");
        assert_eq!(limited["nodes"].as_array().unwrap().len(), 1, "{limited}");
        assert_eq!(limited["edges"], json!([]));
        let (code, operator) = get(&route, "dave").await;
        assert_eq!(code, 200, "{operator}");
        assert_eq!(operator["nodes"].as_array().unwrap().len(), 2, "{operator}");
        assert_eq!(operator["edges"].as_array().unwrap().len(), 1, "{operator}");
    }
}

#[tokio::test]
async fn operator_paths_hide_other_repositories_sharing_an_installation() {
    let Some(url) = start_with(None, |manifest| {
        let repo = manifest["kinds"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|k| k["name"] == "Repository")
            .unwrap();
        repo["fields"]["sharedInstalls"] = json!({
            "type":"list", "items":"string", "facet":"operator",
            "traverse":["^installedOn","installedOn"], "computed":"paths.map(p, p[1].id)"
        });
    })
    .await
    else {
        return;
    };
    let route = format!("{url}/v1/entities/repository:payments-api");
    let (status, limited) = get(&route, "alice").await;
    assert_eq!(status, 200);
    assert_eq!(limited["fields"]["sharedInstalls"]["redacted"], true);
    assert!(
        !limited["fields"]["sharedInstalls"]
            .to_string()
            .contains("checkout-web")
    );
    let (status, full) = get(&route, "dave").await;
    assert_eq!(status, 200);
    assert!(
        full["fields"]["sharedInstalls"]
            .as_array()
            .unwrap()
            .contains(&json!("repository:checkout-web"))
    );
}
