//! Read-only catalog schema. REST and the portal execute server-owned documents
//! against the same caller and publication. No loopback HTTP or response cache.
//! With the graphql-poc feature, dev servers also accept ad hoc documents.

use crate::{AppState, Published, access::Caller, routes};
use async_graphql::{
    BatchRequest, BatchResponse, Context, EmptyMutation, EmptySubscription, Request, Schema,
    Variables,
};
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::Value;
use std::sync::{Arc, LazyLock, Mutex};

mod catalog;
pub(crate) mod documents;
mod entity;

type Catalog = Schema<catalog::Query, EmptyMutation, EmptySubscription>;

static SCHEMA: LazyLock<Catalog> = LazyLock::new(|| {
    Schema::build(catalog::Query, EmptyMutation, EmptySubscription)
        .limit_depth(5)
        .limit_complexity(64)
        .limit_recursive_depth(16)
        .disable_introspection()
        .finish()
});

// Only the finite set of compiled-in operations enters this cache. Variables,
// callers, ad hoc text and results are always request-local.
fn prepared(document: &'static str) -> Request {
    use async_graphql::parser::types::ExecutableDocument;
    use std::{collections::HashMap, sync::RwLock};
    static PARSED: LazyLock<RwLock<HashMap<&'static str, ExecutableDocument>>> =
        LazyLock::new(Default::default);
    let mut request = Request::new(document);
    let cached = PARSED
        .read()
        .ok()
        .and_then(|docs| docs.get(document).cloned());
    if let Some(parsed) = cached {
        request.set_parsed_query(parsed);
    } else if let Ok(parsed) = request.parsed_query()
        && let Ok(mut docs) = PARSED.write()
    {
        docs.insert(document, parsed.clone());
    }
    request
}

#[derive(Clone)]
pub(crate) struct Read {
    pub state: Arc<AppState>,
    pub caller: Caller,
    pub snapshot: Arc<Published>,
    rest: bool,
    pub page_turn: bool,
    pub if_none_match: Option<axum::http::HeaderValue>,
}

impl Read {
    pub(crate) fn guarded(state: Arc<AppState>, caller: Caller, snapshot: Arc<Published>) -> Self {
        Self {
            state,
            caller,
            snapshot,
            rest: true,
            page_turn: false,
            if_none_match: None,
        }
    }

    async fn new(
        state: Arc<AppState>,
        headers: &HeaderMap,
        min: Option<&str>,
        rest: bool,
    ) -> Result<Self, Response> {
        let caller = state.caller(headers).await?;
        let snapshot = routes::snapshot_for(&state, min).await?;
        Ok(Self {
            state,
            caller,
            snapshot,
            rest,
            page_turn: false,
            if_none_match: headers.get(axum::http::header::IF_NONE_MATCH).cloned(),
        })
    }
}

// Keep the original status, problem details, authentication and retry headers
// for HTTP adapters. Only the status is visible to other GraphQL fields.
fn failure(response: Response) -> async_graphql::Error {
    let mut error = async_graphql::Error::new(response.status().to_string());
    // A batched operation has no HTTP status line of its own.
    error
        .extensions
        .get_or_insert_default()
        .set("status", response.status().as_u16());
    error.source = Some(Arc::new(Mutex::new(Some(response))));
    error
}

fn problem(answer: &async_graphql::Response) -> Option<Response> {
    let source = answer.errors.first()?.source.as_ref()?;
    source
        .downcast_ref::<Mutex<Option<Response>>>()?
        .lock()
        .ok()?
        .take()
}

/// Tell the audit log which reads of a batch were refused, and what a single one was called.
fn audited(request: &BatchRequest, answer: &BatchResponse) {
    let named = |request: &Request| {
        let registered = request.query.is_empty();
        request.operation_name.clone().filter(|_| registered)
    };
    let (requests, answers) = match (request, answer) {
        (BatchRequest::Batch(requests), BatchResponse::Batch(answers)) => (requests, answers),
        (BatchRequest::Single(request), _) => {
            // Its problem is the answer to the request, which is recorded as any other is.
            if let Some(name) = named(request) {
                crate::audit::note(|n| n.detail("operation", name));
            }
            return;
        }
        _ => return,
    };
    for (request, answer) in requests.iter().zip(answers) {
        for error in &answer.errors {
            let source = error.source.as_ref();
            let source = source.and_then(|s| s.downcast_ref::<Mutex<Option<Response>>>());
            if let Some(Ok(problem)) = source.map(|s| s.lock())
                && let Some(problem) = problem.as_ref()
            {
                crate::audit::refused_within(named(request), problem);
            }
        }
    }
}

fn invalid_document() -> Response {
    routes::problem(
        StatusCode::INTERNAL_SERVER_ERROR,
        "invalid-document",
        "catalog operation failed",
    )
}

/// GET already runs inside coherent_read. Unwrap only the selected root field.
/// Dynamic values always go through variables, never through query string interpolation.
pub(crate) async fn rest(
    state: Arc<AppState>,
    headers: HeaderMap,
    min: Option<&str>,
    document: &'static str,
    variables: Value,
) -> Response {
    let read = match Read::new(state, &headers, min, true).await {
        Ok(read) => read,
        Err(r) => return r,
    };
    published(read, document, variables).await
}

/// Reads of the run store, connector status, identity and settings also work
/// before the first snapshot is published.
pub(crate) async fn account(
    state: Arc<AppState>,
    headers: HeaderMap,
    document: &'static str,
    variables: Value,
) -> Response {
    let caller = match state.caller(&headers).await {
        Ok(caller) => caller,
        Err(r) => return r,
    };
    let request = prepared(document)
        .variables(Variables::from_json(variables))
        .data((state, caller));
    unwrap_rest(request, None).await
}

fn account_of<'a>(ctx: &'a Context<'_>) -> async_graphql::Result<(&'a Arc<AppState>, &'a Caller)> {
    if let Some((state, caller)) = ctx.data_opt::<(Arc<AppState>, Caller)>() {
        return Ok((state, caller));
    }
    let read = ctx.data::<Read>()?;
    Ok((&read.state, &read.caller))
}

pub(crate) async fn published(read: Read, document: &'static str, variables: Value) -> Response {
    let snapshot = read.snapshot.clone();
    let request = prepared(document)
        .variables(Variables::from_json(variables))
        .data(read);
    unwrap_rest(request, Some(snapshot)).await
}

async fn unwrap_rest(request: Request, snapshot: Option<Arc<Published>>) -> Response {
    let answer = SCHEMA.execute(request).await;
    if !answer.is_ok() {
        return problem(&answer).unwrap_or_else(|| {
            tracing::error!(errors = ?answer.errors, "invalid catalog operation");
            invalid_document()
        });
    }
    let async_graphql::Value::Object(mut fields) = answer.data else {
        return invalid_document();
    };
    let Some(value) = fields.swap_remove("result") else {
        return invalid_document();
    };
    let mut response = Json(value).into_response();
    response.headers_mut().extend(answer.http_headers);
    if let Some(p) = snapshot {
        response = routes::of_snapshot(&p, response);
    }
    routes::unkept(response)
}

/// The browser may group the independent reads of a single render. Restrict
/// arrays to inexpensive named operations. In particular, no ad hoc text,
/// nested filter turns, or amplification of the whole-catalog queries.
const MAX_BATCH: usize = 5;

fn batchable(request: &Request) -> bool {
    request.query.is_empty()
        && matches!(
            request.operation_name.as_deref(),
            Some(
                "PortalStatus"
                    | "PortalUnread"
                    | "PortalHome"
                    | "EntityTools"
                    | "Ownership"
                    | "EntityHistory"
            )
        )
}

fn operation(request: &Request, dev: bool) -> Option<Request> {
    let mut op = if request.query.is_empty() {
        prepared(documents::portal(request.operation_name.as_deref())?)
    } else if cfg!(feature = "graphql-poc") && dev {
        Request::new(&request.query)
    } else {
        return None;
    };
    op.operation_name = request.operation_name.clone();
    op.variables = request.variables.clone();
    // async-graphql evaluates @include against supplied variables before applying
    // document defaults. Make the registered operation's default visible there too.
    if request.query.is_empty() && op.operation_name.as_deref() == Some("EntityTools") {
        op.variables
            .entry(async_graphql::Name::new("rated"))
            .or_insert(async_graphql::Value::Boolean(true));
    }
    Some(op)
}

async fn run(read: &mut Read, request: &BatchRequest) -> Result<BatchResponse, Response> {
    let operations = match request {
        BatchRequest::Single(one) => {
            let Some(op) = operation(one, read.state.config.auth_mode == "dev") else {
                return Err(if one.query.is_empty() {
                    routes::problem(
                        StatusCode::BAD_REQUEST,
                        "unknown-operation",
                        "unknown portal operation",
                    )
                } else {
                    routes::problem(
                        StatusCode::BAD_REQUEST,
                        "untrusted-document",
                        "use a registered portal operation",
                    )
                });
            };
            // Search already takes sliced turns for restricted titles.
            read.page_turn = !one.query.is_empty()
                || !matches!(
                    one.operation_name.as_deref(),
                    Some("Search" | "Radar" | "PortalStatus" | "PortalUnread")
                );
            BatchRequest::Single(op)
        }
        BatchRequest::Batch(group) => {
            let invalid = || {
                routes::problem(
                    StatusCode::BAD_REQUEST,
                    "invalid-batch",
                    "batch up to five distinct registered page reads",
                )
            };
            let mut names = std::collections::HashSet::new();
            if group.len() > MAX_BATCH
                || group
                    .iter()
                    .any(|op| !batchable(op) || !names.insert(&op.operation_name))
            {
                return Err(invalid());
            }
            read.page_turn = true;
            let ops = group
                .iter()
                .map(|op| operation(op, false))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(invalid)?;
            BatchRequest::Batch(ops)
        }
    };
    // execute_batch polls the independent queries concurrently and returns
    // responses in input order. One scheduling permit covers the whole group.
    let work = SCHEMA.execute_batch(operations.data(read.clone()));
    if read.page_turn {
        read.state
            .turns
            .page(&read.caller.user, work)
            .await
            .map_err(|e| e.answer())
    } else {
        Ok(work.await)
    }
}

// Count only the final coherent answer. A batch can have failures behind HTTP 200.
// Never put client-supplied document text, variables or ad hoc names in labels.
fn record_operations(request: &BatchRequest, answer: &BatchResponse) {
    let answers = match answer {
        BatchResponse::Single(one) => std::slice::from_ref(one),
        BatchResponse::Batch(many) => many.as_slice(),
    };
    for (operation, response) in request.iter().zip(answers) {
        if !operation.query.is_empty() {
            continue;
        }
        // run accepted the operation through the portal registry.
        if let Some(name) = operation.operation_name.as_deref() {
            seikika_telemetry::catalog::record_graphql_operation(name, outcome(response));
        }
    }
}

fn outcome(response: &async_graphql::Response) -> &'static str {
    let Some(error) = response.errors.first() else {
        return "ok";
    };
    let status = error.extensions.as_ref().and_then(|e| e.get("status"));
    let Some(async_graphql::Value::Number(code)) = status else {
        return "graphql_error";
    };
    match code.as_u64() {
        Some(404) => "not_found",
        Some(400..=499) => "client_error",
        _ => "server_error",
    }
}

/// Authenticate once per attempt, fence the entire batch against publication
/// changes, and preserve the existing HTTP error contract for single requests.
pub(crate) async fn execute(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<BatchRequest>,
) -> Response {
    let result = routes::coherent(&state, None, || async {
        let mut read = Read::new(state.clone(), &headers, None, false).await?;
        let answer = run(&mut read, &request).await?;
        Ok((read.snapshot, answer))
    })
    .await;
    let (snapshot, answer) = match result.flatten() {
        Ok(pair) => pair,
        Err(response) => return routes::unkept(response),
    };
    record_operations(&request, &answer);
    audited(&request, &answer);
    if let BatchResponse::Single(one) = &answer
        && let Some(response) = problem(one)
    {
        return routes::unkept(response);
    }
    routes::unkept(routes::of_snapshot(&snapshot, Json(answer).into_response()))
}

pub(crate) use entity::Entity;

/// The HTML shell only needs the visible record, with the same lookup as the API.
pub(crate) async fn page_entity(
    state: Arc<AppState>,
    headers: &HeaderMap,
    id: &str,
) -> Result<Value, Response> {
    Read::new(state, headers, None, false)
        .await?
        .entity(id.to_owned())
        .await?
        .shaped(None)
        .ok_or_else(|| routes::missing_entity(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_problem_keeps_its_status_and_counts_one_outcome() {
        for (status, expected) in [
            (StatusCode::NOT_FOUND, "not_found"),
            (StatusCode::FORBIDDEN, "client_error"),
            (StatusCode::TOO_MANY_REQUESTS, "client_error"),
            (StatusCode::SERVICE_UNAVAILABLE, "server_error"),
        ] {
            let error = failure(status.into_response()).into_server_error(Default::default());
            let reply = async_graphql::Response::from_errors(vec![error]);
            assert_eq!(outcome(&reply), expected);
            assert_eq!(problem(&reply).unwrap().status(), status);
        }
    }
}
