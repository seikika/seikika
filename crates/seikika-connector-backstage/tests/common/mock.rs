//! A stand-in for a Backstage backend's catalog: the two routes the connector calls, seeded with
//! the entities a real `@backstage/plugin-catalog-backend` 4.0.6 served
//! (`fixtures/backstage-4.0.6-acme.json`), with its error bodies
//! (`fixtures/backstage-4.0.6-errors.json`) and its paging: an opaque cursor, `nextCursor` until
//! the last page, which has only `prevCursor`.
//!
//! It refuses a missing or wrong bearer token with the real catalog's 401 `AuthenticationError`.
//! It is stricter than the real catalog in one place: 4.0.6 ignores filters sent with a cursor,
//! and the stand-in refuses them with a 400, so a test fails if the connector sends both.
//! Switches play the failures a deployment has in practice.

#![allow(dead_code)]

use axum::Router;
use axum::extract::{Path, RawQuery, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

pub const TOKEN: &str = "backstage-canary-token-5d1e7b";
const ENTITIES: &str = include_str!("../fixtures/backstage-4.0.6-acme.json");
const ERRORS: &str = include_str!("../fixtures/backstage-4.0.6-errors.json");

#[derive(Default)]
pub struct Catalog {
    pub entities: Vec<Value>,
    /// Every request, as `/path?query`.
    pub calls: Vec<String>,
    /// The most entities on one page, whatever `limit` asks: small, so tests page.
    pub page_cap: usize,
    /// Answer this page of a list (1-based) with HTTP 500.
    pub fail_page: Option<usize>,
    /// Answer every request with a 200 HTML page, as Backstage's app or an SSO proxy does for a
    /// path outside the API.
    pub html: bool,
    /// Answer every request with 429 and `Retry-After: 7`.
    pub rate_limited: bool,
    /// Give every page the first page's cursor, as a broken proxy cache would.
    pub loop_cursor: bool,
    /// Answer lookups with a 404 that is not Backstage's (an ingress's).
    pub foreign_404: bool,
    /// Answer as 4.0.6 does a token denied `catalog.entity.read`: an empty list, and
    /// `NotFoundError` for every lookup.
    pub denied: bool,
    /// Give page 2 no items but a next cursor, as no real catalog does.
    pub empty_page_with_cursor: bool,
    /// A proxy that lets only reads through.
    pub only_get: bool,
}

pub type Shared = Arc<Mutex<Catalog>>;

impl Catalog {
    pub fn seeded() -> Self {
        Self::from_fixture(ENTITIES).expect("fixture")
    }

    /// A catalog from a fixture: `{"items": [entity, …]}`, as `GET /entities/by-query` answers.
    pub fn from_fixture(text: &str) -> Result<Self, String> {
        let doc: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let entities = doc["items"]
            .as_array()
            .ok_or("the fixture has no items")?
            .clone();
        Ok(Catalog {
            entities,
            page_cap: 3,
            ..Catalog::default()
        })
    }
}

fn backstage_error(status: StatusCode, name: &str, message: &str, url: &str) -> Response {
    let body = json!({"error": {"name": name, "message": message},
                      "request": {"method": "GET", "url": url},
                      "response": {"statusCode": status.as_u16()}});
    (status, axum::Json(body)).into_response()
}

/// The error bodies a real catalog sent, so the shapes above stay honest.
pub fn recorded_errors() -> Value {
    serde_json::from_str(ERRORS).expect("fixture")
}

fn params(query: &Option<String>) -> Vec<(String, String)> {
    query
        .as_deref()
        .unwrap_or("")
        .split('&')
        .filter(|p| !p.is_empty())
        .filter_map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            Some((decode(k)?, decode(v)?))
        })
        .collect()
}

fn decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                out.push(
                    u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?, 16).ok()?,
                );
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// Backstage's filter grammar for what the connector sends: each `filter` param is an
/// alternative; within one, comma-separated `key=value` conditions all hold, compared without case.
fn matches(entity: &Value, filters: &[String]) -> bool {
    filters.is_empty()
        || filters.iter().any(|f| {
            f.split(',').all(|cond| {
                let (key, value) = cond.split_once('=').unwrap_or((cond, ""));
                let mut at = entity;
                for part in key.split('.') {
                    at = &at[part];
                }
                at.as_str().is_some_and(|v| v.eq_ignore_ascii_case(value))
            })
        })
}

fn authorized(headers: &HeaderMap) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        == Some(&format!("Bearer {TOKEN}"))
}

fn trouble(c: &Catalog) -> Option<Response> {
    if c.html {
        return Some(
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/html")],
                "<!doctype html><title>Backstage</title>",
            )
                .into_response(),
        );
    }
    if c.rate_limited {
        return Some(
            (
                StatusCode::TOO_MANY_REQUESTS,
                [(header::RETRY_AFTER, "7")],
                axum::Json(json!({"error": {"name": "Error", "message": "Too many requests"}})),
            )
                .into_response(),
        );
    }
    None
}

async fn by_query(State(s): State<Shared>, headers: HeaderMap, RawQuery(q): RawQuery) -> Response {
    let mut c = s.lock().unwrap();
    let url = format!("/entities/by-query?{}", q.clone().unwrap_or_default());
    c.calls.push(url.clone());
    if !authorized(&headers) {
        return backstage_error(
            StatusCode::UNAUTHORIZED,
            "AuthenticationError",
            "Missing credentials",
            &url,
        );
    }
    if let Some(r) = trouble(&c) {
        return r;
    }
    let ps = params(&q);
    let filters: Vec<String> = ps
        .iter()
        .filter(|(k, _)| k == "filter")
        .map(|(_, v)| v.clone())
        .collect();
    let cursor = ps
        .iter()
        .find(|(k, _)| k == "cursor")
        .map(|(_, v)| v.clone());
    let limit: usize = ps
        .iter()
        .find(|(k, _)| k == "limit")
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(20);
    let (filters, offset, page) = match cursor {
        Some(cur) => {
            if !filters.is_empty() {
                return backstage_error(
                    StatusCode::BAD_REQUEST,
                    "InputError",
                    "Cannot specify both cursor and filter",
                    &url,
                );
            }
            match serde_json::from_str::<Value>(&cur) {
                Ok(v) => (
                    v["filters"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|f| f.as_str().map(str::to_owned))
                                .collect()
                        })
                        .unwrap_or_default(),
                    v["offset"].as_u64().unwrap_or(0) as usize,
                    v["page"].as_u64().unwrap_or(1) as usize,
                ),
                Err(_) => {
                    return backstage_error(
                        StatusCode::BAD_REQUEST,
                        "InputError",
                        "Malformed cursor",
                        &url,
                    );
                }
            }
        }
        None => (filters, 0, 1),
    };
    if c.fail_page == Some(page) {
        return backstage_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Error",
            "database connection lost",
            &url,
        );
    }
    if c.denied {
        return axum::Json(json!({"items": [], "totalItems": 0, "pageInfo": {}})).into_response();
    }
    if c.empty_page_with_cursor && page == 2 {
        let cur = json!({"filters": filters, "offset": offset, "page": 3}).to_string();
        return axum::Json(json!({"items": [], "totalItems": 0, "pageInfo": {"nextCursor": cur}}))
            .into_response();
    }
    let all: Vec<&Value> = c.entities.iter().filter(|e| matches(e, &filters)).collect();
    let size = limit.min(c.page_cap.max(1));
    let items: Vec<Value> = all
        .iter()
        .skip(offset)
        .take(size)
        .map(|e| (*e).clone())
        .collect();
    let mut page_info = serde_json::Map::new();
    let next = offset + items.len();
    if next < all.len() {
        let cur = if c.loop_cursor {
            json!({"filters": filters, "offset": size, "page": 2}).to_string()
        } else {
            json!({"filters": filters, "offset": next, "page": page + 1}).to_string()
        };
        page_info.insert("nextCursor".into(), Value::from(cur));
    }
    if offset > 0 {
        page_info.insert("prevCursor".into(), Value::from("previous"));
    }
    axum::Json(json!({"items": items, "totalItems": all.len(), "pageInfo": page_info}))
        .into_response()
}

async fn by_name(
    State(s): State<Shared>,
    headers: HeaderMap,
    Path((kind, namespace, name)): Path<(String, String, String)>,
) -> Response {
    let mut c = s.lock().unwrap();
    let url = format!("/entities/by-name/{kind}/{namespace}/{name}");
    c.calls.push(url.clone());
    if !authorized(&headers) {
        return backstage_error(
            StatusCode::UNAUTHORIZED,
            "AuthenticationError",
            "Missing credentials",
            &url,
        );
    }
    if let Some(r) = trouble(&c) {
        return r;
    }
    if c.foreign_404 {
        return (StatusCode::NOT_FOUND, "404 page not found").into_response();
    }
    let found = c.entities.iter().filter(|_| !c.denied).find(|e| {
        e["kind"]
            .as_str()
            .is_some_and(|k| k.eq_ignore_ascii_case(&kind))
            && e["metadata"]["namespace"]
                .as_str()
                .unwrap_or("default")
                .eq_ignore_ascii_case(&namespace)
            && e["metadata"]["name"]
                .as_str()
                .is_some_and(|n| n.eq_ignore_ascii_case(&name))
    });
    match found {
        Some(e) => axum::Json(e.clone()).into_response(),
        None => backstage_error(
            StatusCode::NOT_FOUND,
            "NotFoundError",
            &format!(
                "No entity named '{name}' found, with kind '{kind}' in namespace '{namespace}'"
            ),
            &url,
        ),
    }
}

/// `POST /entities/by-refs`: each entity in order, `null` for one the catalog does not have.
async fn by_refs(
    State(s): State<Shared>,
    headers: HeaderMap,
    axum::Json(body): axum::Json<Value>,
) -> Response {
    let mut c = s.lock().unwrap();
    let url = "/entities/by-refs";
    c.calls.push(url.to_owned());
    if !authorized(&headers) {
        return backstage_error(
            StatusCode::UNAUTHORIZED,
            "AuthenticationError",
            "Missing credentials",
            url,
        );
    }
    if c.only_get {
        return (StatusCode::METHOD_NOT_ALLOWED, "not allowed").into_response();
    }
    if let Some(r) = trouble(&c) {
        return r;
    }
    let reference = |e: &Value| {
        let part = |v: &Value| v.as_str().unwrap_or("default").to_lowercase();
        let (kind, meta) = (part(&e["kind"]), &e["metadata"]);
        format!(
            "{kind}:{}/{}",
            part(&meta["namespace"]),
            part(&meta["name"])
        )
    };
    let items: Vec<Value> = body["entityRefs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let mut found = c.entities.iter().filter(|_| !c.denied);
            let found = found.find(|e| r.as_str() == Some(reference(e).as_str()));
            found.map_or(Value::Null, |e| json!({"kind": e["kind"]}))
        })
        .collect();
    axum::Json(json!({"items": items})).into_response()
}

pub fn router(state: Shared) -> Router {
    Router::new()
        .route("/api/catalog/entities/by-query", get(by_query))
        .route(
            "/api/catalog/entities/by-refs",
            axum::routing::post(by_refs),
        )
        .route(
            "/api/catalog/entities/by-name/{kind}/{namespace}/{name}",
            get(by_name),
        )
        .with_state(state)
}

/// Serve on a free port; returns the shared state and the backend's base URL.
pub async fn serve(catalog: Catalog) -> (Shared, String) {
    let state = Arc::new(Mutex::new(catalog));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = router(state.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (state, url)
}
