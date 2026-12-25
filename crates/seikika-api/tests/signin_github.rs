//! Sign-in with GitHub accounts (docs/design/browser-sign-in.md §4) against a GitHub that lies.
//! What the protocols share, such as sessions, cookies and CSRF, is `signin.rs`'s.

use axum::body::{Body, to_bytes};
use axum::extract::{Form, State};
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use reqwest::Url;
use seikika_authz::authn::{AuthConfig, Authenticator, Mode, pat_hash};
use seikika_authz::signin::github::ISSUER;
use seikika_authz::signin::{MemorySessions, Protocol, SignIn, SignInConfig};
use seikika_store::SharedMem;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt;

const PORTAL: &str = "https://portal.example";
const SESSION: &str = "__Host-seikika-session";
const FLOW: &str = "__Host-seikika-signin";

/// What GitHub is asked, and what it answers.
struct GitHub {
    challenge: String,
    sent: HashMap<String, String>,
    token: Value,
    account: Value,
    status: u16,
}

type Shared = Arc<Mutex<GitHub>>;

async fn token(
    State(g): State<Shared>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Json<Value> {
    let mut g = g.lock().unwrap();
    // GitHub answers with a form unless JSON is asked for.
    assert_eq!(headers["accept"], "application/json");
    assert!(!headers.contains_key("authorization"));
    g.sent = form;
    let verifier = oauth2::PkceCodeVerifier::new(g.sent["code_verifier"].clone());
    let challenge = oauth2::PkceCodeChallenge::from_code_verifier_sha256(&verifier);
    if challenge.as_str() != g.challenge {
        return Json(json!({"error": "bad_verification_code"}));
    }
    Json(g.token.clone())
}

async fn user(State(g): State<Shared>, headers: HeaderMap) -> Response {
    let g = g.lock().unwrap();
    // GitHub's API answers 403 to a request without a User-Agent.
    if headers["authorization"] != "Bearer gho_at" || !headers.contains_key("user-agent") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let status = StatusCode::from_u16(g.status).unwrap();
    (status, Json(g.account.clone())).into_response()
}

struct Portal {
    github: Shared,
    issuer: String,
    state: Arc<seikika_api::AppState>,
}

struct Answer {
    status: u16,
    headers: HeaderMap,
    body: String,
}

impl Answer {
    fn cookie(&self, name: &str) -> Option<&str> {
        let set = self.headers.get_all(header::SET_COOKIE).iter();
        set.filter_map(|v| v.to_str().unwrap().strip_prefix(name)?.strip_prefix('='))
            .map(|v| v.split(';').next().unwrap())
            .find(|v| !v.is_empty())
    }
}

/// The reference portal, whose people have these ids elsewhere.
async fn catalog(ids: &Value, sign_in: SignIn) -> Arc<seikika_api::AppState> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal");
    let mut document = seikika_model::load::load(&root).unwrap().document;
    let kinds = document["kinds"].as_array_mut().unwrap();
    let user = kinds.iter_mut().find(|k| k["name"] == "User").unwrap();
    user["map"][0]["set"] = json!(format!(
        "{{'name': record.name, 'email': record.email, 'externalIds': record.login in {ids} ? {ids}[record.login] : []}}"
    ));
    let (manifest, problems) = seikika_model::validate_manifest(&document, "seikika.yaml");
    let manifest = manifest.unwrap_or_else(|| panic!("{problems:?}"));
    let mut auth = AuthConfig::from_env(Mode::GitHub);
    auth.static_pats = [(pat_hash("tbx_bob"), "bob".to_owned())].into();
    let config = seikika_api::Config {
        auth_mode: "github".into(),
        allow_unrestricted: true,
        debounce: Duration::from_millis(1),
        ..Default::default()
    };
    let store = seikika_store::load_fixtures(&root).unwrap();
    let state = seikika_api::app_state_with(
        manifest,
        &document,
        Arc::new(SharedMem(Mutex::new(store))),
        None,
        config,
        Authenticator::new(auth, None).with_sign_in(Some(sign_in)),
        None,
    );
    tokio::spawn(state.clone().run_snapshot_loop());
    state.wait_for(0, Duration::from_secs(10)).await.unwrap();
    state
}

impl Portal {
    async fn start() -> Portal {
        let github = Arc::new(Mutex::new(GitHub {
            challenge: String::new(),
            sent: HashMap::new(),
            token: json!({"access_token": "gho_at", "token_type": "bearer", "scope": ""}),
            account: json!({"id": 1001, "node_id": "U_alice", "login": "alice-gh", "type": "User"}),
            status: 200,
        }));
        let app = Router::new()
            .route("/login/oauth/access_token", post(token))
            .route("/api/user", get(user))
            .with_state(github.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let issuer = format!("{base}/login/oauth");
        let config = SignInConfig {
            protocol: Protocol::GitHub {
                api: format!("{base}/api"),
            },
            issuer: issuer.clone(),
            ..SignInConfig::github(
                "portal".into(),
                Some("s3cret".into()),
                PORTAL.into(),
                Duration::from_secs(3600),
            )
        };
        let sign_in = SignIn::new(config, Box::<MemorySessions>::default()).unwrap();
        let ids = json!({
            "alice": ["scim:7", "github-id:1001"],
            "bob": ["github-id:1002"],
            "carol": ["github-id:1002"],
            "erin": ["github-node-id:U_erin"],
            "dave": ["github:dave-gh", "github:1003", "gitlab-id:1003"],
        });
        let state = catalog(&ids, sign_in).await;
        Portal {
            github,
            issuer,
            state,
        }
    }

    fn lie(&self, edit: impl FnOnce(&mut GitHub)) {
        edit(&mut self.github.lock().unwrap());
    }

    async fn get(&self, uri: &str, name: &str, value: &str) -> Answer {
        let request = Request::get(uri).header(name, value);
        let r = seikika_api::routes::router(self.state.clone())
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let (parts, body) = r.into_parts();
        let bytes = to_bytes(body, 1 << 24).await.unwrap();
        Answer {
            status: parts.status.as_u16(),
            headers: parts.headers,
            body: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    /// Begin at the portal, and come back from GitHub with `extra` in the callback's query.
    async fn sign_in(&self, extra: &str) -> Answer {
        let r = self.get("/auth/login", "accept", "text/html").await;
        assert_eq!(r.status, 303, "{}", r.body);
        let to = Url::parse(r.headers[header::LOCATION].to_str().unwrap()).unwrap();
        let q: HashMap<_, _> = to.query_pairs().into_owned().collect();
        assert_eq!(
            to.as_str().split('?').next().unwrap(),
            format!("{}/authorize", self.issuer)
        );
        assert_eq!(q["redirect_uri"], format!("{PORTAL}/auth/callback"));
        assert_eq!(q["code_challenge_method"], "S256");
        assert_eq!(q["allow_signup"], "false");
        assert!(!q.contains_key("scope") && !q.contains_key("nonce"));
        self.lie(|g| g.challenge = q["code_challenge"].clone());
        let flow = format!("{FLOW}={}", r.cookie(FLOW).unwrap());
        let uri = format!("/auth/callback?code=c&state={}{extra}", q["state"]);
        self.get(&uri, "cookie", &flow).await
    }

    async fn me(&self, session: &str) -> Answer {
        self.get("/v1/me", "cookie", &format!("{SESSION}={session}"))
            .await
    }
}

#[tokio::test]
async fn a_github_account_signs_in_as_the_user_with_its_id() {
    let p = Portal::start().await;
    let iss = Url::parse_with_params("x:/", [("iss", &p.issuer)]).unwrap();
    // GitHub names itself in some answers and not in others.
    for extra in [String::new(), format!("&{}", iss.query().unwrap())] {
        let r = p.sign_in(&extra).await;
        assert_eq!(r.status, 303, "{}", r.body);
        let me = p.me(r.cookie(SESSION).unwrap()).await;
        let me: Value = serde_json::from_str(&me.body).unwrap();
        assert_eq!(me["user"], "user:alice");
    }
    // Backstage records the GraphQL node id instead of the number.
    p.lie(|g| g.account = json!({"id": 1005, "node_id": "U_erin", "type": "User"}));
    let r = p.sign_in("").await;
    let me = p.me(r.cookie(SESSION).unwrap()).await;
    assert!(me.body.contains("user:erin"), "{}", me.body);
    let sent = p.github.lock().unwrap().sent.clone();
    assert_eq!(
        (sent["client_id"].as_str(), sent["client_secret"].as_str()),
        ("portal", "s3cret")
    );
    // Tools keep their tokens, and a JWT is no credential here.
    let tool = p.get("/v1/me", "authorization", "Bearer tbx_bob").await;
    assert!(tool.body.contains("user:bob"), "{}", tool.body);
    let jwt = p.get("/v1/me", "authorization", "Bearer a.b.c").await;
    assert_eq!(jwt.status, 401);
}

#[tokio::test]
async fn an_account_the_catalog_does_not_name_once_by_id_gets_no_session() {
    let p = Portal::start().await;
    for (name, id, login) in [
        ("a stranger", 9, "stranger"),
        ("an id that begins like alice's", 100, "x"),
        ("someone who took a user's login", 9, "alice"),
        ("someone who took a username the catalog has", 9, "dave-gh"),
        ("an id two users claim", 1002, "bob"),
        ("an id under another system's name", 1003, "dave"),
    ] {
        p.lie(|g| g.account = json!({"id": id, "login": login, "type": "User"}));
        let r = p.sign_in("").await;
        assert_eq!(r.status, 403, "{name}: {}", r.body);
        assert!(r.body.contains("No portal account"), "{name}");
        assert!(r.cookie(SESSION).is_none(), "{name}");
    }
    for (name, node) in [
        ("a node id that smuggles in another id", "x github-id:1001"),
        ("a node id that is alice's number", "1001"),
        ("a node id in another case", "u_ERIN"),
    ] {
        p.lie(|g| g.account = json!({"id": 9, "node_id": node, "type": "User"}));
        assert_eq!(p.sign_in("").await.status, 403, "{name}");
    }
    p.lie(|g| g.account = json!({"id": 1001, "node_id": "U_erin", "type": "User"}));
    assert_eq!(p.sign_in("").await.status, 403, "ids of two users");
    p.lie(|g| g.account = json!({"id": 1001, "login": "renamed", "type": "User"}));
    assert_eq!(p.sign_in("").await.status, 303, "a rename changes nothing");
}

#[tokio::test]
async fn an_answer_of_githubs_that_fails_a_check_signs_nobody_in() {
    let p = Portal::start().await;
    let good = json!({"id": 1001, "login": "alice-gh", "type": "User"});
    for (name, token, account, api, status) in [
        (
            "an error with status 200",
            json!({"error": "bad_verification_code"}),
            good.clone(),
            200,
            502,
        ),
        (
            "an error beside a token",
            json!({"error": "x", "access_token": "gho_at", "token_type": "bearer"}),
            good.clone(),
            200,
            502,
        ),
        ("no token", json!({}), good.clone(), 200, 502),
        (
            "a bot",
            Value::Null,
            json!({"id": 1001, "type": "Bot"}),
            200,
            502,
        ),
        (
            "an organization",
            Value::Null,
            json!({"id": 1001, "type": "Organization"}),
            200,
            502,
        ),
        ("no type", Value::Null, json!({"id": 1001}), 200, 502),
        (
            "no id",
            Value::Null,
            json!({"login": "alice", "type": "User"}),
            200,
            502,
        ),
        (
            "an id in words",
            Value::Null,
            json!({"id": "1001", "type": "User"}),
            200,
            502,
        ),
        (
            "a zero id",
            Value::Null,
            json!({"id": 0, "type": "User"}),
            200,
            502,
        ),
        ("an API that refuses", Value::Null, good.clone(), 403, 503),
    ] {
        p.lie(|g| {
            g.token = match token {
                Value::Null => json!({"access_token": "gho_at", "token_type": "bearer"}),
                token => token,
            };
            (g.account, g.status) = (account, api);
        });
        let r = p.sign_in("").await;
        assert_eq!(r.status, status, "{name}: {}", r.body);
        assert!(r.cookie(SESSION).is_none(), "{name}");
    }
    p.lie(|g| {
        g.token = json!({"access_token": "gho_at", "token_type": "bearer"});
        (g.account, g.status) = (good, 200);
    });
    let mixed = p.sign_in("&iss=https%3A%2F%2Fevil.example").await;
    assert_eq!(mixed.status, 502, "another issuer");
    assert_eq!(p.sign_in("").await.status, 303, "the control");
}

#[test]
fn the_shipped_configuration_asks_github_com() {
    let config = SignInConfig::github("c".into(), None, PORTAL.into(), Duration::from_secs(1));
    assert_eq!(config.issuer, ISSUER);
    let api = "https://api.github.com".into();
    assert_eq!(config.protocol, Protocol::GitHub { api });
    let sessions = Box::<MemorySessions>::default();
    let refused = SignIn::new(config, sessions).err().unwrap();
    assert!(
        refused.contains("SEIKIKA_GITHUB_CLIENT_SECRET"),
        "{refused}"
    );
}
