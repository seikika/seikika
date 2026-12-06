//! A stand-in for the Argo CD API server: the four routes the connector calls, with Argo CD's
//! request and response shapes (`assets/swagger.json` at v2.6.15 and v3.2.0) and its errors. A
//! `tick` plays the application controller: it picks up a requested operation, then finishes it.
//!
//! Where Argo CD's behaviour is not in the API description, it follows a real Argo CD v2.6.15
//! (the 2026-12-05 Argo CD entry in docs/research-log/): `items: null` for an empty list,
//! `permission denied` for a GET of a missing application, and NotFound for a list filtered by a
//! missing name.
//!
//! It checks what the real server would refuse, so a test fails if the connector sends it: a
//! missing or wrong bearer token, a sync while an operation runs, a terminate with nothing running.
//! A terminate marks the current operation state, as Argo CD's `TerminateOperation` does: before
//! the controller starts a requested sync, that is the previous operation's.

#![allow(dead_code)]

use axum::Json;
use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub const TOKEN: &str = "argocd-canary-token-7f3a9c";

#[derive(Default)]
pub struct Argo {
    pub apps: BTreeMap<(String, String), Value>,
    /// Every request, as `METHOD /path?query`.
    pub calls: Vec<String>,
    /// Answer the list with HTTP 500.
    pub fail_list: bool,
    /// Answer reads of these application names with HTTP 503.
    pub unavailable: Vec<String>,
    /// Answer reads of these existing application names `permission denied`, as for a token
    /// whose role may list an application but not get it.
    pub denied: Vec<String>,
    /// Finish syncs of these application names `Failed`.
    pub failing: Vec<String>,
    /// Answer reads with a 200 HTML page, as Argo CD's UI or an SSO proxy does for a path
    /// outside the API.
    pub html: bool,
    /// For a sync of these application names, start the requested sync first, as another
    /// delivery of the same run would between the connector's read and its sync, then refuse
    /// this one as Argo CD does.
    pub racing: Vec<String>,
    clock: u64,
}

pub type Shared = Arc<Mutex<Argo>>;

fn now(clock: u64) -> String {
    format!("2026-12-05T10:{:02}:{:02}Z", clock / 60 % 60, clock % 60)
}

/// An application as the API returns it.
pub fn app(namespace: &str, name: &str, project: &str, sync: &str, health: &str) -> Value {
    json!({
        "metadata": {"name": name, "namespace": namespace, "labels": {"seikika.dev/fixture": "argocd"},
                     "resourceVersion": "1"},
        "spec": {
            "project": project,
            "source": {"repoURL": "https://git.example/platform/apps.git", "path": name, "targetRevision": "HEAD"},
            "destination": {"server": "https://kubernetes.default.svc", "namespace": name},
        },
        "status": {
            "sync": {"status": sync, "revision": "1111111111111111111111111111111111111111",
                     "comparedTo": {"source": {"repoURL": "https://git.example/platform/apps.git"}}},
            "health": {"status": health},
            "reconciledAt": "2026-12-05T09:00:00Z",
            "resources": [
                {"kind": "Deployment", "name": name, "namespace": name, "status": sync,
                 "health": {"status": health}},
                {"kind": "Service", "name": name, "namespace": name, "status": "Synced",
                 "health": {"status": "Healthy"}},
            ],
        },
    })
}

impl Argo {
    /// Three applications in two namespaces and two projects.
    pub fn seeded() -> Self {
        let mut a = Argo::default();
        a.put(app(
            "argocd",
            "guestbook",
            "default",
            "OutOfSync",
            "Healthy",
        ));
        let mut helm = app("argocd", "helm-guestbook", "platform", "Synced", "Healthy");
        helm["spec"]["syncPolicy"] = json!({"automated": {"prune": true, "selfHeal": true}});
        a.put(helm);
        a.put(app("team-a", "billing", "platform", "Synced", "Degraded"));
        a
    }

    pub fn put(&mut self, app: Value) {
        let key = (
            app["metadata"]["namespace"].as_str().unwrap().to_owned(),
            app["metadata"]["name"].as_str().unwrap().to_owned(),
        );
        self.apps.insert(key, app);
    }

    pub fn get(&self, namespace: &str, name: &str) -> &Value {
        &self.apps[&(namespace.to_owned(), name.to_owned())]
    }

    pub fn get_mut(&mut self, namespace: &str, name: &str) -> &mut Value {
        self.apps
            .get_mut(&(namespace.to_owned(), name.to_owned()))
            .unwrap()
    }

    pub fn syncs(&self) -> usize {
        self.calls.iter().filter(|c| c.starts_with("POST ")).count()
    }

    /// One pass of the application controller.
    pub fn tick(&mut self) {
        self.clock += 7;
        let t = now(self.clock);
        let failing = self.failing.clone();
        for app in self.apps.values_mut() {
            let name = app["metadata"]["name"].as_str().unwrap_or("").to_owned();
            let phase = app["status"]["operationState"]["phase"]
                .as_str()
                .map(str::to_owned);
            match phase.as_deref() {
                Some("Terminating") => {
                    let s = &mut app["status"]["operationState"];
                    s["phase"] = json!("Failed");
                    s["message"] = json!("Operation terminated");
                    s["finishedAt"] = json!(t);
                    app.as_object_mut().unwrap().remove("operation");
                }
                Some("Running") => {
                    let revision = app["status"]["operationState"]["operation"]["sync"]["revision"]
                        .as_str()
                        .unwrap_or("2222222222222222222222222222222222222222")
                        .to_owned();
                    let s = &mut app["status"]["operationState"];
                    s["finishedAt"] = json!(t);
                    s["syncResult"] = json!({"revision": revision});
                    if failing.contains(&name) {
                        s["phase"] = json!("Failed");
                        s["message"] = json!("one or more objects failed to apply");
                    } else {
                        s["phase"] = json!("Succeeded");
                        s["message"] = json!("successfully synced (all tasks run)");
                        app["status"]["sync"] = json!({"status": "Synced", "revision": revision});
                        if let Some(r) = app["status"]["resources"].as_array_mut() {
                            for x in r {
                                x["status"] = json!("Synced");
                            }
                        }
                    }
                    app.as_object_mut().unwrap().remove("operation");
                }
                _ if app["operation"].is_object() => {
                    app["status"]["operationState"] = json!({
                        "operation": app["operation"].clone(),
                        "phase": "Running", "message": "", "startedAt": t,
                    });
                }
                _ => {}
            }
        }
    }
}

fn error(status: StatusCode, code: u32, message: &str) -> Response {
    (
        status,
        Json(json!({"error": message, "code": code, "message": message})),
    )
        .into_response()
}

fn authorized(headers: &HeaderMap) -> bool {
    headers.get("authorization").and_then(|h| h.to_str().ok()) == Some(&format!("Bearer {TOKEN}"))
}

fn log(s: &Shared, method: &str, path: &str, query: &[(String, String)]) {
    let q: Vec<String> = query.iter().map(|(k, v)| format!("{k}={v}")).collect();
    s.lock()
        .unwrap()
        .calls
        .push(format!("{method} {path}?{}", q.join("&")));
}

/// The value of the `name` info entry of `app`'s requested or current operation.
pub fn info_of(app: &Value, name: &str) -> Option<String> {
    [
        &app["operation"],
        &app["status"]["operationState"]["operation"],
    ]
    .into_iter()
    .find_map(|op| {
        op["info"]
            .as_array()?
            .iter()
            .find_map(|i| (i["name"] == name).then(|| i["value"].as_str().unwrap_or("").to_owned()))
    })
}

fn html() -> Response {
    (
        [(axum::http::header::CONTENT_TYPE, "text/html")],
        "<!doctype html><html><body>Argo CD</body></html>",
    )
        .into_response()
}

fn param<'a>(query: &'a [(String, String)], key: &str) -> Option<&'a str> {
    query
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

async fn list(
    State(s): State<Shared>,
    headers: HeaderMap,
    Query(query): Query<Vec<(String, String)>>,
) -> Response {
    log(&s, "GET", "/api/v1/applications", &query);
    if !authorized(&headers) {
        return error(
            StatusCode::UNAUTHORIZED,
            16,
            "invalid session: token signature is invalid",
        );
    }
    let a = s.lock().unwrap();
    if a.html {
        return html();
    }
    if a.fail_list {
        return error(
            StatusCode::INTERNAL_SERVER_ERROR,
            13,
            "rpc error: listing failed",
        );
    }
    // Filtered by name, a missing application is NotFound (Argo CD 2.6.15, checked on a real one).
    if let Some(name) = param(&query, "name") {
        let ns = param(&query, "appNamespace").unwrap_or("argocd").to_owned();
        return match a.apps.get(&(ns, name.to_owned())) {
            Some(app) => Json(json!({"metadata": {}, "items": [app]})).into_response(),
            None => error(
                StatusCode::NOT_FOUND,
                5,
                &format!("application '{name}' not found"),
            ),
        };
    }
    let projects: Vec<&str> = query
        .iter()
        .filter(|(k, _)| k == "projects")
        .map(|(_, v)| v.as_str())
        .collect();
    let items: Vec<Value> = a
        .apps
        .values()
        .filter(|app| {
            projects.is_empty() || projects.contains(&app["spec"]["project"].as_str().unwrap_or(""))
        })
        .cloned()
        .collect();
    // Argo CD sends `null`, not `[]`, for an empty list.
    let items = if items.is_empty() {
        Value::Null
    } else {
        json!(items)
    };
    Json(json!({"metadata": {"resourceVersion": "1"}, "items": items})).into_response()
}

async fn one(
    State(s): State<Shared>,
    headers: HeaderMap,
    Path(name): Path<String>,
    Query(query): Query<Vec<(String, String)>>,
) -> Response {
    log(&s, "GET", &format!("/api/v1/applications/{name}"), &query);
    if !authorized(&headers) {
        return error(
            StatusCode::UNAUTHORIZED,
            16,
            "invalid session: token signature is invalid",
        );
    }
    let a = s.lock().unwrap();
    if a.html {
        return html();
    }
    if a.unavailable.contains(&name) {
        return error(
            StatusCode::SERVICE_UNAVAILABLE,
            14,
            "rpc error: unavailable",
        );
    }
    let ns = param(&query, "appNamespace").unwrap_or("argocd").to_owned();
    match a.apps.get(&(ns, name.clone())) {
        Some(app) if !a.denied.contains(&name) => Json(app.clone()).into_response(),
        // Argo CD does not say whether a name exists: a missing application is denied too.
        _ => error(StatusCode::FORBIDDEN, 7, "permission denied"),
    }
}

async fn sync(
    State(s): State<Shared>,
    headers: HeaderMap,
    Path(name): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    log(
        &s,
        "POST",
        &format!("/api/v1/applications/{name}/sync"),
        &[],
    );
    if !authorized(&headers) {
        return error(
            StatusCode::UNAUTHORIZED,
            16,
            "invalid session: token signature is invalid",
        );
    }
    let mut guard = s.lock().unwrap();
    let a = &mut *guard;
    if body["name"] != name.as_str() {
        return error(
            StatusCode::BAD_REQUEST,
            3,
            "name in body does not match the path",
        );
    }
    let ns = body["appNamespace"].as_str().unwrap_or("argocd").to_owned();
    let Some(app) = a.apps.get_mut(&(ns, name.clone())) else {
        return error(
            StatusCode::NOT_FOUND,
            5,
            &format!("applications.argoproj.io \"{name}\" not found"),
        );
    };
    let operation = |body: &Value| {
        let mut sync = json!({"prune": body["prune"] == true});
        if let Some(r) = body["revision"].as_str() {
            sync["revision"] = json!(r);
        }
        json!({"sync": sync, "initiatedBy": {"username": "admin"},
               "info": body["infos"].clone(), "retry": {}})
    };
    if a.racing.contains(&name) && !app["operation"].is_object() {
        app["operation"] = operation(&body);
    }
    let running = matches!(
        app["status"]["operationState"]["phase"].as_str(),
        Some("Running" | "Terminating")
    );
    if app["operation"].is_object() || running {
        return error(
            StatusCode::BAD_REQUEST,
            9,
            "another operation is already in progress",
        );
    }
    app["operation"] = operation(&body);
    Json(app.clone()).into_response()
}

async fn terminate(
    State(s): State<Shared>,
    headers: HeaderMap,
    Path(name): Path<String>,
    Query(query): Query<Vec<(String, String)>>,
) -> Response {
    log(
        &s,
        "DELETE",
        &format!("/api/v1/applications/{name}/operation"),
        &query,
    );
    if !authorized(&headers) {
        return error(
            StatusCode::UNAUTHORIZED,
            16,
            "invalid session: token signature is invalid",
        );
    }
    let mut a = s.lock().unwrap();
    let ns = param(&query, "appNamespace").unwrap_or("argocd").to_owned();
    let Some(app) = a.apps.get_mut(&(ns, name.clone())) else {
        return error(StatusCode::NOT_FOUND, 5, "not found");
    };
    // Argo CD checks only that an operation is requested and some operation state exists, then
    // marks that state, which is the previous operation's until the controller starts this one.
    if app["operation"].is_object() && app["status"]["operationState"].is_object() {
        app["status"]["operationState"]["phase"] = json!("Terminating");
        Json(json!({})).into_response()
    } else {
        error(
            StatusCode::BAD_REQUEST,
            9,
            "Unable to terminate operation. No operation is in progress",
        )
    }
}

pub fn router(state: Shared) -> Router {
    Router::new()
        .route("/api/v1/applications", get(list))
        .route("/api/v1/applications/{name}", get(one))
        .route("/api/v1/applications/{name}/sync", post(sync))
        .route("/api/v1/applications/{name}/operation", delete(terminate))
        .with_state(state)
}

/// Serves `state` on a free local port; returns its base URL.
pub async fn serve(state: Shared) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, router(state)).await.unwrap();
    });
    format!("http://{addr}")
}
