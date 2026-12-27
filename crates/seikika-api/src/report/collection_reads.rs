//! Signed-in collection discovery and paged reads over the same membership as the portal.

use super::{AppState, Audience, Caller, Published, collections, problem};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Default, Deserialize)]
pub(crate) struct Page {
    limit: Option<usize>,
    after: Option<String>,
    snapshot: Option<String>,
}

pub(crate) async fn list(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    read(&state, &headers, None, Page::default()).await
}

pub(crate) async fn detail(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(name): Path<String>,
    Query(page): Query<Page>,
) -> Response {
    read(&state, &headers, Some(&name), page).await
}

async fn read(state: &AppState, headers: &HeaderMap, name: Option<&str>, page: Page) -> Response {
    let caller = match state.caller(headers).await {
        Ok(caller) => caller,
        Err(response) => return response,
    };
    let Some(published) = state.snapshot() else {
        return problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "starting",
            "no snapshot yet",
        );
    };
    if page
        .snapshot
        .as_ref()
        .is_some_and(|s| s != &published.snapshot_id)
    {
        return problem(
            StatusCode::CONFLICT,
            "snapshot-changed",
            "restart from the first collection page",
        );
    }
    let limit = page.limit.unwrap_or(100);
    if !(1..=1000).contains(&limit) {
        return problem(
            StatusCode::BAD_REQUEST,
            "bad-limit",
            "limit must be between 1 and 1000",
        );
    }
    let mut views = match visible_views(state, &published, &caller, name).await {
        Ok(views) => views,
        Err(response) => return response,
    };
    if name.is_some()
        && let Some(view) = views.pop()
    {
        return detail_json(view, &page, limit, &published.snapshot_id);
    }
    let summaries: Vec<_> = views.into_iter().map(|view| json!({
        "name": view.name, "title": view.title, "description": view.description, "kinds": view.kinds,
        "columns": view.columns, "count": view.members.len(),
    })).collect();
    private_json(json!({"snapshot": published.snapshot_id, "collections": summaries}))
}

async fn visible_views<'a>(
    state: &'a AppState,
    published: &'a Published,
    caller: &Caller,
    name: Option<&str>,
) -> Result<Vec<collections::CollectionView<'a>>, Response> {
    let manifest = &state.manifest;
    let definitions: Vec<_> = manifest
        .collections
        .iter()
        .filter(|c| name.is_none_or(|n| c.name == n))
        .collect();
    if name.is_some() && definitions.is_empty() {
        return Err(problem(
            StatusCode::NOT_FOUND,
            "not-found",
            "no such collection",
        ));
    }

    let kinds: BTreeSet<_> = definitions
        .iter()
        .flat_map(|c| c.member_kinds(manifest))
        .collect();
    let ids: Vec<_> = published
        .derived
        .entities
        .iter()
        .filter(|(_, e)| kinds.contains(e.kind.as_str()))
        .map(|(id, _)| id.as_str())
        .collect();
    let access = state.visibility(caller, &ids).await?;
    let audience = Audience {
        subject: Some(&caller.subject),
        reader: caller.reader.clone(),
        guest: false,
        entities: ids.into_iter().zip(access).collect(),
        groups: BTreeSet::new(),
    };
    Ok(collections::project(
        manifest,
        &published.derived,
        Some(&audience),
        name,
    ))
}

fn detail_json(
    mut view: collections::CollectionView<'_>,
    page: &Page,
    limit: usize,
    snapshot: &str,
) -> Response {
    let count = view.members.len();
    let start = page
        .after
        .as_deref()
        .map_or(0, |after| view.members.partition_point(|id| *id <= after));
    let end = start.saturating_add(limit).min(count);
    let members = &view.members[start..end];
    let next = (end < count).then(|| members[members.len() - 1]);
    view.card_facts
        .retain(|id, _| members.binary_search(id).is_ok());
    view.members = members.to_vec();
    let mut collection = json!(view);
    collection["count"] = json!(count);
    private_json(json!({"snapshot": snapshot, "collection": collection, "next": next}))
}

fn private_json(value: Value) -> Response {
    ([(header::CACHE_CONTROL, "private, no-store")], Json(value)).into_response()
}
