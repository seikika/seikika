//! `GET /v1/audit`: the log, for the portal's administrators and the readers that `audit.readers`
//! names.

use crate::AppState;
use crate::access::Caller;
use crate::routes::{problem, store_problem, unkept};
use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use seikika_connect::hub::{parse_rfc3339, rfc3339};
use seikika_store::audit::{Outcome, Select, Stored};
use seikika_store::{PgStore, StoreError};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

const PAGE: u32 = 100;
const LONGEST_PAGE: u32 = 1000;
/// How long a reader waits for others to have read.
const TURN: Duration = Duration::from_secs(3);

pub(crate) fn routes() -> axum::Router<Arc<AppState>> {
    axum::Router::new().route("/v1/audit", get(list))
}

/// Whether this portal keeps a log that `caller` may read.
pub(crate) async fn readable(s: &AppState, caller: &Caller) -> Result<bool, Response> {
    if super::database(s).is_none() {
        return Ok(false);
    }
    if caller.reader.admin {
        return Ok(true);
    }
    let named = s.manifest.audit.iter().flat_map(|audit| &audit.readers);
    let named = named.filter_map(|group| group.strip_prefix("group:"));
    let named: Vec<String> = named.map(str::to_owned).collect();
    Ok(!s.member_groups(&caller.user, &named).await?.is_empty())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuditQuery {
    after: Option<i64>,
    before: Option<i64>,
    event: Option<String>,
    outcome: Option<String>,
    actor: Option<String>,
    target: Option<String>,
    since: Option<String>,
    until: Option<String>,
    limit: Option<u32>,
}

fn invalid(what: &str) -> Response {
    problem(StatusCode::BAD_REQUEST, "invalid-request", what)
}

/// The time in the one spelling that the database is asked with.
fn time(name: &str, at: Option<&str>) -> Result<Option<String>, String> {
    let refused = || format!("{name} takes a time such as 2027-01-31T09:00:00Z");
    at.map(|at| parse_rfc3339(at).map(rfc3339).ok_or_else(refused))
        .transpose()
}

/// Read when it is this reader's turn. It goes on when they leave, because the database does too:
/// until it is done, the next one waits.
async fn read(
    s: &AppState,
    pg: PgStore,
    q: AuditQuery,
    limit: u32,
) -> Result<Result<Vec<Stored>, StoreError>, Response> {
    let turn = s.audit.reading.clone().acquire_owned();
    let Ok(Ok(turn)) = tokio::time::timeout(TURN, turn).await else {
        let detail = "others are reading the audit log; try again in a few seconds";
        return Err(problem(StatusCode::SERVICE_UNAVAILABLE, "busy", detail));
    };
    let read = tokio::spawn(async move {
        let select = Select {
            after: q.after,
            before: q.before,
            event: q.event.as_deref(),
            outcome: q.outcome.as_deref(),
            actor: q.actor.as_deref(),
            target: q.target.as_deref(),
            since: q.since.as_deref(),
            until: q.until.as_deref(),
            limit,
        };
        let found = pg.in_reach(pg.audit(&select)).await;
        drop(turn);
        found
    });
    Ok(read
        .await
        .unwrap_or_else(|e| Err(StoreError::Io(e.to_string()))))
}

/// `GET /v1/audit?event=&outcome=&actor=&target=&since=&until=&before=&limit=` — the newest events
/// first; `next` is the `before` of the following page, or null at the end. With `after`, the
/// oldest first from that place on, and `next` is the `after` to go on with, also later.
async fn list(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    query: Result<Query<AuditQuery>, QueryRejection>,
) -> Result<Response, Response> {
    let caller = s.caller(&headers).await?;
    let Some(pg) = super::database(&s) else {
        let detail = "this portal stores no audit log: that needs Postgres and audit.days above 0";
        return Err(problem(StatusCode::NOT_FOUND, "no-audit-log", detail));
    };
    if !readable(&s, &caller).await? {
        let detail = format!(
            "{} is neither a portal admin nor in a group that audit.readers names",
            caller.user
        );
        return Err(problem(StatusCode::FORBIDDEN, "forbidden", detail));
    }
    let Query(mut q) = query.map_err(|error| invalid(&error.body_text()))?;
    let outcome = q.outcome.as_deref();
    if outcome.is_some_and(|outcome| Outcome::parse(outcome).is_none()) {
        return Err(invalid("outcome is success, refused, failed or unknown"));
    }
    let names = [&q.event, &q.actor, &q.target];
    if names.into_iter().flatten().any(|name| name.contains('\0')) {
        return Err(invalid("a name has no NUL character"));
    }
    q.since = time("since", q.since.as_deref()).map_err(|e| invalid(&e))?;
    q.until = time("until", q.until.as_deref()).map_err(|e| invalid(&e))?;
    let limit = q.limit.unwrap_or(PAGE).clamp(1, LONGEST_PAGE);
    let after = q.after;
    let found = read(&s, pg.clone(), q, limit).await?;
    let found = found.map_err(|error| store_problem(&error))?;
    let last = found.last().map(|event| event.seq);
    let next = match after {
        Some(after) => Some(last.unwrap_or(after)),
        None => last.filter(|_| found.len() == limit as usize),
    };
    let event = |Stored { seq, mut doc }| {
        doc["seq"] = json!(seq);
        doc
    };
    let events: Vec<Value> = found.into_iter().map(event).collect();
    Ok(unkept(
        Json(json!({"events": events, "next": next})).into_response(),
    ))
}
