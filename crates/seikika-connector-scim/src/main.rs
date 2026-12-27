//! The SCIM connector (remote): an identity provider provisions users and groups into it with
//! SCIM 2.0 (RFC 7644), and it stores each change at the portal as connector records, so a removed
//! member loses access within seconds (the revocation fast path, §9).
//!
//! Usage: `seikika-connector-scim --seikika URL --listen ADDR [--connector idp]`
//! Env: `SEIKIKA_SCIM_TOKEN` (bearer token the IdP sends), `SEIKIKA_CONNECTOR_TOKEN` (for Seikika).
//!
//! Records (shapes match examples/reference-portal/fixtures/idp.ndjson):
//! - `user` `idp:user/<userName>`: login, name, email, externalId?, title?, department?
//! - `group` `idp:group/<slug>`: slug, displayName, externalId?, parent?, githubTeam?, members
//!   (logins), memberGroups? (slugs); slug/parent/githubTeam come from the
//!   `urn:ietf:params:scim:schemas:extension:seikika:2.0:Group` extension, defaulting the slug to
//!   the lower-cased display name.
//!
//! A deactivated user has no record and is in no group. What the provider sent is kept at the portal
//! too ([`directory`]), so a restart loses nothing. SCIM is push-only, so the connector registers
//! without refresh or resync capabilities.

mod directory;
mod scim;

use axum::Router;
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use directory::{Directory, Entry, Failure, Keeper};
use scim::{Filter, Kind, Refusal, Resource};
use seikika_connect::portal::{Portal, PortalError};
use seikika_connect::sdk::{Out, Source, run_remote};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::{Mutex, watch};

/// A group of 100,000 members sent as a whole takes about 10 MB.
const MAX_BODY: usize = 32 << 20;
/// How many resources a page holds at most, and when the provider names no number.
const MAX_PAGE: usize = 1000;
const PAGE: usize = 100;
/// How long a request waits for the ones before it.
const TURN: Duration = Duration::from_secs(25);
/// How long the connector waits before it asks a portal again that did not answer.
const START_AGAIN: Duration = Duration::from_secs(2);

struct App {
    scim_token: Option<String>,
    keeper: Mutex<Keeper>,
    /// Whether the directory was read from the portal.
    ready: watch::Sender<bool>,
}

/// An answer that is not a resource: the status, `scimType` and what to do about it.
struct Problem(StatusCode, Option<&'static str>, String);

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let Problem(status, kind, detail) = self;
        let mut body = json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:Error"],
            "status": status.as_u16().to_string(),
            "detail": detail,
        });
        if let Some(kind) = kind {
            body["scimType"] = json!(kind);
        }
        let mut answer = scim_json(status, &body);
        if status == StatusCode::SERVICE_UNAVAILABLE {
            let soon = header::HeaderValue::from_static("30");
            answer.headers_mut().insert(header::RETRY_AFTER, soon);
        }
        answer
    }
}

impl From<Refusal> for Problem {
    fn from(Refusal(kind, why): Refusal) -> Self {
        Problem(StatusCode::BAD_REQUEST, Some(kind), why)
    }
}

impl From<Failure> for Problem {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Refused(refusal) => refusal.into(),
            Failure::Missing => missing(),
            Failure::Taken(name) => Problem(
                StatusCode::CONFLICT,
                Some("uniqueness"),
                format!("another resource is already called `{name}`"),
            ),
            Failure::Unstored(why) => unavailable(&why),
        }
    }
}

fn missing() -> Problem {
    Problem(StatusCode::NOT_FOUND, None, "no such resource".into())
}

fn not_supported(method: &Method) -> Problem {
    let what = format!("{method} is not supported here");
    Problem(StatusCode::METHOD_NOT_ALLOWED, None, what)
}

/// The portal's own words stay in the log: the provider shows what it gets to its administrators.
fn unavailable(why: &str) -> Problem {
    eprintln!("seikika-connector-scim: the portal did not store a change: {why}");
    let what = "the portal cannot store this now: send it again";
    Problem(StatusCode::SERVICE_UNAVAILABLE, None, what.into())
}

fn scim_json(status: StatusCode, body: &Value) -> Response {
    let kind = [(header::CONTENT_TYPE, "application/scim+json")];
    (status, kind, body.to_string()).into_response()
}

fn authorized(token: Option<&str>, h: &HeaderMap) -> bool {
    let Some(token) = token else {
        return true;
    };
    let presented = h.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok());
    let presented = presented.and_then(|v| v.split_once(' '));
    presented.is_some_and(|(scheme, presented)| {
        // Digests take the same time to compare wherever they differ, as far as a caller can use.
        scheme.eq_ignore_ascii_case("bearer")
            && Sha256::digest(presented.trim()) == Sha256::digest(token)
    })
}

fn now() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    seikika_connect::hub::rfc3339(now.unwrap_or_default().as_secs())
}

/// A new id. It starts with the time, so new resources come last in a list and do not move the
/// pages a provider is reading.
fn new_id() -> std::io::Result<String> {
    use std::io::Read;
    let mut random = [0u8; 10];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let millis = now.unwrap_or_default().as_millis() as u64 & 0xffff_ffff_ffff;
    let (a, b) = random.split_at(2);
    let a = u16::from_be_bytes([a[0], a[1]]) & 0x0fff | 0x7000;
    let b = u64::from_be_bytes(b.try_into().expect("8 bytes")) & (u64::MAX >> 2) | 1 << 63;
    Ok(format!(
        "{:08x}-{:04x}-{a:04x}-{:04x}-{:012x}",
        millis >> 16,
        millis & 0xffff,
        b >> 48,
        b & 0xffff_ffff_ffff
    ))
}

/// Where the provider reaches this connector, for the addresses in an answer.
fn base(h: &HeaderMap) -> String {
    let text = |name: &str| h.get(name).and_then(|v| v.to_str().ok());
    let scheme = text("x-forwarded-proto").unwrap_or("http");
    let host = text("x-forwarded-host")
        .or(text("host"))
        .unwrap_or("localhost");
    format!("{scheme}://{host}/scim/v2")
}

/// Which attributes a request wants, from `attributes` and `excludedAttributes`.
struct Wanted {
    only: Option<Vec<String>>,
    without: Vec<String>,
}

/// The parts of `name` that `all` lists, as `name.part` or `urn:ext:part`.
fn parts_of(all: &[String], name: &str) -> Vec<String> {
    let part = |listed: &String| {
        let rest = listed.strip_prefix(name)?;
        rest.strip_prefix(['.', ':']).map(str::to_owned)
    };
    all.iter().filter_map(part).collect()
}

/// Keeps the parts of an object, or of each object in a list, that `keep` accepts.
fn prune(value: &mut Value, keep: &impl Fn(&str) -> bool) {
    match value {
        Value::Object(all) => all.retain(|name, _| keep(&name.to_ascii_lowercase())),
        Value::Array(all) => all.iter_mut().for_each(|one| prune(one, keep)),
        _ => {}
    }
}

impl Wanted {
    fn of(kind: Kind, query: &HashMap<String, String>) -> Wanted {
        let core = format!("{}:", kind.schema()).to_ascii_lowercase();
        let list = |name: &str| {
            query.get(name).map(|all| {
                let names = all.split(',').map(|n| n.trim().to_ascii_lowercase());
                let names = names.map(|n| n.strip_prefix(&core).map_or(n.clone(), str::to_owned));
                names.filter(|n| !n.is_empty()).collect::<Vec<_>>()
            })
        };
        Wanted {
            only: list("attributes"),
            without: list("excludedAttributes").unwrap_or_default(),
        }
    }

    /// What of the attribute the request wants. The value is made only if it wants any.
    fn take(&self, name: &str, value: impl FnOnce() -> Value) -> Option<Value> {
        let name = name.to_ascii_lowercase();
        let named = |all: &[String]| all.contains(&name);
        let only = self.only.as_deref().filter(|only| !named(only));
        let only = only.map(|only| parts_of(only, &name));
        if named(&self.without) || only.as_ref().is_some_and(Vec::is_empty) {
            return None;
        }
        let without = parts_of(&self.without, &name);
        let mut value = value();
        prune(&mut value, &|part| {
            let within = |all: &[String]| all.iter().any(|p| p == part);
            only.as_deref().is_none_or(within) && !within(&without)
        });
        (value != json!({})).then_some(value)
    }
}

/// The resource as the provider reads it.
fn shown(
    all: &Directory,
    kind: Kind,
    id: &str,
    entry: &Entry,
    wanted: &Wanted,
    base: &str,
) -> Value {
    let mut schemas = vec![kind.schema()];
    let mut out = serde_json::Map::new();
    out.insert("id".into(), json!(id));
    let mut show = |name: &str, value: &dyn Fn() -> Value| {
        if let Some(value) = wanted.take(name, value) {
            out.insert(name.to_owned(), value);
            if name == kind.extension() {
                schemas.push(kind.extension());
            }
        }
    };
    for (name, value) in &entry.resource.attributes {
        show(name, &|| value.clone());
    }
    if kind == Kind::User {
        show("active", &|| json!(entry.resource.active()));
    } else {
        let member = |id: &String| {
            let kind = if all.is_group(id) {
                Kind::Group
            } else {
                Kind::User
            };
            json!({"value": id, "type": kind.name(), "$ref": format!("{base}/{}/{id}", kind.endpoint())})
        };
        // Someone who was deleted cannot come back under the same id, so they are no member either.
        let gone = |id: &&String| all.is_gone(Kind::User, id) || all.is_gone(Kind::Group, id);
        let members = entry.resource.members.iter().filter(|id| !gone(id));
        let members = || members.clone().map(member).collect();
        show("members", &members);
    }
    show("meta", &|| {
        json!({
            "resourceType": kind.name(),
            "created": entry.created,
            "lastModified": entry.modified,
            "location": format!("{base}/{}/{id}", kind.endpoint()),
        })
    });
    out.insert("schemas".into(), json!(schemas));
    Value::Object(out)
}

fn list(total: usize, start: usize, resources: Vec<Value>) -> Response {
    let body = json!({
        "schemas": ["urn:ietf:params:scim:api:messages:2.0:ListResponse"],
        "totalResults": total,
        "startIndex": start,
        "itemsPerPage": resources.len(),
        "Resources": resources,
    });
    scim_json(StatusCode::OK, &body)
}

fn find(
    all: &Directory,
    kind: Kind,
    query: &HashMap<String, String>,
    base: &str,
) -> Result<Response, Problem> {
    let number = |name: &str| {
        let text = query.get(name)?;
        Some(
            text.parse::<i64>()
                .map_err(|_| Refusal("invalidValue", format!("`{name}` must be a number"))),
        )
    };
    let start = number("startIndex").transpose()?.unwrap_or(1).max(1) as usize;
    let count = number("count")
        .transpose()?
        .map_or(PAGE, |n| n.max(0) as usize)
        .min(MAX_PAGE);
    let filter = query.get("filter").filter(|f| !f.trim().is_empty());
    let filter = filter.map(|f| Filter::parse(kind, f)).transpose()?;
    let wanted = Wanted::of(kind, query);
    let show = |(id, entry): (&str, &Entry)| shown(all, kind, id, entry, &wanted, base);
    // Every provider looks up each person by login, so that one does not read them all.
    let login = filter.as_ref().filter(|_| kind == Kind::User);
    if let Some(login) = login.and_then(|f| f.exactly("userName")) {
        let found = all
            .user_named(login)
            .and_then(|id| Some((id, all.get(kind, id)?)));
        let found =
            found.filter(|(id, e)| filter.as_ref().is_none_or(|f| f.finds(id, &e.resource)));
        let resources = found.into_iter().skip(start - 1).take(count).map(show);
        return Ok(list(found.iter().len(), start, resources.collect()));
    }
    let hits = || {
        let hit = |(id, entry): &(&str, &Entry)| {
            filter.as_ref().is_none_or(|f| f.finds(id, &entry.resource))
        };
        all.all(kind).filter(hit)
    };
    let page = hits().skip(start - 1).take(count).map(show).collect();
    Ok(list(hits().count(), start, page))
}

/// The query that the body of a `/.search` request writes as JSON.
fn searched(body: &Value) -> HashMap<String, String> {
    let text = |value: &Value| match value {
        Value::String(text) => text.clone(),
        Value::Array(all) => all
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(","),
        other => other.to_string(),
    };
    let all = body.as_object().into_iter().flatten();
    all.map(|(name, value)| (name.clone(), text(value)))
        .collect()
}

fn resource_types(base: &str) -> Vec<Value> {
    let of = |kind: Kind| {
        json!({
            "schemas": ["urn:ietf:params:scim:schemas:core:2.0:ResourceType"],
            "id": kind.name(),
            "name": kind.name(),
            "endpoint": format!("/{}", kind.endpoint()),
            "schema": kind.schema(),
            "schemaExtensions": [{"schema": kind.extension(), "required": false}],
            "meta": {
                "resourceType": "ResourceType",
                "location": format!("{base}/ResourceTypes/{}", kind.name()),
            },
        })
    };
    vec![of(Kind::User), of(Kind::Group)]
}

fn provider_config(base: &str) -> Value {
    json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:ServiceProviderConfig"],
        "documentationUri": "https://seikika.com/connectors/scim/",
        "patch": {"supported": true},
        "bulk": {"supported": false, "maxOperations": 0, "maxPayloadSize": 0},
        "filter": {"supported": true, "maxResults": MAX_PAGE},
        "changePassword": {"supported": false},
        "sort": {"supported": false},
        "etag": {"supported": false},
        "authenticationSchemes": [{
            "type": "oauthbearertoken",
            "name": "Bearer token",
            "description": "The token in SEIKIKA_SCIM_TOKEN",
            "primary": true,
        }],
        "meta": {"resourceType": "ServiceProviderConfig", "location": format!("{base}/ServiceProviderConfig")},
    })
}

/// What describes this endpoint rather than a person or a group.
fn described(path: &str, base: &str) -> Option<Result<Response, Problem>> {
    let (what, one) = path
        .split_once('/')
        .map_or((path, None), |(w, o)| (w, Some(o)));
    let all = match what {
        "ServiceProviderConfig" if one.is_none() => {
            return Some(Ok(scim_json(StatusCode::OK, &provider_config(base))));
        }
        "ResourceTypes" => resource_types(base),
        "Schemas" => {
            let mut all = scim::schemas();
            for schema in &mut all {
                let id = schema["id"].as_str().unwrap_or_default().to_owned();
                schema["meta"]["location"] = json!(format!("{base}/Schemas/{id}"));
            }
            all
        }
        _ => return None,
    };
    let Some(one) = one else {
        return Some(Ok(list(all.len(), 1, all)));
    };
    let found = all.iter().find(|d| {
        d["id"]
            .as_str()
            .is_some_and(|id| id.eq_ignore_ascii_case(one))
    });
    Some(
        found
            .map(|d| scim_json(StatusCode::OK, d))
            .ok_or_else(missing),
    )
}

/// Everything under `/scim/v2/`.
async fn handle(
    State(app): State<Arc<App>>,
    Path(path): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    request: Request,
) -> Response {
    let (head, body) = request.into_parts();
    let (method, headers) = (head.method, head.headers);
    // Before the body is read, so that a stranger cannot fill the memory.
    if !authorized(app.scim_token.as_deref(), &headers) {
        let what = "send the token in SEIKIKA_SCIM_TOKEN as a bearer token";
        return Problem(StatusCode::UNAUTHORIZED, None, what.into()).into_response();
    }
    let Ok(body) = axum::body::to_bytes(body, MAX_BODY).await else {
        let what = format!("the body did not arrive, or is over {MAX_BODY} bytes");
        return Problem(StatusCode::PAYLOAD_TOO_LARGE, None, what).into_response();
    };
    // Finish what was begun also when the provider stops waiting: half a change is no change.
    let request = method.clone();
    let task =
        tokio::spawn(async move { answer(&app, &request, &path, &query, &headers, &body).await });
    match task.await {
        Ok(Ok(response)) => response,
        Ok(Err(problem)) => {
            if method != Method::GET {
                eprintln!(
                    "seikika-connector-scim: {method} refused, {}: {}",
                    problem.0, problem.2
                );
            }
            problem.into_response()
        }
        Err(error) => {
            eprintln!("seikika-connector-scim: a request failed: {error}");
            let what = "the connector failed: look at its log";
            Problem(StatusCode::INTERNAL_SERVER_ERROR, None, what.into()).into_response()
        }
    }
}

/// A request about users or groups.
struct Asked<'a> {
    method: &'a Method,
    kind: Kind,
    id: Option<&'a str>,
    query: &'a HashMap<String, String>,
    base: &'a str,
    body: &'a [u8],
}

async fn answer(
    app: &App,
    method: &Method,
    path: &str,
    query: &HashMap<String, String>,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<Response, Problem> {
    let base = &base(headers);
    let path = path.trim_end_matches('/');
    if let Some(answer) = described(path, base) {
        return match *method {
            Method::GET => answer,
            _ => Err(not_supported(method)),
        };
    }
    let (endpoint, id) = path
        .split_once('/')
        .map_or((path, None), |(e, id)| (e, Some(id)));
    let kind = Kind::of(endpoint).ok_or_else(missing)?;
    // Right after a start this takes a moment, and not every provider asks again by itself.
    let mut ready = app.ready.subscribe();
    let ready = async { ready.wait_for(|ready| *ready).await.is_ok() };
    if tokio::time::timeout(TURN, ready).await != Ok(true) {
        return Err(unavailable("it has not given the directory yet"));
    }
    let keeper = tokio::time::timeout(TURN, app.keeper.lock()).await;
    let mut keeper = keeper.map_err(|_| unavailable("other changes take too long"))?;
    let asked = Asked {
        method,
        kind,
        id,
        query,
        base,
        body,
    };
    if *method == Method::GET || (method, id) == (&Method::POST, Some(".search")) {
        let read = keeper.refresh().await;
        read.map_err(|e| unavailable(&e.to_string()))?;
        return asked.read(keeper.directory());
    }
    asked.change(&mut keeper).await
}

impl Asked<'_> {
    fn json(&self) -> Result<Value, Refusal> {
        serde_json::from_slice(self.body)
            .map_err(|e| Refusal("invalidSyntax", format!("the body is not JSON: {e}")))
    }

    fn shown(&self, all: &Directory, id: &str, entry: &Entry) -> Value {
        let wanted = Wanted::of(self.kind, self.query);
        shown(all, self.kind, id, entry, &wanted, self.base)
    }

    fn read(&self, all: &Directory) -> Result<Response, Problem> {
        match self.id {
            None => find(all, self.kind, self.query, self.base),
            Some(".search") => find(all, self.kind, &searched(&self.json()?), self.base),
            Some(id) => {
                let entry = all.get(self.kind, id).ok_or_else(missing)?;
                Ok(scim_json(StatusCode::OK, &self.shown(all, id, entry)))
            }
        }
    }

    async fn change(&self, keeper: &mut Keeper) -> Result<Response, Problem> {
        let kind = self.kind;
        let now = &now();
        let (id, changed) = match (self.method, self.id) {
            (&Method::POST, None) => {
                let new = Resource::replaced_by(kind, &self.json()?, None)?;
                let id = new_id().map_err(|e| {
                    let what = format!("no random source: {e}");
                    Problem(StatusCode::INTERNAL_SERVER_ERROR, None, what)
                })?;
                let decide = |_: Option<&Entry>| Ok(Some(new.clone()));
                let made = keeper.change(kind, &id, now, &decide).await?;
                (id, made)
            }
            // A PUT to an id nobody used creates it. That is more than the RFC allows, and it is how
            // a provider that knew an earlier release goes on.
            (&Method::PUT, Some(id)) if id.len() <= 256 => {
                let body = self.json()?;
                let decide = |before: Option<&Entry>| {
                    Resource::replaced_by(kind, &body, before.map(|e| &e.resource)).map(Some)
                };
                (id.to_owned(), keeper.change(kind, id, now, &decide).await?)
            }
            (&Method::PATCH, Some(id)) => {
                let body = self.json()?;
                let decide = |before: Option<&Entry>| {
                    before.map(|e| e.resource.patched(kind, &body)).transpose()
                };
                (id.to_owned(), keeper.change(kind, id, now, &decide).await?)
            }
            (&Method::DELETE, Some(id)) => {
                keeper.change(kind, id, now, &|_| Ok(None)).await?;
                return Ok(StatusCode::NO_CONTENT.into_response());
            }
            _ => return Err(not_supported(self.method)),
        };
        let entry = changed.ok_or_else(missing)?;
        // The members of a large group would make each answer to a PATCH as large.
        if (self.method, kind) == (&Method::PATCH, Kind::Group) {
            return Ok(StatusCode::NO_CONTENT.into_response());
        }
        let shown = self.shown(keeper.directory(), &id, &entry);
        if self.method != Method::POST {
            return Ok(scim_json(StatusCode::OK, &shown));
        }
        let mut answer = scim_json(StatusCode::CREATED, &shown);
        if let Ok(location) = format!("{}/{}/{id}", self.base, kind.endpoint()).parse() {
            answer.headers_mut().insert(header::LOCATION, location);
        }
        Ok(answer)
    }
}

/// Reads the directory from the portal, however long the portal takes to come up.
async fn get_ready(app: Arc<App>, forget: bool) {
    let mut told = String::new();
    loop {
        let started = app.keeper.lock().await.start(forget).await;
        let error = match started {
            Ok(()) => {
                app.ready.send_replace(true);
                let keeper = app.keeper.lock().await;
                let count = |kind| keeper.directory().all(kind).count();
                eprintln!(
                    "seikika-connector-scim: ready with {} users and {} groups",
                    count(Kind::User),
                    count(Kind::Group)
                );
                return;
            }
            Err(PortalError::Refused(why)) => {
                format!(
                    "the portal refuses: {why}. It has to be of this release, with a Postgres database"
                )
            }
            Err(error) => error.to_string(),
        };
        if error != told {
            eprintln!("seikika-connector-scim: waiting for the portal: {error}");
            told = error;
        }
        tokio::time::sleep(START_AGAIN).await;
    }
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

fn router(app: Arc<App>) -> Router {
    Router::new()
        .route("/scim/v2/{*path}", axum::routing::any(handle))
        .route("/healthz", get(|| async { "ok" }))
        .with_state(app)
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let Some(seikika) = arg("--seikika") else {
        eprintln!(
            "usage: seikika-connector-scim --seikika URL --listen ADDR [--connector idp] \
             [--remove-unprovisioned]"
        );
        std::process::exit(2);
    };
    let seikika = seikika.trim_end_matches('/').to_owned();
    let listen = arg("--listen").unwrap_or_else(|| "127.0.0.1:9100".into());
    let connector = arg("--connector").unwrap_or_else(|| "idp".into());
    let listener = tokio::net::TcpListener::bind(&listen)
        .await
        .expect("listen");
    let token = inbound_token(
        listener.local_addr().expect("bound address"),
        std::env::var("SEIKIKA_SCIM_TOKEN").ok(),
        flag("--allow-unauthenticated-loopback"),
    );
    let scim_token = token.unwrap_or_else(|error| {
        eprintln!("error: {error}");
        std::process::exit(2)
    });
    let token = std::env::var("SEIKIKA_CONNECTOR_TOKEN").ok();
    let portal = Portal::new(&seikika, &connector, token.as_deref());
    let app = Arc::new(App {
        scim_token,
        keeper: Mutex::new(Keeper::new(portal)),
        ready: watch::Sender::new(false),
    });
    tokio::spawn(get_ready(app.clone(), flag("--remove-unprovisioned")));
    tokio::spawn(async move {
        loop {
            let source = Registrar {
                connector: connector.clone(),
            };
            if let Err(e) = run_remote(source, &seikika, token.as_deref()).await {
                eprintln!("seikika-connector-scim: control channel: {e}");
            }
            tokio::time::sleep(START_AGAIN * 5).await;
        }
    });
    eprintln!("seikika-connector-scim: SCIM on http://{listen}/scim/v2");
    axum::serve(listener, router(app)).await.expect("serve");
}

#[cfg(test)]
mod tests;
