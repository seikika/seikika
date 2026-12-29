//! The server's way to its connectors for the `connector` executor: a [`Line`] over the hub, so
//! a `preview`, `run`, verification `refresh` or `cancel` is queued, delivered and completed like
//! any other connector command, whatever transport the connector uses.

use crate::control::Cancel;
use crate::state::AppState;
use seikika_connect::{Command, Request, Status};
use seikika_exec::line::{Call, Line, Reply};
use serde_json::{Value, json};
use std::sync::{Arc, Weak};

/// A [`Line`] over the portal's hub. It holds the state weakly: the line registry outlives it.
pub struct HubLine {
    s: Weak<AppState>,
}

impl HubLine {
    /// Install a hub line for `s`'s portal, replacing any earlier one.
    pub fn install(s: &Arc<AppState>) {
        seikika_exec::line::install(
            &s.manifest.portal.name,
            Arc::new(Self {
                s: Arc::downgrade(s),
            }),
        );
    }

    /// Run `f` with this server's line as the way to its portal's connectors on this thread.
    pub fn scoped<T>(s: &Arc<AppState>, f: impl FnOnce() -> T) -> T {
        let line = Arc::new(Self {
            s: Arc::downgrade(s),
        });
        seikika_exec::line::scoped(&s.manifest.portal.name, line, f)
    }

    fn state(&self) -> Result<Arc<AppState>, String> {
        self.s
            .upgrade()
            .ok_or_else(|| "the portal is shutting down".into())
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// The [`Reply`] for a command the hub holds.
fn reply(c: Command) -> Reply {
    let status = serde_json::to_value(&c.status)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| "failed".into());
    Reply {
        command_id: c.id,
        status,
        errors: c.errors,
        result: c.result.unwrap_or_else(|| json!({})),
        external: c.external,
        progress: c.progress.into_iter().collect(),
        records: c.records,
    }
}

impl Line for HubLine {
    fn capabilities(&self, connector: &str) -> Result<Value, String> {
        self.state()?
            .hub
            .registration(connector)
            .map(|r| r.capabilities)
            .ok_or_else(|| format!("connector {connector} has not registered with this portal"))
    }

    /// Blocks until the command ends: call it off the async workers (the action lifecycle runs in
    /// `spawn_blocking`).
    fn call(&self, connector: &str, call: Call) -> Result<Reply, String> {
        let s = self.state()?;
        let rt = tokio::runtime::Handle::try_current()
            .map_err(|_| "no async runtime to wait on the hub".to_owned())?;
        let ms = u64::try_from(call.timeout.as_millis()).unwrap_or(u64::MAX);
        let reason = call.body["reason"].as_str().unwrap_or_default().to_owned();
        let request = match call.command {
            "cancel" => return rt.block_on(cancel(&s, connector, &call.body, &reason)),
            "refresh" => Request {
                kind: call.body["kind"].as_str().map(str::to_owned),
                external_ids: strings(&call.body["external_ids"]),
                selector: call.body.get("selector").cloned(),
                keep_records: true,
                accept_removals: None,
                reason,
                ..Request::new(connector, "refresh", "verification", ms)
            },
            command @ ("preview" | "run") => Request {
                idempotent: call.idempotent,
                requested_by: call.body["identity"]["principal"]
                    .as_str()
                    .unwrap_or("seikika")
                    .to_owned(),
                reason: if reason.is_empty() {
                    format!("{command} an action")
                } else {
                    reason
                },
                ..Request::action(connector, command, call.body.clone(), ms)
            },
            other => return Err(format!("no {other} command on a hub line")),
        };
        let id = rt.block_on(crate::control::enqueue(&s, request))?;
        let done = rt
            .block_on(
                s.hub
                    .wait(&id, call.timeout + std::time::Duration::from_secs(5)),
            )
            .ok_or_else(|| format!("command {id} is gone"))?;
        if !done.status.terminal() {
            let unwanted = Cancel {
                id: id.clone(),
                reason: "nobody waits for it any more".into(),
                unknown_to: None,
            };
            if let Err(e) = rt.block_on(crate::control::cancel(&s, unwanted)) {
                tracing::warn!(command = %id, error = %e, "could not cancel a connector command");
            }
            return Err(format!(
                "connector {connector} did not complete {} {id} in time",
                call.command
            ));
        }
        Ok(reply(done))
    }
}

/// A cancel goes out on the connector's session; nothing waits for the connector to stop.
async fn cancel(
    s: &Arc<AppState>,
    connector: &str,
    body: &Value,
    reason: &str,
) -> Result<Reply, String> {
    let target = body["target"].as_str().ok_or("a cancel names its target")?;
    let before = s.hub.get(target);
    // The hub forgets old commands; a tracked run still lives at the connector.
    let sent = crate::control::cancel(
        s,
        Cancel {
            id: target.to_owned(),
            reason: reason.to_owned(),
            unknown_to: before.is_none().then(|| connector.to_owned()),
        },
    )
    .await?;
    let stopped = s
        .hub
        .get(target)
        .is_some_and(|c| c.status == Status::Cancelled);
    let errors = if sent || stopped {
        vec![]
    } else if before.is_some() {
        vec![json!({"code": "invalid", "message": format!("{target} has already ended")})]
    } else {
        vec![
            json!({"code": "disconnected", "message": format!("connector {connector} is not connected")}),
        ]
    };
    Ok(Reply {
        command_id: format!("{target}x"),
        status: if errors.is_empty() {
            "succeeded"
        } else {
            "failed"
        }
        .into(),
        errors,
        result: json!({}),
        external: None,
        progress: vec![],
        records: vec![],
    })
}
