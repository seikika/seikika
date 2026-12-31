//! Browser sign-in against a provider in this process that can be told to lie: the code flow, the
//! session's cookies, CSRF and sign-out, and every answer that must sign nobody in.

use axum::body::{Body, to_bytes};
use axum::extract::{Form, State};
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use reqwest::Url;
use seikika_authz::authn::{
    AuthConfig, Authenticator, Grant, Holder, Limits, Mode, PatLookup, pat_hash,
};
use seikika_authz::signin::{MemorySessions, Protocol, SignIn, SignInConfig};
use seikika_store::SharedMem;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt;

const PORTAL: &str = "https://portal.example";
const SESSION: &str = "__Host-seikika-session";
const CSRF: &str = "__Host-seikika-csrf";
const FLOW: &str = "__Host-seikika-signin";

/// The provider: what it answers next, and what it was last sent.
#[derive(Default)]
struct Idp {
    issuer: String,
    /// Merged over the discovery document, the ID token's claims and the userinfo answer. A
    /// `null` removes the member.
    discovery: Value,
    claims: Value,
    userinfo: Value,
    /// Signs the ID token; the good RSA key when `None`.
    sign: Option<fn(&Value) -> String>,
    nonce: String,
    challenge: String,
    token_status: Option<u16>,
    sent: HashMap<String, String>,
    authorization: Option<String>,
}

type Shared = Arc<Mutex<Idp>>;

fn merged(mut base: Value, over: &Value) -> Value {
    for (k, v) in over.as_object().into_iter().flatten() {
        if v.is_null() {
            base.as_object_mut().unwrap().remove(k);
        } else {
            base[k] = v.clone();
        }
    }
    base
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../seikika-authz/tests/fixtures")
        .join(name)
}

fn now() -> u64 {
    jsonwebtoken::get_current_timestamp()
}

fn signed(kid: &str, claims: &Value) -> String {
    let mut h = Header::new(Algorithm::RS256);
    h.kid = Some(kid.into());
    let pem = std::fs::read(fixture("test-rsa.pem")).unwrap();
    encode(&h, claims, &EncodingKey::from_rsa_pem(&pem).unwrap()).unwrap()
}

/// The classic confusion: the public key's text used as an HMAC secret, under the RSA key's id.
fn signed_with_the_public_key(claims: &Value) -> String {
    let jwks = std::fs::read(fixture("test-jwks.json")).unwrap();
    let mut h = Header::new(Algorithm::HS256);
    h.kid = Some("test-rsa".into());
    encode(&h, claims, &EncodingKey::from_secret(&jwks).unwrap()).unwrap()
}

async fn discovery(State(s): State<Shared>) -> Json<Value> {
    let s = s.lock().unwrap();
    let at = |path: &str| format!("{}{path}", s.issuer);
    let document = json!({"issuer": s.issuer, "authorization_endpoint": at("/authorize"),
        "token_endpoint": at("/token"), "jwks_uri": at("/jwks"), "userinfo_endpoint": at("/userinfo")});
    Json(merged(document, &s.discovery))
}

async fn token(
    State(s): State<Shared>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let mut s = s.lock().unwrap();
    s.authorization = headers
        .get("authorization")
        .map(|v| v.to_str().unwrap().to_owned());
    s.sent = form;
    if let Some(status) = s.token_status {
        let status = StatusCode::from_u16(status).unwrap();
        return (status, Json(json!({"error": "invalid_grant"}))).into_response();
    }
    let verifier = oauth2::PkceCodeVerifier::new(s.sent["code_verifier"].clone());
    let challenge = oauth2::PkceCodeChallenge::from_code_verifier_sha256(&verifier);
    if challenge.as_str() != s.challenge {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "invalid_grant"})),
        )
            .into_response();
    }
    let claims = json!({"iss": s.issuer, "aud": "portal", "sub": "1", "exp": now() + 300,
        "iat": now(), "nonce": s.nonce, "email": "alice@acme.example", "email_verified": true});
    let claims = merged(claims, &s.claims);
    let id_token = s
        .sign
        .map_or_else(|| signed("test-rsa", &claims), |sign| sign(&claims));
    Json(json!({"access_token": "at", "token_type": "Bearer", "id_token": id_token}))
        .into_response()
}

async fn userinfo(State(s): State<Shared>, headers: HeaderMap) -> Response {
    if headers["authorization"] != "Bearer at" {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    Json(s.lock().unwrap().userinfo.clone()).into_response()
}

struct Portal {
    idp: Shared,
    state: Arc<seikika_api::AppState>,
}

struct Answer {
    status: u16,
    headers: HeaderMap,
    body: String,
}

impl Answer {
    /// `name=value; attributes` of the cookies this answer sets, by name.
    fn cookies(&self) -> HashMap<String, String> {
        self.headers
            .get_all(header::SET_COOKIE)
            .iter()
            .map(|v| {
                let (name, rest) = v.to_str().unwrap().split_once('=').unwrap();
                (name.to_owned(), rest.to_owned())
            })
            .collect()
    }

    fn cookie(&self, name: &str) -> String {
        self.cookies()[name].split(';').next().unwrap().to_owned()
    }

    fn location(&self) -> &str {
        self.headers[header::LOCATION].to_str().unwrap()
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap()
    }
}

/// A started sign-in: the callback's state, and the flow cookie.
struct Begun {
    state: String,
    flow: String,
}

/// A signed-in browser.
struct Browser {
    session: String,
    csrf: String,
}

impl Browser {
    fn cookies(&self) -> String {
        format!("{CSRF}={}; {SESSION}={}", self.csrf, self.session)
    }
}

impl Portal {
    async fn start() -> Portal {
        Portal::start_with(Some("s3cret"), "email").await
    }

    async fn start_with(secret: Option<&str>, claim: &str) -> Portal {
        Portal::start_matching(secret, claim, None).await
    }

    async fn start_matching(secret: Option<&str>, claim: &str, external: Option<&str>) -> Portal {
        let idp = Shared::default();
        let keys: Value =
            serde_json::from_slice(&std::fs::read(fixture("test-jwks.json")).unwrap()).unwrap();
        let app = Router::new()
            .route("/.well-known/openid-configuration", get(discovery))
            .route("/jwks", get(async move || Json(keys.clone())))
            .route("/token", post(token))
            .route("/userinfo", get(userinfo))
            .with_state(idp.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let issuer = format!("http://{}", listener.local_addr().unwrap());
        idp.lock().unwrap().issuer = issuer.clone();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let config = SignInConfig {
            protocol: Protocol::OpenIdConnect,
            issuer: issuer.clone(),
            client_id: "portal".into(),
            client_secret: secret.map(str::to_owned),
            public_url: PORTAL.into(),
            scopes: vec!["email".into()],
            subject_claim: claim.into(),
            subject_external_id: external.map(str::to_owned),
            session_ttl: Duration::from_secs(3600),
        };
        let sign_in = SignIn::new(config, Box::<MemorySessions>::default()).unwrap();
        let state = portal(Some(sign_in), claim, external, None).await;
        Portal { idp, state }
    }

    fn lie(&self, edit: impl FnOnce(&mut Idp)) {
        edit(&mut self.idp.lock().unwrap());
    }

    async fn send(
        &self,
        method: Method,
        uri: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Answer {
        send(&self.state, method, uri, headers, body).await
    }

    async fn get(&self, uri: &str, cookies: &str) -> Answer {
        self.send(Method::GET, uri, &[("cookie", cookies)], "")
            .await
    }

    /// Open the sign-in route, and give the provider the nonce and challenge a browser would.
    async fn begin(&self, return_to: &str) -> Begun {
        let query = Url::parse_with_params(PORTAL, [("return_to", return_to)]).unwrap();
        let r = self
            .get(&format!("/auth/login?{}", query.query().unwrap()), "")
            .await;
        assert_eq!(r.status, 303, "{}", r.body);
        let to = Url::parse(r.location()).unwrap();
        let q: HashMap<_, _> = to.query_pairs().into_owned().collect();
        assert_eq!(to.path(), "/authorize");
        assert_eq!(q["response_type"], "code");
        assert_eq!(q["client_id"], "portal");
        assert_eq!(q["redirect_uri"], format!("{PORTAL}/auth/callback"));
        assert_eq!(q["scope"], "openid email");
        assert_eq!(q["code_challenge_method"], "S256");
        self.lie(|idp| {
            idp.nonce = q["nonce"].clone();
            idp.challenge = q["code_challenge"].clone();
        });
        Begun {
            state: q["state"].clone(),
            flow: format!("{FLOW}={}", r.cookie(FLOW)),
        }
    }

    async fn sign_in(&self) -> Answer {
        let begun = self.begin("/").await;
        self.get(
            &format!("/auth/callback?code=c&state={}", begun.state),
            &begun.flow,
        )
        .await
    }

    async fn browser(&self) -> Browser {
        let r = self.sign_in().await;
        assert_eq!(r.status, 303, "{}", r.body);
        Browser {
            session: r.cookie(SESSION),
            csrf: r.cookie(CSRF),
        }
    }
}

/// The hash, subject and holder of a stored token.
type Token = (String, String, Option<Holder>);

#[derive(Clone, Default)]
struct Tokens(Arc<Mutex<Vec<Token>>>);

impl Tokens {
    fn issue(&self, token: &str, subject: &str) {
        let token = (pat_hash(token), subject.to_owned(), None);
        self.0.lock().unwrap().push(token);
    }
}

#[async_trait::async_trait]
impl PatLookup for Tokens {
    async fn grant_for(&self, hash: &str) -> Result<Option<Grant>, String> {
        let all = self.0.lock().unwrap();
        let found = all.iter().find(|(h, ..)| h == hash);
        Ok(found.map(|(_, subject, holder)| Grant {
            subject: subject.clone(),
            limits: Limits::default(),
            holder: holder.clone(),
        }))
    }
    async fn without_holder(&self) -> Result<Vec<(String, String)>, String> {
        let all = self.0.lock().unwrap();
        let open = all
            .iter()
            .filter(|(_, _, h)| h.as_ref().is_none_or(|h| h.ids.is_empty()));
        Ok(open.map(|(h, s, _)| (h.clone(), s.clone())).collect())
    }
    async fn hold(&self, hash: &str, holder: &Holder) -> Result<(), String> {
        let mut all = self.0.lock().unwrap();
        for (_, _, held) in all.iter_mut().filter(|(h, ..)| h == hash) {
            *held = Some(holder.clone());
        }
        Ok(())
    }
}

async fn portal(
    sign_in: Option<SignIn>,
    claim: &str,
    external: Option<&str>,
    tokens: Option<Tokens>,
) -> Arc<seikika_api::AppState> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal");
    let mut src = seikika_model::load::load(&root).unwrap();
    let kinds = src.document["kinds"].as_array_mut().unwrap();
    let user = kinds.iter_mut().find(|k| k["name"] == "User").unwrap();
    user["map"][0]["set"] = json!(
        "{'name': record.name, 'email': record.email, 'externalIds': has(record.externalId) ? \
         ['idp:' + record.externalId] : []}"
    );
    let (manifest, _) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    let mut auth = AuthConfig::from_env(Mode::Oidc);
    auth.subject_claim = claim.into();
    auth.subject_external_id = external.map(str::to_owned);
    auth.static_pats = [(pat_hash("tbx_bob"), "bob".to_owned())].into();
    let config = seikika_api::Config {
        auth_mode: "oidc".into(),
        allow_unrestricted: true,
        debounce: Duration::from_millis(1),
        ..Default::default()
    };
    let store = seikika_store::load_fixtures(&root).unwrap();
    let state = seikika_api::app_state_with(
        manifest.unwrap(),
        &src.document,
        Arc::new(SharedMem(Mutex::new(store))),
        None,
        config,
        Authenticator::new(auth, tokens.map(|t| Box::new(t) as Box<dyn PatLookup>))
            .with_sign_in(sign_in),
        None,
    );
    tokio::spawn(state.clone().run_snapshot_loop());
    state.wait_for(0, Duration::from_secs(10)).await.unwrap();
    state
}

async fn send(
    state: &Arc<seikika_api::AppState>,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Answer {
    let mut request = Request::builder().method(method).uri(uri);
    if !body.is_empty() {
        request = request.header("content-type", "application/json");
    }
    for (k, v) in headers {
        request = request.header(*k, *v);
    }
    let request = request.body(Body::from(body.to_owned())).unwrap();
    let r = seikika_api::routes::router(state.clone())
        .oneshot(request)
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

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;

#[tokio::test]
async fn a_person_signs_in_and_out() {
    let p = Portal::start().await;
    let refused = p.get("/v1/me", "").await;
    assert_eq!(
        (refused.status, &refused.json()["sign_in"]),
        (401, &json!("/auth/login"))
    );

    let begun = p.begin("/e/repository:payments?tab=1#scorecards").await;
    let r = p
        .get(
            &format!("/auth/callback?code=the-code&state={}", begun.state),
            &begun.flow,
        )
        .await;
    assert_eq!(r.status, 303, "{}", r.body);
    assert_eq!(
        r.location(),
        format!("{PORTAL}/e/repository:payments?tab=1#scorecards")
    );
    assert_eq!(r.headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(r.headers[header::REFERRER_POLICY], "no-referrer");
    let set = r.cookies();
    for (name, wants, never) in [
        (
            SESSION,
            "Path=/; Max-Age=3600; Secure; HttpOnly; SameSite=Strict",
            "Domain",
        ),
        (
            CSRF,
            "Path=/; Max-Age=3600; Secure; SameSite=Strict",
            "HttpOnly",
        ),
        (
            FLOW,
            "Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Lax",
            "Domain",
        ),
    ] {
        assert!(set[name].ends_with(wants), "{name}: {}", set[name]);
        assert!(!set[name].contains(never), "{name}: {}", set[name]);
    }
    {
        let idp = p.idp.lock().unwrap();
        assert_eq!(idp.sent["code"], "the-code");
        assert_eq!(idp.sent["redirect_uri"], format!("{PORTAL}/auth/callback"));
        // `portal:s3cret`, and never in the body as well.
        assert_eq!(
            idp.authorization.as_deref(),
            Some("Basic cG9ydGFsOnMzY3JldA==")
        );
        assert!(!idp.sent.contains_key("client_secret"));
    }

    let browser = Browser {
        session: r.cookie(SESSION),
        csrf: r.cookie(CSRF),
    };
    let me = p.get("/v1/me", &browser.cookies()).await.json();
    assert_eq!(
        (&me["user"], &me["method"]),
        (&json!("user:alice"), &json!("session"))
    );

    let cookies = browser.cookies();
    let logout = [
        ("cookie", cookies.as_str()),
        ("x-seikika-csrf", &browser.csrf),
    ];
    let out = p.send(Method::POST, "/auth/logout", &logout, "").await;
    assert_eq!(
        (out.status, &out.json()["location"]),
        (200, &json!("/auth/signed-out"))
    );
    assert!(out.cookies()[SESSION].starts_with("; Path=/; Max-Age=0"));
    assert!(out.cookies()[CSRF].starts_with("; Path=/; Max-Age=0"));
    // The cookie itself is dead, not only forgotten by the browser.
    assert_eq!(p.get("/v1/me", &cookies).await.status, 401);
    assert_eq!(p.get("/auth/signed-out", "").await.status, 200);
}

#[tokio::test]
async fn a_change_needs_the_csrf_token_and_this_origin() {
    let p = Portal::start().await;
    let browser = p.browser().await;
    let other = p.browser().await;
    let cookies = browser.cookies();
    let own = browser.csrf.as_str();
    for (name, extra, status) in [
        ("no token", vec![], 403),
        ("empty token", vec![("x-seikika-csrf", "")], 403),
        (
            "another session's token",
            vec![("x-seikika-csrf", other.csrf.as_str())],
            403,
        ),
        (
            "the session itself",
            vec![("x-seikika-csrf", browser.session.as_str())],
            403,
        ),
        (
            "another origin",
            vec![("x-seikika-csrf", own), ("origin", "https://evil.example")],
            403,
        ),
        (
            "a sandboxed page",
            vec![("x-seikika-csrf", own), ("origin", "null")],
            403,
        ),
        (
            "the portal's page",
            vec![("x-seikika-csrf", own), ("origin", PORTAL)],
            200,
        ),
        (
            "a client that sends no origin",
            vec![("x-seikika-csrf", own)],
            200,
        ),
    ] {
        let mut headers = vec![("cookie", cookies.as_str())];
        headers.extend(extra);
        let r = p.send(Method::POST, "/mcp", &headers, INITIALIZE).await;
        assert_eq!(r.status, status, "{name}: {}", r.body);
        if status == 403 {
            assert_eq!(r.json()["code"], "csrf", "{name}");
        }
        let status_query = r#"{"operationName":"PortalStatus"}"#;
        let result = p
            .send(Method::POST, "/v1/graphql", &headers, status_query)
            .await;
        assert_eq!(result.status, status, "{name}: {}", result.body);
        if status == 403 {
            assert_eq!(result.json()["code"], "csrf", "{name}");
        } else {
            assert!(result.json()["data"]["portalStatus"]["snapshot"].is_string());
        }
        let batch = r#"[{"operationName":"PortalStatus"},{"operationName":"PortalUnread"}]"#;
        let result = p.send(Method::POST, "/v1/graphql", &headers, batch).await;
        assert_eq!(result.status, status, "{name}: {}", result.body);
        if status == 200 {
            assert!(result.json()[0]["data"]["portalStatus"]["snapshot"].is_string());
        }
    }
    // Neither can another site sign this browser out.
    let forged = p
        .send(
            Method::POST,
            "/auth/logout",
            &[("cookie", cookies.as_str())],
            "",
        )
        .await;
    assert_eq!(forged.status, 403);
    // Its request really comes without the `Strict` cookie, and must not clear it either.
    let blind = p.send(Method::POST, "/auth/logout", &[], "").await;
    assert!(blind.cookies().is_empty());
    assert_eq!(p.get("/v1/me", &cookies).await.status, 200);
    assert_eq!(p.get("/auth/logout", &cookies).await.status, 405);
}

#[tokio::test]
async fn a_session_approves_as_a_person_and_a_bearer_token_still_wins_over_it() {
    let p = Portal::start().await;
    let browser = p.browser().await;
    let cookies = browser.cookies();
    let page = [
        ("cookie", cookies.as_str()),
        ("x-seikika-csrf", &browser.csrf),
    ];
    let token = [
        ("cookie", cookies.as_str()),
        ("authorization", "Bearer tbx_bob"),
    ];
    let approve = "/v1/runs/none/approvals";
    // The session passes the check for a person and finds no such run; the token stops there.
    let by_session = p.send(Method::POST, approve, &page, "{}").await;
    assert_eq!(by_session.status, 404, "{}", by_session.body);
    let by_token = p.send(Method::POST, approve, &token, "{}").await;
    assert_eq!(by_token.json()["code"], "approval-needs-a-person");
    let me = p.send(Method::GET, "/v1/me", &token, "").await.json();
    assert_eq!(me["user"], "user:bob");
    // A bad token is refused rather than replaced by the session.
    let bad = [
        ("cookie", cookies.as_str()),
        ("authorization", "Bearer tbx_no"),
    ];
    assert_eq!(p.send(Method::GET, "/v1/me", &bad, "").await.status, 401);
}

#[tokio::test]
async fn an_id_token_that_fails_a_check_signs_nobody_in() {
    let p = Portal::start().await;
    type Forge = fn(&Value) -> String;
    let cases: Vec<(&str, Value, Option<Forge>)> = vec![
        (
            "another issuer",
            json!({"iss": "https://evil.example"}),
            None,
        ),
        ("another audience", json!({"aud": "other"}), None),
        ("no audience", json!({"aud": null}), None),
        (
            "several audiences and no party",
            json!({"aud": ["portal", "other"]}),
            None,
        ),
        ("another authorized party", json!({"azp": "other"}), None),
        ("expired", json!({"exp": now() - 3600}), None),
        ("no expiry", json!({"exp": null}), None),
        ("not valid yet", json!({"nbf": now() + 3600}), None),
        ("another nonce", json!({"nonce": "replayed"}), None),
        ("no nonce", json!({"nonce": null}), None),
        (
            "an unverified email",
            json!({"email_verified": false}),
            None,
        ),
        (
            "an email verified in words",
            json!({"email_verified": "false"}),
            None,
        ),
        (
            "a padded email",
            json!({"email": " alice@acme.example"}),
            None,
        ),
        ("an unknown key", json!({}), Some(|c| signed("gone", c))),
        (
            "the wrong key's name",
            json!({}),
            Some(|c| signed("test-ec", c)),
        ),
        (
            "the public key as a secret",
            json!({}),
            Some(signed_with_the_public_key),
        ),
        (
            "a changed signature",
            json!({}),
            Some(|c| {
                let token = signed("test-rsa", c);
                let (signed, _) = token.rsplit_once('.').unwrap();
                format!("{signed}.AAAA")
            }),
        ),
        // {"alg":"none","typ":"JWT"}
        (
            "no signature",
            json!({}),
            Some(|c| {
                let token = signed("test-rsa", c);
                let payload = token.split('.').nth(1).unwrap();
                format!("eyJhbGciOiJub25lIiwidHlwIjoiSldUIn0.{payload}.")
            }),
        ),
    ];
    for (name, claims, sign) in cases {
        p.lie(|idp| (idp.claims, idp.sign) = (claims, sign));
        let r = p.sign_in().await;
        assert_eq!(r.status, 502, "{name}: {}", r.body);
        assert!(!r.cookies().contains_key(SESSION), "{name}");
    }
    p.lie(|idp| {
        (idp.claims, idp.sign) = (json!({"aud": ["portal", "other"], "azp": "portal"}), None)
    });
    assert_eq!(p.sign_in().await.status, 303, "the control");
}

#[tokio::test]
async fn an_answer_this_browser_did_not_ask_for_signs_nobody_in() {
    let p = Portal::start().await;
    let mine = p.begin("/").await;
    let theirs = p.begin("/").await;
    let (m, t) = (&mine.state, &theirs.state);
    for (name, query, cookie, status) in [
        ("no flow cookie", format!("code=c&state={m}"), "", 400),
        (
            "another flow's cookie",
            format!("code=c&state={m}"),
            theirs.flow.as_str(),
            400,
        ),
        (
            "another flow's state",
            format!("code=c&state={t}"),
            mine.flow.as_str(),
            400,
        ),
        ("no state", "code=c".into(), mine.flow.as_str(), 400),
        (
            "an empty state and cookie",
            "code=c&state=".into(),
            "__Host-seikika-signin=state%3D",
            400,
        ),
        (
            "a refusal nobody asked for",
            "error=access_denied".into(),
            "",
            400,
        ),
        (
            "a refusal",
            format!("error=access_denied&state={m}"),
            mine.flow.as_str(),
            403,
        ),
        (
            "another issuer",
            format!("code=c&state={m}&iss=https://evil.example"),
            mine.flow.as_str(),
            502,
        ),
        ("no code", format!("state={m}"), mine.flow.as_str(), 502),
        // The provider's nonce and challenge are `theirs`, so its PKCE check refuses this code.
        (
            "a code for another verifier",
            format!("code=c&state={m}"),
            mine.flow.as_str(),
            502,
        ),
    ] {
        let r = p.get(&format!("/auth/callback?{query}"), cookie).await;
        assert_eq!(r.status, status, "{name}: {}", r.body);
        assert!(!r.cookies().contains_key(SESSION), "{name}");
        assert!(r.cookies()[FLOW].contains("Max-Age=0"), "{name}");
    }
    // What the provider says never reaches the page.
    let r = p
        .get(
            &format!("/auth/callback?error=%3Cscript%3E&error_description=%3Cscript%3E&state={m}"),
            &mine.flow,
        )
        .await;
    assert!(!r.body.contains("script"));
    assert!(
        r.headers[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .contains("default-src 'none'")
    );
}

#[tokio::test]
async fn signing_in_never_leads_off_the_portal() {
    let p = Portal::start().await;
    let front = format!("{PORTAL}/");
    let long = format!("/{}", "a".repeat(2000));
    for (to, lands) in [
        (
            "/#entity/repository:x?tab=1",
            format!("{PORTAL}/#entity/repository:x?tab=1"),
        ),
        ("", front.clone()),
        ("report", front.clone()),
        ("https://evil.example/", front.clone()),
        ("//evil.example/", front.clone()),
        ("/\\evil.example/", front.clone()),
        ("/\t/evil.example/", front.clone()),
        ("\\/evil.example", front.clone()),
        ("javascript:alert(1)", front.clone()),
        ("/auth/login", front.clone()),
        ("/x/../auth/logout", front.clone()),
        // A path that becomes another host's address once its dots are resolved.
        ("/.//evil.example/", front.clone()),
        (
            "/a\r\nset-cookie: x=1",
            format!("{PORTAL}/aset-cookie:%20x=1"),
        ),
        (&long, front.clone()),
    ] {
        let begun = p.begin(to).await;
        let uri = format!("/auth/callback?code=c&state={}", begun.state);
        let r = p.get(&uri, &begun.flow).await;
        assert_eq!(r.status, 303, "{to:?}: {}", r.body);
        let landed = Url::parse(r.location()).unwrap();
        assert_eq!(landed.origin().ascii_serialization(), PORTAL, "{to:?}");
        assert_eq!(r.location(), lands, "{to:?}");
    }
    // Nor does a flow cookie someone planted.
    let begun = p.begin("/").await;
    for planted in [
        "https://evil.example/",
        "https://portal.example.evil.example/",
        "https://portal.example@evil.example/",
    ] {
        let (rest, _) = begun.flow.rsplit_once("to=").unwrap();
        let uri = format!("/auth/callback?code=c&state={}", begun.state);
        let r = p.get(&uri, &format!("{rest}to={planted}")).await;
        assert_eq!(r.location(), front, "{planted}");
    }
}

#[tokio::test]
async fn someone_the_catalog_does_not_know_gets_no_session() {
    let p = Portal::start().await;
    p.lie(|idp| idp.claims = json!({"email": "stranger@acme.example"}));
    let r = p.sign_in().await;
    assert_eq!(r.status, 403);
    assert!(r.body.contains("No portal account"));
    assert!(!r.cookies().contains_key(SESSION));
}

#[tokio::test]
async fn userinfo_names_the_person_when_the_id_token_does_not() {
    let p = Portal::start().await;
    p.lie(|idp| idp.claims = json!({"email": null, "email_verified": null}));
    for (name, info, status) in [
        (
            "the same subject",
            json!({"sub": "1", "email": "alice@acme.example"}),
            303,
        ),
        (
            "another subject",
            json!({"sub": "2", "email": "alice@acme.example"}),
            502,
        ),
        ("no subject", json!({"email": "alice@acme.example"}), 502),
        (
            "unverified",
            json!({"sub": "1", "email": "alice@acme.example", "email_verified": false}),
            502,
        ),
        ("no email", json!({"sub": "1"}), 502),
    ] {
        p.lie(|idp| idp.userinfo = info);
        assert_eq!(p.sign_in().await.status, status, "{name}");
    }
}

#[tokio::test]
async fn the_client_authenticates_as_the_provider_asks() {
    let p = Portal::start().await;
    p.lie(|idp| {
        idp.discovery = json!({"token_endpoint_auth_methods_supported": ["client_secret_post"]})
    });
    p.browser().await;
    {
        let idp = p.idp.lock().unwrap();
        assert_eq!(idp.sent["client_secret"], "s3cret");
        assert_eq!(idp.authorization, None);
    }
    let public = Portal::start_with(None, "preferred_username").await;
    public.lie(|idp| idp.claims = json!({"preferred_username": "alice"}));
    public.browser().await;
    let idp = public.idp.lock().unwrap();
    assert!(!idp.sent.contains_key("client_secret"));
    assert_eq!(idp.authorization, None);
}

#[tokio::test]
async fn a_provider_that_is_not_the_configured_one_is_never_used() {
    for (name, discovery) in [
        ("another issuer", json!({"issuer": "https://evil.example"})),
        (
            "a token endpoint in the clear",
            json!({"token_endpoint": "http://idp.example/token"}),
        ),
        (
            "a login page in the clear",
            json!({"authorization_endpoint": "http://idp.example/a"}),
        ),
        (
            "a script for a login page",
            json!({"authorization_endpoint": "javascript:alert(1)"}),
        ),
        ("no keys", json!({"jwks_uri": null})),
    ] {
        let p = Portal::start().await;
        p.lie(|idp| idp.discovery = discovery);
        let r = p.get("/auth/login", "").await;
        assert_eq!(r.status, 503, "{name}");
        assert!(r.cookies().is_empty(), "{name}");
    }
    let p = Portal::start().await;
    p.lie(|idp| idp.token_status = Some(400));
    assert_eq!(p.sign_in().await.status, 502);
}

#[tokio::test]
async fn signing_in_again_replaces_the_session_and_a_planted_one_is_never_adopted() {
    let p = Portal::start().await;
    let first = p.browser().await;
    let begun = p.begin("/").await;
    let cookies = format!("{}; {}", begun.flow, first.cookies());
    let uri = format!("/auth/callback?code=c&state={}", begun.state);
    let r = p.get(&uri, &cookies).await;
    assert_ne!(r.cookie(SESSION), first.session);
    assert_eq!(p.get("/v1/me", &first.cookies()).await.status, 401);
    // Session fixation: a value an attacker chose is not a session after someone signs in with it.
    let begun = p.begin("/").await;
    let uri = format!("/auth/callback?code=c&state={}", begun.state);
    let planted = format!("{SESSION}=chosen");
    let r = p.get(&uri, &format!("{}; {planted}", begun.flow)).await;
    assert_ne!(r.cookie(SESSION), "chosen");
    assert_eq!(p.get("/v1/me", &planted).await.status, 401);
}

#[tokio::test]
async fn a_link_from_another_site_opens_the_page_and_shows_nothing_until_it_signs_in() {
    let p = Portal::start().await;
    let r = p.get("/e/repository:payments", "").await;
    assert_eq!(r.status, 200);
    assert!(
        r.body.contains("<!-- seikika:entity -->")
            || !r.body.contains("seikika-initial-entity\"><h1>")
    );
    assert!(!r.body.contains("Owner:"));
}

#[tokio::test]
async fn a_portal_without_browser_sign_in_has_no_sign_in_routes_and_reads_no_session_cookie() {
    let state = portal(None, "email", None, None).await;
    for uri in [
        "/auth/login",
        "/auth/callback",
        "/auth/signed-out",
        "/auth/none",
    ] {
        let r = send(&state, Method::GET, uri, &[], "").await;
        assert_eq!(r.status, 404, "{uri}");
    }
    let cookie = format!("{SESSION}=x");
    let r = send(&state, Method::GET, "/v1/me", &[("cookie", &cookie)], "").await;
    assert_eq!(r.status, 401);
    assert!(r.json().get("sign_in").is_none());
}

#[tokio::test]
async fn a_permanent_id_finds_the_provisioned_person_whatever_they_are_called() {
    let p = Portal::start_matching(Some("s3cret"), "oid", Some("idp")).await;
    let provision = async |login: &str, id: &str, there: bool| {
        let kind = if there { "record" } else { "delete" };
        let mut message =
            json!({"type": kind, "kind": "user", "externalId": format!("idp:user/{login}")});
        if there {
            message["data"] = json!({"login": login, "name": login, "email": "", "externalId": id});
        }
        let version = p.state.store.ingest("idp", &[message]).await.unwrap();
        p.state.changed.notify_one();
        p.state
            .wait_for(version, Duration::from_secs(10))
            .await
            .unwrap();
    };
    provision("ada", "0a21", true).await;
    // The email claim names somebody else, as a changeable claim can.
    p.lie(|idp| idp.claims = json!({"oid": "0a21", "email": "bob@acme.example"}));
    let browser = p.browser().await;
    let me = async || p.get("/v1/me", &browser.cookies()).await;
    assert_eq!(me().await.json()["user"], "user:ada");

    // Renamed, and then gone: the same session follows.
    provision("ada", "0a21", false).await;
    assert_eq!(me().await.status, 403);
    provision("ada.l", "0a21", true).await;
    assert_eq!(me().await.json()["user"], "user:ada.l");
    // Somebody new who got the old login has another id.
    provision("ada", "ffff", true).await;
    assert_eq!(me().await.json()["user"], "user:ada.l");
    // Two with the same id are nobody.
    provision("ada", "0a21", true).await;
    assert_eq!(me().await.status, 403);

    for id in ["alice", "user:alice", "0A21", "idp:ffff", "a1"] {
        p.lie(|idp| idp.claims = json!({"oid": id}));
        assert_eq!(p.sign_in().await.status, 403, "{id}");
    }
}

#[tokio::test]
async fn a_token_belongs_to_the_person_and_not_to_the_name() {
    let tokens = Tokens::default();
    let state = portal(None, "email", None, Some(tokens.clone())).await;
    // Each step is one snapshot: who leaves and who comes, with their login and external id.
    let change = async |gone: &[&str], here: &[(&str, &str)]| {
        let gone = gone.iter().map(
            |login| json!({"type": "delete", "kind": "user", "externalId": format!("idp:user/{login}")}),
        );
        let here = here.iter().map(|(login, id)| {
            json!({"type": "record", "kind": "user", "externalId": format!("idp:user/{login}"),
                "data": {"login": login, "name": login, "email": format!("{login}@new.example"),
                    "externalId": id}})
        });
        let batch: Vec<Value> = gone.chain(here).collect();
        let version = state.store.ingest("idp", &batch).await.unwrap();
        state.changed.notify_one();
        let wait = state.wait_for(version, Duration::from_secs(10));
        wait.await.unwrap();
    };
    let who = async |token: &str| {
        let bearer = format!("Bearer {token}");
        let headers = [("authorization", bearer.as_str())];
        let me = send(&state, Method::GET, "/v1/me", &headers, "").await;
        match me.status {
            200 => me.json()["user"].as_str().unwrap().to_owned(),
            status => status.to_string(),
        }
    };
    change(&[], &[("ada", "1"), ("eve", "3")]).await;
    // Issued while nothing in the catalog changes, and never used before their owner leaves.
    for (token, name) in [
        ("tbx_login", "ada"),
        ("tbx_id", "user:ada"),
        ("tbx_email", "ada@new.example"),
        ("tbx_program", "deploy-script"),
    ] {
        tokens.issue(token, name);
    }
    let hers = ["tbx_login", "tbx_id", "tbx_email"];
    let all = async |expected: &str| {
        for token in hers {
            assert_eq!(who(token).await, expected, "{token}");
        }
        assert_eq!(who("tbx_program").await, "user:deploy-script");
    };
    all("user:ada").await;

    change(&["ada"], &[]).await;
    all("403").await;
    // Somebody new gets the login and the email, and a token of their own.
    change(&[], &[("ada", "2")]).await;
    all("403").await;
    tokens.issue("tbx_second", "ada");
    assert_eq!(who("tbx_second").await, "user:ada");
    // The first one comes back under another login.
    change(&[], &[("ada.l", "1")]).await;
    all("user:ada.l").await;
    assert_eq!(who("tbx_second").await, "user:ada");
    // One snapshot in which the login changes hands.
    change(&["ada.l"], &[("ada", "1")]).await;
    all("user:ada").await;
    assert_eq!(who("tbx_second").await, "403");
}

static OUTPUT: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// Writes to [`OUTPUT`].
struct Output;

impl std::io::Write for Output {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        OUTPUT.lock().unwrap().write(bytes)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// What the audit log says of sign-ins, read where a company's log system reads it: in the
/// server's own output, once the server has ended.
#[tokio::test]
async fn sign_ins_are_in_the_output_with_who_and_without_a_secret() {
    let lines = tracing_subscriber::fmt().json().with_writer(|| Output);
    // Only this test starts a server, so only its events are written.
    tracing::subscriber::set_global_default(lines.finish()).unwrap();
    let p = Portal::start().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let served = seikika_api::serve_until(p.state.clone(), listener, async {
        let _ = stopped.await;
    });
    let served = tokio::spawn(served);

    let browser = p.browser().await;
    let cookies = browser.cookies();
    let logout = [
        ("cookie", cookies.as_str()),
        ("x-seikika-csrf", &browser.csrf),
    ];
    let out = p.send(Method::POST, "/auth/logout", &logout, "").await;
    assert_eq!(out.status, 200);
    p.lie(|idp| idp.claims = json!({"email": "stranger@acme.example"}));
    assert_eq!(p.sign_in().await.status, 403);
    // A page asks who is there before anybody signs in. That is no refusal.
    assert_eq!(p.get("/v1/me", "").await.status, 401);
    let bearer = [("authorization", "Bearer tbx_stolen")];
    let r = p.send(Method::GET, "/v1/me", &bearer, "").await;
    assert_eq!(r.status, 401);
    stop.send(()).unwrap();
    served.await.unwrap().unwrap();

    let output = String::from_utf8(OUTPUT.lock().unwrap().clone()).unwrap();
    let lines = output.lines().map(|l| serde_json::from_str(l).unwrap());
    let audit = lines.filter(|l: &Value| l["target"] == "seikika::audit");
    let events: Vec<Value> = audit
        .map(|l| serde_json::from_str(l["fields"]["record"].as_str().unwrap()).unwrap())
        .collect();
    let of = |name: &str, outcome: &str| -> Vec<&Value> {
        let of = events.iter();
        of.filter(|e| e["event"] == name && e["outcome"] == outcome)
            .collect()
    };
    for name in ["sign-in", "sign-out"] {
        let done = of(name, "success");
        assert_eq!(done.len(), 1, "{events:#?}");
        assert_eq!(done[0]["actor"]["user"], "user:alice");
    }
    let refused = of("sign-in", "refused");
    assert_eq!(refused.len(), 1, "{events:#?}");
    assert_eq!(refused[0]["reason"], "identity-unmapped");
    assert_eq!(refused[0]["actor"]["subject"], "stranger@acme.example");
    let token = of("read", "refused");
    assert_eq!(token.len(), 1, "{events:#?}");
    assert_eq!(token[0]["actor"]["method"], "pat");
    assert_eq!(events.len(), 4, "{events:#?}");
    let text = json!(events).to_string();
    for secret in [&*browser.session, &*browser.csrf, "tbx_stolen", "code=c"] {
        assert!(!text.contains(secret), "{text}");
    }
}
