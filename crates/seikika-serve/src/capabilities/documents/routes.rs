//! `GET /v1/docs`, `/v1/entities/{id}/docs`, `/v1/entities/{id}/docs/{path}` and `/v1/search`.
//! A document the caller may not read answers as one that does not exist.

use super::markdown::{self, Target};
use super::room::Room;
use super::search::{self, Query as Search};
use super::{Document, Documents, Format, openapi};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use seikika_api::capability::{
    AppState, Caller, Published, TooMany, Turn, Visibility, of_snapshot, problem, snapshot_for,
    with_snapshot,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::OwnedSemaphorePermit;

type S = State<Arc<AppState>>;

/// Image data one page may carry, in base64 characters. Later images show their text instead.
const MAX_PAGE_IMAGES: usize = 8 << 20;

/// How long a reader waits for a page while others are read.
const PAGE_WAIT: Duration = Duration::from_secs(10);

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/docs", get(all))
        .route("/v1/search", get(find))
        .route("/v1/entities/{id}/docs", get(index))
        .route("/v1/entities/{id}/docs/{*path}", get(document))
}

#[derive(Deserialize)]
struct Snap {
    min_snapshot: Option<String>,
}

#[derive(Deserialize)]
struct PageQuery {
    min_snapshot: Option<String>,
    /// One operation of an API definition, such as `GET /payments/{id}`.
    operation: Option<String>,
    /// Adds `source_text`, a definition as its author wrote it, for a client that reads it itself.
    #[serde(default)]
    source_text: bool,
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
    /// Comma-separated: `entity`, `page`, `operation`. All of them when left out.
    #[serde(rename = "type")]
    types: Option<String>,
    kind: Option<String>,
    entity: Option<String>,
    limit: Option<usize>,
    min_snapshot: Option<String>,
}

/// A caller's own view of the documents must not be kept by a shared cache.
fn private(p: &Published, body: Value) -> Response {
    unshared(with_snapshot(p, body))
}

fn unshared(mut response: Response) -> Response {
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    response
}

fn missing(what: &str) -> Response {
    problem(StatusCode::NOT_FOUND, "not-found", what)
}

/// The documents of `entity` this caller may read.
async fn readable(
    s: &AppState,
    p: &Published,
    caller: &Caller,
    entity: &str,
) -> Result<Vec<Arc<Document>>, Response> {
    let vis = s.visibility(caller, &[entity]).await?[0];
    if !vis.view || !p.derived.entities.contains_key(entity) {
        return Err(missing(&format!("no entity {entity}")));
    }
    Ok(crate::capabilities::part::<Documents>(p)
        .of(entity)
        .iter()
        .filter(|d| d.readable(&caller.reader, vis))
        .cloned()
        .collect())
}

/// A document in a list. Images are shown by the pages that use them, not listed.
fn listed(document: &Document) -> Option<Value> {
    (document.format() != Format::Image).then(|| {
        let mut body = json!({"path": document.path(), "title": document.title(),
            "section": document.section(), "format": document.format().name()});
        for (name, value) in [
            ("status", document.about().status.as_ref()),
            ("date", document.about().date.as_ref()),
        ] {
            if let Some(value) = value {
                body[name] = value.as_str().into();
            }
        }
        body
    })
}

/// What the caller may see of each of `ids`, which can be most of the catalog.
async fn visible<'a>(
    s: &AppState,
    caller: &Caller,
    turn: &mut Turn<'_>,
    ids: BTreeSet<&'a str>,
) -> Result<HashMap<&'a str, Visibility>, Response> {
    let ids: Vec<&str> = ids.into_iter().collect();
    let mut out = HashMap::with_capacity(ids.len());
    for ids in ids.chunks(500) {
        turn.ask(ids.len());
        out.extend(ids.iter().copied().zip(s.visibility(caller, ids).await?));
        turn.resume().await.map_err(TooMany::answer)?;
        // Answers that are known already let nothing else run.
        tokio::task::yield_now().await;
    }
    Ok(out)
}

/// `GET /v1/docs`: the entities with documents the caller may read.
async fn all(State(s): S, headers: HeaderMap, Query(q): Query<Snap>) -> Response {
    let caller = match s.caller(&headers).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let p = match snapshot_for(&s, q.min_snapshot.as_deref()).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let mut turn = match s.turns.start(&caller.user, s.config.filter_page).await {
        Ok(turn) => turn,
        Err(refused) => return refused.answer(),
    };
    let ids: BTreeSet<&str> = crate::capabilities::part::<Documents>(&p)
        .iter()
        .map(|(id, _)| id.as_str())
        .collect();
    let visible = match visible(&s, &caller, &mut turn, ids).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let items: Vec<Value> = crate::capabilities::part::<Documents>(&p)
        .iter()
        .filter_map(|(id, documents)| {
            let vis = *visible.get(id.as_str())?;
            let shown: Vec<&Arc<Document>> = documents
                .iter()
                .filter(|d| d.format() != Format::Image && d.readable(&caller.reader, vis))
                .collect();
            let first = shown.first()?;
            let title = search::entity_title(&s.manifest, &p, id);
            Some(
                json!({"entity": id, "title": title, "kind": p.derived.entities[id].kind,
                "documents": shown.len(), "first": first.path()}),
            )
        })
        .collect();
    private(&p, json!({"snapshot": p.snapshot_id, "items": items}))
}

/// `GET /v1/entities/{id}/docs`: the entity's navigation.
async fn index(
    State(s): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<Snap>,
) -> Response {
    let caller = match s.caller(&headers).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let p = match snapshot_for(&s, q.min_snapshot.as_deref()).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    match readable(&s, &p, &caller, &id).await {
        Ok(documents) => {
            let items: Vec<Value> = documents.iter().filter_map(|d| listed(d)).collect();
            private(
                &p,
                json!({"snapshot": p.snapshot_id, "entity": id, "items": items}),
            )
        }
        Err(r) => r,
    }
}

/// `GET /v1/entities/{id}/docs/{path}`: one page, definition or operation.
async fn document(
    State(s): S,
    Extension(room): Extension<Arc<Room>>,
    headers: HeaderMap,
    Path((id, path)): Path<(String, String)>,
    Query(q): Query<PageQuery>,
) -> Response {
    let caller = match s.caller(&headers).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let p = match snapshot_for(&s, q.min_snapshot.as_deref()).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let documents = match readable(&s, &p, &caller, &id).await {
        Ok(d) => d,
        Err(r) => return r,
    };
    let Some(found) = documents
        .iter()
        .find(|d| d.path() == path && d.format() != Format::Image)
        .cloned()
    else {
        return missing(&format!("{id} has no document {path}"));
    };
    let mut turn = match s.turns.start(&caller.user, PAGE_WAIT).await {
        Ok(turn) => turn,
        Err(refused) => return refused.answer(),
    };
    let reading = match room_to_read(&room, &mut turn, found.text().len()).await {
        Ok(reading) => reading,
        Err(refused) => return refused.answer(),
    };
    // Its nodes are gone before the next long page is read, so only its bytes wait to be sent.
    let (snapshot, user) = (p.snapshot_id.clone(), caller.user.clone());
    let shown = turn.work(move || {
        let answer = show(&documents, &found, q.operation.as_deref()).map(|mut body| {
            if q.source_text && found.format() != Format::Markdown {
                body["source_text"] = found.text().into();
            }
            body["entity"] = id.into();
            body["snapshot"] = snapshot.into();
            body.to_string().into_bytes()
        });
        drop(reading);
        answer.map(|answer| room.keep(&user, answer))
    });
    match shown.await {
        Ok(Some(Some(answer))) => {
            let mut response = answer.into_response();
            let json = HeaderValue::from_static("application/json");
            response.headers_mut().insert(header::CONTENT_TYPE, json);
            unshared(of_snapshot(&p, response))
        }
        Ok(Some(None)) => TooMany.answer(),
        Ok(None) => missing("the API has no such operation"),
        Err(error) => {
            tracing::error!(%error, "showing a document failed");
            problem(
                StatusCode::INTERNAL_SERVER_ERROR,
                "document",
                "the document could not be shown",
            )
        }
    }
}

/// Waits until a page with this much text may be read. Its processor is free for others meanwhile.
async fn room_to_read(
    room: &Room,
    turn: &mut Turn<'_>,
    text: usize,
) -> Result<Option<OwnedSemaphorePermit>, TooMany> {
    if !Room::is_long(text) {
        return Ok(None);
    }
    turn.ask(0);
    let reading = tokio::time::timeout(PAGE_WAIT, room.reading(text)).await;
    let reading = reading.map_err(|_| TooMany)?;
    turn.resume().await?;
    Ok(Some(reading))
}

/// A document's content for its reader; `None` for an operation it does not have.
fn show(documents: &[Arc<Document>], found: &Document, operation: Option<&str>) -> Option<Value> {
    let mut body = listed(found)?;
    if let Some(source) = found.source() {
        body["source"] = source.into();
    }
    match found.format() {
        Format::Markdown => {
            let images = Cell::new(MAX_PAGE_IMAGES);
            let by_path = documents.iter().map(|d| (d.path(), &**d)).collect();
            let page = markdown::page(found.text(), &|to| {
                resolve(&by_path, found.path(), to, &images)
            });
            let contents: Vec<Value> = page
                .sections
                .iter()
                .filter(|s| s.level > 1)
                .map(|s| json!({"level": s.level, "id": s.id, "title": s.title}))
                .collect();
            body["contents"] = contents.into();
            if !page.properties.is_empty() {
                body["properties"] = page.properties.into();
            }
            body["body"] = page.body.into();
        }
        Format::Openapi => match (found.api(), operation) {
            (Ok(doc), Some(key)) => body["operation"] = openapi::operation(doc, key)?,
            (Ok(doc), None) => body["api"] = openapi::overview(doc),
            (Err(_), Some(_)) => return None,
            // Readers still get the file, and its author sees what is wrong with it.
            (Err(error), None) => {
                body["error"] = error.into();
                body["text"] = found.text().into();
            }
        },
        Format::Text | Format::Image => body["text"] = found.text().into(),
    }
    Some(body)
}

/// What an address in the page at `from` leads to among the documents this reader may open.
fn resolve(
    documents: &HashMap<&str, &Document>,
    from: &str,
    to: &str,
    images: &Cell<usize>,
) -> Option<Target> {
    let to = unescape(to)?;
    let mut parts: Vec<&str> = match to.strip_prefix('/') {
        Some(_) => Vec::new(),
        None => from.split('/').rev().skip(1).collect::<Vec<_>>(),
    };
    parts.reverse();
    for part in to.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    let path = parts.join("/");
    let named = |path: &str| documents.get(path).copied();
    // MkDocs pages also link to where a page is served: `setup/` for `setup.md`.
    let stem = path.trim_end_matches(".html");
    let found = named(&path)
        .or_else(|| named(&format!("{stem}.md")))
        .or_else(|| {
            let folder = if stem.is_empty() {
                String::new()
            } else {
                format!("{stem}/")
            };
            named(&format!("{folder}index.md")).or_else(|| named(&format!("{folder}README.md")))
        })?;
    if found.format() != Format::Image {
        return Some(Target::Page(found.path().to_owned()));
    }
    let data = found.text();
    let media = media_type(found.path())?;
    let valid = data
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b));
    if !valid || data.len() > images.get() {
        return None;
    }
    images.set(images.get() - data.len());
    Some(Target::Image(format!("data:{media};base64,{data}")))
}

/// Image types shown in pages. In an `<img>`, SVG runs no script and loads nothing.
fn media_type(path: &str) -> Option<&'static str> {
    let extension = path.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        _ => return None,
    })
}

/// A path with its `%` escapes read, when that gives text.
fn unescape(path: &str) -> Option<String> {
    let mut out = Vec::with_capacity(path.len());
    let mut bytes = path.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            let hex = std::str::from_utf8(&hex).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).ok()
}

/// `GET /v1/search`: entities, pages and API operations the caller may see, best first.
async fn find(State(s): S, headers: HeaderMap, Query(q): Query<SearchQuery>) -> Response {
    let caller = match s.caller(&headers).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let query = match requested(&q) {
        Ok(query) => query,
        Err(e) => return problem(StatusCode::BAD_REQUEST, "bad-type", e),
    };
    let limit = q.limit.unwrap_or(20).clamp(1, 100);
    let p = match snapshot_for(&s, q.min_snapshot.as_deref()).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let failed = |error: tokio::task::JoinError| {
        tracing::error!(%error, "search failed");
        problem(
            StatusCode::INTERNAL_SERVER_ERROR,
            "search",
            "the search could not be completed",
        )
    };
    let mut turn = match s.turns.start(&caller.user, s.config.filter_page).await {
        Ok(turn) => turn,
        Err(refused) => return refused.answer(),
    };
    let (state, snapshot, wanted) = (s.clone(), p.clone(), query.clone());
    let matches = turn.work(move || search::matches(&state.manifest, &snapshot, &wanted));
    let found = match matches.await {
        Ok(found) => found,
        Err(error) => return failed(error),
    };
    let ids: BTreeSet<&str> = found.iter().map(|m| m.entity.as_str()).collect();
    let readable: Vec<bool> = match visible(&s, &caller, &mut turn, ids).await {
        Ok(visible) => {
            let readable = |m: &search::Match| {
                let vis = visible[m.entity.as_str()];
                vis.view && m.document().is_none_or(|d| d.readable(&caller.reader, vis))
            };
            found.iter().map(readable).collect()
        }
        Err(r) => return r,
    };
    let (state, snapshot) = (s.clone(), p.clone());
    let rank = turn.work(move || {
        let found = found.into_iter().zip(readable);
        let found = found.filter_map(|(m, readable)| readable.then_some(m));
        search::rank(&state.manifest, &snapshot, &query, found.collect(), limit)
    });
    match rank.await {
        Ok((total, items)) => private(
            &p,
            json!({"snapshot": p.snapshot_id, "total": total, "items": items}),
        ),
        Err(error) => failed(error),
    }
}

/// The search a request asks for, or what is wrong with it.
fn requested(q: &SearchQuery) -> Result<Search, String> {
    let mut query = Search {
        terms: search::terms(q.q.as_deref().unwrap_or_default()),
        kind: q.kind.clone(),
        entity: q.entity.clone(),
        ..Search::default()
    };
    for name in q
        .types
        .as_deref()
        .unwrap_or("entity,page,operation")
        .split(',')
    {
        match name.trim() {
            "entity" => query.entities = true,
            "page" => query.pages = true,
            "operation" => query.operations = true,
            other => {
                return Err(format!("type={other}: use entity, page or operation"));
            }
        }
    }
    Ok(query)
}
