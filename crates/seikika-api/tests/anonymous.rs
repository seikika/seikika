//! No route answers a caller without credentials, except those listed here as open. Each handler
//! asks who is calling by itself, so a new route that forgets to would otherwise go unnoticed.
//! The routes are read from the source: one that is added is checked without changing this file.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Routes that answer anyone, and where that is decided or tested.
const OPEN: [&str; 8] = [
    // The same for every portal of a release, and it names nothing in this one.
    "/v1/openapi.json",
    // For load balancers and monitoring (npm/site/src/content/docs/operators/observability.md).
    "/healthz",
    "/readyz",
    "/metrics",
    // Signing in and out (tests/signin.rs).
    "/auth/login",
    "/auth/callback",
    "/auth/logout",
    "/auth/signed-out",
];

/// Surfaces check the caller only once the portal declares one (crates/seikika-surface/tests).
const SURFACES: &str = "/x/{name}";

/// The source of this crate, without its unit tests.
fn source(directory: &Path) -> String {
    let mut all = String::new();
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all += &source(&path);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let file = std::fs::read_to_string(&path).unwrap();
            all += file.split("#[cfg(test)]").next().unwrap();
        }
    }
    all
}

/// The path in every `.route(…)`, written there or as a constant.
fn declared(source: &str) -> BTreeSet<String> {
    let literal = |text: &str| {
        Some(
            text.trim_start()
                .strip_prefix('"')?
                .split('"')
                .next()?
                .to_owned(),
        )
    };
    let paths = source.split(".route(").skip(1).map(|call| {
        literal(call).unwrap_or_else(|| {
            let name = call.split(',').next().unwrap().trim();
            let constant = format!("const {}: &str =", name.rsplit("::").next().unwrap());
            let value = source.split(&constant).nth(1).and_then(literal);
            value.unwrap_or_else(|| panic!("cannot tell which path `{name}` is"))
        })
    });
    paths.collect()
}

/// `route` with a value for each parameter, and the query its handler needs to be called at all.
fn address(route: &str) -> String {
    let path: Vec<&str> = route
        .split('/')
        .map(|part| match part {
            "{id}" => "repository:ledger",
            part if part.starts_with('{') => "test",
            part => part,
        })
        .collect();
    let query = "entity=repository:ledger&workload=w&pod=p&container=c&q=test";
    format!("{}?{query}", path.join("/"))
}

/// A body that the handler of `route` accepts, so that it is the caller that is refused.
fn body(route: &str) -> Value {
    match route {
        "/mcp" => json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
        "/v1/graphql" => json!({"operationName":"PortalHome"}),
        "/v1/ingest" => json!([]),
        "/v1/announcements" => json!({"title": "test"}),
        "/v1/rebellion" => {
            json!({"assignment": "a", "revision": "1", "caseId": "c", "eventId": "e",
            "action": "reject", "reason": "test", "evidence": "private://test"})
        }
        "/v1/notifications/read" => json!({"notifications": []}),
        "/v1/notifications/settings" => json!({"mute": []}),
        _ => json!({"value": "test", "entity": "repository:ledger", "inputs": {}}),
    }
}

async fn start() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal");
    let source = seikika_model::load::load(&root).unwrap();
    let (manifest, errors) = seikika_model::validate_manifest(&source.document, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:?}");
    let store = seikika_store::load_fixtures(&root).unwrap();
    let config = seikika_api::Config {
        auth_mode: "token".into(),
        ..Default::default()
    };
    let mode = seikika_authz::authn::Mode::Token;
    let authn = seikika_authz::authn::Authenticator::new(
        seikika_authz::authn::AuthConfig::from_env(mode),
        None,
    );
    let state = seikika_api::app_state_with(
        manifest.unwrap(),
        &source.document,
        Arc::new(seikika_store::SharedMem(Mutex::new(store))),
        None,
        config,
        authn,
        None,
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(seikika_api::serve(state, listener));
    url
}

#[tokio::test]
async fn every_route_refuses_a_caller_without_credentials() {
    let url = start().await;
    let client = reqwest::Client::new();
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    // The sign-in paths are constants of the authorization crate.
    let shared = source(&here.join("../seikika-authz/src"));
    let mut routes = declared(&(source(&here.join("src")) + &shared));
    routes.retain(|r| !OPEN.contains(&r.as_str()) && !r.starts_with(SURFACES));
    assert!(routes.len() > 40, "found only {routes:?}");
    let mut wrong = Vec::new();
    for route in &routes {
        let mut refused = 0;
        for method in ["GET", "POST", "PUT", "DELETE", "PATCH"] {
            let request = client
                .request(method.parse().unwrap(), format!("{url}{}", address(route)))
                // What development mode trusts, and a session no portal opened.
                .header("x-seikika-user", "dave")
                .header("x-seikika-connector", "idp")
                .header("cookie", "__Host-seikika_session=x")
                .json(&body(route));
            match request.send().await.unwrap().status().as_u16() {
                401 => refused += 1,
                405 => {}
                status => wrong.push(format!("{method} {route}: {status}")),
            }
        }
        if refused == 0 {
            wrong.push(format!("{route}: no method was refused"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[tokio::test]
async fn a_portal_that_takes_only_tokens_names_no_place_to_sign_in() {
    let url = start().await;
    let refused = reqwest::get(format!("{url}/v1/views/home")).await.unwrap();
    assert_eq!(refused.status().as_u16(), 401);
    let body: serde_json::Value = refused.json().await.unwrap();
    assert_eq!(body.get("sign_in"), Some(&serde_json::Value::Null));
}
