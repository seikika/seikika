//! A stand-in for the tools in `packages/tools`. `fixtures/tools.json` holds, for each tool, the
//! credential it wants and its answer to each request, by path and query. A request that is not
//! there gets 404, so a changed request fails the test that made it.
//!
//! Where the answers come from is in `fixtures/README.md`.

#![allow(dead_code)]

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[derive(Deserialize)]
pub struct Tool {
    /// The header a request must carry, and its value.
    credential: Option<(String, String)>,
    /// Answers by path and query.
    answers: BTreeMap<String, Value>,
}

pub struct Tools {
    tools: BTreeMap<String, Tool>,
    /// Every request, as `METHOD /path?query`.
    pub calls: Mutex<Vec<String>>,
    /// Answers that replace the recorded ones: status, headers and body, by path and query.
    pub instead: Mutex<BTreeMap<String, Canned>>,
}

pub type Canned = (u16, Vec<(&'static str, String)>, String);

impl Tools {
    pub fn recorded() -> Arc<Self> {
        let recorded = include_str!("../fixtures/tools.json");
        Arc::new(Tools {
            tools: serde_json::from_str(recorded).expect("the recorded answers"),
            calls: Mutex::default(),
            instead: Mutex::default(),
        })
    }

    pub fn answer_with(&self, request: &str, canned: Canned) {
        let mut instead = self.instead.lock().expect("state");
        instead.insert(request.to_owned(), canned);
    }

    pub fn calls(&self) -> Vec<String> {
        std::mem::take(&mut *self.calls.lock().expect("state"))
    }
}

async fn answer(State(tools): State<Arc<Tools>>, request: Request) -> Response {
    let asked = request.uri().to_string();
    let call = format!("{} {asked}", request.method());
    tools.calls.lock().expect("state").push(call);
    if request.method() != Method::GET {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    if let Some((status, headers, body)) = tools.instead.lock().expect("state").get(&asked) {
        let status = StatusCode::from_u16(*status).expect("a status");
        let mut sent = HeaderMap::new();
        for (name, value) in headers {
            sent.insert(*name, HeaderValue::from_str(value).expect("a header"));
        }
        return (status, sent, body.clone()).into_response();
    }
    let (name, rest) = asked[1..].split_at(asked[1..].find('/').unwrap_or(asked.len() - 1));
    let Some(tool) = tools.tools.get(name) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Some((header, value)) = &tool.credential {
        let sent = request.headers().get(header).and_then(|v| v.to_str().ok());
        if sent != Some(value) {
            return (StatusCode::UNAUTHORIZED, axum::Json(json!({}))).into_response();
        }
    }
    match tool.answers.get(rest) {
        Some(body) => axum::Json(body.clone()).into_response(),
        None => {
            eprintln!("{name} has no answer to {rest}");
            (StatusCode::NOT_FOUND, axum::Json(json!({}))).into_response()
        }
    }
}

pub fn router(tools: Arc<Tools>) -> Router {
    Router::new().fallback(answer).with_state(tools)
}

pub async fn serve(tools: Arc<Tools>) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("address"));
    tokio::spawn(async move { axum::serve(listener, router(tools)).await });
    url
}
