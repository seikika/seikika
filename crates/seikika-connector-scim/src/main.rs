//! The SCIM connector (remote): an identity provider provisions users and groups into it with
//! SCIM 2.0 (RFC 7644), and it pushes each change to Seikika as connector records, so membership
//! removals reach authorization within seconds (the revocation fast path, §9).
//!
//! Usage: `seikika-connector-scim --seikika URL --listen ADDR [--connector idp]`
//! Env: `SEIKIKA_SCIM_TOKEN` (bearer token the IdP sends), `SEIKIKA_CONNECTOR_TOKEN` (for Seikika).
//!
//! Records (shapes match examples/reference-portal/fixtures/idp.ndjson):
//! - `user` `idp:user/<userName>`: login, name, email
//! - `group` `idp:group/<slug>`: slug, displayName, parent?, githubTeam?, members (logins);
//!   slug/parent/githubTeam come from the `urn:ietf:params:scim:schemas:extension:seikika:2.0:Group`
//!   extension, defaulting the slug to the lower-cased display name.
//!
//! SCIM is push-only, so the connector registers without refresh or resync capabilities.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use seikika_connect::sdk::{Out, Source, push, run_remote};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const EXT: &str = "urn:ietf:params:scim:schemas:extension:seikika:2.0:Group";

struct App {
    seikika: String,
    connector: String,
    token: Option<String>,
    scim_token: Option<String>,
    users: Mutex<HashMap<String, Value>>, // SCIM id → user resource
    groups: Mutex<HashMap<String, Value>>, // SCIM id → group resource
    /// Held for a whole write, so that a group sent beside its new member still finds that user.
    writes: tokio::sync::Mutex<()>,
}

fn authorized(app: &App, h: &HeaderMap) -> bool {
    match &app.scim_token {
        None => true,
        Some(t) => {
            h.get("authorization").and_then(|v| v.to_str().ok()) == Some(&format!("Bearer {t}"))
        }
    }
}

/// Whether the provider has deactivated this user. Some send the word instead of the boolean.
fn inactive(u: &Value) -> bool {
    match &u["active"] {
        Value::String(word) => word.eq_ignore_ascii_case("false"),
        active => *active == false,
    }
}

/// The groups that list the user `id`, as `users` now says who may be a member.
fn groups_of(
    users: &HashMap<String, Value>,
    groups: &HashMap<String, Value>,
    id: &str,
) -> Vec<Value> {
    let lists = |g: &&Value| {
        let mut members = g["members"].as_array().into_iter().flatten();
        members.any(|m| m["value"] == id)
    };
    let listing = groups.values().filter(lists);
    listing.map(|g| group_record(users, g)).collect()
}

fn user_record(u: &Value) -> Value {
    let login = u["userName"].as_str().unwrap_or_default();
    let name = u["name"]["formatted"]
        .as_str()
        .or(u["displayName"].as_str())
        .unwrap_or(login);
    let email = u["emails"]
        .as_array()
        .and_then(|e| e.first())
        .and_then(|e| e["value"].as_str())
        .unwrap_or_default();
    json!({"type": "record", "kind": "user", "externalId": format!("idp:user/{login}"), "data": {"login": login, "name": name, "email": email}})
}

fn group_record(users: &HashMap<String, Value>, g: &Value) -> Value {
    let display = g["displayName"].as_str().unwrap_or_default();
    let ext = &g[EXT];
    let slug = ext["slug"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| display.to_lowercase().replace(' ', "-"));
    let members: Vec<Value> = g["members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["value"].as_str())
        .filter_map(|id| {
            users
                .get(id)
                .filter(|u| !inactive(u))
                .and_then(|u| u["userName"].as_str())
                .map(|s| json!(s))
        })
        .collect();
    let mut data = json!({"slug": slug, "displayName": display, "members": members});
    for k in ["parent", "githubTeam"] {
        if let Some(v) = ext[k].as_str() {
            data[k] = json!(v);
        }
    }
    json!({"type": "record", "kind": "group", "externalId": format!("idp:group/{slug}"), "data": data})
}

fn record(users: &HashMap<String, Value>, is_user: bool, v: &Value) -> Value {
    if is_user {
        user_record(v)
    } else {
        group_record(users, v)
    }
}

/// The messages that make the portal match `body` as the resource `id`. A record's ID holds the
/// login or slug, so a rename also deletes the record under the old name. Otherwise a group would
/// keep its old members there. A renamed login is sent again in every group that lists the user.
/// A deactivated user is deleted and leaves those groups, until the provider activates them again.
///
/// `users` is as before when this returns: `body` is in it only while the groups are read, which
/// saves a copy of every user for each write.
fn changes(
    users: &mut HashMap<String, Value>,
    groups: &HashMap<String, Value>,
    resource: &str,
    id: &str,
    body: &Value,
) -> Vec<Value> {
    let is_user = resource == "Users";
    let external = |v: &Value| record(users, is_user, v)["externalId"].clone();
    let store = if is_user { &*users } else { groups };
    let left = is_user && inactive(body);
    let was_left = is_user && store.get(id).is_some_and(inactive);
    let new = external(body);
    let old = store.get(id).map(external).filter(|old| *old != new);
    // Another resource can already have taken the old name.
    let taken = |name: &Value| {
        store
            .iter()
            .any(|(other, v)| other != id && !(is_user && inactive(v)) && external(v) == *name)
    };
    let vacated = old.clone().filter(|old| !taken(old));
    let leaves = left && !taken(&new);
    let before = is_user.then(|| users.insert(id.to_owned(), body.clone()));
    let current = record(users, is_user, body);
    let delete =
        |name: Value| json!({"type": "delete", "kind": current["kind"], "externalId": name});
    let mut messages: Vec<Value> = leaves.then(|| delete(new)).into_iter().collect();
    messages.extend(vacated.map(delete));
    if !left {
        messages.insert(0, current);
    }
    if is_user && (old.is_some() || left || was_left) {
        messages.extend(groups_of(users, groups, id));
    }
    if let Some(before) = before {
        put_back(users, id, before);
    }
    messages
}

/// Make `users` hold what it held for `id` before a change.
fn put_back(users: &mut HashMap<String, Value>, id: &str, before: Option<Value>) {
    match before {
        Some(user) => users.insert(id.to_owned(), user),
        None => users.remove(id),
    };
}

async fn send(app: &App, msgs: Vec<Value>) -> Result<(), Response> {
    push(&app.seikika, &app.connector, app.token.as_deref(), msgs)
        .await
        .map(|_| ())
        .map_err(|e| (StatusCode::BAD_GATEWAY, Json(json!({"schemas": ["urn:ietf:params:scim:api:messages:2.0:Error"], "detail": e}))).into_response())
}

async fn upsert(
    State(app): State<Arc<App>>,
    h: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
    Json(mut body): Json<Value>,
) -> Response {
    if !authorized(&app, &h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    body["id"] = json!(id);
    let store = match resource.as_str() {
        "Users" => &app.users,
        "Groups" => &app.groups,
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let _write = app.writes.lock().await;
    let messages = {
        let (Ok(mut users), Ok(groups)) = (app.users.lock(), app.groups.lock()) else {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        };
        changes(&mut users, &groups, &resource, &id, &body)
    };
    if let Err(r) = send(&app, messages).await {
        return r;
    }
    // Stored only once the portal has it, so that a retry after a failed push still knows the
    // name to delete.
    let Ok(mut map) = store.lock() else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    map.insert(id, body.clone());
    drop(map);
    (StatusCode::OK, Json(body)).into_response()
}

async fn create(
    State(app): State<Arc<App>>,
    h: HeaderMap,
    Path(resource): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let id = body["externalId"]
        .as_str()
        .or(body["userName"].as_str())
        .or(body["displayName"].as_str())
        .unwrap_or("x")
        .to_owned();
    let r = upsert(State(app), h, Path((resource, id)), Json(body)).await;
    if r.status() == StatusCode::OK {
        (StatusCode::CREATED, r.into_body()).into_response()
    } else {
        r
    }
}

/// SCIM PATCH (RFC 7644 §3.5.2) is not implemented. Its body is a list of operations, not a
/// resource, so storing it as one would push a group with no name or members and leave a removed
/// member in place. A 501 tells the IdP to send the full resource with PUT instead.
async fn patch(State(app): State<Arc<App>>, h: HeaderMap) -> Response {
    if !authorized(&app, &h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:Error"],
            "status": "501",
            "detail": "PATCH is not supported: replace the resource with PUT"
        })),
    )
        .into_response()
}

/// Delete a user or group. The delete reaches Seikika before the resource is forgotten here: if
/// the push fails the IdP gets an error and its retry finds the resource and pushes again, instead
/// of a 404 that would leave the deprovision undone.
async fn remove(
    State(app): State<Arc<App>>,
    h: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
) -> Response {
    if !authorized(&app, &h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let store = match resource.as_str() {
        "Users" => &app.users,
        "Groups" => &app.groups,
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let _write = app.writes.lock().await;
    let current = match store.lock() {
        Ok(map) => map.get(&id).cloned(),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let Some(current) = current else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let messages = {
        let (Ok(mut users), Ok(groups)) = (app.users.lock(), app.groups.lock()) else {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        };
        if resource == "Users" {
            // To the portal, a deleted user is one who was deactivated: gone, from groups too.
            let mut gone = current;
            gone["active"] = json!(false);
            changes(&mut users, &groups, "Users", &id, &gone)
        } else {
            vec![
                json!({"type": "delete", "kind": "group", "externalId": group_record(&users, &current)["externalId"]}),
            ]
        }
    };
    if let Err(r) = send(&app, messages).await {
        return r;
    }
    let Ok(mut map) = store.lock() else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    map.remove(&id);
    StatusCode::NO_CONTENT.into_response()
}

async fn fetch(
    State(app): State<Arc<App>>,
    Path((resource, id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    if !authorized(&app, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let found = match resource.as_str() {
        "Users" => match app.users.lock() {
            Ok(users) => users.get(&id).cloned(),
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        "Groups" => match app.groups.lock() {
            Ok(groups) => groups.get(&id).cloned(),
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        _ => None,
    };
    found.map_or(StatusCode::NOT_FOUND.into_response(), |v| {
        Json(v).into_response()
    })
}

struct Registrar {
    connector: String,
}

impl Source for Registrar {
    fn name(&self) -> &str {
        &self.connector
    }
    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }
    fn capabilities(&self) -> Value {
        json!({"max_concurrency": 1})
    }
    async fn handle(&mut self, _cmd: &Value, _out: &mut Out) -> Result<(), String> {
        Err("SCIM is push-only: the identity provider sends changes; nothing to refresh".into())
    }
}

fn inbound_token(
    bound: std::net::SocketAddr,
    token: Option<String>,
    local_demo: bool,
) -> Result<Option<String>, &'static str> {
    match token {
        Some(token) if !token.trim().is_empty() && token.trim() == token => Ok(Some(token)),
        None if local_demo && bound.ip().is_loopback() => Ok(None),
        _ => Err(
            "set SEIKIKA_SCIM_TOKEN; a loopback-only demo can use --allow-unauthenticated-loopback",
        ),
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let Some(seikika) = arg("--seikika") else {
        eprintln!("usage: seikika-connector-scim --seikika URL --listen ADDR [--connector idp]");
        std::process::exit(2);
    };
    let listen = arg("--listen").unwrap_or_else(|| "127.0.0.1:9100".into());
    let connector = arg("--connector").unwrap_or_else(|| "idp".into());
    let listener = tokio::net::TcpListener::bind(&listen)
        .await
        .expect("listen");
    let token = inbound_token(
        listener.local_addr().expect("bound address"),
        std::env::var("SEIKIKA_SCIM_TOKEN").ok(),
        args.iter().any(|a| a == "--allow-unauthenticated-loopback"),
    );
    let scim_token = token.unwrap_or_else(|error| {
        eprintln!("error: {error}");
        std::process::exit(2)
    });
    let app = Arc::new(App {
        seikika: seikika.clone(),
        connector: connector.clone(),
        token: std::env::var("SEIKIKA_CONNECTOR_TOKEN").ok(),
        scim_token,
        users: Mutex::new(HashMap::new()),
        groups: Mutex::new(HashMap::new()),
        writes: tokio::sync::Mutex::new(()),
    });
    let token = app.token.clone();
    tokio::spawn(async move {
        if let Err(e) = run_remote(Registrar { connector }, &seikika, token.as_deref()).await {
            eprintln!("seikika-connector-scim: control channel: {e}");
        }
    });
    let router = Router::new()
        .route("/scim/v2/{resource}", axum::routing::post(create))
        .route(
            "/scim/v2/{resource}/{id}",
            get(fetch).put(upsert).patch(patch).delete(remove),
        )
        .with_state(app);
    eprintln!("seikika-connector-scim: SCIM on http://{listen}/scim/v2");
    axum::serve(listener, router).await.expect("serve");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_explicit_loopback_demo_can_omit_provisioning_credentials() {
        let local = "[::1]:9100".parse().unwrap();
        let shared = "0.0.0.0:9100".parse().unwrap();
        assert!(inbound_token(local, None, true).unwrap().is_none());
        assert!(inbound_token(local, None, false).is_err());
        assert!(inbound_token(shared, None, true).is_err());
        assert!(inbound_token(shared, Some(" ".into()), false).is_err());
        assert!(
            inbound_token(shared, Some("test-token".into()), false)
                .unwrap()
                .is_some()
        );
    }

    fn app(scim_token: Option<&str>) -> App {
        App {
            seikika: String::new(),
            connector: "idp".into(),
            token: None,
            scim_token: scim_token.map(str::to_owned),
            users: Mutex::new(HashMap::new()),
            groups: Mutex::new(HashMap::new()),
            writes: tokio::sync::Mutex::new(()),
        }
    }

    #[test]
    fn only_the_configured_bearer_token_is_authorized() {
        let mut h = HeaderMap::new();
        assert!(authorized(&app(None), &h));
        assert!(!authorized(&app(Some("s3")), &h));
        h.insert("authorization", "Bearer s3".parse().unwrap());
        assert!(authorized(&app(Some("s3")), &h));
        h.insert("authorization", "Bearer other".parse().unwrap());
        assert!(!authorized(&app(Some("s3")), &h));
    }

    #[test]
    fn user_records_fall_back_from_formatted_name_to_display_name_to_login() {
        let r = user_record(&json!({"userName": "ada", "emails": [{"value": "ada@example.com"}]}));
        assert_eq!(r["externalId"], "idp:user/ada");
        assert_eq!(
            r["data"],
            json!({"login": "ada", "name": "ada", "email": "ada@example.com"})
        );
        let r = user_record(&json!({"userName": "ada", "displayName": "Ada L"}));
        assert_eq!(r["data"]["name"], "Ada L");
    }

    #[tokio::test]
    async fn reads_require_the_configured_bearer_token() {
        let app = Arc::new(app(Some("test-token")));
        app.users
            .lock()
            .unwrap()
            .insert("u1".into(), json!({"userName": "ada"}));
        let path = || Path(("Users".into(), "u1".into()));
        let mut headers = HeaderMap::new();
        let unauthenticated = fetch(State(app.clone()), path(), headers.clone()).await;
        assert_eq!(unauthenticated.status(), StatusCode::UNAUTHORIZED);

        headers.insert("authorization", "Bearer test-token".parse().unwrap());
        let authenticated = fetch(State(app), path(), headers).await;
        assert_eq!(authenticated.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn poisoned_user_state_returns_server_errors_without_mutating_groups() {
        let app = Arc::new(app(None));
        app.groups
            .lock()
            .unwrap()
            .insert("g0".into(), json!({"displayName": "Existing"}));
        let poison = app.clone();
        let _ = std::thread::spawn(move || {
            let _guard = poison.users.lock().unwrap();
            panic!("poison user state");
        })
        .join();
        let headers = HeaderMap::new();
        let user = fetch(
            State(app.clone()),
            Path(("Users".into(), "u1".into())),
            headers.clone(),
        )
        .await;
        assert_eq!(user.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let group = upsert(
            State(app.clone()),
            headers,
            Path(("Groups".into(), "g1".into())),
            Json(json!({"displayName": "Team"})),
        )
        .await;
        assert_eq!(group.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let deleted = remove(
            State(app.clone()),
            HeaderMap::new(),
            Path(("Groups".into(), "g0".into())),
        )
        .await;
        assert_eq!(deleted.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let groups = app.groups.lock().unwrap();
        assert_eq!(groups.len(), 1);
        assert!(groups.contains_key("g0"));
    }

    #[tokio::test]
    async fn poisoned_group_state_returns_server_error() {
        let app = Arc::new(app(None));
        let poison = app.clone();
        let _ = std::thread::spawn(move || {
            let _guard = poison.groups.lock().unwrap();
            panic!("poison group state");
        })
        .join();
        let response = fetch(
            State(app),
            Path(("Groups".into(), "g1".into())),
            HeaderMap::new(),
        )
        .await;
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    /// A Seikika that refuses the first `/v1/ingest` push and accepts the rest, recording each.
    async fn flaky_seikika() -> (String, Arc<Mutex<Vec<Value>>>) {
        let pushes = Arc::new(Mutex::new(Vec::<Value>::new()));
        let seen = pushes.clone();
        let router = Router::new().route(
            "/v1/ingest",
            axum::routing::post(move |Json(body): Json<Value>| {
                let seen = seen.clone();
                async move {
                    let mut seen = seen.lock().unwrap();
                    seen.push(body);
                    if seen.len() == 1 {
                        (StatusCode::SERVICE_UNAVAILABLE, Json(json!({})))
                    } else {
                        (StatusCode::OK, Json(json!({"accepted": 1})))
                    }
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        (url, pushes)
    }

    #[tokio::test]
    async fn a_delete_whose_push_fails_is_kept_so_the_retry_pushes_it() {
        for (resource, id, resp, kind, external) in [
            (
                "Users",
                "u1",
                json!({"userName": "ada"}),
                "user",
                "idp:user/ada",
            ),
            (
                "Groups",
                "g1",
                json!({"displayName": "Core"}),
                "group",
                "idp:group/core",
            ),
        ] {
            let (url, pushes) = flaky_seikika().await;
            let mut a = app(None);
            a.seikika = url;
            let app = Arc::new(a);
            let store = if resource == "Users" {
                &app.users
            } else {
                &app.groups
            };
            store.lock().unwrap().insert(id.into(), resp);
            let path = || Path((resource.to_owned(), id.to_owned()));

            let first = remove(State(app.clone()), HeaderMap::new(), path()).await;
            assert_eq!(first.status(), StatusCode::BAD_GATEWAY, "{resource}");
            assert!(store.lock().unwrap().contains_key(id), "{resource} kept");

            let retry = remove(State(app.clone()), HeaderMap::new(), path()).await;
            assert_eq!(retry.status(), StatusCode::NO_CONTENT, "{resource}");
            assert!(
                !store.lock().unwrap().contains_key(id),
                "{resource} forgotten"
            );

            let pushes = pushes.lock().unwrap();
            assert_eq!(pushes.len(), 2, "{resource}");
            for p in pushes.iter() {
                assert_eq!(
                    p,
                    &json!([{"type": "delete", "kind": kind, "externalId": external}])
                );
            }
        }
    }

    #[tokio::test]
    async fn deleting_an_unknown_resource_is_not_found_and_pushes_nothing() {
        let app = Arc::new(app(None));
        for resource in ["Users", "Groups", "Widgets"] {
            let r = remove(
                State(app.clone()),
                HeaderMap::new(),
                Path((resource.into(), "missing".into())),
            )
            .await;
            assert_eq!(r.status(), StatusCode::NOT_FOUND, "{resource}");
        }
    }

    #[tokio::test]
    async fn patch_is_refused_without_touching_state_or_pushing() {
        let (url, pushes) = flaky_seikika().await;
        let mut a = app(Some("t"));
        a.seikika = url;
        let app = Arc::new(a);
        let group = json!({"displayName": "Core", "members": [{"value": "u1"}]});
        app.groups
            .lock()
            .unwrap()
            .insert("g1".into(), group.clone());
        let mut headers = HeaderMap::new();
        headers.insert("authorization", "Bearer x".parse().unwrap());
        let denied = patch(State(app.clone()), headers.clone()).await;
        assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
        headers.insert("authorization", "Bearer t".parse().unwrap());
        let refused = patch(State(app.clone()), headers).await;
        assert_eq!(refused.status(), StatusCode::NOT_IMPLEMENTED);
        assert_eq!(app.groups.lock().unwrap().get("g1"), Some(&group));
        assert!(pushes.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn unauthorized_writes_and_deletes_change_nothing() {
        let app = Arc::new(app(Some("t")));
        let group = json!({"displayName": "Core", "members": [{"value": "u1"}]});
        app.groups
            .lock()
            .unwrap()
            .insert("g1".into(), group.clone());
        let mut headers = HeaderMap::new();
        headers.insert("authorization", "Bearer x".parse().unwrap());
        let put = upsert(
            State(app.clone()),
            headers.clone(),
            Path(("Groups".into(), "g1".into())),
            Json(json!({"displayName": "Core", "members": []})),
        )
        .await;
        assert_eq!(put.status(), StatusCode::UNAUTHORIZED);
        let delete = remove(
            State(app.clone()),
            headers,
            Path(("Groups".into(), "g1".into())),
        )
        .await;
        assert_eq!(delete.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(app.groups.lock().unwrap().get("g1"), Some(&group));
    }

    #[tokio::test]
    async fn a_put_that_drops_a_member_pushes_the_group_without_them_and_retries() {
        let (url, pushes) = flaky_seikika().await;
        let mut a = app(None);
        a.seikika = url;
        let app = Arc::new(a);
        {
            let mut users = app.users.lock().unwrap();
            users.insert("u1".into(), json!({"userName": "ada"}));
            users.insert("u2".into(), json!({"userName": "bob"}));
        }
        app.groups.lock().unwrap().insert(
            "g1".into(),
            json!({"displayName": "Core", "members": [{"value": "u1"}, {"value": "u2"}]}),
        );
        let put = || {
            upsert(
                State(app.clone()),
                HeaderMap::new(),
                Path(("Groups".into(), "g1".into())),
                Json(json!({"displayName": "Core", "members": [{"value": "u1"}]})),
            )
        };
        assert_eq!(put().await.status(), StatusCode::BAD_GATEWAY);
        assert_eq!(put().await.status(), StatusCode::OK);
        let pushes = pushes.lock().unwrap();
        assert_eq!(pushes.len(), 2);
        for p in pushes.iter() {
            assert_eq!(p[0]["externalId"], "idp:group/core");
            assert_eq!(p[0]["data"]["members"], json!(["ada"]));
        }
    }

    #[test]
    fn group_records_resolve_members_to_logins_and_read_the_extension() {
        let a = app(None);
        a.users
            .lock()
            .unwrap()
            .insert("u1".into(), json!({"userName": "ada"}));
        let g = json!({
            "displayName": "Platform Team",
            "members": [{"value": "u1"}, {"value": "gone"}],
            EXT: {"parent": "eng", "githubTeam": "acme/platform"}
        });
        let r = group_record(&a.users.lock().unwrap(), &g);
        assert_eq!(r["externalId"], "idp:group/platform-team");
        assert_eq!(r["data"]["members"], json!(["ada"]));
        assert_eq!(r["data"]["parent"], "eng");
        assert_eq!(r["data"]["githubTeam"], "acme/platform");
        let r = group_record(
            &a.users.lock().unwrap(),
            &json!({"displayName": "X", EXT: {"slug": "core"}}),
        );
        assert_eq!(r["externalId"], "idp:group/core");
    }

    #[tokio::test]
    async fn a_rename_deletes_the_old_record_even_after_a_failed_push() {
        let (url, pushes) = flaky_seikika().await;
        let mut a = app(None);
        a.seikika = url;
        let app = Arc::new(a);
        app.users
            .lock()
            .unwrap()
            .insert("u1".into(), json!({"userName": "ada"}));
        app.groups.lock().unwrap().insert(
            "g1".into(),
            json!({"displayName": "Core", "members": [{"value": "u1"}]}),
        );
        let put = |resource: &str, id: &str, body: Value| {
            let path = Path((resource.to_owned(), id.to_owned()));
            upsert(State(app.clone()), HeaderMap::new(), path, Json(body))
        };

        let failed = put("Groups", "g1", json!({"displayName": "Base"})).await;
        assert_eq!(failed.status(), StatusCode::BAD_GATEWAY);
        let base = json!({"displayName": "Base", "members": [{"value": "u1"}]});
        assert_eq!(put("Groups", "g1", base).await.status(), StatusCode::OK);
        let renamed = put("Users", "u1", json!({"userName": "ada.l"})).await;
        assert_eq!(renamed.status(), StatusCode::OK);

        let pushes = pushes.lock().unwrap();
        let sent = |i: usize| {
            pushes[i]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| {
                    let field = |k: &str| m[k].as_str().unwrap().to_owned();
                    let members = m["data"]["members"].clone();
                    (field("type"), field("externalId"), members)
                })
                .collect::<Vec<_>>()
        };
        let message = |t: &str, id: &str, members: Value| (t.to_owned(), id.to_owned(), members);
        assert_eq!(
            sent(1),
            [
                message("record", "idp:group/base", json!(["ada"])),
                message("delete", "idp:group/core", Value::Null),
            ]
        );
        assert_eq!(
            sent(2),
            [
                message("record", "idp:user/ada.l", Value::Null),
                message("delete", "idp:user/ada", Value::Null),
                message("record", "idp:group/base", json!(["ada.l"])),
            ]
        );
    }

    #[test]
    fn a_user_who_leaves_is_gone_from_the_portal_and_from_every_group() {
        let user = |active: Value| json!({"userName": "ada", "active": active});
        let mut users = HashMap::from([
            ("u1".to_owned(), user(json!(true))),
            ("u2".to_owned(), json!({"userName": "bob"})),
        ]);
        let core = json!({"displayName": "Core", "members": [{"value": "u1"}, {"value": "u2"}]});
        let groups = HashMap::from([("g1".to_owned(), core)]);
        for left in [json!(false), json!("False")] {
            let messages = changes(&mut users, &groups, "Users", "u1", &user(left));
            assert_eq!(messages.len(), 2);
            assert_eq!(messages[0]["type"], "delete");
            assert_eq!(messages[0]["externalId"], "idp:user/ada");
            assert_eq!(messages[1]["data"]["members"], json!(["bob"]));
        }
        // A later change to the group does not bring them back, and activating them does.
        users.insert("u1".into(), user(json!(false)));
        let group = changes(&mut users, &groups, "Groups", "g1", &groups["g1"]);
        assert_eq!(group[0]["data"]["members"], json!(["bob"]));
        let back = changes(&mut users, &groups, "Users", "u1", &user(json!(true)));
        assert_eq!(back[0]["type"], "record");
        assert_eq!(back[1]["data"]["members"], json!(["ada", "bob"]));
    }

    #[tokio::test]
    async fn deleting_a_user_takes_them_out_of_their_groups() {
        let (url, pushes) = flaky_seikika().await;
        let mut a = app(None);
        a.seikika = url;
        let app = Arc::new(a);
        let ada = json!({"userName": "ada"});
        app.users.lock().unwrap().insert("u1".into(), ada);
        app.groups.lock().unwrap().insert(
            "g1".into(),
            json!({"displayName": "Core", "members": [{"value": "u1"}]}),
        );
        let path = || Path(("Users".to_owned(), "u1".to_owned()));
        for status in [StatusCode::BAD_GATEWAY, StatusCode::NO_CONTENT] {
            let answer = remove(State(app.clone()), HeaderMap::new(), path()).await;
            assert_eq!(answer.status(), status);
        }
        let last = pushes.lock().unwrap().pop().unwrap();
        assert_eq!(last[0]["externalId"], "idp:user/ada");
        assert_eq!(last[1]["externalId"], "idp:group/core");
        assert_eq!(last[1]["data"]["members"], json!([]));
    }

    #[test]
    fn a_change_is_not_stored_before_the_portal_has_it() {
        let ada = json!({"userName": "ada"});
        let mut users = HashMap::from([("u1".to_owned(), ada.clone())]);
        let core = json!({"displayName": "Core", "members": [{"value": "u1"}]});
        let groups = HashMap::from([("g1".to_owned(), core)]);
        for id in ["u1", "u2"] {
            let body = json!({"userName": "ada.l"});
            let messages = changes(&mut users, &groups, "Users", id, &body);
            assert_eq!(messages[0]["externalId"], "idp:user/ada.l");
            assert_eq!(users, HashMap::from([("u1".to_owned(), ada.clone())]));
        }
    }

    #[test]
    fn a_name_that_another_group_has_taken_is_not_deleted() {
        let mut users = HashMap::new();
        let groups = HashMap::from([
            ("g1".to_owned(), json!({"displayName": "Core"})),
            ("g2".to_owned(), json!({"displayName": "Core"})),
        ]);
        let body = json!({"displayName": "Base"});
        let messages = changes(&mut users, &groups, "Groups", "g1", &body);
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["externalId"], "idp:group/base");
    }
}
