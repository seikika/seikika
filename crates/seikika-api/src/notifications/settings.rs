//! What the caller set for their own notifications: muted senders, and email.

use super::outside::loaded;
use super::{blocking, files, private, unavailable};
use crate::routes::problem;
use crate::state::AppState;
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use seikika_store::StoreError;
use seikika_store::notifications::{Settings, SettingsChange};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub(super) async fn settings_of(s: &AppState, reader: &str) -> Result<Settings, StoreError> {
    if let Some(pg) = &s.pg {
        return pg
            .notification_settings(&s.manifest.portal.name, reader)
            .await;
    }
    let (inbox, reader) = (files(s), reader.to_owned());
    blocking(move || inbox.settings(&reader)).await
}

async fn document(s: &Arc<AppState>, settings: &Settings) -> Value {
    let muted: Vec<&str> = settings
        .muted
        .iter()
        .filter_map(|m| m.strip_prefix("connector:"))
        .collect();
    let mut doc = json!({"muted": muted});
    // Nothing to turn off where the portal sends no email.
    if loaded(s).await.emails() {
        doc["email"] = json!(settings.email);
    }
    doc
}

/// `GET /v1/notifications/settings` — the senders the caller muted, and, where the portal sends
/// email, whether it emails them.
pub async fn show(State(s): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    crate::graphql::account(s, headers, crate::graphql::documents::SETTINGS, Value::Null).await
}

pub(crate) async fn settings_data(s: &Arc<AppState>, user: &str) -> Result<Value, Response> {
    let settings = settings_of(s, user).await.map_err(unavailable)?;
    Ok(document(s, &settings).await)
}

/// Body of `POST /v1/notifications/settings`. What it leaves out stays as it is.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeBody {
    /// Connectors to mute.
    #[serde(default)]
    mute: Vec<String>,
    /// Connectors to hear from again.
    #[serde(default)]
    unmute: Vec<String>,
    email: Option<bool>,
}

/// `POST /v1/notifications/settings` — change the caller's own settings, and return them.
pub async fn change(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<ChangeBody>,
) -> Response {
    let caller = match s.caller(&headers).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let known = |name: &String| s.manifest.connectors.iter().any(|c| c.name == *name);
    if let Some(name) = body.mute.iter().find(|name| !known(name)) {
        return problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            "unknown-sender",
            format!("no connector is named {name}; only connectors can be muted"),
        );
    }
    let sources = |names: Vec<String>| {
        names
            .into_iter()
            .map(|n| format!("connector:{n}"))
            .collect()
    };
    let change = SettingsChange {
        mute: sources(body.mute),
        unmute: sources(body.unmute),
        email: body.email,
    };
    let portal = s.manifest.portal.name.clone();
    let changed = if let Some(pg) = &s.pg {
        pg.change_notification_settings(&portal, &caller.user, &change)
            .await
    } else {
        let inbox = files(&s);
        blocking(move || {
            crate::actions::private_directory(&crate::actions::served_dir(&portal))
                .map_err(StoreError::Io)?;
            inbox.change_settings(&caller.user, &change)
        })
        .await
    };
    match changed {
        Ok(settings) => private(document(&s, &settings).await),
        Err(e) => unavailable(e),
    }
}
