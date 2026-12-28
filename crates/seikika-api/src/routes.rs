//! REST API (docs/v1-spec.md §7.2), M2 subset: entities, scorecards, native writes, ingest,
//! snapshot info, health, metrics and the operator export used for differential checks.

use crate::access::{Caller, Guard, Visibility};
use crate::reads::{Incoming, readable_relations, relation_arrays};
use crate::state::{AppState, Published, parse_min_snapshot};
use crate::turns::Turn;
use aws_lc_rs::constant_time::verify_slices_are_equal;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use seikika_expr::{ExprValue, Question, Unanswered};
use seikika_store::NativeValue;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

type S = State<Arc<AppState>>;

/// Every HTTP route the server answers: health, the REST API, `/mcp` and the UI.
pub fn router(state: Arc<AppState>) -> Router {
    let added = state.config.capabilities.iter().map(|c| c.routes());
    let capabilities = added.fold(Router::new(), Router::merge);
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/readyz", get(readyz))
        .route("/metrics", get(metrics))
        .route("/v1/snapshot", get(snapshot_info))
        .route("/v1/entities", get(list_entities))
        .route("/v1/entities/{id}", get(get_entity))
        .route("/v1/entities/{id}/scorecards", get(entity_scorecards))
        .route("/v1/entities/{id}/view", get(entity_view))
        .route("/v1/entities/{id}/native/{field}", put(put_native))
        .route("/v1/ingest", post(ingest))
        .route("/v1/ops/derived", get(ops_derived))
        .route("/v1/me", get(me))
        .route("/v1/connectors", get(crate::connectors::list_connectors))
        .route(
            "/v1/connectors/{name}/commands",
            get(crate::connectors::poll_commands),
        )
        .route(
            "/v1/connectors/{name}/records",
            get(crate::connectors::own_records),
        )
        .route(
            "/v1/connectors/{name}/resync",
            post(crate::resync::resync_connector),
        )
        .route(
            "/v1/entities/{id}/refresh",
            post(crate::connectors::refresh_entity),
        )
        .route("/v1/commands/{id}", get(crate::connectors::command_status))
        .merge(view_routes(&state))
        .merge(capabilities)
        .route(
            "/v1/rebellion",
            get(crate::rebellion::list).post(crate::rebellion::act),
        )
        .route(
            "/v1/rebellion/{case}/history",
            get(crate::rebellion::history),
        )
        .route(
            "/mcp",
            post(crate::mcp::handle)
                .layer(axum::extract::DefaultBodyLimit::max(crate::mcp::MAX_BODY)),
        )
        .route("/e/{id}", get(entity_page))
        .merge(crate::surfaces::routes())
        .merge(crate::signin::routes())
        .fallback(crate::ui::asset)
        .merge(crate::actions::routes())
        .merge(crate::notifications::routes())
        .merge(crate::history::routes())
        .merge(crate::plans::routes())
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            coherent_read,
        ))
        .layer(axum::middleware::from_fn(problems_only))
        .layer(axum::middleware::from_fn(crate::scope::layer))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::http_server::layer,
        ))
        .layer(axum::middleware::from_fn(crate::http_trace::layer))
        .with_state(state)
}

/// Read projections used by the portal, offline publication clients, and catalog readers. Their
/// work grows with the catalog, so they take turns.
fn view_routes(state: &Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/entities/{id}/graph", get(crate::reads::graph))
        .route("/v1/entities/{id}/explain", get(crate::reads::explain))
        .route(
            "/v1/actions/{name}/options/{input}",
            get(crate::reads::options),
        )
        .route("/v1/scorecards", get(crate::reads::scorecards))
        .route(
            "/v1/scorecards/{name}",
            get(crate::reads::scorecard_results),
        )
        .route("/v1/campaigns", get(crate::reads::campaigns))
        .route("/v1/campaigns/{name}", get(crate::reads::campaign_results))
        .route("/v1/views/home", get(crate::reads::view_home))
        .route("/v1/views/report", get(crate::report::view))
        .route(
            "/v1/views/report/children/{key}",
            get(crate::report::view_child),
        )
        .route("/v1/views/entity/{id}", get(crate::reads::view_entity))
        .route(
            "/v1/views/scorecard/{name}",
            get(crate::reads::view_scorecard),
        )
        .route(
            "/v1/views/campaign/{name}",
            get(crate::reads::view_campaign),
        )
        .route("/v1/views/ops", get(crate::reads::view_ops))
        .route(
            "/v1/collections",
            get(crate::report::collection_reads::list),
        )
        .route(
            "/v1/collections/{name}",
            get(crate::report::collection_reads::detail),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::turns::page,
        ))
}

use crate::state::Revision;

/// How long a read that races a publication waits for this instance to have it, before a 503. When
/// another instance published, this one still has to compute the snapshot.
const COHERENT_WAIT: Duration = Duration::from_secs(5);
/// How often a read that takes longer than that is made.
const COHERENT_TRIES: usize = 3;

/// Discard a protected read if publication changed while data and permissions were
/// being read, and build it again on the new snapshot. MCP data tools go through this same
/// REST router.
async fn coherent_read(
    State(s): S,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let path = req
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map(|p| p.as_str())
        .unwrap_or("");
    if !matches!(
        req.method(),
        &axum::http::Method::GET | &axum::http::Method::HEAD
    ) || !(path.starts_with("/v1/") || path == "/e/{id}")
        || matches!(
            path,
            "/v1/connectors/{name}/commands" | "/v1/actions" | "/v1/commands/{id}"
        )
        // A connector reads its own records, which are not part of a snapshot.
        || path == "/v1/connectors/{name}/records"
        // These wait on a cluster or another tool, so only their permission check is repeated.
        || s.config.capabilities.iter().any(|c| c.waits(path))
    {
        return next.run(req).await;
    }
    let min = Query::<BTreeMap<String, String>>::try_from_uri(req.uri())
        .ok()
        .and_then(|query| {
            query
                .get("min_snapshot")
                .and_then(|v| parse_min_snapshot(v))
        });
    // A GET has no body, so the request is rebuilt from its parts for each attempt.
    let (parts, body) = req.into_parts();
    let mut body = Some(body);
    let read = || {
        let body = body.take().unwrap_or_else(axum::body::Body::empty);
        next.clone()
            .run(axum::extract::Request::from_parts(parts.clone(), body))
    };
    coherent(&s, min, read).await.unwrap_or_else(|r| r)
}

/// What `read` gives when the snapshot and permissions it saw were current for all of it. A read
/// that races a publication is made again from the new snapshot rather than refused.
pub async fn coherent<T, F: Future<Output = T>>(
    s: &AppState,
    min: Option<u64>,
    mut read: impl FnMut() -> F,
) -> Result<T, Response> {
    if s.authz.is_none() && s.pg.is_none() {
        return Ok(read().await);
    }
    let mut published = s.current.subscribe();
    let deadline = tokio::time::Instant::now() + COHERENT_WAIT;
    let mut tries = 0;
    loop {
        published.mark_unchanged();
        let snap = if let Some(version) = min {
            s.wait_for(version, Duration::from_secs(10)).await
        } else {
            s.snapshot()
        };
        let Some(snap) = snap else {
            // An instance that restarts faster than its load balancer notices gets reads at once.
            if s.preparing()
                && tokio::time::timeout_at(deadline, published.changed())
                    .await
                    .is_ok()
            {
                continue;
            }
            return Err(not_ready(s));
        };
        let fence = (snap.snapshot_id.clone(), snap.permission_generation);
        let answer = crate::access::FENCE.scope(fence, read()).await;
        // Asked once, after the read. A snapshot is installed before an instance serves it and
        // no publication is installed twice, so one that is still current now was current for
        // the whole read. Asking beforehand as well would only refuse some stale reads sooner.
        match s.permission_revision(&snap).await {
            Revision::Current => return Ok(answer),
            // Postgres is out of reach: say so now (503 with Retry-After), not after more tries.
            Revision::Unreachable => return Err(not_ready(s)),
            Revision::Moved => {}
        }
        // Another instance may have published: compute that now rather than at the next poll.
        s.changed.notify_one();
        // The next publication may be there already, however long the read took. One that takes
        // longer than the time between two would go on for ever.
        tries += 1;
        let late = tokio::time::Instant::now() >= deadline;
        if (late && tries >= COHERENT_TRIES)
            || tokio::time::timeout_at(deadline, published.changed())
                .await
                .is_err()
        {
            return Err(not_ready(s));
        }
    }
}

/// Why this instance has no snapshot that a read could use now.
pub(crate) fn not_ready(s: &AppState) -> Response {
    if s.refused() {
        // Waiting does not end this, so say what does. The digests are in the log: `/readyz` needs
        // no authentication.
        return problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "policy-not-approved",
            "the database serves another manifest or access model, which this one may not replace by \
             itself; to replace it, restart with the SEIKIKA_REPLACES_POLICY setting that this instance's log names",
        );
    }
    synchronizing()
}

pub(crate) fn synchronizing() -> Response {
    problem(
        StatusCode::SERVICE_UNAVAILABLE,
        "snapshot-not-ready",
        "catalog and permissions are synchronizing",
    )
}

/// RFC 9457 problem details.
pub fn problem(status: StatusCode, code: &str, detail: impl Into<String>) -> Response {
    let body = json!({"type": format!("https://seikika.com/problems/{code}"), "title": code, "status": status.as_u16(),
                      "code": code, "detail": detail.into()});
    let mut r = (status, Json(body)).into_response();
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    // A 503 is temporary (a snapshot still synchronizing, a database out of reach): say when to
    // ask again (RFC 9110 §10.2.3), so a parent or a client backs off rather than hammering. A
    // portal without an authorization model is misconfigured, and asking again won't help.
    if status == StatusCode::SERVICE_UNAVAILABLE && code != "missing-authorization-model" {
        r.headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from_static("2"));
    }
    r
}

/// Longest text of a refusal that is passed on.
const REFUSAL_LIMIT: usize = 4096;

/// What the framework refuses by itself, such as a query that does not parse, as a problem
/// document like every other refusal of the API.
async fn problems_only(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let api = req.uri().path().starts_with("/v1/");
    let answer = next.run(req).await;
    let status = answer.status();
    let kind = answer.headers().get(header::CONTENT_TYPE);
    let bare = kind.is_none_or(|v| v.as_bytes().starts_with(b"text/plain"));
    if !(api && status.is_client_error() && bare) {
        return answer;
    }
    let (parts, body) = answer.into_parts();
    let said = axum::body::to_bytes(body, REFUSAL_LIMIT)
        .await
        .unwrap_or_default();
    let said = String::from_utf8_lossy(&said).into_owned();
    let reason = status.canonical_reason().unwrap_or("refused");
    let code = match status {
        StatusCode::NOT_FOUND => "not-found".to_owned(),
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => "invalid-request".to_owned(),
        _ => reason.to_lowercase().replace(' ', "-"),
    };
    let detail = if said.is_empty() {
        reason.to_owned()
    } else {
        said
    };
    let mut answer = problem(status, &code, detail);
    // `Allow` of a 405, for one.
    for (name, value) in &parts.headers {
        if name != header::CONTENT_TYPE && name != header::CONTENT_LENGTH {
            answer.headers_mut().append(name, value.clone());
        }
    }
    answer
}

/// `body`, and which snapshot it was read from.
pub fn with_snapshot(p: &Published, body: Value) -> Response {
    of_snapshot(p, Json(body).into_response())
}

/// Says that `r` was read from this snapshot.
pub fn of_snapshot(p: &Published, mut r: Response) -> Response {
    if let Ok(v) = HeaderValue::from_str(&p.snapshot_id) {
        r.headers_mut().insert("x-seikika-snapshot", v);
    }
    r
}

/// What one caller may see must not be kept by a shared cache.
pub fn unkept(mut response: Response) -> Response {
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    response
}

/// The snapshot to answer from, honouring `min_snapshot` (read-your-writes, P8).
pub async fn snapshot_for(state: &AppState, min: Option<&str>) -> Result<Arc<Published>, Response> {
    let wanted = match min {
        Some(s) => Some(parse_min_snapshot(s).ok_or_else(|| {
            problem(
                StatusCode::BAD_REQUEST,
                "bad-min-snapshot",
                "min_snapshot must be <version> or <version>.<hash>",
            )
        })?),
        None => None,
    };
    match wanted {
        Some(v) => state
            .wait_for(v, Duration::from_secs(10))
            .await
            .ok_or_else(|| {
                let cur = state
                    .snapshot()
                    .map(|p| p.snapshot_id.clone())
                    .unwrap_or_default();
                problem(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "snapshot-not-ready",
                    format!("snapshot {v} not published within 10 s (current {cur})"),
                )
            }),
        None => state.snapshot().ok_or_else(|| {
            problem(
                StatusCode::SERVICE_UNAVAILABLE,
                "starting",
                "no snapshot yet",
            )
        }),
    }
}

/// Ready once a snapshot is published and, for a portal with federation children, once that
/// snapshot holds the first read of them, so a preview right after start finds their actions.
async fn readyz(State(s): S) -> Response {
    if s.control.draining() {
        return problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "stopping",
            "this instance is shutting down",
        );
    }
    let snapshot = s.snapshot();
    let current = match &snapshot {
        Some(p) => s.permission_revision(p).await,
        None => Revision::Moved,
    };
    // Behind the published catalog is ready for a while: readers wait here meanwhile, and taking
    // every other instance out of rotation at each change would leave them nowhere to go.
    match current {
        Revision::Current => {}
        Revision::Moved if s.catching_up() => s.changed.notify_one(),
        Revision::Moved if snapshot.is_none() && !s.refused() => {
            return problem(
                StatusCode::SERVICE_UNAVAILABLE,
                "starting",
                "waiting for the first snapshot",
            );
        }
        Revision::Moved | Revision::Unreachable => return not_ready(&s),
    }
    let children = crate::connectors::reads_children(&s);
    let read = s
        .hub
        .first_sync(seikika_model::federation::CONNECTOR, "portal");
    match snapshot {
        Some(p) if children && read.is_none_or(|v| p.input_version < v) => problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "reading-children",
            "waiting for the first read of the federation children",
        ),
        Some(p) => {
            // Counts only: this endpoint is unauthenticated, and `/v1/connectors` names them.
            let c = crate::connectors::confinement_summary(&s);
            let count = |k: &str| c[k].as_array().map_or(0, Vec::len);
            Json(json!({"ready": true, "snapshot": p.snapshot_id,
                "connectors": {"confinement": c["setting"],
                    "reading": crate::connectors::reading(&s, p.input_version),
                    "unconfined": count("unconfined"), "refused": count("refused")}}))
            .into_response()
        }
        None => Json(json!({"ready": true})).into_response(),
    }
}

async fn metrics(State(s): S) -> Response {
    if !seikika_telemetry::metrics_served() {
        let off = "SEIKIKA_METRICS_PROMETHEUS turns the metrics off here";
        return problem(StatusCode::NOT_FOUND, "not-found", off);
    }
    s.measure();
    let text = seikika_telemetry::metrics_text();
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], text).into_response()
}

#[derive(Deserialize)]
struct SnapQuery {
    min_snapshot: Option<String>,
}

async fn snapshot_info(State(s): S, headers: HeaderMap, Query(q): Query<SnapQuery>) -> Response {
    let caller = match s.caller(&headers).await {
        Ok(caller) => caller,
        Err(response) => return response,
    };
    let p = match snapshot_for(&s, q.min_snapshot.as_deref()).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let mut body = json!({"snapshot": p.snapshot_id, "input_version": p.input_version,
        "manifest_hash": s.manifest_hash,
        "reading": crate::connectors::reading(&s, p.input_version)});
    if caller.reader.admin {
        body["unreadable"] = json!(crate::connectors::unreadable(&s));
        body["recompute_ms"] = json!(p.recompute.as_millis() as u64);
        body["entities"] = json!(p.derived.entities.len());
        body["tuples"] = json!(p.derived.tuples.len());
        body["orphans"] = json!(p.derived.orphans);
        body["diagnostics"] = json!(p.derived.diagnostics);
    }
    let mut response = with_snapshot(&p, body);
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    response
}

#[derive(Deserialize)]
struct ListQuery {
    kind: Option<String>,
    filter: Option<String>,
    fields: Option<String>,
    cursor: Option<String>,
    limit: Option<usize>,
    q: Option<String>,
    min_snapshot: Option<String>,
    /// `relations`: each item also has `inbound` and `outbound` (relation → ids), as
    /// `GET /v1/entities/{id}` does, limited to entities the caller may see.
    include: Option<String>,
}

/// Candidates for a list in id order from the cursor, of the kind and matching `q`. Visibility is
/// checked later in batches; filters see only what the caller may see, so a filter can't probe
/// hidden facets.
fn list_candidates<'a>(
    s: &AppState,
    p: &'a Published,
    q: &ListQuery,
    filter: Option<&Question>,
) -> Vec<&'a String> {
    let needle = q.q.as_deref().map(str::to_lowercase);
    let lower = q
        .cursor
        .as_ref()
        .map_or(std::ops::Bound::Unbounded, std::ops::Bound::Excluded);
    // A filter that requires `entity.<field> == '<value>'` matches only entities whose field has
    // that value, so start from those. Only for a field that everybody who may view the entity may
    // read: whether one has a value they may not know would show in the time. Only when `kind`
    // names exactly one kind, and never for `id`, which the filter sees as the entity id.
    let kind = q.kind.as_deref().and_then(|k| {
        let mut named = s
            .manifest
            .kinds
            .iter()
            .filter(|m| m.name.eq_ignore_ascii_case(k));
        named.next().filter(|_| named.next().is_none())
    });
    let posting = kind.and_then(|k| {
        filter
            .map(Question::required_equalities)
            .unwrap_or_default()
            .into_iter()
            .filter(|(f, _)| {
                let field = k.fields.get(f);
                f != "id" && field.is_some_and(|f| !Guard::field(Some(f)).restricted())
            })
            .map(|(f, v)| (p.by_field.get(&p.derived, &k.name, &f), v))
            .min_by_key(|(ix, v)| ix.get(v).map_or(0, Vec::len))
    });
    let start: Box<dyn Iterator<Item = (&String, &seikika_derive::Entity)>> = match &posting {
        Some((ix, v)) => {
            let ids = ix.get(v).map_or(&[][..], Vec::as_slice);
            let from = match &lower {
                std::ops::Bound::Excluded(c) => ids.partition_point(|id| id <= *c),
                _ => 0,
            };
            Box::new(
                ids[from..]
                    .iter()
                    .filter_map(|id| p.derived.entities.get_key_value(id)),
            )
        }
        None => Box::new(
            p.derived
                .entities
                .range::<String, _>((lower, std::ops::Bound::Unbounded)),
        ),
    };
    start
        .filter(|(_, e)| {
            q.kind
                .as_deref()
                .is_none_or(|k| k.eq_ignore_ascii_case(&e.kind))
        })
        // A title that not everybody may read is compared in `Listing::names`, for who may.
        .filter(|(id, e)| {
            needle
                .as_ref()
                .is_none_or(|n| restricts_title(s, &e.kind) || names(id, &e.fields, n))
        })
        .map(|(id, _)| id)
        .collect()
}

/// Whether the id or the title of an entity with these `fields` contains `needle`.
fn names(id: &str, fields: &serde_json::Map<String, Value>, needle: &str) -> bool {
    let title = fields.get("title").and_then(Value::as_str);
    id.to_lowercase().contains(needle)
        || title.is_some_and(|title| title.to_lowercase().contains(needle))
}

/// Whether some who may view an entity of `kind` may not read its title.
fn restricts_title(s: &AppState, kind: &str) -> bool {
    let kind = s.manifest.kinds.iter().find(|k| k.name == kind);
    let title = kind.and_then(|k| k.fields.get("title"));
    Guard::field(title).restricted()
}

/// A filter did more work for one entity than it may.
struct TooMuchWork;

impl From<TooMuchWork> for Response {
    fn from(_: TooMuchWork) -> Self {
        problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            "filter-too-expensive",
            "the filter does too much work for one entity; use fewer nested loops or a simpler pattern",
        )
    }
}

/// A list filter, evaluated against what the caller may see of each entity.
struct ListFilter<'a> {
    s: &'a AppState,
    p: &'a Published,
    caller: &'a Caller,
    question: Question,
    policy: ExprValue,
    truthy: ExprValue,
    wants_scores: bool,
}

impl ListFilter<'_> {
    fn matches(&self, id: &str, v: Visibility) -> Result<bool, TooMuchWork> {
        let (s, p) = (self.s, self.p);
        s.turns.filter();
        let mut visible = Value::Object(s.visible_fields(p, self.caller, id, v, None).unwrap());
        visible["id"] = json!(id);
        let entity = ExprValue::from_json(&visible);
        // `scores['<scorecard>']` = {level, rules: {rule: outcome}}, as the caller may see it.
        let scores = if self.wants_scores {
            ExprValue::from_json(&score_outcomes(s.shape_scores(p, self.caller, id, v)))
        } else {
            ExprValue::from_json(&json!({}))
        };
        let answer = self.question.eval(&[
            ("entity", &entity),
            ("policy", &self.policy),
            ("scores", &scores),
        ]);
        match answer {
            Ok(b) => Ok(b == self.truthy),
            // It does not fit this entity, which therefore is not one of those asked for.
            Err(Unanswered::Failed(_)) => Ok(false),
            Err(Unanswered::TooMuchWork) => Err(TooMuchWork),
        }
    }
}

async fn list_entities(State(s): S, headers: HeaderMap, Query(q): Query<ListQuery>) -> Response {
    if crate::public_catalog::guest(&s, &headers) {
        if q.filter.is_some()
            || q.fields.is_some()
            || q.min_snapshot.is_some()
            || q.include.is_some()
        {
            return problem(
                StatusCode::BAD_REQUEST,
                "public-catalog-query",
                "use search, kind, or pagination for the public catalog",
            );
        }
        return crate::public_catalog::list(
            &s,
            q.kind.as_deref(),
            q.q.as_deref(),
            q.cursor.as_deref(),
            q.limit,
        );
    }
    let relations = match q.include.as_deref() {
        None => false,
        Some("relations") => true,
        Some(other) => {
            return problem(
                StatusCode::BAD_REQUEST,
                "bad-include",
                format!("include={other}: the one value is relations"),
            );
        }
    };
    list_authenticated_entities(s, headers, q, relations).await
}

async fn list_authenticated_entities(
    s: Arc<AppState>,
    headers: HeaderMap,
    q: ListQuery,
    relations: bool,
) -> Response {
    let caller = match s.caller(&headers).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let p = match snapshot_for(&s, q.min_snapshot.as_deref()).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    // Even parsing a filter is work. So is asking for permission to compare titles.
    let mut kinds = s.manifest.kinds.iter();
    let slow =
        q.filter.is_some() || q.q.is_some() && kinds.any(|kind| restricts_title(&s, &kind.name));
    let turn = match slow {
        true => match s.turns.start(&caller.user, s.config.filter_page).await {
            Ok(turn) => Some(turn),
            Err(refused) => return refused.answer(),
        },
        false => None,
    };
    let filter = match q.filter.as_deref().map(Question::compile).transpose() {
        Ok(f) => f,
        Err(e) => {
            return problem(
                StatusCode::BAD_REQUEST,
                "bad-filter",
                format!("the filter cannot be used: {e}"),
            );
        }
    };
    let candidates = list_candidates(&s, &p, &q, filter.as_ref());
    let matcher = filter.map(|question| ListFilter {
        s: &s,
        p: &p,
        caller: &caller,
        question,
        policy: ExprValue::from_json(&Value::Object(s.manifest.policies.clone())),
        truthy: ExprValue::from_json(&Value::Bool(true)),
        wants_scores: q.filter.as_deref().is_some_and(|f| f.contains("scores")),
    });
    let mut listing = Listing {
        s: &s,
        p: &p,
        caller: &caller,
        fields: q
            .fields
            .as_deref()
            .map(|f| f.split(',').map(str::trim).collect()),
        limit: q.limit.unwrap_or(100).clamp(1, 1000),
        needle: q.q.as_deref().map(str::to_lowercase),
        matcher,
        turn,
        items: Vec::new(),
        seen: None,
    };
    let next = match listing.fill(candidates.into_iter()).await {
        Ok(next) => next,
        Err(r) => return r,
    };
    // The rest needs no turn: let the next filter run.
    let Listing { items, .. } = listing;
    page(&s, &p, &caller, items, next, relations).await
}

/// One page of a list while it is filled.
struct Listing<'a> {
    s: &'a AppState,
    p: &'a Published,
    caller: &'a Caller,
    fields: Option<Vec<&'a str>>,
    limit: usize,
    needle: Option<String>,
    matcher: Option<ListFilter<'a>>,
    /// Only a list that may take long needs one.
    turn: Option<Turn<'a>>,
    items: Vec<Value>,
    /// The last entity that is dealt with. The caller may view it, so a cursor may name it.
    seen: Option<&'a str>,
}

impl<'a> Listing<'a> {
    /// Fill the page from `candidates`. Returns the cursor of the next one, if there is more. A
    /// page whose turn ends is not full and has a cursor too: the caller goes on from there.
    async fn fill(
        &mut self,
        mut candidates: impl Iterator<Item = &'a String>,
    ) -> Result<Option<String>, Response> {
        loop {
            // Few at a time, so a page stops reading candidates once it is full.
            let ids: Vec<&str> = candidates.by_ref().take(200).map(String::as_str).collect();
            if ids.is_empty() {
                return Ok(None);
            }
            let Some(visibility) = self.visibility(&ids).await? else {
                return Ok(self.seen.map(str::to_owned));
            };
            for (id, v) in ids.into_iter().zip(visibility) {
                if !v.view {
                    continue;
                }
                if self.matches(id, v)? {
                    if self.items.len() == self.limit {
                        let last = self.items.last();
                        return Ok(last.and_then(|v| v["id"].as_str().map(str::to_owned)));
                    }
                    self.add(id, v);
                }
                self.seen = Some(id);
                if let Some(turn) = &mut self.turn
                    && !turn.goes_on().await
                {
                    return Ok(self.seen.map(str::to_owned));
                }
            }
        }
    }

    /// What the caller may see of `ids`, or `None` when the turn is over. The filter runs after
    /// this and only on what the caller may view: anything else could show in how long the answer
    /// takes.
    async fn visibility(&mut self, ids: &[&str]) -> Result<Option<Vec<Visibility>>, Response> {
        if let Some(turn) = &mut self.turn {
            if turn.is_over() && self.seen.is_some() {
                return Ok(None);
            }
            turn.ask(ids.len());
        }
        let visibility = self.s.visibility(self.caller, ids).await?;
        if let Some(turn) = &mut self.turn
            && let Err(refused) = turn.resume().await
        {
            return match self.seen {
                Some(_) => Ok(None),
                None => Err(refused.answer()),
            };
        }
        Ok(Some(visibility))
    }

    /// Whether the id or the title contains the text asked for, as far as the caller may read them.
    fn names(&self, id: &str, v: Visibility) -> bool {
        let Some(needle) = &self.needle else {
            return true;
        };
        let title = Some(&["title"][..]);
        let fields = self.s.visible_fields(self.p, self.caller, id, v, title);
        fields.is_some_and(|fields| names(id, &fields, needle))
    }

    fn matches(&self, id: &str, v: Visibility) -> Result<bool, TooMuchWork> {
        if !self.names(id, v) {
            return Ok(false);
        }
        let Some(matcher) = &self.matcher else {
            return Ok(true);
        };
        matcher.matches(id, v)
    }

    fn add(&mut self, id: &str, v: Visibility) {
        let shaped = self
            .s
            .shape_entity(self.p, self.caller, id, v, self.fields.as_deref());
        self.items.push(shaped.unwrap());
    }
}

/// A list page, with each item's relations when asked for.
async fn page(
    s: &AppState,
    p: &Published,
    caller: &crate::access::Caller,
    mut items: Vec<Value>,
    next: Option<String>,
    relations: bool,
) -> Response {
    if relations && let Err(r) = with_relations(s, p, caller, &mut items).await {
        return r;
    }
    with_snapshot(
        p,
        json!({"snapshot": p.snapshot_id, "items": items, "next_cursor": next}),
    )
}

/// Group visible relations by name, retaining empty declared inbound lists.
async fn with_relations(
    s: &AppState,
    p: &Published,
    caller: &crate::access::Caller,
    items: &mut [Value],
) -> Result<(), Response> {
    let ids: std::collections::BTreeSet<&str> = items
        .iter()
        .filter_map(|item| item["id"].as_str())
        .filter(|id| p.derived.entities.contains_key(*id))
        .collect();
    let mut relations = readable_relations(s, p, caller, &ids, Incoming::Declared).await?;
    for item in items {
        let Some(id) = item["id"].as_str() else {
            continue;
        };
        let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (rel, target) in relations.outbound.remove(id).unwrap_or_default() {
            out.entry(rel.into_name()).or_default().push(target);
        }
        let mut into: BTreeMap<String, Vec<String>> = p
            .derived
            .entities
            .get(id)
            .into_iter()
            .flat_map(|entity| entity.inbound.keys())
            .map(|rel| (rel.clone(), Vec::new()))
            .collect();
        for (rel, source) in relations.inbound.remove(id).unwrap_or_default() {
            into.entry(rel.into_name()).or_default().push(source);
        }
        item["inbound"] = json!(into);
        item["outbound"] = json!(out);
    }
    Ok(())
}

/// One authenticated entity read. Keep the visibility decision with the snapshot
/// it describes. The router retries the whole read if publication races it.
pub(crate) struct EntityRead<'a> {
    state: &'a AppState,
    id: &'a str,
    pub(crate) caller: Caller,
    pub(crate) snapshot: Arc<Published>,
    pub(crate) visibility: Visibility,
}

impl EntityRead<'_> {
    pub(crate) fn visibility(&self) -> Visibility {
        self.visibility
    }

    pub(crate) fn shaped(&self, fields: Option<&[&str]>) -> Option<Value> {
        self.state.shape_entity(
            &self.snapshot,
            &self.caller,
            self.id,
            self.visibility,
            fields,
        )
    }

    pub(crate) fn scores(&self) -> Map<String, Value> {
        self.state
            .shape_scores(&self.snapshot, &self.caller, self.id, self.visibility)
    }
}

pub(crate) fn missing_entity(id: &str) -> Response {
    problem(
        StatusCode::NOT_FOUND,
        "not-found",
        format!("no entity {id}"),
    )
}

pub(crate) async fn read_entity<'a>(
    state: &'a AppState,
    headers: &HeaderMap,
    id: &'a str,
    min: Option<&str>,
) -> Result<EntityRead<'a>, Response> {
    let caller = state.caller(headers).await?;
    let snapshot = snapshot_for(state, min).await?;
    let visibility = state.visibility(&caller, &[id]).await?[0];
    if !visibility.view || !snapshot.derived.entities.contains_key(id) {
        return Err(missing_entity(id));
    }
    Ok(EntityRead {
        state,
        id,
        caller,
        snapshot,
        visibility,
    })
}

#[derive(Deserialize)]
struct GetQuery {
    min_snapshot: Option<String>,
    /// Comma-separated fields to return (default: every visible field).
    fields: Option<String>,
}

async fn get_entity(
    State(s): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<GetQuery>,
) -> Result<Response, Response> {
    let read = read_entity(&s, &headers, &id, q.min_snapshot.as_deref()).await?;
    let fields: Option<Vec<&str>> = q
        .fields
        .as_deref()
        .map(|f| f.split(',').map(str::trim).collect());
    let mut body = read
        .shaped(fields.as_deref())
        .ok_or_else(|| missing_entity(&id))?;
    with_relations(
        &s,
        &read.snapshot,
        &read.caller,
        std::slice::from_mut(&mut body),
    )
    .await?;
    body["snapshot"] = json!(read.snapshot.snapshot_id);
    // For a program that keeps data of its own about the entity, and shows it to the owners only.
    body["caller"] = json!({"seesOwnerFacet":
        read.visibility.allows(&read.caller.reader, crate::access::Guard::rule(Some("owner")))});
    Ok(with_snapshot(&read.snapshot, body))
}

#[derive(Deserialize)]
struct PageQuery {
    #[serde(rename = "as")]
    as_user: Option<String>,
}

/// A deep link names the visible entity before the Astro document loads its Vue app.
async fn entity_page(
    State(s): S,
    mut headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<PageQuery>,
) -> Response {
    if crate::public_catalog::guest(&s, &headers) {
        return crate::public_catalog::entity(&s, &id, true);
    }
    if headers.get("x-seikika-user").is_none()
        && let Some(user) = q.as_user.as_deref().filter(|u| !u.is_empty())
        && let Ok(value) = HeaderValue::from_str(user)
    {
        headers.insert("x-seikika-user", value);
    }
    let entity = match read_entity(&s, &headers, &id, None).await {
        Ok(read) => read.shaped(None),
        Err(r) if r.status() == StatusCode::NOT_FOUND => None,
        // The page asks the reader to sign in. A link from another site lands here signed out even
        // with a live session, whose cookie is `SameSite=Strict`; the page's own requests carry it.
        Err(r) if r.status() == StatusCode::UNAUTHORIZED && s.authn.sign_in().is_some() => {
            return crate::ui::shell();
        }
        Err(r) => return r,
    };
    let Some(entity) = entity else {
        return problem(StatusCode::NOT_FOUND, "not-found", "no entity");
    };
    let fields = &entity["fields"];
    let title = fields["title"]
        .as_str()
        .or_else(|| fields["displayName"].as_str())
        .or_else(|| fields["name"].as_str())
        .unwrap_or(&id);
    let owner = fields["ownership"]["owner"]
        .as_str()
        .or_else(|| fields["owner"].as_str());
    crate::ui::entity(title, owner)
}

async fn entity_scorecards(
    State(s): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<SnapQuery>,
) -> Result<Response, Response> {
    let read = read_entity(&s, &headers, &id, q.min_snapshot.as_deref()).await?;
    Ok(with_snapshot(
        &read.snapshot,
        json!({"entity": id, "snapshot": read.snapshot.snapshot_id, "scorecards": read.scores()}),
    ))
}

/// The entity view (`seikika.com/view/v1`) as the caller may see it.
async fn entity_view(
    State(s): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<SnapQuery>,
) -> Result<Response, Response> {
    let read = read_entity(&s, &headers, &id, q.min_snapshot.as_deref()).await?;
    let entity = read.shaped(None).ok_or_else(|| missing_entity(&id))?;
    let (outbound, inbound) = relation_arrays(
        &s,
        &read.snapshot,
        &read.caller,
        &id,
        Incoming::Declared,
        None,
    )
    .await?;
    let relations = json!({"in": inbound, "out": outbound});
    let mut body = crate::view::entity_view(&s.manifest, &entity, &read.scores(), relations);
    body["snapshot"] = json!(read.snapshot.snapshot_id);
    Ok(with_snapshot(&read.snapshot, body))
}

#[derive(Deserialize)]
struct NativeBody {
    value: Value,
    reason: Option<String>,
}

async fn put_native(
    State(s): S,
    Path((id, field)): Path<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<NativeBody>,
) -> Response {
    let snapshot = s.snapshot();
    let caller = match s.caller(&headers).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let Some(p) = snapshot else {
        return crate::routes::synchronizing();
    };
    let Ok(mut guard) = s.guard_permissions(&p).await else {
        return crate::routes::synchronizing();
    };
    let visible = match s.visibility(&caller, &[id.as_str()]).await {
        Ok(v) => v[0].view || caller.reader.admin,
        Err(r) => return r,
    };
    // An entity the caller may not see is answered as one that does not exist.
    let Some(e) = p.derived.entities.get(&id).filter(|_| visible) else {
        return problem(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("no entity {id}"),
        );
    };
    let kind = s
        .manifest
        .kinds
        .iter()
        .find(|k| k.name == e.kind)
        .expect("entity kinds come from the manifest");
    let sources = kind
        .sources
        .fields
        .get(&field)
        .unwrap_or(&kind.sources.default);
    if !sources.iter().any(|x| x == "native") {
        return problem(
            StatusCode::CONFLICT,
            "not-native",
            format!(
                "{}.{field} is not a native field; its sources are {sources:?}",
                e.kind
            ),
        );
    }
    let may = if caller.reader.admin {
        true
    } else {
        match s.allowed(&caller, "can_edit", &id).await {
            Ok(allowed) => allowed,
            Err(response) => return response,
        }
    };
    if !may {
        return problem(
            StatusCode::FORBIDDEN,
            "forbidden",
            format!(
                "{} may not edit native fields of {id} (needs `can_edit` or portal admin)",
                caller.user
            ),
        );
    }
    let revision = headers
        .get(header::IF_MATCH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim_matches('"').parse::<u64>().ok());
    let author = Some(caller.user.clone());
    let write = NativeValue {
        entity: id,
        field,
        value: body.value,
        revision: revision.map_or(0, |r| r + 1),
        author,
        at: None,
        reason: body.reason,
    };
    let writing = async {
        match &mut guard.database {
            Some(database) => database.put_native(vec![write]).await,
            None => s.store.put_native(vec![write]).await,
        }
    };
    let result = s.in_reach(writing).await;
    match result {
        Ok(version) => {
            s.changed.notify_one();
            (
                StatusCode::ACCEPTED,
                Json(json!({"input_version": version})),
            )
                .into_response()
        }
        Err(seikika_store::StoreError::Conflict(m)) => {
            problem(StatusCode::PRECONDITION_FAILED, "revision-conflict", m)
        }
        Err(e) => store_problem(&e),
    }
}

/// The answer to a read whose permission checks got no answer. OpenFGA is started again when it
/// stops, so this passes.
pub(crate) fn unanswered(cause: &str) -> Response {
    if cause == crate::access::MOVED {
        tracing::debug!(cause, "a read is made again");
    } else {
        tracing::warn!(cause, "a permission check got no answer");
    }
    problem(
        StatusCode::SERVICE_UNAVAILABLE,
        "authz-unavailable",
        "permissions cannot be checked right now; try again",
    )
}

/// The answer to a write that was not stored. One that may work later is a 503, so the caller
/// sends it again; the database's own words are for the log.
pub(crate) fn store_problem(error: &seikika_store::StoreError) -> Response {
    use seikika_store::StoreError;
    match error {
        StoreError::Unavailable(cause) => {
            tracing::warn!(cause, "the database refused a write for now");
            problem(
                StatusCode::SERVICE_UNAVAILABLE,
                "store-unavailable",
                "the portal's database cannot store this now; send it again",
            )
        }
        StoreError::Changed(what) => problem(StatusCode::CONFLICT, "record-changed", what.clone()),
        // Another instance took over while this one was writing.
        StoreError::Conflict(_) => crate::connectors::not_leading(),
        _ => problem(
            StatusCode::INTERNAL_SERVER_ERROR,
            "store",
            error.to_string(),
        ),
    }
}

/// The connector a request comes from: a configured bearer token, or (dev mode) a header.
pub fn connector_of(s: &AppState, headers: &HeaderMap) -> Option<String> {
    connector_from(&s.config, headers)
}

/// [`connector_of`] for one server configuration.
fn connector_from(config: &crate::state::Config, headers: &HeaderMap) -> Option<String> {
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    if let Some(tok) = bearer
        && let Some(name) = connector_for_token(&config.connector_tokens, tok)
    {
        return Some(name.to_owned());
    }
    if config.auth_mode == "dev" {
        return headers
            .get("x-seikika-connector")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
    }
    None
}

/// The connector whose configured token is `presented`, the first one when several match.
///
/// Each comparison is constant-time over SHA-256 digests, so it takes the same time whatever
/// the presented token's length or how much of it matches; and every configured token is
/// compared, with no early return, so the time does not depend on where a match sits in the list.
fn connector_for_token<'a>(tokens: &'a [(String, String)], presented: &str) -> Option<&'a str> {
    let presented = Sha256::digest(presented.as_bytes());
    let mut found = None;
    for (name, token) in tokens {
        let stored = Sha256::digest(token.as_bytes());
        let equal = verify_slices_are_equal(&stored, &presented).is_ok();
        if equal && found.is_none() {
            found = Some(name.as_str());
        }
    }
    found
}

/// How long the sender of a batch waits for an answer. Many give up after 30 s.
const INGEST_ANSWER: Duration = Duration::from_secs(27);
/// How long a batch waits until it may change anything. After that it is refused for good.
const INGEST_TURN: Duration = Duration::from_secs(20);

/// The largest batch: one record can take as much as a frame of a connector in the image.
const MAX_BATCH: usize = seikika_connect::stdio::MAX_FRAME_BYTES;

async fn ingest(State(s): S, headers: HeaderMap, body: axum::body::Body) -> Response {
    let Some(connector) = connector_of(&s, &headers) else {
        return problem(
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
            "ingest needs a connector token",
        );
    };
    let Ok(body) = axum::body::to_bytes(body, MAX_BATCH).await else {
        return problem(
            StatusCode::PAYLOAD_TOO_LARGE,
            "batch-too-large",
            format!("a batch takes at most {MAX_BATCH} bytes; send it in parts"),
        );
    };
    let mut messages = match seikika_connect::core::check::parse_batch(&body) {
        Ok(m) => m,
        Err(e) => return problem(StatusCode::BAD_REQUEST, "bad-json", e),
    };
    // Once accepted for processing, finish even if the connector loses the response.
    for message in &mut messages {
        crate::connectors::without_nul(&connector, message);
    }
    let mut applying = tokio::spawn(route_ingest(s, connector, headers, messages));
    match tokio::time::timeout(INGEST_ANSWER, &mut applying).await {
        Err(_) => problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "ingest-unconfirmed",
            "the portal could not confirm this batch in time and may still apply it: send it again",
        ),
        Ok(Ok(response)) => response,
        Ok(Err(error)) => {
            tracing::error!(%error, "connector ingest task failed");
            problem(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ingest",
                "connector ingest failed",
            )
        }
    }
}

/// Apply a remote connector's batch here, or pass it to the instance that leads.
async fn route_ingest(
    s: Arc<AppState>,
    connector: String,
    headers: HeaderMap,
    messages: Vec<Value>,
) -> Response {
    let numbered = (
        header(&headers, "seikika-instance"),
        header(&headers, "seikika-batch"),
    );
    match tokio::time::timeout(INGEST_TURN, s.control.lead()).await {
        Ok(Some(lead)) => return apply_ingest(&s, &lead, &connector, numbered, messages).await,
        Ok(None) => {}
        Err(_) => return crate::connectors::not_leading(),
    }
    match crate::control::relay_ingest(&s, &connector, numbered, &messages).await {
        Ok(reply) => response_from(&reply),
        Err(e) => {
            tracing::warn!(connector, error = %e, "could not pass a connector batch on");
            crate::connectors::not_leading()
        }
    }
}

/// The headers of an ingest response a connector reads.
const INGEST_HEADERS: [&str; 3] = ["content-type", "retry-after", "seikika-batch-expected"];

/// `r` as the document one instance hands another.
pub(crate) async fn response_document(r: Response) -> Result<Value, String> {
    let (parts, body) = r.into_parts();
    let body = axum::body::to_bytes(body, usize::MAX)
        .await
        .map_err(|e| e.to_string())?;
    let headers: serde_json::Map<String, Value> = INGEST_HEADERS
        .iter()
        .filter_map(|k| Some(((*k).to_owned(), json!(header(&parts.headers, k)?))))
        .collect();
    Ok(json!({"status": parts.status.as_u16(), "headers": headers,
              "body": String::from_utf8_lossy(&body)}))
}

/// The response [`response_document`] described.
fn response_from(doc: &Value) -> Response {
    let status = doc["status"]
        .as_u64()
        .and_then(|n| StatusCode::from_u16(u16::try_from(n).ok()?).ok());
    let Some(status) = status else {
        return crate::connectors::not_leading();
    };
    let mut r = (status, doc["body"].as_str().unwrap_or_default().to_owned()).into_response();
    for k in INGEST_HEADERS {
        if let Some(v) = doc["headers"][k].as_str().and_then(|v| v.parse().ok()) {
            r.headers_mut().insert(k, v);
        }
    }
    r
}

/// Apply a remote connector's batch as the leader, and store what it changed before answering.
/// `numbered` holds the connector's instance and batch number headers.
pub(crate) async fn apply_ingest(
    s: &Arc<AppState>,
    lead: &crate::control::Lead<'_>,
    connector: &str,
    numbered: (Option<&str>, Option<&str>),
    messages: Vec<Value>,
) -> Response {
    let n = messages.len();
    let registered = messages.iter().any(|m| m["type"] == "register");
    // A resent registration still gets its `welcome`: the first answer may be the one lost.
    let welcome = async || match registered {
        true => Some(crate::connectors::welcome(s, connector).await),
        false => None,
    };
    let mut reserved = match batch_number(s, connector, numbered, welcome().await) {
        Ok(n) => n.map(|(instance, seq)| Reserved {
            s: s.clone(),
            connector: connector.to_owned(),
            instance,
            seq,
            settled: false,
        }),
        Err(r) => {
            // The first answer to a duplicate may have failed before its effects were stored.
            return match crate::connectors::stored(s, lead, connector).await {
                Ok(()) => *r,
                Err(unstored) => unstored,
            };
        }
    };
    let result = crate::connectors::ingest_numbered(s, lead, connector, messages, None).await;
    // An invalid batch is consumed like an applied one; a storage failure is not, so a resend
    // with the same number applies (the guard releases it).
    let consumed = result
        .as_ref()
        .map_or_else(|r| r.status().is_client_error(), |_| true);
    if let Some(r) = reserved.as_mut().filter(|_| consumed) {
        s.hub.commit_batch(&r.connector, &r.instance, r.seq);
        r.settled = true;
    }
    if let Err(unstored) = crate::connectors::stored(s, lead, connector).await {
        return unstored;
    }
    match result {
        Ok(version) => {
            let mut body = json!({"input_version": version, "accepted": n});
            if let Some(w) = welcome().await {
                body["welcome"] = w;
            }
            (StatusCode::ACCEPTED, Json(body)).into_response()
        }
        Err(r) => r,
    }
}

/// `batch_sequence`: a connector that numbers its batches gets each applied once, in order.
/// Returns the batch's instance and number to apply, or the response for a duplicate, a gap or
/// a bad number. A duplicate's answer carries `welcome` when given one.
fn batch_number(
    s: &AppState,
    connector: &str,
    (instance, batch): (Option<&str>, Option<&str>),
    welcome: Option<Value>,
) -> Result<Option<(String, u64)>, Box<Response>> {
    let (instance, seq) = match (instance, batch.map(str::parse::<u64>)) {
        (Some(instance), Some(Ok(seq))) if seq > 0 => (instance.to_owned(), seq),
        (_, None) => return Ok(None),
        _ => {
            return Err(Box::new(problem(
                StatusCode::BAD_REQUEST,
                "bad-batch-number",
                "Seikika-Batch needs a positive integer and Seikika-Instance the connector's instance",
            )));
        }
    };
    match s.hub.batch(connector, &instance, seq) {
        seikika_connect::hub::Batch::Apply => Ok(Some((instance, seq))),
        seikika_connect::hub::Batch::Duplicate => {
            let mut body = json!({"accepted": 0, "duplicate": true});
            if let Some(w) = welcome {
                body["welcome"] = w;
            }
            Err(Box::new((StatusCode::OK, Json(body)).into_response()))
        }
        seikika_connect::hub::Batch::Busy => {
            let mut r = problem(
                StatusCode::SERVICE_UNAVAILABLE,
                "batch-in-progress",
                format!("batch {seq} is being applied by another request: try again shortly"),
            );
            r.headers_mut()
                .insert("retry-after", axum::http::HeaderValue::from_static("1"));
            Err(Box::new(r))
        }
        seikika_connect::hub::Batch::Gap { expected } => {
            let mut r = problem(
                StatusCode::CONFLICT,
                "batch-out-of-order",
                format!("batch {seq} arrived before batch {expected}: resend from {expected}"),
            );
            r.headers_mut().insert(
                "seikika-batch-expected",
                expected
                    .to_string()
                    .parse()
                    .expect("a number is a header value"),
            );
            Err(Box::new(r))
        }
    }
}

/// A batch number [`batch_number`] reserved. Unless the request commits it, dropping the guard
/// releases it: a client that hangs up mid-request drops the handler, and its number must not
/// stay reserved.
struct Reserved {
    s: Arc<AppState>,
    connector: String,
    instance: String,
    seq: u64,
    settled: bool,
}

impl Drop for Reserved {
    fn drop(&mut self) {
        if !self.settled {
            self.s
                .hub
                .release_batch(&self.connector, &self.instance, self.seq);
        }
    }
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

/// The reference-format outputs of the current snapshot (operator export for differential checks).
async fn ops_derived(State(s): S, headers: HeaderMap, Query(q): Query<SnapQuery>) -> Response {
    match s.caller(&headers).await {
        Ok(c) if c.reader.admin => {}
        Ok(c) => {
            return problem(
                StatusCode::FORBIDDEN,
                "forbidden",
                format!("{} is not a portal admin", c.user),
            );
        }
        Err(r) => return r,
    }
    let p = match snapshot_for(&s, q.min_snapshot.as_deref()).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let files: Map<String, Value> = p
        .derived
        .reference_files()
        .into_iter()
        .map(|(k, v)| (k.to_owned(), Value::String(v)))
        .collect();
    with_snapshot(&p, json!({"snapshot": p.snapshot_id, "files": files}))
}

async fn me(State(s): S, headers: HeaderMap) -> Response {
    match s.caller(&headers).await {
        Ok(c) => Json(
            json!({"user": c.user, "subject": c.subject, "method": c.method, "admin": c.reader.admin}),
        )
        .into_response(),
        Err(r) => r,
    }
}

/// Shaped scorecards reduced to `{card: {level, rules: {rule: outcome}}}` for filters (a redacted
/// part stays a redaction marker, so filters can't probe it).
pub(crate) fn score_outcomes(shaped: serde_json::Map<String, Value>) -> Value {
    let mut out = serde_json::Map::new();
    for (card, c) in shaped {
        let rules = match c.get("rules") {
            Some(r) if r.get("redacted").is_some() => r.clone(),
            Some(r) => Value::Object(
                r.as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, o)| (k.clone(), o["outcome"].clone()))
                    .collect(),
            ),
            None => json!({}),
        };
        out.insert(card, json!({"level": c["level"], "rules": rules}));
    }
    Value::Object(out)
}

#[cfg(test)]
mod coherent_read_tests {
    use super::*;
    use axum::body::Body;
    use futures_util::FutureExt;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tower::ServiceExt;

    static NULL: Value = Value::Null;

    /// Allows everything and counts how often it is asked: the fence, not the answers, is under
    /// test.
    #[derive(Default)]
    struct Allow(Arc<AtomicUsize>);

    #[async_trait::async_trait]
    impl seikika_authz::Authorizer for Allow {
        async fn check(&self, _: &str, _: &str, _: &str) -> Result<bool, String> {
            Ok(true)
        }
        async fn batch_check(&self, checks: &[seikika_authz::Tuple]) -> Result<Vec<bool>, String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(vec![true; checks.len()])
        }
        async fn list_objects(&self, _: &str, _: &str, _: &str) -> Result<Vec<String>, String> {
            Ok(Vec::new())
        }
        fn model(&self) -> &Value {
            &NULL
        }
        async fn sync_tuples(
            &self,
            _: &[seikika_authz::Tuple],
            _: &[seikika_authz::Tuple],
        ) -> Result<(), String> {
            Ok(())
        }
    }

    fn published(id: &str) -> Arc<Published> {
        Arc::new(Published {
            snapshot_id: id.into(),
            permission_generation: 0,
            derived: Default::default(),
            input_version: 1,
            recompute: Default::default(),
            published_at: std::time::SystemTime::now(),
            epoch: String::new(),
            store: "memory",
            as_of: None,
            decisions: None,
            by_field: Default::default(),
            parts: Default::default(),
        })
    }

    fn portal(authz: Allow) -> Arc<AppState> {
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:operators", "seikika": "0.2"},
            "kinds": [],
        });
        crate::app_state_with(
            serde_json::from_value(document.clone()).unwrap(),
            &document,
            Arc::new(seikika_store::SharedMem(Default::default())),
            None,
            Default::default(),
            seikika_authz::authn::Authenticator::new(
                seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
                None,
            ),
            Some(Arc::new(authz)),
        )
    }

    #[tokio::test]
    async fn a_read_whose_snapshot_was_replaced_asks_for_no_more_permissions() {
        let asked = Arc::new(AtomicUsize::new(0));
        let state = portal(Allow(asked.clone()));
        state.current.send_replace(Some(published("2.new")));
        let checks = [("user:ann".into(), "can_view".into(), "service:a".into())];
        let fenced = |id: &str| {
            let (state, checks) = (state.clone(), checks.clone());
            let read = async move { state.decide(&checks).await };
            crate::access::FENCE.scope((id.to_owned(), 0), read)
        };
        assert_eq!(fenced("1.old").await, Err(crate::access::MOVED.into()));
        assert_eq!(asked.load(Ordering::SeqCst), 0);
        assert_eq!(fenced("2.new").await, Ok(vec![true]));
        // A write is not fenced: it asks for the permissions as they are now.
        assert_eq!(state.decide(&checks).await, Ok(vec![true]));
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_permission_the_model_does_not_define_is_nobodys() {
        let asked = Arc::new(AtomicUsize::new(0));
        let state = portal(Allow(asked.clone()));
        state.current.send_replace(Some(published("1.a")));
        let caller = crate::access::Caller {
            user: "user:ann".into(),
            subject: "ann".into(),
            method: "dev",
            reader: crate::access::Reader {
                admin: true,
                ..Default::default()
            },
        };
        let allowed = state.allowed(&caller, "can_refresh", "service:a").await;
        assert!(matches!(allowed, Ok(false)));
        assert_eq!(asked.load(Ordering::SeqCst), 0);
    }

    /// Reads that can cost as much as the catalog is large wait behind their caller's others.
    #[tokio::test(start_paused = true)]
    async fn a_costly_read_takes_a_turn_of_its_caller() {
        let state = portal(Allow::default());
        state.current.send_replace(Some(published("1.a")));
        let limit = state.config.filter_page;
        let mut costly = state.turns.start("user:ann", limit).await.unwrap();
        costly.ask(1_000_000);
        // As many as she may have, all of them waiting for permissions.
        let mut hers = Vec::new();
        while let Ok(mut turn) = state.turns.start("user:ann", limit).await {
            turn.ask(1);
            hers.push(turn);
        }
        for path in [
            "/v1/entities?filter=true",
            "/v1/views/home",
            "/v1/scorecards",
        ] {
            let get = async |user: &str| {
                let request = axum::http::Request::get(path).header("x-seikika-user", user);
                let request = request.body(axum::body::Body::empty()).unwrap();
                let answer = tower::ServiceExt::oneshot(router(state.clone()), request).await;
                answer.unwrap().status().as_u16()
            };
            assert_eq!((get("ann").await, get("bob").await), (429, 200), "{path}");
        }
    }

    #[tokio::test]
    async fn a_read_built_on_a_replaced_snapshot_is_built_again_on_the_new_one() {
        let state = portal(Allow::default());
        state.current.send_replace(Some(published("1.old")));
        // The first time through, the handler takes the snapshot, then waits while a newer one
        // is published, and answers with what it took: a stale answer.
        let (parked, on_parked) = tokio::sync::oneshot::channel();
        let parked = Arc::new(Mutex::new(Some(parked)));
        let go = Arc::new(tokio::sync::Notify::new());
        let calls = Arc::new(AtomicUsize::new(0));
        let handler = {
            let (go, calls) = (go.clone(), calls.clone());
            move |State(s): S| async move {
                let p = s.snapshot().unwrap();
                if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                    let _ = parked.lock().unwrap().take().unwrap().send(());
                    go.notified().await;
                }
                p.snapshot_id.clone()
            }
        };
        let app = Router::new()
            .route("/v1/probe", get(handler))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                coherent_read,
            ))
            .with_state(state.clone());
        let request = axum::http::Request::get("/v1/probe")
            .body(Body::empty())
            .unwrap();
        let read = tokio::spawn(app.oneshot(request));
        on_parked.await.unwrap();
        state.current.send_replace(Some(published("2.new")));
        go.notify_one();
        let response = read.await.unwrap().unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(&body[..], b"2.new", "the answer built on 1.old was served");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_read_that_arrives_before_the_first_snapshot_waits_for_it() {
        let state = portal(Allow::default());
        let read = {
            let state = state.clone();
            tokio::spawn(async move { coherent(&state, None, async || "read").await.ok() })
        };
        tokio::task::yield_now().await;
        assert!(!read.is_finished());
        state.current.send_replace(Some(published("1.first")));
        assert_eq!(read.await.unwrap(), Some("read"));
    }

    #[tokio::test(start_paused = true)]
    async fn a_read_slower_than_the_publications_ends_and_one_that_met_a_few_is_answered() {
        for (publications, answered) in [(COHERENT_TRIES - 1, true), (usize::MAX, false)] {
            let state = portal(Allow::default());
            state.current.send_replace(Some(published("1.first")));
            let made = AtomicUsize::new(0);
            let read = async || {
                tokio::time::sleep(2 * COHERENT_WAIT).await;
                let n = made.fetch_add(1, Ordering::SeqCst);
                if n < publications {
                    let next = published(&format!("{}.next", n + 2));
                    state.current.send_replace(Some(next));
                }
            };
            let answer = coherent(&state, None, read).await;
            assert_eq!(answer.is_ok(), answered);
            assert_eq!(made.load(Ordering::SeqCst), COHERENT_TRIES);
        }
    }

    #[tokio::test]
    async fn a_read_waits_for_no_snapshot_that_may_not_be_published() {
        let state = portal(Allow::default());
        state.policy_refused.store(true, Ordering::Relaxed);
        let answer = coherent(&state, None, async || "read").now_or_never();
        assert!(answer.expect("no wait").is_err());
    }
}

#[cfg(test)]
mod connector_token_tests {
    use super::*;
    use crate::state::Config;

    fn tokens() -> Vec<(String, String)> {
        vec![
            ("github".into(), "tok-github-1".into()),
            ("scim".into(), "tok-scim-22".into()),
        ]
    }

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (name, value) in pairs {
            h.insert(*name, HeaderValue::from_str(value).unwrap());
        }
        h
    }

    #[test]
    fn a_configured_token_names_its_connector() {
        assert_eq!(
            connector_for_token(&tokens(), "tok-github-1"),
            Some("github")
        );
        assert_eq!(connector_for_token(&tokens(), "tok-scim-22"), Some("scim"));
    }

    #[test]
    fn a_wrong_or_wrong_length_token_names_no_connector() {
        for presented in [
            "tok-github-2",
            "tok-github-1x",
            "tok-github-",
            "",
            "tok-scim-22 ",
            "TOK-GITHUB-1",
        ] {
            assert_eq!(
                connector_for_token(&tokens(), presented),
                None,
                "{presented:?}"
            );
        }
        assert_eq!(connector_for_token(&[], "tok-github-1"), None);
    }

    #[test]
    fn the_first_of_two_entries_with_one_token_wins() {
        let mut t = tokens();
        t.push(("other".into(), "tok-github-1".into()));
        assert_eq!(connector_for_token(&t, "tok-github-1"), Some("github"));
    }

    #[test]
    fn a_bearer_token_identifies_a_connector_in_any_mode() {
        let mut config = Config {
            auth_mode: "oidc".into(),
            connector_tokens: tokens(),
            ..Config::default()
        };
        let bearer = headers(&[("authorization", "Bearer tok-scim-22")]);
        assert_eq!(connector_from(&config, &bearer).as_deref(), Some("scim"));
        let wrong = headers(&[("authorization", "Bearer tok-scim-2")]);
        assert_eq!(connector_from(&config, &wrong), None);
        let not_bearer = headers(&[("authorization", "tok-scim-22")]);
        assert_eq!(connector_from(&config, &not_bearer), None);
        config.auth_mode = "dev".into();
        assert_eq!(connector_from(&config, &bearer).as_deref(), Some("scim"));
    }

    #[test]
    fn only_dev_mode_trusts_the_connector_header() {
        let mut config = Config {
            connector_tokens: tokens(),
            ..Config::default()
        };
        assert_eq!(config.auth_mode, "dev");
        let named = headers(&[("x-seikika-connector", "things")]);
        assert_eq!(connector_from(&config, &named).as_deref(), Some("things"));
        // A token that matches nothing falls back to the header in dev mode, as before.
        let both = headers(&[
            ("authorization", "Bearer nope"),
            ("x-seikika-connector", "things"),
        ]);
        assert_eq!(connector_from(&config, &both).as_deref(), Some("things"));
        // A matching token wins over the header.
        let token_and_header = headers(&[
            ("authorization", "Bearer tok-github-1"),
            ("x-seikika-connector", "things"),
        ]);
        assert_eq!(
            connector_from(&config, &token_and_header).as_deref(),
            Some("github")
        );
        assert_eq!(connector_from(&config, &HeaderMap::new()), None);

        config.auth_mode = "oidc".into();
        assert_eq!(connector_from(&config, &named), None);
        assert_eq!(connector_from(&config, &both), None);
    }
}
