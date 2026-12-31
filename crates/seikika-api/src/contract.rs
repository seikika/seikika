//! The public contract at work (docs/design/api-contract.md): each `/v1` answer says whom it is
//! for, the contract can be fetched, and a debug build refuses to give an answer that the contract
//! doesn't describe. Every test that calls the server therefore tests the contract too.

use crate::routes::problem;
use axum::Json;
use axum::extract::{MatchedPath, Request};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use seikika_model::api;
use serde_json::Value;

/// The response header that says whom a route is for.
pub const AUDIENCE: &str = "x-seikika-audience";

/// `GET /v1/openapi.json`. It holds nothing about the portal, so it needs no sign-in.
pub async fn document() -> Response {
    let cache = [(header::CACHE_CONTROL, "public, max-age=300")];
    (cache, Json(api::document())).into_response()
}

/// Name the audience of a `/v1` answer, and check the answer in a debug build.
pub async fn layer(req: Request, next: Next) -> Response {
    let method = req.method().as_str().to_owned();
    let route = req.extensions().get::<MatchedPath>();
    let route = route.map(|p| p.as_str().to_owned()).unwrap_or_default();
    let mut answer = next.run(req).await;
    let Some(audience) = api::audience(&method, &route) else {
        return answer;
    };
    if cfg!(debug_assertions) && method != "HEAD" {
        answer = checked(&method, &route, answer).await;
    }
    answer
        .headers_mut()
        .insert(AUDIENCE, HeaderValue::from_static(audience));
    answer
}

/// A 500 instead of an answer that the contract doesn't describe.
async fn checked(method: &str, route: &str, answer: Response) -> Response {
    let kind = answer.headers().get(header::CONTENT_TYPE);
    let json = kind.is_some_and(|k| {
        let k = k.as_bytes();
        k.starts_with(b"application/json") || k.starts_with(b"application/problem+json")
    });
    if !json {
        return answer;
    }
    let (parts, body) = answer.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, usize::MAX).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let value: Value = serde_json::from_slice(&bytes).unwrap_or_default();
    match api::disagreement(method, route, parts.status.as_u16(), &value) {
        None => Response::from_parts(parts, bytes.into()),
        Some(why) => broken(&format!("{method} {route}: {why}")),
    }
}

fn broken(why: &str) -> Response {
    tracing::error!(why, "an answer disagrees with openapi.json");
    problem(StatusCode::INTERNAL_SERVER_ERROR, "contract-broken", why)
}

/// What a tool's structured result has wrong, in a debug build.
pub(crate) fn tool_fault(tool: &str, answer: &Value) -> Option<String> {
    if cfg!(debug_assertions) {
        api::tool_disagreement(tool, answer)
    } else {
        None
    }
}
