//! A stand-in for a Kubernetes API server: the lists the connector asks for, with the objects a
//! real k3s v1.34.1 returned for `examples/kubernetes/cluster/` (`fixtures/k3s-1.34.1.json`, with
//! `managedFields` and the last applied configuration left out).
//!
//! It answers as the real server does where the connector depends on it: pages with a `continue`
//! token, HTTP 410 for a token that has expired, 401 for a wrong token, a `Status` object that
//! names the missing permission for 403, and an empty list for a namespace that does not exist.
//! It refuses anything but `GET`. It also serves one object by name, the metrics API as
//! `podmetrics`, and the recorded logs, with 400 for a container that has none.

#![allow(dead_code)]

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{Method, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

pub const TOKEN: &str = "kubernetes-canary-token-51d0";

pub struct Cluster {
    /// Objects by resource, such as `pods`.
    pub objects: BTreeMap<String, Vec<Value>>,
    /// Every request, as `METHOD /path?query`.
    pub calls: Vec<String>,
    /// Resources the token may not list.
    pub forbidden: BTreeSet<&'static str>,
    /// Objects in one page, whatever limit the request asks for.
    pub page: usize,
    /// How many `continue` tokens to answer with HTTP 410 before they work again.
    pub expired: usize,
    /// Whether a bearer token is good.
    pub accepts: fn(&str) -> bool,
    /// Answer with a 200 HTML page, as a login proxy in front of the server does.
    pub html: bool,
}

pub type Shared = Arc<Mutex<Cluster>>;

impl Cluster {
    pub fn recorded() -> Self {
        let recorded = include_str!("../fixtures/k3s-1.34.1.json");
        Cluster {
            objects: serde_json::from_str(recorded).expect("the recorded objects"),
            calls: Vec::new(),
            forbidden: BTreeSet::new(),
            page: 500,
            expired: 0,
            accepts: |token| token == TOKEN,
            html: false,
        }
    }
}

fn refusal(status: StatusCode, reason: &str, message: &str) -> Response {
    let body = json!({"kind": "Status", "apiVersion": "v1", "status": "Failure",
        "message": message, "reason": reason, "code": status.as_u16()});
    (status, axum::Json(body)).into_response()
}

async fn answer(State(state): State<Shared>, request: Request) -> Response {
    let mut c = state.lock().expect("state");
    let uri = request.uri();
    c.calls.push(format!("{} {uri}", request.method()));
    if request.method() != Method::GET {
        return refusal(StatusCode::FORBIDDEN, "Forbidden", "read only");
    }
    if c.html {
        return Html("<html><body>Sign in</body></html>").into_response();
    }
    let sent = request.headers().get("authorization");
    let token = sent
        .and_then(|t| t.to_str().ok())
        .and_then(|t| t.strip_prefix("Bearer "));
    if !token.is_some_and(c.accepts) {
        return refusal(StatusCode::UNAUTHORIZED, "Unauthorized", "Unauthorized");
    }
    let path: Vec<&str> = uri.path().trim_matches('/').split('/').collect();
    // `<resource>`, or `namespaces/<namespace>/<resource>` and then a name and a subresource.
    let (namespace, rest) = match path.iter().position(|p| *p == "namespaces") {
        Some(at) => (path.get(at + 1).copied(), &path[at + 2..]),
        None => (None, &path[path.len() - 1..]),
    };
    let resource = match (rest, path.contains(&"metrics.k8s.io")) {
        (_, true) => "podmetrics",
        ([_, _, "log"], _) => "logs",
        _ => rest[0],
    }
    .to_owned();
    if c.forbidden.contains(resource.as_str()) {
        let message = format!(
            "{resource} is forbidden: User \"system:serviceaccount:seikika:seikika-reader\" cannot list resource \"{resource}\" in API group \"\" at the cluster scope"
        );
        return refusal(StatusCode::FORBIDDEN, "Forbidden", &message);
    }
    let Some(all) = c.objects.get(&resource) else {
        return refusal(
            StatusCode::NOT_FOUND,
            "NotFound",
            "the server could not find the requested resource",
        );
    };
    let query = uri.query().unwrap_or_default();
    if let ([_, pod, "log"], Some(namespace)) = (rest, namespace) {
        let given = |name: &str| {
            let mut pairs = query.split('&').filter_map(|p| p.split_once('='));
            pairs.find(|(k, _)| *k == name).map_or("", |(_, v)| v)
        };
        let key = format!(
            "{namespace}/{pod}/{}/{}",
            given("container"),
            given("previous")
        );
        return match all[0][&key].as_str() {
            Some(log) => log.to_owned().into_response(),
            None => {
                let message = format!("container in pod \"{pod}\" is waiting to start");
                refusal(StatusCode::BAD_REQUEST, "BadRequest", &message)
            }
        };
    }
    if let ([_, name], Some(namespace)) = (rest, namespace) {
        let o = all
            .iter()
            .find(|o| o["metadata"]["namespace"] == namespace && o["metadata"]["name"] == *name);
        return match o {
            Some(o) => axum::Json(o.clone()).into_response(),
            None => refusal(StatusCode::NOT_FOUND, "NotFound", "not found"),
        };
    }
    let found: Vec<Value> = all
        .iter()
        .filter(|o| namespace.is_none_or(|n| o["metadata"]["namespace"] == n))
        .cloned()
        .collect();
    let from = query
        .split('&')
        .find_map(|p| p.strip_prefix("continue=from-"))
        .and_then(|n| n.parse::<usize>().ok());
    if from.is_some() && c.expired > 0 {
        c.expired -= 1;
        let message = "The provided continue parameter is too old";
        return refusal(StatusCode::GONE, "Expired", message);
    }
    let from = from.unwrap_or(0);
    let to = found.len().min(from + c.page);
    let mut metadata = json!({"resourceVersion": "1"});
    if to < found.len() {
        metadata["continue"] = json!(format!("from-{to}"));
    }
    axum::Json(json!({"kind": "List", "metadata": metadata, "items": found[from..to]}))
        .into_response()
}

pub fn router(state: Shared) -> Router {
    Router::new().fallback(answer).with_state(state)
}

pub async fn serve(state: Shared) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("address"));
    tokio::spawn(async move { axum::serve(listener, router(state)).await });
    url
}
