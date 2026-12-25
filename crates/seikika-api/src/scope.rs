//! Token scopes and expiry on each request. A middleware records which route a request matched;
//! [`AppState::caller`](crate::state::AppState) checks a scoped token against it, so a token
//! limited to `report:read` authenticates only on the report, whichever handler it reaches, and
//! nothing is authenticated twice. A response to a token that expires says when, so a parent
//! portal can warn before its read token lapses.

use axum::extract::{MatchedPath, Request};
use axum::http::HeaderValue;
use axum::middleware::Next;
use axum::response::Response;
use seikika_authz::authn::Limits;
use std::cell::Cell;

/// The response header that names when the caller's token expires (RFC 3339, UTC).
pub const TOKEN_EXPIRES: &str = "seikika-token-expires";

struct Current {
    method: String,
    route: String,
    expires_at: Cell<Option<u64>>,
}

tokio::task_local! {
    static CURRENT: Current;
}

/// Record the matched route for [`permits`], and name the token's expiry on the response.
pub async fn layer(req: Request, next: Next) -> Response {
    let current = Current {
        method: req.method().as_str().to_owned(),
        route: req
            .extensions()
            .get::<MatchedPath>()
            .map(|p| p.as_str().to_owned())
            .unwrap_or_default(),
        expires_at: Cell::new(None),
    };
    let (mut response, expires_at) = CURRENT
        .scope(current, async move {
            let response = next.run(req).await;
            (response, CURRENT.with(|c| c.expires_at.get()))
        })
        .await;
    if let Some(at) = expires_at
        && let Ok(value) = HeaderValue::from_str(&seikika_connect::hub::rfc3339(at))
    {
        response.headers_mut().insert(TOKEN_EXPIRES, value);
    }
    response
}

/// Whether a credential with these limits may make the current request; notes its expiry for
/// the response. Outside a request (no route recorded), a scoped credential is refused.
pub fn permits(limits: &Limits) -> bool {
    let _ = CURRENT.try_with(|c| {
        if limits.expires_at.is_some() {
            c.expires_at.set(limits.expires_at);
        }
    });
    match limits.scope {
        None => true,
        Some(scope) => CURRENT
            .try_with(|c| scope.allows(&c.method, &c.route))
            .unwrap_or(false),
    }
}

/// Whether the current request only reads, by its method. Outside a request, no.
pub fn reads_only() -> bool {
    CURRENT
        .try_with(|c| matches!(c.method.as_str(), "GET" | "HEAD"))
        .unwrap_or(false)
}
