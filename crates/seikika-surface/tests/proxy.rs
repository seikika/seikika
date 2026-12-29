//! `seikika serve` with a surface (D01M96X8TGAM7WXTFXRARRX1PCQ): the echo surface answers with
//! what core handed it, so each test reads what crossed the process boundary. Core
//! authenticates the caller, passes no credential of the caller's, mints one that reads `/v1` as
//! the caller and revokes it when the answer ends, and returns answers that cannot run script.

use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const ECHO: &str = env!("CARGO_BIN_EXE_seikika-surface-echo");

async fn start() -> String {
    // The clock alone isn't unique: tests run in parallel, and two that read the same instant
    // shared a directory, so one truncated the manifest while the other read it. The counter
    // separates tests in this process; the pid and time separate processes.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "seikika-surface-proxy-{}-{}-{n}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = json!({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "surfaces", "owner": "group:platform", "seikika": "0.6"},
        "connectors": [{"name": "inv", "package": "builtin:git-files", "runtime": "remote", "records": ["service"]}],
        "kinds": [{
            "name": "Service",
            "identityFrom": ["connector:inv"],
            "fields": {"title": {"type": "string"}},
            "sources": {"default": ["connector:inv"]},
            "map": [{"from": "inv/service", "id": "'service:' + record.name", "set": "{'title': record.name}"}],
        }],
        "surfaces": [
            {"name": "echo", "package": ECHO, "config": {"greeting": "hello"}},
            {"name": "large", "package": ECHO, "maxRequestMiB": 2},
            {"name": "missing", "package": dir.join("no-such-program").display().to_string()},
        ],
    });
    std::fs::write(dir.join("seikika.yaml"), manifest.to_string()).unwrap();
    let src = seikika_model::load::load(&dir).unwrap();
    let (m, errors) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:?}");
    let store = Arc::new(seikika_store::SharedMem(Mutex::new(
        seikika_store::MemStore::new(),
    )));
    let config = seikika_api::Config {
        debounce: Duration::from_millis(20),
        ..Default::default()
    };
    let mut auth = seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev);
    (auth.static_pats, auth.pat_limits, _) = seikika_authz::authn::parse_static_pats(
        "deploys=tbx_reads;scope=read, parent=tbx_report;scope=report:read",
    );
    let authn = seikika_authz::authn::Authenticator::new(auth, None);
    let state =
        seikika_api::app_state_with(m.unwrap(), &src.document, store, None, config, authn, None);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(seikika_api::serve(state, listener));
    // Wait for the surface's ready line.
    let client = reqwest::Client::new();
    for _ in 0..100 {
        let r = client
            .get(format!("{url}/x/echo/"))
            .header("x-seikika-user", "ada")
            .send()
            .await;
        if r.is_ok_and(|r| r.status() != 503) {
            return url;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the echo surface did not become ready");
}

async fn echo(url: &str, path: &str) -> Value {
    reqwest::Client::new()
        .get(format!("{url}{path}"))
        .header("x-seikika-user", "ada")
        .header("cookie", "portal-session=secret")
        .header("seikika-user", "user:root")
        .header("seikika-surface-key", "guess")
        .header("seikika-scope", "read")
        .header("accept", "application/json")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap()
}

#[tokio::test]
async fn a_token_that_only_reads_may_use_a_surface() {
    let url = start().await;
    let client = reqwest::Client::new();
    // POST too: Backstage's clients read many entities with one.
    for method in [reqwest::Method::GET, reqwest::Method::POST] {
        let answer = client
            .request(method.clone(), format!("{url}/x/echo/entities"))
            .bearer_auth("tbx_reads")
            .send()
            .await
            .unwrap();
        assert_eq!(answer.status(), 200, "{method}");
        let got: Value = answer.json().await.unwrap();
        assert_eq!(got["user"], "user:deploys");
        assert_eq!(got["scope"], "read", "a surface may keep data of its own");
        assert_eq!(got["writeRefused"]["code"], "insufficient-scope", "{got}");
    }
    let report = client
        .get(format!("{url}/x/echo/entities"))
        .bearer_auth("tbx_report")
        .send()
        .await
        .unwrap();
    assert_eq!(
        report.status(),
        403,
        "a report reader reads the report only"
    );
}

#[tokio::test]
async fn a_surface_gets_the_request_and_a_credential_that_reads_as_the_caller() {
    let url = start().await;
    let got = echo(
        &url,
        "/x/echo/api/catalog/entities?filter=kind%3Dcomponent&limit=2",
    )
    .await;
    assert_eq!(got["method"], "GET");
    assert_eq!(got["path"], "/api/catalog/entities");
    assert_eq!(got["query"], "filter=kind%3Dcomponent&limit=2");
    assert_eq!(got["prefix"], "/x/echo");
    assert_eq!(got["config"], json!({"greeting": "hello"}));
    // Core's view of the caller, not the caller's claim.
    assert_eq!(got["user"], "user:ada");
    assert_eq!(got["me"]["user"], "user:ada", "{got}");
    assert_eq!(got["scope"], Value::Null, "a session has no limit: {got}");
    // The credential reads; it does not write.
    assert_eq!(
        got["writeRefused"],
        json!({"status": 403, "code": "insufficient-scope"}),
        "{got}"
    );
    // Nor does it reach a surface, this one included.
    assert_eq!(
        got["surfaceRefused"],
        json!({"status": 403, "code": "insufficient-scope"}),
        "{got}"
    );
    let headers = got["headers"].as_object().unwrap();
    assert_eq!(headers["accept"], "application/json");
    for gone in ["cookie", "x-seikika-user"] {
        assert!(!headers.contains_key(gone), "{gone} reached the surface");
    }
    assert!(
        headers["authorization"]
            .as_str()
            .unwrap()
            .starts_with("Bearer tbs_")
    );
    assert_ne!(headers["seikika-surface-key"], "guess");

    let root = echo(&url, "/x/echo").await;
    assert_eq!(root["path"], "/");
}

#[tokio::test]
async fn the_credential_ends_with_the_answer() {
    let url = start().await;
    let got = echo(&url, "/x/echo/anything").await;
    let token = got["headers"]["authorization"].as_str().unwrap().to_owned();
    let me = reqwest::Client::new()
        .get(format!("{url}/v1/me"))
        .header("authorization", token)
        .send()
        .await
        .unwrap();
    assert_eq!(me.status(), 401);
}

#[tokio::test]
async fn a_caller_core_does_not_know_never_reaches_the_surface() {
    let url = start().await;
    let client = reqwest::Client::new();
    let anonymous = client.get(format!("{url}/x/echo/")).send().await.unwrap();
    assert_eq!(anonymous.status(), 401);
    let forged = client
        .get(format!("{url}/x/echo/"))
        .header("authorization", "Bearer tbs_0000")
        .send()
        .await
        .unwrap();
    assert_eq!(forged.status(), 401);
}

#[tokio::test]
async fn an_answer_cannot_run_script_or_set_cookies_on_the_portal() {
    let url = start().await;
    let page = reqwest::Client::new()
        .get(format!("{url}/x/echo/page"))
        .header("x-seikika-user", "ada")
        .send()
        .await
        .unwrap();
    assert_eq!(page.status(), 200);
    for gone in [
        "set-cookie",
        "access-control-allow-origin",
        "access-control-allow-credentials",
        "clear-site-data",
    ] {
        assert!(
            page.headers().get(gone).is_none(),
            "{gone} reached the caller"
        );
    }
    assert_eq!(page.headers()["etag"], "\"page\"");
    assert_eq!(
        page.headers()["content-security-policy"],
        "sandbox; default-src 'none'"
    );
    assert_eq!(page.headers()["x-content-type-options"], "nosniff");
}

#[tokio::test]
async fn an_unknown_or_stopped_surface_says_so() {
    let url = start().await;
    let client = reqwest::Client::new();
    let unknown = client
        .get(format!("{url}/x/nothing/"))
        .header("x-seikika-user", "ada")
        .send()
        .await
        .unwrap();
    assert_eq!(unknown.status(), 404);
    // A mount spelled with escapes is not forwarded to the surface's root.
    let escaped = client
        .get(format!("{url}/x/ec%68o/admin"))
        .header("x-seikika-user", "ada")
        .send()
        .await
        .unwrap();
    assert_eq!(escaped.status(), 404);
    let missing = client
        .get(format!("{url}/x/missing/"))
        .header("x-seikika-user", "ada")
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), 503);
    assert_eq!(missing.headers()["retry-after"], "5");
    let body: Value = missing.json().await.unwrap();
    assert_eq!(body["code"], "surface-unavailable", "{body}");
}

#[tokio::test]
async fn a_body_is_forwarded_up_to_its_limit() {
    let url = start().await;
    let client = reqwest::Client::new();
    let posted: Value = client
        .post(format!("{url}/x/echo/api/catalog/entities/by-refs"))
        .header("x-seikika-user", "ada")
        .json(&json!({"entityRefs": ["component:default/a"]}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(posted["method"], "POST");
    let post = async |surface: &str, bytes: usize| {
        client
            .post(format!("{url}/x/{surface}/"))
            .header("x-seikika-user", "ada")
            .body(vec![b'x'; bytes])
            .send()
            .await
            .unwrap()
            .status()
    };
    assert_eq!(post("echo", (1 << 20) + 1).await, 413);
    // `large` sets its own limit. It may still be starting.
    let mut status = post("large", (1 << 20) + 1).await;
    for _ in 0..100 {
        if status != 503 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        status = post("large", (1 << 20) + 1).await;
    }
    assert_eq!(status, 200);
    assert_eq!(post("large", (2 << 20) + 1).await, 413);
}
