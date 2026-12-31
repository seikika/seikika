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
    build_state_answered_by(Default::default(), root, edit, configure, model).await
}

/// [`build_state_with_model`] with `checks` choosing who answers permission checks.
async fn build_state_answered_by(
    checks: seikika_api::decisions::Checks,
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
        capabilities: seikika_serve::server::capabilities(),
        debounce: Duration::from_millis(50),
        report_root: root,
        authz_checks: checks,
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

/// Start only the publisher, with OpenFGA answering every check: that call is where
/// [`request_across_publication`] parks a request. The fixture and the test write supply every
/// input revision.
async fn start_publication_test() -> Option<Arc<seikika_api::AppState>> {
    let checks = seikika_api::decisions::Checks::OpenFga;
    let state = build_state_answered_by(checks, None, |_| {}, |_| {}, |dsl| dsl).await?;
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
    request_across_publication_at(state, request, 0)
        .await
        .expect("request completed before we published its replacement snapshot")
}

/// The same, after the request has waited `waits` times before. `None` when it needs no more.
async fn request_across_publication_at(
    state: &Arc<seikika_api::AppState>,
    request: axum::extract::Request,
    mut waits: usize,
) -> Option<(axum::response::Response, String, String)> {
    use std::task::Poll;

    let before = state.snapshot().unwrap();
    let mut read = Box::pin(seikika_api::routes::router(state.clone()).oneshot(request));
    // On this single-thread runtime, the uncached OpenFGA check yields inside the
    // handler. Park the request until a new publication has completely replaced it.
    let parked = std::future::poll_fn(|cx| match read.as_mut().poll(cx) {
        Poll::Ready(_) => Poll::Ready(false),
        Poll::Pending if waits == 0 => Poll::Ready(true),
        Poll::Pending => {
            waits -= 1;
            Poll::Pending
        }
    });
    if !parked.await {
        return None;
    }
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
    Some((
        read.await.unwrap(),
        before.snapshot_id.clone(),
        after.snapshot_id.clone(),
    ))
}

/// Preview `action` as `user`. `serve` runs background loops (freshness, in-image connectors)
/// that may publish while a test runs. A preview that publications keep overtaking answers 503
/// `snapshot-not-ready`, which a client retries. Any other answer is returned as it came.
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
async fn a_group_of_reads_straddling_publication_is_answered_from_the_new_snapshot() {
    let group = json!([
        {"operationName":"PortalStatus"},
        {"operationName":"EntityTools", "variables":{"id":"repository:payments-api"}},
    ]);
    // Publish at every point where the group waits: before it takes its snapshot, and after.
    let mut waits = 0;
    loop {
        // A new server each time: one that has answered before knows the permissions and waits less.
        let Some(state) = start_publication_test().await else {
            return;
        };
        let request = axum::http::Request::post("/v1/graphql")
            .header("content-type", "application/json")
            .header("x-seikika-user", "alice")
            .body(axum::body::Body::from(group.to_string()))
            .unwrap();
        let answer = request_across_publication_at(&state, request, waits).await;
        let Some((response, _, after)) = answer else {
            break;
        };
        assert_eq!(response.status(), 200, "after {waits} waits");
        assert_eq!(response.headers()["x-seikika-snapshot"], after);
        assert_eq!(response.headers()["cache-control"], "private, no-store");
        let answers = response_json(response).await;
        let status = &answers[0]["data"]["portalStatus"];
        assert_eq!(status["snapshot"], after, "after {waits} waits");
        assert_eq!(answers[1]["data"]["entity"]["snapshot"], after);
        // How many files could not be read is for administrators.
        assert_eq!(status["admin"], false);
        assert!(status["unreadable"].is_null(), "{status}");
        waits += 1;
    }
    assert!(
        waits > 1,
        "the group never waited after it took its snapshot"
    );
}

#[tokio::test]
async fn preview_straddling_publication_is_prepared_again() {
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
    // yields. On resume, prepared returns Err because the action is absent. That refusal belongs
    // to the superseded snapshot, so the answer comes from preparing it again on the new one.
    // (`scripts/action-durability-acceptance.py` checks this with an executor whose first
    // preview fails and whose second does not.)
    let (stale, before, after) = request_across_publication(&state, request()).await;
    let status = stale.status();
    let problem = response_json(stale).await;
    assert_eq!(status, 404, "preview across {before} → {after}: {problem}");
    assert_eq!(problem["code"], "not-offered");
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
    let Some(state) = build_state(None, |_| {}, |fga| fga.move_to(|place| place.base = base)).await
    else {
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
    // Where a missing tuple can grant, one that OpenFGA refuses keeps the set from being used.
    let outsider = |dsl: String| {
        let member = "    define member: [user, group#member]\n";
        dsl.replacen(
            member,
            &format!("{member}    define outsider: [user] but not member\n"),
            1,
        )
    };
    let Some(state) = build_state_with_model(None, |_| {}, |_| {}, outsider).await else {
        return;
    };
    let url = listen(state.clone()).await;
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

    // A program that keeps data of its own asks whether the caller is among the owners.
    for (who, entity, sees) in [
        ("bob", "repository:checkout-web", true),
        ("dave", "repository:checkout-web", true),
        ("erin", "repository:checkout-web", false),
        ("alice", "repository:ledger", false),
    ] {
        let (_, r) = get(&format!("{url}/v1/entities/{entity}"), who).await;
        assert_eq!(r["caller"]["seesOwnerFacet"], sees, "{who} {entity}");
    }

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
    build_state_with_model(None, |_| {}, |_| {}, owner_only).await
}

/// The reference model, where only its owners and administrators view an entity.
fn owner_only(dsl: String) -> String {
    let open = "define can_view: viewer from portal";
    assert!(dsl.contains(open));
    dsl.replace(
        open,
        "define can_view: member from owner or admin from portal",
    )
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
    // The snapshot's own tuples would answer most checks without asking.
    let checks = seikika_api::decisions::Checks::OpenFga;
    let away = |fga: &mut seikika_authz::OpenFga| fga.move_to(|place| place.base = base);
    let state = build_state_answered_by(checks, None, |_| {}, away, |dsl| dsl).await;
    let Some(state) = state else {
        return;
    };
    let url = listen(state).await;
    for path in ["repository:payments-api", "repository:absent"]
        .into_iter()
        .flat_map(entity_paths)
    {
        let (status, error) = get(&format!("{url}{path}"), "alice").await;
        assert_eq!(status, 503, "{path}: {error}");
        assert_eq!(error["code"], "authz-unavailable", "{path}");
    }
    // A request that shows nobody's data still gets its answer.
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let list = reqwest::Client::new()
        .post(format!("{url}/mcp"))
        .header("x-seikika-user", "alice")
        .json(&list)
        .send()
        .await
        .unwrap();
    assert_eq!(list.status(), 200);
    let list: Value = list.json().await.unwrap();
    assert!(list["result"]["tools"][0]["name"].is_string(), "{list}");
    // Nor does an administrator look like anyone else.
    let (status, error) = get(&format!("{url}/v1/views/ops"), "alice").await;
    assert_eq!(status, 503, "{error}");
    assert_eq!(error["code"], "authz-unavailable");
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

// Reconstruct the entity tools from the two responses the portal originally used.
async fn entity_tools(url: &str, id: &str, user: &str) -> Value {
    let page = format!("{url}/v1/views/entity/{id}");
    let (status, full) = get(&page, user).await;
    assert_eq!(status, 200, "{full}");
    assert_eq!(full["entity"]["id"], id);
    assert!(full["fixes"]["ownership"].is_object());
    assert!(full["relations"].is_object());
    let restricted: serde_json::Map<_, _> = full["scorecards"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, score)| score["level"]["redacted"] == true)
        .map(|(name, score)| (name.clone(), score["level"].clone()))
        .collect();
    let (status, decisions) = get(&format!("{url}/v1/rebellion"), user).await;
    assert_eq!(status, 200, "{decisions}");
    let assigned = decisions["assignments"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["binding"]["scope"] == id);
    let expected = json!({
        "snapshot": full["snapshot"], "actions": full["actions"], "freshness": full["freshness"],
        "refreshable": full["refreshable"], "restricted": restricted, "assigned": assigned
    });
    let (status, tools) = get(&format!("{page}?view=tools"), user).await;
    assert_eq!(status, 200, "{tools}");
    assert_eq!(tools, expected);
    tools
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
        // Keep connector freshness fixed between the full and projected reads.
        for connector in doc["connectors"].as_array_mut().unwrap() {
            connector["runtime"] = json!("remote");
        }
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
    let id = "repository:checkout-web";
    let observer_tools = entity_tools(&url, id, "erin").await;
    assert_eq!(observer_tools["assigned"], true);
    assert_eq!(
        observer_tools["restricted"]["private-summary"]["redacted"],
        true
    );
    assert_eq!(
        entity_tools(&url, "repository:ledger", "erin").await["assigned"],
        false
    );
    // Only the hidden assignment remains. A delegate can still review it.
    write_policy(&bindings[1..2]);
    assert_eq!(entity_tools(&url, id, "erin").await["assigned"], false);
    assert_eq!(entity_tools(&url, id, "alice").await["assigned"], true);
    // The menu's hint follows the same rule, and does not tell that a hidden assignment exists.
    for (user, expected) in [("erin", false), ("alice", true)] {
        let answer: Value = reqwest::Client::new()
            .post(format!("{url}/v1/graphql"))
            .header("x-seikika-user", user)
            .json(&json!({"operationName": "PortalStatus"}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let status = &answer["data"]["portalStatus"];
        assert_eq!(status["hasAssignedStandards"], expected, "{user}: {answer}");
    }
    let admin_tools = entity_tools(&url, id, "dave").await;
    assert_eq!(admin_tools["assigned"], true);
    assert_eq!(admin_tools["restricted"], json!({}));
    write_policy(&bindings);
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
            capabilities: seikika_serve::server::capabilities(),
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
                subject_external_id: None,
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

/// A portal whose name, and so whose run records, no other test uses. The directory goes with it.
async fn start_with_runs(
    model: impl FnOnce(String) -> String,
) -> Option<(String, tempfile::TempDir, String)> {
    let portal = seikika_exec::run::new_id("visibility").replace('_', "-");
    let served = seikika_api::actions::served_dir(&portal);
    let parent = served.parent().unwrap();
    std::fs::create_dir_all(parent).unwrap();
    let temp = tempfile::Builder::new()
        .prefix(&portal)
        .rand_bytes(0)
        .tempdir_in(parent)
        .unwrap();
    let named = |doc: &mut Value| {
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
    };
    let state = build_state_with_model(None, named, |_| {}, model).await?;
    Some((listen(state).await, temp, portal))
}

/// Store a complete run that bob requested, as an earlier request would have. Returns its id.
fn store_run(directory: &Path, portal: &str, marker: &str) -> String {
    let id = seikika_exec::run::new_id("run");
    let directory = directory.join("runs");
    let path = directory.join(format!("{id}.json"));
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
    id
}

/// Whoever may not view an entity learns of no run on it, not even that there is one.
#[tokio::test]
async fn a_run_on_a_hidden_entity_does_not_exist_for_others() {
    let Some((url, temp, portal)) = start_with_runs(owner_only).await else {
        return;
    };
    let id = store_run(temp.path(), &portal, "why");
    let hidden = get(
        &format!("{url}/v1/entities/repository:checkout-web"),
        "erin",
    )
    .await;
    assert_eq!(hidden.0, 404, "erin must not see the entity in this test");
    for (user, sees) in [("bob", true), ("erin", false)] {
        let (code, run) = get(&format!("{url}/v1/runs/{id}"), user).await;
        assert_eq!(code, if sees { 200 } else { 404 }, "{user}: {run}");
        let (code, list) = get(&format!("{url}/v1/runs"), user).await;
        assert_eq!(code, 200);
        let listed = list["runs"].as_array().unwrap().iter();
        assert_eq!(
            listed.filter(|r| r["id"] == id).count(),
            usize::from(sees),
            "{user}: {list}"
        );
    }
}

#[tokio::test]
async fn run_fields_follow_the_same_role_boundary_on_rest_and_mcp() {
    let Some((url, temp, portal)) = start_with_runs(|dsl| dsl).await else {
        return;
    };
    let client = reqwest::Client::new();
    let marker = seikika_exec::run::new_id("review");
    let id = store_run(temp.path(), &portal, &marker);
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
    // Someone who may see that the run exists may not cancel it; its requester may.
    for (user, status) in [("erin", 403), ("bob", 200)] {
        let cancel = client.post(format!("{endpoint}/cancel"));
        let answer = cancel.header("x-seikika-user", user).send().await.unwrap();
        assert_eq!(answer.status(), status, "{user}");
    }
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
    // The reference portal has no rule for either, which its empty entity pages don't say.
    assert_eq!(ops["not_set_up"], json!(["documentation", "tool-panels"]));
    // Facts about a repository that the kind's own source does not list, and who said what.
    let unlisted = ops["unlisted"].as_array().unwrap();
    let repositories = unlisted
        .iter()
        .find(|group| group["prefix"] == "repository")
        .expect("one repository is not listed");
    assert_eq!(repositories["ids"], json!(["repository:ghost-service"]));
    assert_eq!(repositories["kind"], "Repository");
    let sources = |key: &str| repositories[key].as_array().unwrap().clone();
    assert!(!sources("listed_by").is_empty(), "{repositories}");
    assert!(
        sources("facts_from")
            .iter()
            .all(|name| !sources("listed_by").contains(name))
    );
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

/// Adds what the workload tests need: a cluster's records and a rule on Repository.
fn with_workloads(doc: &mut Value, facet: Option<&str>) {
    doc["connectors"].as_array_mut().unwrap().push(json!({
        "name": "prod", "package": "seikika-connector-kubernetes-not-installed",
        "runtime": "remote", "config": {"cluster": "prod"}, "records": ["kubernetes-workload"],
    }));
    let kinds = doc["kinds"].as_array_mut().unwrap();
    let repo = kinds.iter_mut().find(|k| k["name"] == "Repository");
    let mut rule =
        json!({"from": "*/kubernetes-workload", "select": "{'selector': 'team in (a,b)'}"});
    if let Some(facet) = facet {
        rule["facet"] = json!(facet);
    }
    repo.unwrap()["workloads"] = rule;
}

/// Extends Repository with a field that only owners may read: `runs.selector`.
fn restrict_in_extension(doc: &mut Value) {
    doc["kindExtensions"] = json!([{"kind": "Repository", "namespace": "runs", "fields": {
        "selector": {"type": "string", "facet": "owner", "computed": "'team=a'"}}}]);
}

async fn put_workload(state: &seikika_api::AppState) {
    let record = json!({"type": "record", "kind": "kubernetes-workload",
        "externalId": "kubernetes:prod/shop/deployment/quiet-otter",
        "data": {"cluster": "prod", "namespace": "shop", "kind": "Deployment",
                 "name": "quiet-otter", "status": "healthy", "labels": {"team": "a"}}});
    let version = state.store.ingest("prod", &[record]).await.unwrap();
    for _ in 0..200 {
        if state.snapshot().is_some_and(|p| p.input_version >= version) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the workload was not published");
}

#[tokio::test]
async fn workloads_are_shown_to_whoever_may_view_the_entity_and_no_one_else() {
    let owners_only = |dsl: String| {
        let open = "define can_view: viewer from portal";
        assert!(dsl.contains(open));
        dsl.replace(
            open,
            "define can_view: member from owner or admin from portal",
        )
    };
    let edit = |doc: &mut Value| with_workloads(doc, None);
    let Some(state) = build_state_with_model(None, edit, |_| {}, owners_only).await else {
        return;
    };
    let url = listen(state.clone()).await;
    put_workload(&state).await;
    let of = |id: &str| format!("{url}/v1/entities/repository:{id}/workloads");

    // alice's team owns payments-api.
    let (status, seen) = get(&of("payments-api"), "alice").await;
    assert_eq!(status, 200, "{seen}");
    assert_eq!(seen["items"][0]["name"], "quiet-otter", "{seen}");
    // erin has no team: the answer is the one for an entity that does not exist.
    let (status, hidden) = get(&of("payments-api"), "erin").await;
    let (missing_status, missing) = get(&of("no-such-thing"), "erin").await;
    assert_eq!((status, missing_status), (404, 404));
    assert_eq!(hidden["code"], missing["code"]);
    assert!(!hidden.to_string().contains("quiet-otter"), "{hidden}");
    // No session, no answer.
    assert_eq!(
        reqwest::get(of("payments-api")).await.unwrap().status(),
        401
    );
    // The records are not entities, so nothing else lists them.
    for path in ["search?q=quiet-otter", "entities?kind=Repository&limit=200"] {
        let (_, listed) = get(&format!("{url}/v1/{path}"), "dave").await;
        assert!(
            !listed.to_string().contains("quiet-otter\""),
            "{path}: {listed}"
        );
    }
}

#[tokio::test]
async fn a_facet_on_the_rule_or_on_a_field_it_reads_withholds_workloads() {
    let on_rule = |doc: &mut Value| with_workloads(doc, Some("owner"));
    let reading = |doc: &mut Value, select: &str| {
        with_workloads(doc, None);
        let kinds = doc["kinds"].as_array_mut().unwrap();
        let repo = kinds.iter_mut().find(|k| k["name"] == "Repository");
        let repo = repo.unwrap();
        repo["fields"]["ownership"]["facet"] = json!("owner");
        repo["workloads"]["select"] = json!(select);
    };
    let on_field = |doc: &mut Value| {
        reading(
            doc,
            "has(entity.ownership) ? {'selector': 'team=a'} : {'selector': 'team=b'}",
        );
    };
    // The field is read without being named as `entity.<field>`.
    let on_index = |doc: &mut Value| {
        reading(
            doc,
            "'ownership' in entity ? {'selector': 'team=a'} : {'selector': 'team=b'}",
        );
    };
    // The restricted field belongs to an extension, and the rule reads its namespace.
    let on_extension = |doc: &mut Value| {
        with_workloads(doc, None);
        restrict_in_extension(doc);
        let kinds = doc["kinds"].as_array_mut().unwrap();
        let repo = kinds.iter_mut().find(|k| k["name"] == "Repository");
        repo.unwrap()["workloads"]["select"] =
            json!("has(entity.runs) ? {'selector': 'team=a'} : {'selector': 'team=a,x=y'}");
    };
    let edits: [&dyn Fn(&mut Value); 4] = [&on_rule, &on_field, &on_index, &on_extension];
    for edit in edits {
        let Some((url, state)) = start_with_state(None, edit).await else {
            return;
        };
        put_workload(&state).await;
        let of = format!("{url}/v1/entities/repository:payments-api/workloads");
        let (status, seen) = get(&of, "alice").await;
        assert_eq!((status, &seen["total"]), (200, &json!(1)), "{seen}");
        let (status, withheld) = get(&of, "erin").await;
        assert_eq!(status, 200, "{withheld}");
        assert_eq!(withheld["items"]["redacted"], true, "{withheld}");
        assert_eq!(withheld["items"]["requires"], "can_view_details");
        // Neither the count nor the selector tells what was withheld.
        assert_eq!(withheld["total"], 0);
        assert!(withheld["selection"].is_null(), "{withheld}");
    }
}

/// A live read is allowed exactly where the workload is shown, and logs only to the rule's
/// `logs` facet of those.
#[cfg(unix)]
#[tokio::test]
async fn live_reads_follow_the_workloads_permission_and_logs_need_their_own() {
    let live = |doc: &mut Value, logs: &str| {
        with_workloads(doc, None);
        let connectors = doc["connectors"].as_array_mut().unwrap();
        let prod = connectors.last_mut().unwrap();
        prod["runtime"] = json!("in-image");
        prod["package"] = json!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/live-connector.sh"
        ));
        let kinds = doc["kinds"].as_array_mut().unwrap();
        let repo = kinds.iter_mut().find(|k| k["name"] == "Repository");
        repo.unwrap()["workloads"]["logs"] = json!(logs);
    };
    // alice's team owns payments-api, erin has no team, and dave runs the portal.
    for (logs, readers) in [
        ("owner", ["alice", "dave"].as_slice()),
        ("operator", &["dave"]),
    ] {
        let edit = |doc: &mut Value| live(doc, logs);
        let Some((url, state)) = start_with_state(None, edit).await else {
            return;
        };
        let of = format!("{url}/v1/entities/repository:payments-api/workloads");
        for _ in 0..200 {
            let registered = state.hub.registration("prod").is_some();
            if registered && get(&of, "alice").await.1["total"] == 1 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let workload = "workload=kubernetes:prod/shop/deployment/quiet-otter";
        for user in ["alice", "erin", "dave"] {
            let may = readers.contains(&user);
            let (_, page) = get(&of, user).await;
            assert_eq!(page["total"], 1, "{user}: {page}");
            assert_eq!(page["logs"] == true, may, "{logs} {user}: {page}");
            let (status, log) = get(&format!("{of}/logs?{workload}&pod=p"), user).await;
            assert_eq!(status, if may { 200 } else { 403 }, "{logs} {user}: {log}");
            // Everyone sees activity; an event that may quote a container needs the logs' facet.
            let (status, seen) = get(&format!("{of}/activity?{workload}"), user).await;
            assert_eq!(status, 200, "{seen}");
            let messages = if may { "all" } else { "safe" };
            assert_eq!(seen["asked"]["inputs"]["messages"], messages, "{user}");
        }
        for read in ["activity", "logs"] {
            let address = format!("{of}/{read}?{workload}&pod=p");
            assert_eq!(reqwest::get(address).await.unwrap().status(), 401);
        }
    }

    // Who may not view the entity, or not its workloads, gets no live read of them.
    let hidden = |dsl: String| {
        dsl.replace(
            "define can_view: viewer from portal",
            "define can_view: member from owner or admin from portal",
        )
    };
    let edit = |doc: &mut Value| live(doc, "public");
    let state = build_state_with_model(None, edit, |_| {}, hidden).await;
    let url = listen(state.unwrap()).await;
    let withheld = |doc: &mut Value| {
        live(doc, "public");
        let kinds = doc["kinds"].as_array_mut().unwrap();
        let repo = kinds.iter_mut().find(|k| k["name"] == "Repository");
        repo.unwrap()["workloads"]["facet"] = json!("owner");
    };
    let (facet_url, _) = start_with_state(None, withheld).await.unwrap();
    for (url, want) in [(url, 404), (facet_url, 403)] {
        for read in ["activity", "logs"] {
            let of = format!("{url}/v1/entities/repository:payments-api/workloads/{read}");
            let asked = "workload=kubernetes:prod/shop/deployment/quiet-otter&pod=p";
            let (status, v) = get(&format!("{of}?{asked}"), "erin").await;
            assert_eq!(status, want, "{read}: {v}");
            assert!(!v.to_string().contains("quiet-otter"), "{v}");
        }
    }
}

/// Adds two panels to Repository: `runs` shows stored records, `builds` asks a connector live.
fn with_panels(doc: &mut Value, facet: Option<&str>, select: &str) {
    let connectors = doc["connectors"].as_array_mut().unwrap();
    connectors.push(
        json!({"name": "ci", "package": "seikika-connector-ci-not-installed",
        "runtime": "remote", "records": ["ci-run"]}),
    );
    connectors.push(
        json!({"name": "tool", "runtime": "in-image", "records": ["tool-build"],
        "package": concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/live-panels.sh")}),
    );
    let mut stored = json!({"name": "runs", "title": "Runs", "kinds": ["Repository"],
        "from": "*/ci-run", "select": select, "key": "record.project",
        "show": "record.hidden ? null : {'title': record.name, 'url': record.url}"});
    let mut live = json!({"name": "builds", "title": "Builds", "kinds": ["Repository"],
        "from": "tool/tool-build", "select": select,
        "show": "{'title': record.key, 'facts': [['Asked', record.asked]]}"});
    if let Some(facet) = facet {
        stored["facet"] = json!(facet);
        live["facet"] = json!(facet);
    }
    doc["panels"] = json!([stored, live]);
}

async fn put_runs(state: &seikika_api::AppState) {
    let run = |id: &str, project: &str, url: &str, hidden: bool| {
        json!({"type": "record", "kind": "ci-run", "externalId": format!("run:{id}"),
            "data": {"project": project, "name": format!("quiet-otter-{id}"), "url": url,
                     "hidden": hidden}})
    };
    let records = [
        run("1", "payments", "https://ci.example/1", false),
        run("2", "payments", "javascript:alert(1)", false),
        run("3", "payments", "https://ci.example/3", true),
        run("4", "elsewhere", "https://ci.example/4", false),
    ];
    let version = state.store.ingest("ci", &records).await.unwrap();
    for _ in 0..200 {
        let published = state.snapshot().is_some_and(|p| p.input_version >= version);
        if published && state.hub.registration("tool").is_some() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the runs were not published, or the connector did not start");
}

#[cfg(unix)]
#[tokio::test]
async fn panels_are_shown_to_whoever_may_view_the_entity_and_no_one_else() {
    let owners_only = |dsl: String| {
        dsl.replace(
            "define can_view: viewer from portal",
            "define can_view: member from owner or admin from portal",
        )
    };
    let edit = |doc: &mut Value| with_panels(doc, None, "'payments'");
    let Some(state) = build_state_with_model(None, edit, |_| {}, owners_only).await else {
        return;
    };
    let url = listen(state.clone()).await;
    put_runs(&state).await;
    let of = |id: &str, rest: &str| format!("{url}/v1/entities/repository:{id}/panels{rest}");

    let (status, list) = get(&of("payments-api", ""), "alice").await;
    assert_eq!(status, 200, "{list}");
    let names: Vec<_> = list["items"].as_array().unwrap().iter().collect();
    assert_eq!(names[0]["name"], "runs");
    assert_eq!(
        (&names[0]["live"], &names[1]["live"]),
        (&json!(false), &json!(true))
    );
    let (_, runs) = get(&of("payments-api", "/runs"), "alice").await;
    // Only this key's records, without the one `show` leaves out, and no link that is not web.
    assert_eq!(runs["total"], 2, "{runs}");
    assert_eq!(runs["items"][0]["url"], "https://ci.example/1");
    assert!(runs["items"][1]["url"].is_null(), "{runs}");
    let (_, builds) = get(&of("payments-api", "/builds"), "alice").await;
    assert_eq!(builds["items"][0]["title"], "payments", "{builds}");
    // A second reader gets the same answer without another question to the tool.
    let (_, again) = get(&of("payments-api", "/builds?fresh=true"), "dave").await;
    assert_eq!(again["items"], builds["items"]);

    for path in ["", "/runs", "/builds", "/no-such-panel"] {
        // erin has no team: the answer is the one for an entity that does not exist.
        let (status, hidden) = get(&of("payments-api", path), "erin").await;
        let (missing_status, missing) = get(&of("no-such-thing", path), "erin").await;
        assert_eq!((status, missing_status), (404, 404), "{path}");
        assert_eq!(hidden["code"], missing["code"]);
        assert!(!hidden.to_string().contains("otter"), "{hidden}");
        let anonymous = reqwest::get(of("payments-api", path)).await.unwrap();
        assert_eq!(anonymous.status(), 401, "{path}");
    }
    let (status, _) = get(&of("payments-api", "/no-such-panel"), "alice").await;
    assert_eq!(status, 404);
}

#[cfg(unix)]
#[tokio::test]
async fn a_facet_on_a_panel_or_on_a_field_it_reads_withholds_its_records() {
    let on_rule = |doc: &mut Value| with_panels(doc, Some("owner"), "'payments'");
    let on_field = |doc: &mut Value| {
        with_panels(
            doc,
            None,
            "'ownership' in entity ? 'payments' : 'elsewhere'",
        );
        let kinds = doc["kinds"].as_array_mut().unwrap();
        let repo = kinds.iter_mut().find(|k| k["name"] == "Repository");
        repo.unwrap()["fields"]["ownership"]["facet"] = json!("owner");
    };
    let on_extension = |doc: &mut Value| {
        let select = "entity.runs.selector == 'team=a' ? 'payments' : 'elsewhere'";
        with_panels(doc, None, select);
        restrict_in_extension(doc);
    };
    let edits: [&dyn Fn(&mut Value); 3] = [&on_rule, &on_field, &on_extension];
    for edit in edits {
        let Some((url, state)) = start_with_state(None, edit).await else {
            return;
        };
        put_runs(&state).await;
        for panel in ["runs", "builds"] {
            let of = format!("{url}/v1/entities/repository:payments-api/panels/{panel}");
            let (status, seen) = get(&of, "alice").await;
            assert_eq!(status, 200, "{seen}");
            assert!(seen["total"].as_u64() > Some(0), "{seen}");
            let (status, withheld) = get(&of, "erin").await;
            assert_eq!(status, 200, "{withheld}");
            assert_eq!(withheld["items"]["redacted"], true, "{withheld}");
            // Neither the count, the key nor the tool's state tells what was withheld.
            assert_eq!(withheld["total"], 0);
            assert_eq!(withheld["links"], json!([]));
            assert_eq!(withheld["sources"], json!([]));
        }
    }
}

/// A team's page gathers what it owns, for each reader from the entities they may see.
#[cfg(unix)]
#[tokio::test]
async fn a_team_page_gathers_the_panels_of_what_the_team_owns() {
    let edit = |facet: Option<&'static str>| {
        move |doc: &mut Value| {
            with_panels(
                doc,
                facet,
                "entity.id == 'repository:payments-api' ? 'payments' : 'elsewhere'",
            );
            for panel in doc["panels"].as_array_mut().unwrap() {
                panel["team"] = json!(true);
            }
        }
    };
    let Some((url, state)) = start_with_state(None, edit(None)).await else {
        return;
    };
    put_runs(&state).await;
    let snapshot = state.snapshot().unwrap();
    let ownership = |id: &str| &snapshot.derived.entities[id].fields["ownership"]["owner"];
    let team = ownership("repository:payments-api").as_str().unwrap();
    let owned = snapshot.by_field.owned_by(&snapshot.derived, team).len();
    let of = |path: &str| format!("{url}/v1/entities/{team}/panels{path}");

    let (status, list) = get(&of(""), "alice").await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list["items"][0]["team"], true, "{list}");
    let (_, runs) = get(&of("/runs"), "alice").await;
    assert_eq!(runs["team"], true);
    assert!(owned > 1 || runs["total"] == 2, "{owned}: {runs}");
    let (_, builds) = get(&of("/builds"), "alice").await;
    assert_eq!(builds["sources"][0]["state"], "read", "{builds}");

    // A panel for owners only gives a reader without a team nothing, not even that it exists.
    let Some((url, state)) = start_with_state(None, edit(Some("owner"))).await else {
        return;
    };
    put_runs(&state).await;
    let of = |path: &str| format!("{url}/v1/entities/{team}/panels{path}");
    let (_, seen) = get(&of("/runs"), "alice").await;
    assert!(seen["total"].as_u64() > Some(0), "{seen}");
    let (status, list) = get(&of(""), "erin").await;
    assert_eq!((status, &list["items"]), (200, &json!([])), "{list}");
    let (status, _) = get(&of("/runs"), "erin").await;
    assert_eq!(status, 404);

    // Nor does a public panel, where who owns an entity is for its owners only.
    let public = edit(None);
    let hidden_owner = move |doc: &mut Value| {
        public(doc);
        let kinds = doc["kinds"].as_array_mut().unwrap();
        let repo = kinds.iter_mut().find(|k| k["name"] == "Repository");
        repo.unwrap()["fields"]["ownership"]["facet"] = json!("owner");
    };
    let (url, state) = start_with_state(None, hidden_owner).await.unwrap();
    put_runs(&state).await;
    let of = |path: &str| format!("{url}/v1/entities/{team}/panels{path}");
    let (_, seen) = get(&of("/runs"), "alice").await;
    assert!(seen["total"].as_u64() > Some(0), "{seen}");
    let (status, list) = get(&of(""), "erin").await;
    assert_eq!((status, &list["items"]), (200, &json!([])), "{list}");
    assert_eq!(get(&of("/runs"), "erin").await.0, 404);
}

/// A team's own key wins. Only an empty selection can fall back to its repositories.
#[cfg(unix)]
#[tokio::test]
async fn named_panels_match_the_list_when_a_team_has_its_own_keys() {
    let edit = |doc: &mut Value| {
        with_panels(doc, None, "'payments'");
        let panel = |name: &str, direct: &str, team: bool| {
            let mut rule = doc["panels"][0].clone();
            rule["name"] = json!(name);
            rule["kinds"] = json!(["Group", "Repository"]);
            rule["team"] = json!(team);
            rule["select"] = json!(format!(
                "entity.id == 'group:payments' ? {direct} : 'payments'"
            ));
            rule
        };
        // Alice can see owner-only repository data but not the group's private panel.
        let mut restricted = panel("restricted", "'elsewhere'", true);
        restricted["facet"] = json!("owner");
        doc["panels"] = json!([
            panel("inherited", "null", true),
            panel("direct", "'elsewhere'", true),
            panel("broken", "false", true),
            restricted,
            panel("local", "null", false),
        ]);
    };
    let Some((url, state)) = start_with_state(None, edit).await else {
        return;
    };
    put_runs(&state).await;
    let base = format!("{url}/v1/entities/group:payments/panels");
    let (status, list) = get(&base, "alice").await;
    assert_eq!(status, 200, "{list}");
    let listed: Vec<_> = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["name"].as_str().unwrap(), p["team"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        listed,
        [
            ("direct", false),
            ("broken", false),
            ("restricted", false),
            ("inherited", true)
        ]
    );
    for (name, team) in listed {
        let (status, body) = get(&format!("{base}/{name}"), "alice").await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["name"], name);
        assert_eq!(body["team"], team);
        match name {
            "direct" => assert_eq!(body["items"][0]["title"], "quiet-otter-4"),
            "broken" => assert!(body["problem"].as_str().unwrap().contains("select")),
            "restricted" => assert_eq!(body["items"]["redacted"], true),
            "inherited" => assert_eq!(body["total"], 2),
            _ => unreachable!(),
        }
    }
    for name in ["local", "unknown"] {
        assert_eq!(get(&format!("{base}/{name}"), "alice").await.0, 404);
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_live_panel_says_what_the_tool_does_not_know_or_refuses() {
    let edit = |doc: &mut Value| with_panels(doc, None, "['gone', 'refused', 'payments']");
    let Some((url, state)) = start_with_state(None, edit).await else {
        return;
    };
    put_runs(&state).await;
    let of = format!("{url}/v1/entities/repository:payments-api/panels/builds");
    let (status, seen) = get(&of, "alice").await;
    assert_eq!(status, 200, "{seen}");
    let sources: Vec<_> = seen["sources"].as_array().unwrap().iter().collect();
    let states: Vec<_> = sources
        .iter()
        .map(|s| (s["key"].as_str(), s["state"].as_str()))
        .collect();
    assert_eq!(
        states,
        [
            (Some("gone"), Some("unknown")),
            (Some("payments"), Some("read")),
            (Some("refused"), Some("failed")),
        ]
    );
    assert_eq!(sources[2]["problem"], "the tool may not");
    // A wrong address answers like this too, so the reason names it.
    let unknown = sources[0]["problem"].as_str().unwrap();
    assert!(unknown.contains("address"), "{unknown}");
    assert!(
        seen["empty"].is_null(),
        "not beside lines or a failure: {seen}"
    );
    assert_eq!(seen["total"], 1, "one key's failure hides no other: {seen}");
    assert!(
        seen["problem"].is_null(),
        "it has something to show: {seen}"
    );

    // Nothing in the way is no member at all, as in 0.20.0.
    let edit = |doc: &mut Value| {
        with_panels(doc, None, "'payments'");
        doc["panels"][1]["show"] = json!("null");
    };
    let (url, _state) = start_with_state(None, edit).await.unwrap();
    let of = format!("{url}/v1/entities/repository:payments-api/panels/builds");
    let (_, seen) = get(&of, "alice").await;
    assert!(seen["empty"].is_string(), "{seen}");
    assert!(seen.get("problem").is_none(), "{seen}");

    // Without a line, the panel itself says why, and Operations says it to an administrator.
    for (key, why) in [("gone", "nothing by this name"), ("refused", "may not")] {
        let edit = |doc: &mut Value| with_panels(doc, None, &format!("'{key}'"));
        let (url, _state) = start_with_state(None, edit).await.unwrap();
        let of = format!("{url}/v1/entities/repository:payments-api/panels/builds");
        let (_, seen) = get(&of, "alice").await;
        assert!(seen["problem"].as_str().unwrap().contains(why), "{seen}");
        let (_, ops) = get(&format!("{url}/v1/views/ops"), "dave").await;
        let connectors = ops["connectors"].as_array().unwrap();
        let tool = connectors.iter().find(|c| c["name"] == "tool").unwrap();
        let failed = &tool["failed_reads"]["tool-build"];
        // That the tool does not know a name is no fault of the connector.
        assert_eq!(failed.is_null(), key == "gone", "{tool}");
        assert!(tool["last_read"].get("tool-build").is_none(), "{tool}");
        assert_eq!(get(&format!("{url}/v1/views/ops"), "alice").await.0, 403);
    }
}

/// An administrator's announcement reaches everyone who can sign in, also those who may view
/// nothing, until each has read it or it is taken back.
#[tokio::test]
async fn an_announcement_reaches_everyone_and_only_an_administrator_makes_one() {
    let portal = seikika_exec::run::new_id("announce").replace('_', "-");
    let served = seikika_api::actions::served_dir(&portal);
    std::fs::create_dir_all(served.parent().unwrap()).unwrap();
    let _state_directory = tempfile::Builder::new()
        .prefix(&portal)
        .rand_bytes(0)
        .tempdir_in(served.parent().unwrap())
        .unwrap();
    let rename = |doc: &mut Value| {
        let tuples = doc["authz"]["tuples"]
            .to_string()
            .replace("portal:acme", &format!("portal:{portal}"));
        doc["authz"]["tuples"] = serde_json::from_str(&tuples).unwrap();
        doc["portal"]["name"] = json!(portal);
        for c in doc["connectors"].as_array_mut().unwrap() {
            if c["name"] == "idp" {
                c["notify"] = json!(true);
            }
        }
    };
    let Some((url, _state)) = start_with_state(None, rename).await else {
        return;
    };
    let call = |method: reqwest::Method, path: String, user: &'static str, body: Value| {
        let request = reqwest::Client::new()
            .request(method, format!("{url}{path}"))
            .header("x-seikika-user", user)
            .json(&body);
        async move {
            let r = request.send().await.unwrap();
            let status = r.status().as_u16();
            (status, r.json::<Value>().await.unwrap_or_default())
        }
    };
    let unread = format!("{url}/v1/notifications/unread");
    let mut admins = Vec::new();
    for user in ["alice", "bob", "dave", "erin"] {
        if get(&unread, user).await.1["announces"] == true {
            admins.push(user);
        }
    }
    let [admin] = admins[..] else {
        panic!("one administrator expected: {admins:?}")
    };
    let post = |user, body| {
        call(
            reqwest::Method::POST,
            "/v1/announcements".into(),
            user,
            body,
        )
    };

    let (status, refused) = post("erin", json!({"title": "Mine"})).await;
    assert_eq!(status, 403, "{refused}");
    let (status, bad) = post(admin, json!({"title": "t", "link": "javascript:1"})).await;
    assert_eq!(status, 422, "{bad}");
    let (status, made) = post(admin, json!({"title": "Releases stop on Friday"})).await;
    assert_eq!(status, 201, "{made}");

    let (_, seen) = get(&unread, "erin").await;
    let banner = &seen["announcement"];
    assert_eq!(banner["title"], "Releases stop on Friday", "{seen}");
    let marks = json!({"notifications": [{"id": banner["id"], "revision": banner["revision"]}]});
    let read = "/v1/notifications/read".to_owned();
    call(reqwest::Method::POST, read, "erin", marks).await;
    assert_eq!(get(&unread, "erin").await.1["announcement"], Value::Null);
    assert_ne!(get(&unread, "bob").await.1["announcement"], Value::Null);

    // It stays the banner, however much has come in after it.
    let many: Vec<Value> = (0..101)
        .map(|n| {
            json!({"type": "notification", "id": format!("n{n}"), "title": "Later",
                "entity": "repository:checkout-web", "to": ["everyone"]})
        })
        .collect();
    let sent = reqwest::Client::new()
        .post(format!("{url}/v1/ingest"))
        .header("x-seikika-connector", "idp")
        .json(&many)
        .send()
        .await
        .unwrap();
    assert_eq!(sent.status(), 202);
    let (_, seen) = get(&unread, "bob").await;
    assert_eq!(seen["more"], true, "{seen}");
    assert_eq!(seen["announcement"]["title"], "Releases stop on Friday");

    let path = format!("/v1/announcements/{}", made["id"].as_str().unwrap());
    let withdraw = |user| call(reqwest::Method::DELETE, path.clone(), user, json!({}));
    assert_eq!(withdraw("erin").await.0, 403);
    assert_eq!(withdraw(admin).await.0, 204);
    assert_eq!(get(&unread, "bob").await.1["announcement"], Value::Null);
}

/// A campaign tells the owners of what falls short, says to each what they still have to do, and
/// leaves the inbox of those who are done.
#[tokio::test]
async fn a_campaign_reminds_the_owners_of_what_falls_short() {
    let portal = seikika_exec::run::new_id("remind").replace('_', "-");
    let served = seikika_api::actions::served_dir(&portal);
    std::fs::create_dir_all(served.parent().unwrap()).unwrap();
    let _state_directory = tempfile::Builder::new()
        .prefix(&portal)
        .rand_bytes(0)
        .tempdir_in(served.parent().unwrap())
        .unwrap();
    let edit = |doc: &mut Value| {
        let tuples = doc["authz"]["tuples"]
            .to_string()
            .replace("portal:acme", &format!("portal:{portal}"));
        doc["authz"]["tuples"] = serde_json::from_str(&tuples).unwrap();
        doc["portal"]["name"] = json!(portal);
        // The fixtures hold what the sources have. Reminders wait for a source this portal runs.
        for c in doc["connectors"].as_array_mut().unwrap() {
            c["runtime"] = json!("remote");
        }
        let campaign = |name: &str, start: &str| {
            json!({"name": name, "title": format!("Goal {name}"), "owner": "group:platform",
                "start": start, "end": "2999-12-31", "reminders": {"start": true},
                "includes": [{"scorecard": "ownership", "atLeast": "silver"}]})
        };
        let today = seikika_derive::utc_ymd_today();
        doc["campaigns"] = json!([
            campaign("silver", &today),
            campaign("old", "2020-01-01"),
            campaign("later", "2999-01-01"),
        ]);
    };
    let Some((url, _state)) = start_with_state(None, edit).await else {
        return;
    };
    let inbox = format!("{url}/v1/notifications");
    let mut found = json!([]);
    for _ in 0..100 {
        found = get(&inbox, "bob").await.1["notifications"].clone();
        if found != json!([]) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let reminders = found.as_array().unwrap();
    assert_eq!(reminders.len(), 1, "{found}");
    let bobs = &reminders[0];
    assert_eq!(bobs["event"], "campaign");
    assert_eq!(bobs["campaign"], "silver");
    assert_eq!(bobs["title"], "Goal silver: due by 2999-12-31");
    assert_eq!(bobs["body"], "1 of 1 still to do: Checkout web app");
    assert_eq!(bobs["entity"], "group:checkout");

    let (_, daves) = get(&inbox, "dave").await;
    let body = &daves["notifications"][0]["body"];
    assert_eq!(body, "1 of 1 still to do: platform-infra");
    let (_, carols) = get(&inbox, "carol").await;
    assert_eq!(carols["notifications"], json!([]), "owns nothing in it");
}

/// The inbox under authorization: an address never widens what a person may see, ownership is
/// followed when the inbox is read, and only a connector the manifest allows may send.
#[tokio::test]
async fn notifications_reach_only_people_who_may_view_the_entity() {
    let portal = seikika_exec::run::new_id("inbox").replace('_', "-");
    let served = seikika_api::actions::served_dir(&portal);
    std::fs::create_dir_all(served.parent().unwrap()).unwrap();
    let _state_directory = tempfile::Builder::new()
        .prefix(&portal)
        .rand_bytes(0)
        .tempdir_in(served.parent().unwrap())
        .unwrap();
    let Some(state) = build_state_with_model(
        None,
        |doc| {
            doc["portal"]["name"] = json!(portal);
            let tuples = doc["authz"]["tuples"]
                .to_string()
                .replace("portal:acme", &format!("portal:{portal}"));
            doc["authz"]["tuples"] = serde_json::from_str(&tuples).unwrap();
            for c in doc["connectors"].as_array_mut().unwrap() {
                if c["name"] == "idp" {
                    c["notify"] = json!(true);
                }
            }
        },
        |_| {},
        |dsl| {
            dsl.replace(
                "define can_view: viewer from portal",
                "define can_view: member from owner or admin from portal",
            )
        },
    )
    .await
    else {
        return;
    };
    let url = listen(state).await;
    let post = |path: &'static str, headers: [(&'static str, &'static str); 1], body: Value| {
        let request = reqwest::Client::new()
            .post(format!("{url}{path}"))
            .header(headers[0].0, headers[0].1)
            .json(&body);
        async move {
            let r = request.send().await.unwrap();
            (r.status().as_u16(), r.text().await.unwrap())
        }
    };
    let send = |connector: &'static str, body: Value| {
        post("/v1/ingest", [("x-seikika-connector", connector)], body)
    };
    let titles = |user: &'static str| {
        let url = format!("{url}/v1/notifications");
        async move {
            // A read that meets a permission change is asked to come back.
            let page = loop {
                match get(&url, user).await {
                    (200, page) => break page,
                    (503, _) => tokio::time::sleep(Duration::from_millis(20)).await,
                    refused => panic!("{refused:?}"),
                }
            };
            page["notifications"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n["title"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        }
    };
    let about = |id: &str, entity: &str, to: Value| json!({"type": "notification", "id": id, "title": id, "entity": entity, "to": to});

    let (code, body) = send(
        "idp",
        json!([
            about(
                "named",
                "repository:checkout-web",
                json!(["user:erin", "user:bob"])
            ),
            about("team", "repository:checkout-web", json!(["group:checkout"])),
            about(
                "all",
                "repository:checkout-web",
                json!(["everyone", "user:erin"])
            ),
            about("owned", "repository:payments-api", json!(["owner"])),
            about(
                "missing",
                "repository:no-such",
                json!(["everyone", "user:dave"])
            ),
        ]),
    )
    .await;
    assert_eq!(code, 202, "{body}");
    // erin is named twice but may not view the repository; an administrator may, and is not named.
    assert!(titles("erin").await.is_empty());
    // bob's team is part of alice's, so he owns what hers does.
    assert_eq!(titles("bob").await, ["owned", "all", "team", "named"]);
    assert_eq!(titles("dave").await, ["all"]);
    // alice's team owns payments-api, whatever the sender knew of it. She may not view the rest.
    assert_eq!(titles("alice").await, ["owned"]);
    let (_, count) = get(&format!("{url}/v1/notifications/unread"), "erin").await;
    assert_eq!(
        count,
        json!({"unread": 0, "more": false, "announcement": null, "announces": false}),
        "the count says nothing more than the list"
    );
    assert_eq!(
        reqwest::get(format!("{url}/v1/notifications"))
            .await
            .unwrap()
            .status(),
        401
    );

    // bob reads everything he can see. His marks are his alone.
    let (_, page) = get(&format!("{url}/v1/notifications?limit=2"), "bob").await;
    assert_eq!(page["notifications"].as_array().unwrap().len(), 2);
    let newest = page["notifications"][0]["revision"].clone();
    let next = &page["next"];
    let (_, rest) = get(&format!("{url}/v1/notifications?before={next}"), "bob").await;
    assert_eq!(rest["notifications"][0]["title"], "team");
    let (code, _) = post(
        "/v1/notifications/read",
        [("x-seikika-user", "bob")],
        json!({"through": newest}),
    )
    .await;
    assert_eq!(code, 204);
    let (_, unread) = get(&format!("{url}/v1/notifications?unread=true"), "bob").await;
    assert_eq!(unread["notifications"], json!([]));
    let (_, unread) = get(&format!("{url}/v1/notifications?unread=true"), "dave").await;
    assert_eq!(unread["notifications"][0]["title"], "all");

    // A connector the manifest does not allow is refused with its whole batch.
    let (code, body) = send(
        "github",
        json!([about("no", "repository:checkout-web", json!(["everyone"]))]),
    )
    .await;
    assert_eq!(code, 422, "{body}");
    assert!(body.contains("notify: true"), "{body}");
    // So is a batch with a link that is not a web address, and nothing in it is delivered.
    let mut bad = about("bad", "repository:checkout-web", json!(["everyone"]));
    bad["link"] = json!("https://portal.example@evil.example/");
    let good = about("good", "repository:checkout-web", json!(["everyone"]));
    let (code, body) = send("idp", json!([good, bad])).await;
    assert_eq!(code, 422, "{body}");
    assert_eq!(titles("dave").await, ["all"]);

    // Leaving the team takes its notifications away, those naming the person included.
    let (code, body) = send(
        "idp",
        json!([{"type": "record", "kind": "group", "externalId": "idp:group/checkout",
                "data": {"slug": "checkout", "displayName": "Checkout", "parent": "payments",
                         "githubTeam": "acme/checkout", "members": []}}]),
    )
    .await;
    assert_eq!(code, 202, "{body}");
    let deadline = Instant::now() + Duration::from_secs(20);
    while !titles("bob").await.is_empty() {
        assert!(Instant::now() < deadline, "bob still reads the inbox");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
