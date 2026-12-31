//! A full read that an administrator asks for, and the removals it may make.
//!
//! A read that leaves out nearly all records of a kind removes none of them, because a broken
//! source looks the same as an empty one. An administrator who has looked at the source accepts the
//! removal by its size: the kind is read again, and what is missing then goes, up to that number.

use crate::AppState;
use crate::routes::problem;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use seikika_connect::hub::{Request, rfc3339};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

/// What to read again.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resync {
    kind: String,
    /// The most records the read may remove, whatever share of the kind they are.
    #[serde(default)]
    accept_removals: Option<usize>,
}

/// The kinds of `c` whose last complete read left out records that are kept.
pub(crate) fn held(s: &AppState, c: &seikika_model::manifest::Connector) -> Value {
    let held = c.records.iter().filter_map(|kind| {
        let h = s.hub.read(|h| h.held_removal(&c.name, kind).cloned())?;
        let at = rfc3339(h.at_ms / 1000);
        Some((
            kind.clone(),
            json!({"missing": h.missing, "existing": h.existing, "reason": h.reason, "at": at}),
        ))
    });
    Value::Object(held.collect())
}

/// `POST /v1/connectors/{name}/resync` — read one kind in full now (administrators).
pub async fn resync_connector(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(name): Path<String>,
    wanted: Result<axum::Json<Resync>, JsonRejection>,
) -> Response {
    let caller = match s.caller(&headers).await {
        Ok(c) if c.reader.admin => c,
        Ok(c) => {
            let detail = format!("{} is not a portal admin", c.user);
            return problem(StatusCode::FORBIDDEN, "forbidden", detail);
        }
        Err(r) => return r,
    };
    let wanted = match wanted {
        Ok(axum::Json(wanted)) => wanted,
        Err(e) => return problem(e.status(), "invalid-request", e.body_text()),
    };
    let kind = wanted.kind;
    crate::audit::note(|n| {
        n.detail("kind", kind.as_str());
        if let Some(up_to) = wanted.accept_removals {
            n.detail("accept_removals", up_to);
        }
    });
    let declared = s.manifest.connectors.iter().find(|c| c.name == name);
    if !declared.is_some_and(|c| c.records.contains(&kind)) {
        let detail = format!("no connector {name} that reads {kind} is declared in the manifest");
        return problem(StatusCode::NOT_FOUND, "not-found", detail);
    }
    if !s.hub.can_resync(&name, &kind) {
        let detail = format!("{name} is not registered, or cannot read all of {kind}");
        return problem(StatusCode::CONFLICT, "not-resyncable", detail);
    }
    let timeout = (s.hub.registration(&name))
        .map_or(seikika_connect::hub::DEFAULT_TIMEOUT_MS, |r| {
            r.timeout_ms("resync")
        });
    let accept_removals = wanted.accept_removals;
    if let Some(up_to) = accept_removals {
        tracing::info!(connector = %name, %kind, up_to, by = %caller.user, "accepted resync deletes");
    }
    let request = Request {
        kinds: vec![kind],
        reason: "asked for by an administrator".into(),
        requested_by: caller.user,
        accept_removals,
        ..Request::new(&name, "resync", "interactive", timeout)
    };
    match crate::control::enqueue(&s, request).await {
        Ok(id) => (StatusCode::ACCEPTED, axum::Json(json!({"command": id}))).into_response(),
        Err(e) => problem(StatusCode::SERVICE_UNAVAILABLE, "connector-control", e),
    }
}
