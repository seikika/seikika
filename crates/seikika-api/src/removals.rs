//! Removals that a full read left waiting: what an administrator sees of them, and accepting one
//! (docs/design/connector-control.md).
//!
//! A read that would remove nearly all records of a kind usually means a source that answered with
//! the wrong thing, so the portal keeps them. When the source did change that much, an
//! administrator accepts the number they looked at. The portal then reads the source again and
//! lets that one read remove up to that many records. What was found earlier is never removed
//! without asking the source once more.

use crate::routes::problem;
use crate::state::AppState;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use seikika_connect::Request;
use seikika_connect::core::hub::held::HeldRemoval;
use seikika_connect::core::reconcile::Plan;
use seikika_connect::hub::{DEFAULT_TIMEOUT_MS, Snapshot, now_ms, rfc3339};
use seikika_model::manifest::Connector;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

/// Keep what `decided` held of a finished read, or that it held nothing.
pub(crate) fn note(s: &AppState, connector: &str, snapshot: &Snapshot, decided: &Plan) {
    let held = match decided {
        Plan::Hold {
            missing,
            existing,
            reason,
        } => Some(HeldRemoval {
            missing: *missing,
            existing: *existing,
            reason: reason.clone(),
            acceptable: !snapshot.tainted,
            at_ms: now_ms(),
        }),
        Plan::Nothing | Plan::Delete { .. } => None,
    };
    s.hub
        .update(|h| h.note_removal(connector, &snapshot.kind, held));
}

/// The kinds of `c` with records that its last full read did not report, for `/v1/connectors`.
pub(crate) fn held(s: &AppState, c: &Connector) -> Value {
    let held = c.records.iter().filter_map(|kind| {
        let h = s.hub.read(|h| h.held_removal(&c.name, kind).cloned())?;
        let acceptable = h.acceptable && s.hub.can_resync(&c.name, kind);
        Some((
            kind.clone(),
            json!({"missing": h.missing, "existing": h.existing, "reason": h.reason,
                "acceptable": acceptable, "at": rfc3339(h.at_ms / 1000)}),
        ))
    });
    Value::Object(held.collect())
}

/// The held removal that an administrator accepts.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accept {
    kind: String,
    /// How many records the administrator saw waiting. No more than that are removed.
    missing: usize,
}

/// `POST /v1/connectors/{name}/removals`: read the kind again and let that read remove as many
/// records as the last one held.
pub async fn accept(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(name): Path<String>,
    Json(body): Json<Accept>,
) -> Response {
    let caller = match s.caller(&headers).await {
        Ok(c) if c.admin => c,
        Ok(c) => {
            return problem(
                StatusCode::FORBIDDEN,
                "forbidden",
                format!("{} is not a portal admin", c.user),
            );
        }
        Err(r) => return r,
    };
    let Accept { kind, missing } = body;
    let held = s.hub.read(|h| h.held_removal(&name, &kind).cloned());
    let Some(held) = held else {
        return problem(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("no removal of {kind} by {name} is waiting"),
        );
    };
    let refused = if held.missing != missing {
        Some(format!(
            "the last read left {} records waiting, not {missing}: look at the new number first",
            held.missing
        ))
    } else if !held.acceptable {
        Some("a message of that read was unusable, so nobody knows which records are gone: correct what the connector sent and let it read again".to_owned())
    } else if !s.hub.can_resync(&name, &kind) {
        Some(format!(
            "{name} cannot be asked to read {kind} again: let it send a `delete` for each record"
        ))
    } else {
        None
    };
    if let Some(why) = refused {
        return problem(StatusCode::CONFLICT, "removal-not-acceptable", why);
    }
    let timeout = |r: seikika_connect::hub::Registration| r.timeout_ms("resync");
    let timeout_ms = s
        .hub
        .registration(&name)
        .map_or(DEFAULT_TIMEOUT_MS, timeout);
    let request = Request {
        kinds: vec![kind.clone()],
        accepted_removals: missing,
        reason: format!("{} accepted the removal of {missing} records", caller.user),
        requested_by: caller.user.clone(),
        ..Request::new(&name, "resync", "interactive", timeout_ms)
    };
    match crate::control::enqueue(&s, request).await {
        Ok(command) => {
            tracing::warn!(connector = %name, kind = %kind, missing, by = %caller.user, "an administrator accepted a held removal");
            (StatusCode::ACCEPTED, Json(json!({"command": command}))).into_response()
        }
        Err(e) => problem(StatusCode::SERVICE_UNAVAILABLE, "connector-control", e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connectors::ingest_messages;
    use seikika_store::{MemStore, SharedMem};
    use std::sync::Mutex;
    use std::time::Duration;

    fn state() -> Arc<AppState> {
        let portal = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-portal");
        let src = seikika_model::load::load(&portal).unwrap();
        let (manifest, errors) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
        assert!(errors.is_empty(), "{errors:?}");
        let store = Arc::new(SharedMem(Mutex::new(MemStore::new())));
        crate::app_state(
            manifest.unwrap(),
            &src.document,
            store,
            None,
            crate::Config::default(),
        )
    }

    /// Answer the read that `command` asks for with the first `kept` repositories.
    async fn answer(s: &Arc<AppState>, command: &str, kept: usize) -> usize {
        // The portal's own first read may be sent before it.
        while !s
            .hub
            .take("github", Duration::from_secs(5))
            .await
            .iter()
            .any(|sent| sent["command_id"] == command)
        {}
        let mut frames: Vec<Value> = (0..kept).map(|i| record(i, command)).collect();
        frames.push(
            json!({"type": "snapshot_complete", "kind": "repository", "command_id": command}),
        );
        frames.push(json!({"type": "complete", "command_id": command, "status": "succeeded"}));
        assert!(ingest_messages(s, "github", frames).await.is_ok());
        s.store.snapshot().await.unwrap().records.len()
    }

    fn record(i: usize, command: &str) -> Value {
        json!({"type": "record", "kind": "repository", "externalId": format!("repo:{i}"),
            "data": {}, "command_id": command})
    }

    async fn accepted(s: &Arc<AppState>, missing: usize) -> Result<String, StatusCode> {
        let body = Accept {
            kind: "repository".into(),
            missing,
        };
        let headers = HeaderMap::from_iter([(
            axum::http::HeaderName::from_static("x-seikika-user"),
            axum::http::HeaderValue::from_static("dave"),
        )]);
        let path = Path("github".to_owned());
        let answer = accept(State(s.clone()), headers, path, Json(body)).await;
        if answer.status() != StatusCode::ACCEPTED {
            return Err(answer.status());
        }
        let body = axum::body::to_bytes(answer.into_body(), 4096)
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&body).unwrap();
        Ok(body["command"].as_str().unwrap().to_owned())
    }

    #[tokio::test]
    async fn an_accepted_removal_is_read_again_and_removes_no_more_than_was_seen() {
        let s = state();
        let register = json!({"type": "register", "connector": "github", "version": "1",
            "instance": "i", "capabilities": {"resync": ["repository"], "max_concurrency": 9}});
        let mut frames = vec![register];
        for i in 0..20 {
            let mut one = record(i, "");
            one.as_object_mut().unwrap().remove("command_id");
            frames.push(one);
        }
        assert!(ingest_messages(&s, "github", frames).await.is_ok());
        let github = |s: &AppState| {
            let mut all = s.manifest.connectors.iter();
            let c = all.find(|c| c.name == "github").unwrap();
            held(s, c)["repository"].clone()
        };
        assert_eq!(accepted(&s, 19).await, Err(StatusCode::NOT_FOUND));

        let mut read = Request::new("github", "resync", "interactive", 60_000);
        read.kinds = vec!["repository".into()];
        let first = s.hub.enqueue(read);
        assert_eq!(answer(&s, &first, 2).await, 20, "18 of 20 are too many");
        let shown = github(&s);
        assert_eq!(
            (&shown["missing"], &shown["acceptable"]),
            (&json!(18), &json!(true))
        );

        assert_eq!(
            accepted(&s, 20).await,
            Err(StatusCode::CONFLICT),
            "not what was seen"
        );
        // The source answers with nothing at all this time: that is more than was accepted.
        let again = accepted(&s, 18).await.unwrap();
        assert_eq!(answer(&s, &again, 0).await, 20);
        assert_eq!(github(&s)["missing"], 20);
        let again = accepted(&s, 20).await.unwrap();
        assert_eq!(answer(&s, &again, 2).await, 2);
        assert_eq!(github(&s), Value::Null);
    }
}
