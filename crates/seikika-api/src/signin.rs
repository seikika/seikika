//! Browser sign-in over HTTP (docs/design/browser-sign-in.md): the `/auth` routes, the cookies and
//! the check that a request which changes something came from the portal's own pages. The
//! protocol and the sessions are [`seikika_authz::signin`]'s.
//!
//! | Cookie | Holds | `HttpOnly` | `SameSite` |
//! |---|---|---|---|
//! | session | an opaque random token | yes | `Strict` |
//! | CSRF | a token derived from the session's, for a page to repeat in [`CSRF_HEADER`] | no | `Strict` |
//! | flow | one sign-in's state, nonce, PKCE verifier and destination, for ten minutes | yes | `Lax`, as the provider sends the browser back from another site |

use crate::audit::note;
use crate::routes::problem;
use crate::state::AppState;
use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use seikika_authz::authn::{Authenticator, Identity, Limits, cookie};
use seikika_authz::signin::{CALLBACK_PATH, Callback, FLOW_TTL, SignIn, SignInError};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

/// The header in which a page repeats its session's CSRF token on a request that changes something.
pub const CSRF_HEADER: &str = "x-seikika-csrf";
const LOGIN_PATH: &str = "/auth/login";
const SIGNED_OUT_PATH: &str = "/auth/signed-out";
const PAGE_CSP: &str =
    "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; frame-ancestors 'none'";

/// The sign-in routes. Without browser sign-in they answer 404.
pub fn routes() -> axum::Router<Arc<AppState>> {
    axum::Router::new()
        .route(LOGIN_PATH, get(login))
        .route(CALLBACK_PATH, get(callback))
        .route("/auth/logout", post(logout))
        .route(SIGNED_OUT_PATH, get(signed_out))
}

/// A request header's value. `Cookie` may come in several lines (RFC 9113 §8.2.3), joined here.
pub(crate) fn header(headers: &HeaderMap, name: &str) -> Option<String> {
    let mut values = headers.get_all(name).iter().filter_map(|v| v.to_str().ok());
    let first = values.next()?.to_owned();
    if !name.eq_ignore_ascii_case("cookie") {
        return Some(first);
    }
    Some(values.fold(first, |all, more| all + "; " + more))
}

/// 401 that tells the portal's pages where to sign in.
pub(crate) fn required() -> Response {
    let detail = "sign in to the portal, or send an OIDC token or a personal access token";
    let body = json!({"type": "https://seikika.com/problems/unauthenticated",
        "title": "unauthenticated", "status": 401, "code": "unauthenticated", "detail": detail,
        "sign_in": LOGIN_PATH});
    let mut r = (StatusCode::UNAUTHORIZED, Json(body)).into_response();
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    r.extensions_mut()
        .insert(crate::audit::Code("unauthenticated".into()));
    r
}

/// 401 of a portal that no browser can sign in to, so that its pages offer no way to.
pub(crate) fn token_needed() -> Response {
    let detail = "this portal has no browser sign-in: send a personal access token as `Authorization: Bearer <token>`";
    let body = json!({"type": "https://seikika.com/problems/unauthenticated",
        "title": "unauthenticated", "status": 401, "code": "unauthenticated", "detail": detail,
        "sign_in": null});
    let mut r = (StatusCode::UNAUTHORIZED, Json(body)).into_response();
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    r.extensions_mut()
        .insert(crate::audit::Code("unauthenticated".into()));
    r
}

/// 403 for a request that carries a session's cookie but not the proof that a portal page sent it.
pub(crate) fn forged() -> Response {
    problem(
        StatusCode::FORBIDDEN,
        "csrf",
        format!("a signed-in browser must repeat its CSRF token in {CSRF_HEADER}; reload the page"),
    )
}

/// Whether the request repeats its session's CSRF token and names no other origin.
pub(crate) fn from_this_portal(authn: &Authenticator, headers: &HeaderMap) -> bool {
    let get = |name: &str| header(headers, name);
    authn
        .sign_in()
        .zip(authn.session_token(get))
        .is_some_and(|(sign_in, session)| {
            sign_in.same_origin(
                &session,
                get(CSRF_HEADER).as_deref(),
                get("origin").as_deref(),
            )
        })
}

/// One of the three cookies' names, and how to set or clear it.
struct Cookies<'a>(&'a SignIn);

impl Cookies<'_> {
    fn name(&self, bare: &str) -> String {
        let host = if self.0.secure() { "__Host-" } else { "" };
        format!("{host}seikika-{bare}")
    }

    fn set(&self, name: &str, value: &str, attributes: &str, seconds: u64) -> HeaderValue {
        let secure = if self.0.secure() { "; Secure" } else { "" };
        // The values are base64url, hex and form encoding, so this always parses.
        HeaderValue::from_str(&format!(
            "{name}={value}; Path=/; Max-Age={seconds}{secure}; {attributes}"
        ))
        .unwrap_or_else(|_| HeaderValue::from_static(""))
    }

    fn flow(&self, value: &str, seconds: u64) -> HeaderValue {
        self.set(
            &self.name("signin"),
            value,
            "HttpOnly; SameSite=Lax",
            seconds,
        )
    }

    fn session(&self, session: &str, csrf: &str, seconds: u64) -> [HeaderValue; 2] {
        [
            self.set(
                self.0.session_cookie(),
                session,
                "HttpOnly; SameSite=Strict",
                seconds,
            ),
            self.set(&self.name("csrf"), csrf, "SameSite=Strict", seconds),
        ]
    }
}

fn not_configured() -> Response {
    note(|n| n.nothing = true);
    problem(
        StatusCode::NOT_FOUND,
        "sign-in-not-configured",
        "this portal has no browser sign-in",
    )
}

/// Keep an answer out of caches and its URL, which may hold a code, out of `Referer`.
fn private(mut r: Response) -> Response {
    let h = r.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    r
}

fn redirect(location: &str) -> Response {
    match HeaderValue::from_str(location) {
        Ok(to) => private((StatusCode::SEE_OTHER, [(header::LOCATION, to)]).into_response()),
        Err(_) => page(
            StatusCode::BAD_GATEWAY,
            "Sign-in did not finish",
            "The identity provider's address could not be used.",
        ),
    }
}

/// A small page of fixed text: nothing from the request or the provider is ever in it.
fn page(status: StatusCode, title: &'static str, text: &'static str) -> Response {
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{title} · Seikika</title><style>:root{{color-scheme:light dark}}\
         body{{font:1rem/1.5 system-ui,sans-serif;max-width:32rem;margin:15vh auto;padding:0 1rem}}\
         h1{{font-size:1.5rem}}</style></head><body><main><h1>{title}</h1><p>{text}</p>\
         <p><a href=\"{LOGIN_PATH}\">Sign in</a></p></main></body></html>"
    );
    let mut r = private((status, Html(html)).into_response());
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(PAGE_CSP),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    r
}

/// The page for a sign-in that did not finish. The log has the reason.
fn failed(error: &SignInError) -> Response {
    tracing::warn!(error = %error, "browser sign-in did not finish");
    let (status, text) = match error {
        SignInError::Stale => (
            StatusCode::BAD_REQUEST,
            "This sign-in expired, or was started in another tab or browser. Start again.",
        ),
        SignInError::Refused(_) => (
            StatusCode::FORBIDDEN,
            "The identity provider did not let you sign in. If you did not cancel, contact your portal operator.",
        ),
        SignInError::Rejected(_) => (
            StatusCode::BAD_GATEWAY,
            "The identity provider's answer could not be verified. Contact your portal operator.",
        ),
        SignInError::Unavailable(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "The identity provider or the portal's database is out of reach. Try again shortly.",
        ),
    };
    let reason = match error {
        SignInError::Stale => "sign-in-expired",
        SignInError::Refused(_) => "refused-by-provider",
        SignInError::Rejected(_) => "not-verified",
        SignInError::Unavailable(_) => "unavailable",
    };
    note(|n| n.reason = Some(reason));
    page(status, "Sign-in did not finish", text)
}

#[derive(Deserialize)]
struct Login {
    #[serde(default)]
    return_to: String,
}

async fn login(State(s): State<Arc<AppState>>, Query(q): Query<Login>) -> Response {
    let Some(sign_in) = s.authn.sign_in() else {
        return not_configured();
    };
    match sign_in.begin(&q.return_to).await {
        Ok(started) => {
            let mut r = redirect(&started.location);
            r.headers_mut().append(
                header::SET_COOKIE,
                Cookies(sign_in).flow(&started.flow, FLOW_TTL.as_secs()),
            );
            r
        }
        Err(e) => failed(&e),
    }
}

async fn callback(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(back): Query<Callback>,
) -> Response {
    let Some(sign_in) = s.authn.sign_in() else {
        return not_configured();
    };
    let cookies = Cookies(sign_in);
    let mut r = finish(&s, sign_in, &headers, back)
        .await
        .unwrap_or_else(|r| r);
    // One answer uses the flow up, whatever it was.
    r.headers_mut()
        .append(header::SET_COOKIE, cookies.flow("", 0));
    r
}

/// Verify the provider's answer, and open a session only for someone the catalog knows.
async fn finish(
    s: &AppState,
    sign_in: &SignIn,
    headers: &HeaderMap,
    back: Callback,
) -> Result<Response, Response> {
    let cookies = Cookies(sign_in);
    let sent = header(headers, "cookie").unwrap_or_default();
    let flow = cookie(&sent, &cookies.name("signin")).unwrap_or_default();
    let verified = sign_in.verify(back, &flow).await.map_err(|e| failed(&e))?;
    let id = Identity {
        subject: verified.subject.clone(),
        method: "session",
        limits: Limits::default(),
        holder: None,
    };
    crate::audit::identified(&id);
    if s.snapshot().is_none() {
        note(|n| n.reason = Some("starting"));
        return Err(page(
            StatusCode::SERVICE_UNAVAILABLE,
            "The portal is starting",
            "Its catalog is not loaded yet. Try again shortly.",
        ));
    }
    if let Err(refusal) = s.person_for_identity(&id) {
        if refusal.status() != StatusCode::FORBIDDEN {
            return Err(failed(&SignInError::Unavailable(
                "the portal could not look the person up".into(),
            )));
        }
        note(|n| n.reason = Some("identity-unmapped"));
        tracing::warn!("a person the identity provider knows matches no single catalog User");
        return Err(page(
            StatusCode::FORBIDDEN,
            "No portal account",
            "You signed in at the identity provider, but this portal's catalog has no matching user. Contact your portal operator.",
        ));
    }
    let session = sign_in
        .open(&verified.subject)
        .await
        .map_err(|e| failed(&e))?;
    // The browser's earlier session ends with the sign-in that replaces it, when the browser sends
    // its cookie: `Strict` keeps it off a redirect from another site, and that one ends with its time.
    if let Some(old) = s.authn.session_token(|name| header(headers, name))
        && let Err(e) = sign_in.close(&old).await
    {
        tracing::warn!(error = %e, "the replaced session could not be ended");
    }
    let mut r = redirect(&verified.return_to);
    let seconds = sign_in.session_ttl().as_secs();
    for value in cookies.session(&session.token, &session.csrf, seconds) {
        r.headers_mut().append(header::SET_COOKIE, value);
    }
    Ok(r)
}

/// End the session on the server and in the browser. The provider's own session is left alone.
async fn logout(State(s): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(sign_in) = s.authn.sign_in() else {
        return not_configured();
    };
    let mut r = private(Json(json!({"location": SIGNED_OUT_PATH})).into_response());
    // Another site's request comes without the `Strict` cookie. Clearing cookies then would sign
    // out a browser that never asked, so an answer to no session changes nothing.
    let Some(session) = s.authn.session_token(|name| header(&headers, name)) else {
        note(|n| n.nothing = true);
        return r;
    };
    if let Ok(Some(subject)) = sign_in.session_subject(&session).await {
        let id = Identity {
            subject,
            method: "session",
            limits: Limits::default(),
            holder: None,
        };
        crate::audit::identified(&id);
        // This notes the person, and somebody who left the catalog may still sign out.
        let _ = s.person_for_identity(&id);
    }
    if !from_this_portal(&s.authn, &headers) {
        return forged();
    }
    if let Err(e) = sign_in.close(&session).await {
        tracing::warn!(error = %e, "a session could not be ended");
        return problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "credentials-unavailable",
            "you are still signed in: the session could not be ended; try again",
        );
    }
    for value in Cookies(sign_in).session("", "", 0) {
        r.headers_mut().append(header::SET_COOKIE, value);
    }
    r.headers_mut().insert(
        HeaderName::from_static("clear-site-data"),
        HeaderValue::from_static("\"cache\""),
    );
    r
}

async fn signed_out(State(s): State<Arc<AppState>>) -> Response {
    if s.authn.sign_in().is_none() {
        return not_configured();
    }
    page(
        StatusCode::OK,
        "You are signed out",
        "Your portal session has ended. You may still be signed in at your identity provider, so on a shared computer sign out there too.",
    )
}
