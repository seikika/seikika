//! What a workload is doing now and what it logs, read from its cluster when a reader asks
//! (crate::live) and never stored.
//!
//! A read is allowed exactly when `GET /v1/entities/{id}/workloads` shows the caller that
//! workload. Logs also need the rule's `logs` facet, because a log can hold anything.

use super::{Found, find, may_read_logs, unkept};
use crate::access::{Caller, facet_needs, redacted};
use crate::live::{Question, Unanswered, ask};
use crate::routes::{coherent, problem, snapshot_for};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use seikika_connect::hub::{now, rfc3339};
use seikika_model::manifest::Connector;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

const ACTIVITY: &str = "/v1/entities/{id}/workloads/activity";
const LOGS: &str = "/v1/entities/{id}/workloads/logs";

/// Whether a route waits on a cluster. Such a read checks permission against one snapshot itself.
pub(crate) fn is_live(path: &str) -> bool {
    matches!(path, ACTIVITY | LOGS)
}

pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(ACTIVITY, get(activity))
        .route(LOGS, get(logs))
}

/// The query of both reads; `activity` takes the workload alone.
#[derive(Deserialize)]
struct Asked {
    /// The workload's `id` in `GET /v1/entities/{id}/workloads`.
    workload: String,
    #[serde(default)]
    pod: String,
    #[serde(default)]
    container: String,
    #[serde(default)]
    previous: bool,
    lines: Option<u64>,
}

/// A workload the caller may see.
struct Allowed<'a> {
    caller: Caller,
    connector: &'a Connector,
    kind: String,
    /// Whether they may read its logs.
    logs: bool,
}

async fn allowed<'a>(
    s: &'a Arc<AppState>,
    headers: &HeaderMap,
    id: &str,
    workload: &str,
    read: &str,
) -> Result<Allowed<'a>, Response> {
    let caller = s.caller(headers).await?;
    let p = snapshot_for(s, None).await?;
    let vis = s.visibility(&caller, &[id]).await?[0];
    let missing = |what: String| problem(StatusCode::NOT_FOUND, "not-found", what);
    if !vis.view || !p.derived.entities.contains_key(id) {
        return Err(missing(format!("no entity {id}")));
    }
    let forbidden = |what: &str, facet: &str| {
        let needs = facet_needs(Some(facet)).unwrap_or("can_view_details");
        let who = redacted(&p.derived, id, needs);
        let who = who["visible_to"].as_str().unwrap_or("others");
        let detail = format!("the {what} of {id} are visible to {who}");
        problem(StatusCode::FORBIDDEN, "forbidden", detail)
    };
    let (rule, found) = match find(s, &p, &caller, id, vis) {
        Found::Workloads(rule, _, found) => (rule, found),
        Found::Withheld(facet) => return Err(forbidden("workloads", facet)),
        Found::None | Found::Unreadable(_) => {
            return Err(missing(format!("no workload {workload} of {id}")));
        }
    };
    let Some(w) = found.iter().find(|w| w.record.external_id == workload) else {
        return Err(missing(format!("no workload {workload} of {id}")));
    };
    let logs = may_read_logs(rule, caller.admin, vis);
    match logs {
        Err(None) if read == "logs" => {
            return Err(problem(
                StatusCode::FORBIDDEN,
                "logs-off",
                "this portal shows no logs; an operator can allow them with `logs` in the kind's `workloads` rule",
            ));
        }
        Err(Some(facet)) if read == "logs" => return Err(forbidden("logs", facet)),
        _ => {}
    }
    let mut declared = s.manifest.connectors.iter();
    let connector = declared
        .find(|c| c.name == w.record.connector)
        .filter(|_| w.reads(s).iter().any(|r| r == read));
    let Some(connector) = connector else {
        return Err(problem(
            StatusCode::CONFLICT,
            "not-live",
            format!(
                "connector {} does not answer live reads in this portal now",
                w.record.connector
            ),
        ));
    };
    Ok(Allowed {
        caller,
        connector,
        kind: w.record.kind.clone(),
        logs: logs.is_ok(),
    })
}

/// Checks permission, asks the cluster and adds who and when to its answer.
async fn answer(
    s: &Arc<AppState>,
    headers: &HeaderMap,
    id: &str,
    asked: &Asked,
    read: &str,
    inputs: impl Fn(&Allowed) -> Value,
) -> Result<Response, Response> {
    let check = || allowed(s, headers, id, &asked.workload, read);
    let to = coherent(s, None, check).await??;
    if read == "logs" {
        // The pod is as the caller typed it, so `?` keeps a line break from forging a line here.
        tracing::info!(user = %to.caller.user, entity = id, workload = %asked.workload,
            pod = ?asked.pod, "log read");
    }
    let question = Question {
        connector: to.connector,
        kind: &to.kind,
        external_id: &asked.workload,
        read,
        inputs: inputs(&to),
    };
    let turn = s.live.own(&to.caller.user).await.map_err(unanswered)?;
    let mut body = ask(s, turn, &question).await.map_err(unanswered)?;
    body["entity"] = json!(id);
    body["workload"] = json!(asked.workload);
    body["read_at"] = json!(rfc3339(now()));
    Ok(Json(body).into_response())
}

fn unanswered(why: Unanswered) -> Response {
    match why {
        Unanswered::Busy => {
            let mut response = problem(
                StatusCode::SERVICE_UNAVAILABLE,
                "busy",
                "too many reads from the clusters are running now; try again in a few seconds",
            );
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
            response
        }
        Unanswered::Gone => problem(
            StatusCode::NOT_FOUND,
            "gone",
            "the cluster no longer has this pod or workload; refresh the page",
        ),
        Unanswered::Refused(said) => problem(StatusCode::BAD_GATEWAY, "cluster-unreadable", said),
        Unanswered::Failed => problem(
            StatusCode::BAD_GATEWAY,
            "cluster-unreadable",
            "the connector did not answer; the portal's log says why",
        ),
    }
}

/// `GET /v1/entities/{id}/workloads/activity?workload=`: a workload's containers with what they
/// use, and its events.
async fn activity(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(asked): Query<Asked>,
) -> Response {
    // An event can quote what a container printed, so all of it is for those who may read logs.
    let inputs = |to: &Allowed| json!({"messages": if to.logs { "all" } else { "safe" }});
    let read = answer(&s, &headers, &id, &asked, "activity", inputs).await;
    unkept(read.unwrap_or_else(|refused| refused))
}

/// `GET /v1/entities/{id}/workloads/logs?workload=&pod=`: the newest lines of a container's log.
async fn logs(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(asked): Query<Asked>,
) -> Response {
    let inputs = |_: &Allowed| {
        let mut inputs = json!({"pod": asked.pod, "container": asked.container,
                                "previous": asked.previous});
        if let Some(lines) = asked.lines {
            inputs["lines"] = json!(lines);
        }
        inputs
    };
    let read = answer(&s, &headers, &id, &asked, "logs", inputs).await;
    unkept(read.unwrap_or_else(|refused| refused))
}
