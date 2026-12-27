//! Backstage's Catalog REST API as a Seikika surface (D01M96X8TGAM7WXTFXRARRX1PCQ): `seikika
//! serve` mounts it at `/x/<name>/`, so a Backstage frontend, `@backstage/catalog-client` or a
//! script written against `/api/catalog` reads the portal instead. Each request reads `/v1` as
//! its caller, so the portal's own authorization decides what each caller sees.
//!
//! Reads: `GET /entities`, `/entities/by-query`, `/entities/by-name/{kind}/{ns}/{name}[/ancestry]`,
//! `/entities/by-uid/{uid}` and `/entity-facets`, and `POST /entities/by-refs`. `POST /refresh`
//! asks the portal to re-read the entity. Writes answer 501: a portal's sources are where its
//! catalog is written (docs/design/backstage-compatibility.md §7).
//!
//! Config (the surface's `config` in the manifest), all optional:
//!
//! | Key | Default | Meaning |
//! |---|---|---|
//! | `origin` | `portal` | Named in each entity's `backstage.io/managed-by-location`, as `seikika:<origin>` |
//! | `maxAge` | `30` | Seconds a caller's catalog is reused while the snapshot is unchanged |
//! | `deployment` | none | The Backstage deployment whose entities keep the references they have there |
//! | `kinds` | Backstage's own | The portal's kinds to serve, or `"*"` for every kind, Seikika's own included |

mod catalog;

use axum::Json;
use axum::Router;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, RawQuery, State};
use axum::http::{Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use catalog::{Filter, Order, View, project, set_definition, wants_definition};
use seikika_surface::{Caller, CoreError, Surface};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The most `/v1` items read per page.
const PAGE: usize = 1000;
/// The page of `by-query` for a client that names no limit, as Backstage's own code has it. Its API
/// description says 20, and a script that reads one page would then miss entities without notice.
const DEFAULT_LIMIT: usize = 200;
/// API definitions read at once for one answer.
const DEFINITIONS: usize = 16;
/// Callers whose catalogs are kept; the least recently built goes first.
const CALLERS: usize = 64;

struct App {
    surface: Surface,
    config: Config,
    /// Per caller: their catalog, behind a lock so concurrent requests build it once.
    views: Mutex<HashMap<String, Arc<tokio::sync::Mutex<Option<Built>>>>>,
}

struct Built {
    view: Arc<View>,
    at: Instant,
}

type S = State<Arc<App>>;

/// An answer in Backstage's error shape.
fn error(status: StatusCode, name: &str, message: impl Into<String>) -> Response {
    let message = message.into();
    (
        status,
        axum::Json(json!({"error": {"name": name, "message": message},
            "response": {"statusCode": status.as_u16()}})),
    )
        .into_response()
}

fn not_found(message: impl Into<String>) -> Response {
    error(StatusCode::NOT_FOUND, "NotFoundError", message)
}

fn input_error(message: impl Into<String>) -> Response {
    error(StatusCode::BAD_REQUEST, "InputError", message)
}

/// A `/v1` read that failed, as Backstage's clients understand it.
fn from_core(e: &CoreError) -> Response {
    match e.status {
        401 => error(
            StatusCode::UNAUTHORIZED,
            "AuthenticationError",
            e.to_string(),
        ),
        403 => error(StatusCode::FORBIDDEN, "NotAllowedError", e.to_string()),
        400 => input_error(e.to_string()),
        404 => not_found(e.to_string()),
        409 => error(StatusCode::CONFLICT, "ConflictError", e.to_string()),
        0 | 502..=504 => error(
            StatusCode::SERVICE_UNAVAILABLE,
            "ServiceUnavailableError",
            e.to_string(),
        ),
        _ => error(StatusCode::BAD_GATEWAY, "Error", e.to_string()),
    }
}

impl App {
    /// The caller's catalog at the portal's current snapshot, built when it is missing, older
    /// than `max_age`, or of an earlier snapshot.
    async fn view(&self, caller: &Caller) -> Result<Arc<View>, Response> {
        let probe = self
            .surface
            .get(caller, "/v1/entities?limit=1")
            .await
            .map_err(|e| from_core(&e))?;
        let snapshot = probe["snapshot"].as_str().unwrap_or_default().to_owned();
        let slot = {
            let mut views = self.views.lock().unwrap_or_else(|p| p.into_inner());
            if !views.contains_key(&caller.user) && views.len() >= CALLERS {
                self.evict(&mut views);
            }
            views.entry(caller.user.clone()).or_default().clone()
        };
        let mut built = slot.lock().await;
        if let Some(b) = built.as_ref()
            && b.view.snapshot == snapshot
            && b.at.elapsed() < self.config.max_age
        {
            return Ok(b.view.clone());
        }
        let mut items = Vec::new();
        let kinds: Vec<Option<&str>> = match &self.config.kinds {
            None => vec![None],
            Some(kinds) => kinds.iter().map(|k| Some(k.as_str())).collect(),
        };
        for kind in kinds {
            self.read(caller, &snapshot, kind, &mut items).await?;
        }
        let view = Arc::new(View::build(
            &items,
            &snapshot,
            &self.config.origin,
            self.config.deployment.as_deref(),
        ));
        *built = Some(Built {
            view: view.clone(),
            at: Instant::now(),
        });
        Ok(view)
    }

    /// Every entity of `kind` (of every kind when `None`) at `snapshot` or later, with relations.
    async fn read(
        &self,
        caller: &Caller,
        snapshot: &str,
        kind: Option<&str>,
        items: &mut Vec<Value>,
    ) -> Result<(), Response> {
        let mut cursor: Option<String> = None;
        loop {
            let mut path = format!(
                "/v1/entities?include=relations&limit={PAGE}&min_snapshot={}",
                encode(snapshot)
            );
            if let Some(kind) = kind {
                path.push_str(&format!("&kind={}", encode(kind)));
            }
            if let Some(c) = &cursor {
                path.push_str(&format!("&cursor={}", encode(c)));
            }
            let page = self
                .surface
                .get(caller, &path)
                .await
                .map_err(|e| from_core(&e))?;
            items.extend(page["items"].as_array().cloned().unwrap_or_default());
            match page["next_cursor"].as_str() {
                Some(next) if Some(next) != cursor.as_deref() => cursor = Some(next.to_owned()),
                _ => return Ok(()),
            }
        }
    }

    /// The entities at `list`, reduced to `fields`, each API with its definition. The portal keeps
    /// definitions as documents, apart from the catalog, so they are read when an answer has them.
    async fn answer(
        self: &Arc<Self>,
        caller: &Caller,
        view: &View,
        list: impl IntoIterator<Item = usize>,
        fields: &[String],
    ) -> Result<Vec<Value>, Response> {
        if !wants_definition(fields) {
            let page = list.into_iter().map(|i| &view.entities[i]);
            return Ok(page.map(|e| project(e, fields)).collect());
        }
        let mut entities: Vec<Value> = Vec::new();
        let mut wanted = Vec::new();
        for i in list {
            let entity = &view.entities[i];
            if let Some(path) = view.definition_path(i) {
                wanted.push((entities.len(), path));
            }
            entities.push(entity.clone());
        }
        for some in wanted.chunks(DEFINITIONS) {
            let mut reads = tokio::task::JoinSet::new();
            for (at, path) in some {
                let (app, caller, at) = (self.clone(), caller.clone(), *at);
                let path = format!(
                    "{path}?source_text=true&min_snapshot={}",
                    encode(&view.snapshot)
                );
                reads.spawn(async move { (at, app.surface.get(&caller, &path).await) });
            }
            while let Some(read) = reads.join_next().await {
                match read {
                    Ok((at, Ok(document))) => {
                        if let Some(text) = document["source_text"].as_str() {
                            set_definition(&mut entities[at], text);
                        }
                    }
                    // The API has no definition, which the entity already says.
                    Ok((_, Err(e))) if e.status == 404 => {}
                    Ok((_, Err(e))) => return Err(from_core(&e)),
                    Err(e) => {
                        return Err(error(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            "Error",
                            e.to_string(),
                        ));
                    }
                }
            }
        }
        Ok(entities.iter().map(|e| project(e, fields)).collect())
    }

    /// One whole entity.
    async fn one(self: &Arc<Self>, caller: &Caller, view: &View, i: usize) -> Response {
        match self.answer(caller, view, [i], &[]).await {
            Ok(mut one) => ok(one.remove(0)),
            Err(r) => r,
        }
    }

    /// Drop the caller whose catalog was built longest ago, or one whose build is under way.
    fn evict(&self, views: &mut HashMap<String, Arc<tokio::sync::Mutex<Option<Built>>>>) {
        let oldest = views
            .iter()
            .map(|(user, slot)| {
                let at = slot.try_lock().ok().and_then(|b| b.as_ref().map(|b| b.at));
                (at, user.clone())
            })
            .min_by_key(|(at, _)| *at)
            .map(|(_, user)| user);
        if let Some(user) = oldest {
            views.remove(&user);
        }
    }
}

/// Percent-encode a query value.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' => match text
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                Some(b) => {
                    out.push(b);
                    i += 3;
                    continue;
                }
                None => out.push(b'%'),
            },
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The query string as name → values, in order.
fn params(query: Option<&str>) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for pair in query
        .unwrap_or_default()
        .split('&')
        .filter(|p| !p.is_empty())
    {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        out.entry(decode(k)).or_default().push(decode(v));
    }
    out
}

struct Query(HashMap<String, Vec<String>>);

impl Query {
    fn all(&self, name: &str) -> impl Iterator<Item = &str> {
        self.0.get(name).into_iter().flatten().map(String::as_str)
    }

    fn one(&self, name: &str) -> Option<&str> {
        self.all(name).next()
    }

    /// A non-negative integer parameter; the error is Backstage's message for it.
    fn number(&self, name: &str) -> Result<Option<usize>, String> {
        self.one(name)
            .map(|v| {
                v.parse::<usize>()
                    .map_err(|_| format!("{name} must be a non-negative integer"))
            })
            .transpose()
    }

    /// `fields`, comma-separated, possibly repeated.
    fn fields(&self) -> Vec<String> {
        self.all("fields")
            .flat_map(|f| f.split(','))
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .map(str::to_owned)
            .collect()
    }

    fn filter(&self) -> Filter {
        Filter::parse(self.all("filter"))
    }
}

fn ok(body: Value) -> Response {
    (StatusCode::OK, axum::Json(body)).into_response()
}

async fn entities(State(app): S, caller: Caller, RawQuery(q): RawQuery) -> Response {
    let q = Query(params(q.as_deref()));
    let view = match app.view(&caller).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let mut orders = Vec::new();
    for o in q.all("order") {
        let (dir, field) = o.split_once(':').unwrap_or(("asc", o));
        if !matches!(dir, "asc" | "desc") || field.is_empty() {
            return input_error(format!("order={o}: write asc:<field> or desc:<field>"));
        }
        orders.push(Order {
            field: field.to_owned(),
            descending: dir == "desc",
        });
    }
    let (offset, limit) = match (q.number("offset"), q.number("limit")) {
        (Ok(o), Ok(l)) => (o.unwrap_or(0), l),
        (Err(e), _) | (_, Err(e)) => return input_error(e),
    };
    let mut list = view.matching(&q.filter());
    view.order(&mut list, &orders);
    let fields = q.fields();
    let page = list
        .into_iter()
        .skip(offset)
        .take(limit.unwrap_or(usize::MAX));
    match app.answer(&caller, &view, page, &fields).await {
        Ok(page) => ok(Value::Array(page)),
        Err(r) => r,
    }
}

/// A `by-query` cursor: the query it pages, and where the page starts. Its text is that query
/// as a query string, hex-encoded, and is read back with the parser every request uses.
#[derive(Clone)]
struct Cursor {
    filter: Vec<String>,
    order_field: Vec<String>,
    term: String,
    term_fields: Vec<String>,
    offset: usize,
}

/// The longest cursor accepted, in characters: far more than any query a client pages.
const MAX_CURSOR: usize = 16 << 10;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| {
            text.get(i..i + 2)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        })
        .collect()
}

impl Cursor {
    /// The query a `by-query` request pages: the one its cursor carries, or its own parameters.
    fn from_query(q: &Query) -> Result<Cursor, String> {
        let Some(c) = q.one("cursor") else {
            return Cursor::from_params(q);
        };
        let malformed = || "malformed cursor".to_owned();
        if c.len() > MAX_CURSOR {
            return Err(malformed());
        }
        let text = unhex(c)
            .and_then(|b| String::from_utf8(b).ok())
            .ok_or_else(malformed)?;
        let inner = Query(params(Some(&text)));
        // A cursor names a query; it never names another cursor.
        if inner.one("cursor").is_some() {
            return Err(malformed());
        }
        Cursor::from_params(&inner).map_err(|_| malformed())
    }

    /// The query a request's own parameters describe.
    fn from_params(q: &Query) -> Result<Cursor, String> {
        Ok(Cursor {
            filter: q.all("filter").map(str::to_owned).collect(),
            order_field: q.all("orderField").map(str::to_owned).collect(),
            term: q
                .one("fullTextFilterTerm")
                .unwrap_or_default()
                .trim()
                .to_owned(),
            term_fields: q
                .one("fullTextFilterFields")
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|f| !f.is_empty())
                .map(str::to_owned)
                .collect(),
            offset: q.number("offset")?.unwrap_or(0),
        })
    }

    /// The opaque text of this query at `offset`.
    fn at(&self, offset: usize) -> String {
        let mut pairs: Vec<String> = Vec::new();
        for f in &self.filter {
            pairs.push(format!("filter={}", encode(f)));
        }
        for o in &self.order_field {
            pairs.push(format!("orderField={}", encode(o)));
        }
        if !self.term.is_empty() {
            pairs.push(format!("fullTextFilterTerm={}", encode(&self.term)));
        }
        if !self.term_fields.is_empty() {
            pairs.push(format!(
                "fullTextFilterFields={}",
                encode(&self.term_fields.join(","))
            ));
        }
        pairs.push(format!("offset={offset}"));
        hex(pairs.join("&").as_bytes())
    }
}

/// `orderField` values, `<field>,asc` or `<field>,desc`.
fn order_fields(values: &[String]) -> Result<Vec<Order>, String> {
    values
        .iter()
        .map(|o| {
            let (field, dir) = o.split_once(',').unwrap_or((o, "asc"));
            if !matches!(dir, "asc" | "desc") || field.is_empty() {
                return Err(format!("orderField={o}: write <field>,asc or <field>,desc"));
            }
            Ok(Order {
                field: field.to_owned(),
                descending: dir == "desc",
            })
        })
        .collect()
}

async fn by_query(State(app): S, caller: Caller, RawQuery(q): RawQuery) -> Response {
    let q = Query(params(q.as_deref()));
    let (state, limit, orders) = match Cursor::from_query(&q).and_then(|state| {
        let limit = q.number("limit")?.unwrap_or(DEFAULT_LIMIT);
        let orders = order_fields(&state.order_field)?;
        Ok((state, limit, orders))
    }) {
        Ok(parsed) => parsed,
        Err(e) => return input_error(e),
    };
    let view = match app.view(&caller).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let mut list = view.matching(&Filter::parse(state.filter.iter().map(String::as_str)));
    // Since catalog-backend 3.7.0, by-query leaves out entities that lack an order field.
    list.retain(|i| orders.iter().all(|o| view.has(*i, &o.field)));
    if !state.term.is_empty() {
        let fields = if state.term_fields.is_empty() {
            vec!["metadata.name".to_owned(), "metadata.title".to_owned()]
        } else {
            state.term_fields.clone()
        };
        list.retain(|i| view.contains_text(*i, &fields, &state.term));
    }
    view.order(&mut list, &orders);
    let total = list.len();
    let fields = q.fields();
    let page = list.iter().copied().skip(state.offset).take(limit);
    let items = match app.answer(&caller, &view, page, &fields).await {
        Ok(items) => items,
        Err(r) => return r,
    };
    let mut page_info = serde_json::Map::new();
    let next = state.offset.saturating_add(limit);
    // A zero limit has no next page: its cursor would name this one again.
    if limit > 0 && next < total {
        page_info.insert("nextCursor".into(), json!(state.at(next)));
    }
    if state.offset > 0 {
        page_info.insert(
            "prevCursor".into(),
            json!(state.at(state.offset.saturating_sub(limit))),
        );
    }
    ok(json!({"items": items, "totalItems": total, "pageInfo": page_info}))
}

/// The most bytes of a request body read: a `by-refs` list of [`MAX_REFS`] refs fits.
const MAX_BODY: usize = 1 << 20;
/// The most refs one `by-refs` request may name.
const MAX_REFS: usize = 10_000;

/// The body of `POST /entities/by-refs`.
#[derive(serde::Deserialize)]
struct RefsBody {
    #[serde(rename = "entityRefs")]
    entity_refs: Vec<String>,
    #[serde(default)]
    fields: Vec<String>,
}

/// The body of `POST /refresh`.
#[derive(serde::Deserialize)]
struct RefreshBody {
    #[serde(rename = "entityRef")]
    entity_ref: String,
}

/// A typed JSON body, or the message of Backstage's `InputError` naming what it should be.
fn body_of<T>(body: Result<Json<T>, JsonRejection>, shape: &str) -> Result<T, String> {
    body.map(|Json(b)| b)
        .map_err(|e| format!("the body must be JSON: {shape} ({})", e.body_text()))
}

async fn by_refs(
    State(app): S,
    caller: Caller,
    RawQuery(q): RawQuery,
    body: Result<Json<RefsBody>, JsonRejection>,
) -> Response {
    let q = Query(params(q.as_deref()));
    let body = match body_of(body, "{\"entityRefs\": [<ref>…], \"fields\": [<field>…]}") {
        Ok(b) => b,
        Err(e) => return input_error(e),
    };
    if body.entity_refs.len() > MAX_REFS {
        return input_error(format!("entityRefs may name at most {MAX_REFS} refs"));
    }
    let refs = body.entity_refs;
    let mut fields = body.fields;
    fields.extend(q.fields());
    let view = match app.view(&caller).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let admitted: std::collections::HashSet<usize> =
        view.matching(&q.filter()).into_iter().collect();
    let found: Vec<Option<usize>> = refs
        .iter()
        .map(|r| view.by_ref(r).filter(|i| admitted.contains(i)))
        .collect();
    let listed = found.iter().copied().flatten();
    let mut entities = match app.answer(&caller, &view, listed, &fields).await {
        Ok(entities) => entities.into_iter(),
        Err(r) => return r,
    };
    let items: Vec<Value> = found
        .iter()
        .map(|i| i.and_then(|_| entities.next()).unwrap_or_default())
        .collect();
    ok(json!({"items": items}))
}

async fn by_name(
    State(app): S,
    caller: Caller,
    Path((kind, namespace, name)): Path<(String, String, String)>,
) -> Response {
    let view = match app.view(&caller).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let text = format!("{kind}:{namespace}/{name}");
    match view.by_ref(&text) {
        Some(i) => app.one(&caller, &view, i).await,
        None => not_found(format!("No entity named '{}' found", text.to_lowercase())),
    }
}

async fn ancestry(
    State(app): S,
    caller: Caller,
    Path((kind, namespace, name)): Path<(String, String, String)>,
) -> Response {
    let view = match app.view(&caller).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let text = format!("{kind}:{namespace}/{name}");
    match view.by_ref(&text) {
        // Every entity is its own root: the portal, not a location entity, produced it.
        Some(i) => match app.answer(&caller, &view, [i], &[]).await {
            Ok(one) => ok(json!({"rootEntityRef": view.key(i),
                "items": [{"entity": one[0], "parentEntityRefs": []}]})),
            Err(r) => r,
        },
        None => not_found(format!("No entity named '{}' found", text.to_lowercase())),
    }
}

async fn by_uid(State(app): S, caller: Caller, Path(uid): Path<String>) -> Response {
    let view = match app.view(&caller).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    match view.by_uid(&uid) {
        Some(i) => app.one(&caller, &view, i).await,
        None => not_found(format!("No entity with uid {uid}")),
    }
}

async fn facets(State(app): S, caller: Caller, RawQuery(q): RawQuery) -> Response {
    let q = Query(params(q.as_deref()));
    let view = match app.view(&caller).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let list = view.matching(&q.filter());
    let mut out = serde_json::Map::new();
    for facet in q.all("facet") {
        out.insert(facet.to_owned(), Value::Array(view.facet(&list, facet)));
    }
    ok(json!({"facets": out}))
}

async fn refresh(
    State(app): S,
    caller: Caller,
    body: Result<Json<RefreshBody>, JsonRejection>,
) -> Response {
    let body = match body_of(body, "{\"entityRef\": <ref>}") {
        Ok(b) => b,
        Err(e) => return input_error(e),
    };
    let text = body.entity_ref.as_str();
    let view = match app.view(&caller).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(i) = view.by_ref(text) else {
        return not_found(format!("No entity named '{text}' found"));
    };
    let Some(id) = view.entities[i]["metadata"]["annotations"]["seikika.com/id"].as_str() else {
        return not_found(format!("No entity named '{text}' found"));
    };
    match app
        .surface
        .post(
            &caller,
            &format!("/v1/entities/{}/refresh", encode(id)),
            &json!({}),
        )
        .await
    {
        Ok(_) => StatusCode::OK.into_response(),
        Err(e) => from_core(&e),
    }
}

/// Backstage lists the locations that people registered. A portal has none, because its connectors
/// name its sources.
async fn locations(_: Caller) -> Response {
    ok(json!([]))
}

/// Backstage's newer predicate queries, which its client sends only when it is given a `query`.
async fn no_predicates(uri: Uri) -> Response {
    error(
        StatusCode::NOT_IMPLEMENTED,
        "NotImplementedError",
        format!(
            "POST {}: this catalog does not evaluate predicate queries; send GET with filter",
            uri.path()
        ),
    )
}

async fn unsupported(method: Method, uri: Uri) -> Response {
    error(
        StatusCode::NOT_IMPLEMENTED,
        "NotImplementedError",
        format!(
            "{method} {}: this catalog is read from Seikika; write to the portal's sources",
            uri.path()
        ),
    )
}

fn routes(app: Arc<App>) -> Router {
    use axum::routing::{get, post};
    let catalog = Router::new()
        .route("/entities", get(entities))
        .route("/entities/by-query", get(by_query).post(no_predicates))
        .route("/entities/by-refs", post(by_refs))
        .route("/entities/by-name/{kind}/{namespace}/{name}", get(by_name))
        .route(
            "/entities/by-name/{kind}/{namespace}/{name}/ancestry",
            get(ancestry),
        )
        .route("/entities/by-uid/{uid}", get(by_uid))
        .route("/entity-facets", get(facets).post(no_predicates))
        .route("/refresh", post(refresh))
        .route("/locations", get(locations).fallback(unsupported))
        .fallback(unsupported)
        .method_not_allowed_fallback(unsupported)
        .layer(axum::extract::DefaultBodyLimit::max(MAX_BODY))
        .with_state(app);
    Router::new()
        .nest("/api/catalog", catalog)
        .fallback(|uri: Uri| async move {
            not_found(format!("{} is not a Backstage API path", uri.path()))
        })
}

/// The surface's `config` from the manifest.
struct Config {
    origin: String,
    max_age: Duration,
    /// The Backstage deployment whose entities keep the references they have there.
    deployment: Option<String>,
    /// The kinds to serve; `None` serves every kind.
    kinds: Option<Vec<String>>,
}

/// The kinds Backstage's model defines that a portal can hold.
const DEFAULT_KINDS: [&str; 7] = [
    "API",
    "Component",
    "Domain",
    "Group",
    "Resource",
    "System",
    "User",
];

impl Config {
    fn parse(c: &Value) -> Result<Config, String> {
        if let Some(unknown) = c.as_object().and_then(|m| {
            m.keys()
                .find(|k| !matches!(k.as_str(), "origin" | "maxAge" | "deployment" | "kinds"))
        }) {
            return Err(format!(
                "config has no key {unknown}: the keys are origin, maxAge, deployment and kinds"
            ));
        }
        let origin = match &c["origin"] {
            Value::Null => "portal".to_owned(),
            Value::String(s) if !s.is_empty() => s.clone(),
            _ => return Err("config origin must be a non-empty string".into()),
        };
        let max_age = match &c["maxAge"] {
            Value::Null => 30,
            v => v
                .as_u64()
                .ok_or("config maxAge must be a whole number of seconds")?,
        };
        let deployment = match &c["deployment"] {
            Value::Null => None,
            Value::String(s) if !s.is_empty() => Some(s.clone()),
            _ => return Err("config deployment must be a non-empty string".into()),
        };
        let kinds = match &c["kinds"] {
            Value::Null => Some(DEFAULT_KINDS.map(str::to_owned).to_vec()),
            Value::String(s) if s == "*" => None,
            Value::Array(a) if !a.is_empty() => Some(
                a.iter()
                    .map(|k| k.as_str().filter(|k| !k.is_empty()).map(str::to_owned))
                    .collect::<Option<Vec<_>>>()
                    .ok_or("config kinds must be kind names")?,
            ),
            _ => return Err("config kinds must be a list of kind names, or \"*\"".into()),
        };
        Ok(Config {
            origin,
            max_age: Duration::from_secs(max_age),
            deployment,
            kinds,
        })
    }
}

#[tokio::main]
async fn main() {
    let fail = |e: String| -> ! {
        eprintln!("seikika-surface-backstage: {e}");
        std::process::exit(2)
    };
    let surface = Surface::from_env().unwrap_or_else(|e| fail(e));
    let config = Config::parse(surface.config()).unwrap_or_else(|e| fail(e));
    let app = Arc::new(App {
        surface,
        config,
        views: Mutex::new(HashMap::new()),
    });
    if let Err(e) = app.surface.serve(routes(app.clone())).await {
        eprintln!("seikika-surface-backstage: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_strings_decode_as_browsers_encode_them() {
        let q = Query(params(Some(
            "filter=kind%3Dcomponent%2Cspec.type%3Dservice&filter=kind=api&fields=a,b&fields=c&x",
        )));
        assert_eq!(
            q.all("filter").collect::<Vec<_>>(),
            ["kind=component,spec.type=service", "kind=api"]
        );
        assert_eq!(q.fields(), ["a", "b", "c"]);
        assert_eq!(q.one("x"), Some(""));
        assert_eq!(decode("a+b%2"), "a b%2");
        assert_eq!(decode(&encode("user:ada@acme/é")), "user:ada@acme/é");
    }

    #[test]
    fn config_defaults_to_backstages_kinds_and_refuses_what_it_does_not_know() {
        let c = Config::parse(&Value::Null).unwrap();
        assert_eq!((c.origin.as_str(), c.max_age.as_secs()), ("portal", 30));
        assert_eq!(c.kinds.unwrap().len(), 7);
        assert!(
            Config::parse(&json!({"kinds": "*"}))
                .unwrap()
                .kinds
                .is_none()
        );
        let c = Config::parse(&json!({"kinds": ["Component", "Repository"], "origin": "acme"}))
            .unwrap();
        assert_eq!(c.kinds.unwrap(), ["Component", "Repository"]);
        for bad in [
            json!({"kinds": []}),
            json!({"kinds": [1]}),
            json!({"maxAge": -1}),
            json!({"origin": ""}),
            json!({"orign": "typo"}),
        ] {
            assert!(Config::parse(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_cursor_round_trips_and_a_forged_one_is_refused() {
        let c = Cursor {
            filter: vec!["kind=component,spec.type=service".into(), "kind=api".into()],
            order_field: vec!["metadata.name,desc".into()],
            term: "tps & co".into(),
            term_fields: vec!["metadata.title".into(), "metadata.name".into()],
            offset: 0,
        };
        let cursor =
            |text: &str| Cursor::from_query(&Query(params(Some(&format!("cursor={text}")))));
        let back = cursor(&c.at(4)).unwrap();
        assert_eq!(back.offset, 4);
        assert_eq!(back.filter, c.filter);
        assert_eq!(back.order_field, c.order_field);
        assert_eq!(back.term, c.term);
        assert_eq!(back.term_fields, c.term_fields);
        for forged in [
            "zz".to_owned(),
            "abc".to_owned(),
            hex(b"offset=-1"),
            hex(&[0xff, 0xfe]),
            hex(format!("cursor={}", c.at(0)).as_bytes()),
            "a".repeat(MAX_CURSOR + 2),
        ] {
            assert!(cursor(&forged).is_err(), "{forged}");
        }
    }
}
