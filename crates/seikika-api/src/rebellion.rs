//! A served portal uses the same local decisions and delegation policy as its CLI.
//! Entity visibility applies in addition to the assignment's delegation.
use crate::{
    AppState,
    access::{Caller, Guard, Reader, Visibility},
    routes::problem,
};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use seikika_model::rebellion::{self, Action, Assignment, Command, Error, Policy};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::Arc,
    time::SystemTime,
};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn missing_root() -> Response {
    problem(
        StatusCode::SERVICE_UNAVAILABLE,
        "rebellion-unavailable",
        "This server has no portal directory.",
    )
}

fn unavailable() -> Response {
    problem(
        StatusCode::NOT_FOUND,
        "not-found",
        "No visible standard assignment or case matches.",
    )
}

fn map_error(error: Error) -> Response {
    match error {
        Error::Forbidden(_) => problem(
            StatusCode::FORBIDDEN,
            "forbidden",
            "The assignment does not delegate this action to you.",
        ),
        Error::Conflict(reason) => problem(StatusCode::CONFLICT, "decision-conflict", reason),
        Error::Invalid(reason) => {
            problem(StatusCode::UNPROCESSABLE_ENTITY, "invalid-decision", reason)
        }
        Error::NotFound(_) => unavailable(),
        Error::Io(_) => problem(
            StatusCode::INTERNAL_SERVER_ERROR,
            "decision-store-unavailable",
            "Unable to access the portal decision store.",
        ),
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Response> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| {
            problem(
                StatusCode::INTERNAL_SERVER_ERROR,
                "decision-store-unavailable",
                "Decision worker unavailable.",
            )
        })?
        .map_err(map_error)
}

async fn policy(root: PathBuf) -> Result<Policy, Response> {
    blocking(move || rebellion::policy(&root)).await
}

fn response(value: impl Serialize) -> Response {
    ([(header::CACHE_CONTROL, "private, no-store")], Json(value)).into_response()
}

fn delegated(assignment: &Assignment, actor: &str) -> bool {
    Action::ALL
        .iter()
        .any(|action| assignment.permits(actor, *action))
}

// Old bindings lack independent facet snapshots. A current public revision cannot
// declassify the earlier revision's case metadata.
pub(crate) fn case_binding_visible(
    subject: Option<&str>,
    admin: bool,
    assignment: &Assignment,
    historical: &rebellion::Binding,
) -> bool {
    assignment.binding.same_assignment(historical)
        && (assignment.binding == *historical
            || admin
            || subject.is_some_and(|actor| delegated(assignment, actor)))
}

pub(crate) fn binding_visible(
    manifest: &seikika_model::Manifest,
    assignment: &Assignment,
    kind: Option<&str>,
    subject: Option<&str>,
    reader: &Reader,
    visibility: Visibility,
) -> bool {
    if !visibility.view {
        return false;
    }
    if subject.is_some_and(|actor| delegated(assignment, actor)) {
        return true;
    }
    let binding = &assignment.binding;
    let Some(card) = manifest.scorecards.iter().find(|sc| {
        sc.name == binding.scorecard
            && manifest
                .kinds
                .iter()
                .any(|k| Some(k.name.as_str()) == kind && sc.targets_kind(k))
    }) else {
        return false;
    };
    let Some(rule) = card.rules.iter().find(|r| r.name == binding.rule) else {
        return false;
    };
    visibility.allows(reader, Guard::score(card, "summary"))
        && visibility.allows(reader, Guard::score(card, "details"))
        && binding
            .rule_digest
            .as_ref()
            .is_none_or(|pin| pin == &rebellion::rule_digest(card, rule))
}

/// Whether the entity page can link to a visible assignment. The policy alone
/// decides this. Missing or unreadable policy leaves the optional link hidden.
pub(crate) async fn has_assignment(
    state: &AppState,
    caller: &Caller,
    id: &str,
    kind: &str,
    visibility: Visibility,
) -> bool {
    let Some(root) = &state.config.report_root else {
        return false;
    };
    let Ok(policy) = policy(root.clone()).await else {
        return false;
    };
    policy.assignments.iter().any(|a| {
        a.binding.scope == id
            && binding_visible(
                &state.manifest,
                a,
                Some(kind),
                Some(&caller.subject),
                &caller.reader,
                visibility,
            )
    })
}

/// Whether any requirement that the caller may see is assigned to somebody who decides about it, so
/// that the portal offers the page for it. As with one entity, no readable policy means no.
pub(crate) async fn any_assignment(state: &AppState, caller: &Caller) -> bool {
    let Some(root) = &state.config.report_root else {
        return false;
    };
    let Ok(policy) = policy(root.clone()).await else {
        return false;
    };
    visible_assignments(state, caller, &policy.assignments)
        .await
        .is_ok_and(|visible| !visible.is_empty())
}

async fn visible_assignments<'a>(
    state: &AppState,
    caller: &Caller,
    assignments: &'a [Assignment],
) -> Result<Vec<&'a Assignment>, Response> {
    let scopes: Vec<_> = assignments
        .iter()
        .map(|a| a.binding.scope.as_str())
        .collect();
    let visibility = state.visibility(caller, &scopes).await?;
    let snapshot = state.snapshot();
    Ok(assignments
        .iter()
        .zip(visibility)
        .filter_map(|(a, v)| {
            let kind = snapshot
                .as_ref()
                .and_then(|p| p.derived.entities.get(&a.binding.scope))
                .map(|entity| entity.kind.as_str());
            binding_visible(
                &state.manifest,
                a,
                kind,
                Some(&caller.subject),
                &caller.reader,
                v,
            )
            .then_some(a)
        })
        .collect())
}

// `gate` is the recorded case decision. The target may still enforce a newer rule or a
// separate obligation. Return both states to API, MCP and portal clients.
fn case_view(
    case: &rebellion::Case,
    policy: &Policy,
    holds: &BTreeMap<(String, String, String), Vec<String>>,
) -> Value {
    let binding = &case.assignment;
    let key = (
        binding.scorecard.clone(),
        binding.scope.clone(),
        binding.rule.clone(),
    );
    let current = policy.adopter == case.adopter
        && policy
            .assignment(&binding.id)
            .is_some_and(|assignment| assignment.binding == *binding);
    let mut value = json!(case);
    value["effectiveGate"] =
        json!(
            (current && binding.meta_standard.is_none()).then(|| if holds.contains_key(&key) {
                rebellion::Gate::Held
            } else {
                rebellion::Gate::Enforcing
            })
        );
    value
}

pub(crate) async fn list(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    crate::graphql::rest(
        state,
        headers,
        None,
        crate::graphql::documents::DECISIONS,
        Value::Null,
    )
    .await
}

pub(crate) async fn list_data(read: &crate::graphql::Read) -> Result<Value, Response> {
    let state = &read.state;
    let caller = read.caller.clone();
    let root = state.config.report_root.clone().ok_or_else(missing_root)?;
    let p = match policy(root.clone()).await {
        Ok(policy) => policy,
        Err(response_error) if response_error.status() == StatusCode::NOT_FOUND => {
            return Ok(json!({"assignments":[],"cases":[]}));
        }
        Err(error) => return Err(error),
    };
    let visible = visible_assignments(state, &caller, &p.assignments).await?;
    let assignments: Vec<_> = visible
        .iter()
        .map(|a| {
            let actions: Vec<_> = Action::ALL
                .iter()
                .filter(|action| a.permits(&caller.subject, **action))
                .collect();
            let mut row = json!({"binding":a.binding,"actions":actions});
            if a.binding.meta_standard.is_some() && delegated(a, &caller.subject) {
                row["hearingRoute"] = json!(a.hearing_route);
            }
            row
        })
        .collect();
    let bindings: HashMap<_, _> = visible
        .iter()
        .map(|&a| (a.binding.id.as_str(), a))
        .collect();
    let mut cases = blocking(move || rebellion::list(&root, now())).await?;
    let holds = crate::report::rebellion::effective_holds(&state.manifest, &p, &cases);
    cases.retain(|c| {
        c.adopter == p.adopter
            && bindings.get(c.assignment.id.as_str()).is_some_and(|a| {
                case_binding_visible(Some(&caller.subject), caller.reader.admin, a, &c.assignment)
            })
    });
    let cases: Vec<_> = cases
        .iter()
        .map(|case| case_view(case, &p, &holds))
        .collect();
    Ok(json!({"adopter":p.adopter,"assignments":assignments,"cases":cases}))
}

pub(crate) async fn act(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(command): Json<Command>,
) -> Result<Response, Response> {
    crate::audit::note(|n| {
        n.target = Some(command.assignment.clone());
        n.detail("action", serde_json::json!(command.action));
    });
    let snap = state.snapshot();
    let caller = state.caller(&headers).await?;
    let snap = snap.ok_or_else(crate::routes::synchronizing)?;
    let _guard = state
        .guard_permissions(&snap)
        .await
        .map_err(|_| crate::routes::synchronizing())?;
    let root = state.config.report_root.clone().ok_or_else(missing_root)?;
    let p = policy(root.clone()).await?;
    let assignment = p
        .assignments
        .iter()
        .find(|a| a.binding.id == command.assignment)
        .ok_or_else(unavailable)?;
    if visible_assignments(&state, &caller, std::slice::from_ref(assignment))
        .await?
        .is_empty()
    {
        let mut hidden = unavailable();
        let there = crate::audit::Missing::Other(true);
        hidden.extensions_mut().insert(there);
        return Err(hidden);
    }
    let binding = assignment.binding.clone();
    Ok(response(
        blocking(move || {
            rebellion::apply_bound(
                &root,
                &caller.subject,
                &command,
                now(),
                &p.adopter,
                &binding,
            )
        })
        .await?,
    ))
}

pub(crate) async fn history(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    crate::graphql::rest(
        state,
        headers,
        None,
        crate::graphql::documents::DECISION_HISTORY,
        json!({"id":id}),
    )
    .await
}

pub(crate) async fn history_data(
    read: &crate::graphql::Read,
    id: String,
) -> Result<Value, Response> {
    let state = &read.state;
    let caller = read.caller.clone();
    let root = state.config.report_root.clone().ok_or_else(missing_root)?;
    let read_root = root.clone();
    let case_id = id.clone();
    let case = blocking(move || rebellion::get(&read_root, &case_id, now())).await?;
    let p = policy(root.clone()).await?;
    let assignment = p
        .assignment(&case.assignment.id)
        .filter(|a| {
            p.adopter == case.adopter
                && case_binding_visible(
                    Some(&caller.subject),
                    caller.reader.admin,
                    a,
                    &case.assignment,
                )
        })
        .ok_or_else(unavailable)?;
    if visible_assignments(state, &caller, std::slice::from_ref(assignment))
        .await?
        .is_empty()
    {
        return Err(unavailable());
    }
    let events = blocking(move || rebellion::history_for(&root, &caller.subject, &id)).await?;
    Ok(json!({"events":events}))
}
