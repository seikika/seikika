//! Connector runtime (docs/design/connector-control.md, v1-spec §7.4): one ingest path for every
//! transport, in-image connectors supervised as child processes over stdio, the long-poll
//! endpoint for remote connectors, refresh requests, command status, initial and freshness-driven
//! resyncs, and resync reconciliation with the deletion safety valve.

use crate::confine::files::Files;
use crate::control::Lead;
use crate::routes::problem;
use crate::state::AppState;
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use seikika_connect::Request;
use seikika_connect::stdio::FrameReader;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};

/// The portal version a `welcome` names.
pub const SEIKIKA_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The `welcome` for `connector`: the hub's, `notifications` when the manifest lets it send them,
/// and `new` when the portal holds none of its records.
pub(crate) async fn welcome(s: &AppState, connector: &str) -> Value {
    let mut welcome = s.hub.welcome(connector, SEIKIKA_VERSION);
    let declared = s.manifest.connectors.iter().find(|c| c.name == connector);
    if let Some(features) = welcome["features"].as_array_mut() {
        if declared.is_some_and(|c| c.notify) {
            features.push(json!("notifications"));
        }
        // Read over HTTP, so only for a connector that runs elsewhere.
        if s.store.keeps_memory() && declared.is_some_and(|c| c.runtime == "remote") {
            features.push(json!("memory"));
        }
    }
    // A shared portal that forgets its records at each restart looks new and is not. That, or a
    // store that cannot say, leaves a connector to take the careful way.
    if (s.store.kind() == "postgres" || s.config.auth_mode == "dev")
        && let Ok(stored) = s.store.snapshot().await
        && !stored.records.iter().any(|r| r.connector == connector)
    {
        welcome["new"] = json!(true);
    }
    welcome
}

/// Validate and apply one batch of connector messages (records, deletes and control messages).
pub async fn ingest_messages(
    s: &Arc<AppState>,
    connector: &str,
    messages: Vec<Value>,
) -> Result<u64, Response> {
    let Some(lead) = s.control.lead().await else {
        return Err(not_leading());
    };
    // Records are found again by their input version. Anything else must be stored before the
    // connector goes on, because another instance may have to.
    let control = messages
        .iter()
        .any(|m| !matches!(m["type"].as_str(), Some("record" | "delete" | "progress")));
    let version = ingest(s, &lead, connector, messages, false).await?;
    if control {
        stored(s, &lead, connector).await?;
    }
    Ok(version)
}

/// The answer of an instance that may not change connector state.
pub(crate) fn not_leading() -> Response {
    problem(
        StatusCode::SERVICE_UNAVAILABLE,
        "connector-control",
        "no instance leads connector control right now: try again shortly",
    )
}

/// Store what `connector`'s messages changed, or say that they must be sent again.
pub(crate) async fn stored(s: &AppState, lead: &Lead<'_>, connector: &str) -> Result<(), Response> {
    crate::control::flush_connector(s, lead, connector)
        .await
        .map_err(|e| problem(StatusCode::SERVICE_UNAVAILABLE, "connector-control", e))
}

/// Applies a remote batch after checking its tagged data results against dispatched work.
///
/// If supplied, commits the reserved (instance, batch number) after reconciliation and control
/// updates. The HTTP handler manages its own reservation so it passes `None` here.
///
/// # Errors
///
/// Rejects an invalid batch or a raw-store failure as an HTTP problem response.
pub async fn ingest_numbered(
    s: &Arc<AppState>,
    lead: &Lead<'_>,
    connector: &str,
    messages: Vec<Value>,
    numbered: Option<(&str, u64)>,
) -> Result<u64, Response> {
    let result = ingest(s, lead, connector, messages, true).await?;
    if let Some((instance, seq)) = numbered {
        s.hub.commit_batch(connector, instance, seq);
    }
    Ok(result)
}

async fn ingest(
    s: &Arc<AppState>,
    lead: &Lead<'_>,
    connector: &str,
    messages: Vec<Value>,
    remote: bool,
) -> Result<u64, Response> {
    let Some(declared) = s.manifest.connectors.iter().find(|c| c.name == connector) else {
        return Err(problem(
            StatusCode::FORBIDDEN,
            "unknown-connector",
            format!("connector {connector} is not declared in the manifest"),
        ));
    };
    // Keep reconciliation and completion in order with other writes from this connector.
    let _ingest = s.connector_ingest[connector].lock().await;
    let messages = validate_batch(s, connector, messages, &declared.records, remote)
        .map_err(|error| *error)?;
    let notifications = crate::notifications::from_messages(connector, declared.notify, &messages)
        .map_err(|e| problem(StatusCode::UNPROCESSABLE_ENTITY, "invalid-notification", e))?;
    let records = messages
        .iter()
        .filter(|m| m.get("type").and_then(Value::as_str) == Some("record"))
        .count();
    let changes_inputs = messages.iter().any(|m| {
        matches!(
            m.get("type").and_then(Value::as_str),
            Some("record" | "delete")
        )
    });
    // Control-only batches (register, ack, complete, …) don't change inputs, so they don't create
    // an input version: the snapshot id changes only when data does.
    let version = if changes_inputs {
        crate::control::store_batch(s, lead, connector, &messages)
            .await
            .map_err(|e| crate::routes::store_problem(&e))?
    } else {
        s.store
            .input_version()
            .await
            .map_err(|e| crate::routes::store_problem(&e))?
    };
    // After the records they may be about, and before a completion says the batch is done. If this
    // fails the connector sends the batch again, which stores the same records and notifications.
    crate::control::store_notifications(s, lead, notifications)
        .await
        .map_err(|e| crate::routes::store_problem(&e))?;
    seikika_telemetry::catalog::record_ingest(records as u64);
    let registered = messages.iter().any(|m| m["type"] == "register");
    for m in messages.iter().filter(|m| m["type"] == "register") {
        for warning in seikika_connect::core::check::capability_warnings(m) {
            tracing::warn!(connector = %connector, "{warning}");
        }
    }
    let instance = || s.hub.registration(connector).map(|r| r.instance);
    let before = instance();
    let version = apply_control(s, lead, connector, &messages, version).await;
    if registered {
        // Another instance does not know what changed at the source before it started.
        let mut declared = s.manifest.connectors.iter();
        if before.is_some()
            && before != instance()
            && let Some(c) = declared.find(|c| c.name == connector)
        {
            s.hub.update(|h| h.read_again(connector, unscheduled(c)));
        }
        initial_resync(s, connector);
    }
    s.changed.notify_one();
    Ok(version)
}

fn validate_batch(
    s: &Arc<AppState>,
    connector: &str,
    messages: Vec<Value>,
    declared: &[String],
    remote: bool,
) -> Result<Vec<Value>, Box<Response>> {
    // Invalid results of a known command are quarantined: dropped, reported on that command,
    // and the rest of the batch kept. Anything else invalid rejects the whole batch.
    let parts = seikika_connect::core::check::partition(messages, declared);
    if !parts.rejected.is_empty() {
        return Err(Box::new(problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid-messages",
            batch_problems(&parts),
        )));
    }
    let uses_memory =
        |m: &Value| m["if_version"].is_u64() || m["kind"] == seikika_store::MEMORY_KIND;
    if !s.store.keeps_memory() && parts.accepted.iter().any(uses_memory) {
        return Err(Box::new(problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            "no-memory",
            "this portal's store does not list `memory` in its `welcome`",
        )));
    }
    if let Err(e) = check_opens(s, connector, &parts.accepted) {
        return Err(Box::new(problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid-open",
            e,
        )));
    }
    if remote && let Err(index) = s.hub.check_remote_results(connector, &parts.accepted) {
        return Err(Box::new(problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            "out-of-scope-result",
            format!(
                "accepted message {} is outside its command scope",
                index + 1
            ),
        )));
    }
    for q in &parts.quarantined {
        tracing::warn!(connector = %connector, command = %q.command_id,
            problems = %q.problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "),
            "quarantined an invalid connector message");
        s.hub.quarantine(connector, q);
    }
    Ok(s.hub.hold_back_preview_results(connector, parts.accepted))
}

/// Every problem of a rejected batch, rejected and quarantined messages alike, as
/// `message N: problem` joined by `; `.
fn batch_problems(parts: &seikika_connect::core::check::Partition) -> String {
    let rejected = parts.rejected.iter().map(|r| (r.index, &r.problems));
    let quarantined = parts.quarantined.iter().map(|q| (q.index, &q.problems));
    rejected
        .chain(quarantined)
        .flat_map(|(index, problems)| problems.iter().map(move |p| format!("message {index}{p}")))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Checks every `open` in a batch before anything is stored: its results must find their
/// command. The error names the first that fails.
fn check_opens(s: &Arc<AppState>, connector: &str, messages: &[Value]) -> Result<(), String> {
    // The same `open` twice is opened once, as a resent one is.
    for (index, m) in messages
        .iter()
        .enumerate()
        .filter(|(_, m)| m["type"] == "open")
    {
        s.hub
            .check_open(connector, m)
            .map_err(|e| format!("message {index}: {e}"))?;
    }
    Ok(())
}

/// Reconcile each marker before exposing a later completion, even when they share a batch.
async fn apply_control(
    s: &AppState,
    lead: &Lead<'_>,
    connector: &str,
    messages: &[Value],
    mut version: u64,
) -> u64 {
    if !messages.iter().any(|m| m["type"] == "snapshot_complete") {
        s.hub.on_messages(connector, messages, version);
        return version;
    }

    // Raw data is stored as one transaction. A later observation in that transaction is
    // already in the store when we apply an earlier marker, and must survive reconciliation.
    let last_records: std::collections::HashMap<_, _> = messages
        .iter()
        .enumerate()
        .filter(|(_, m)| m["type"] == "record")
        .filter_map(|(index, m)| Some(((m["kind"].as_str()?, m["externalId"].as_str()?), index)))
        .collect();
    let mut end = 0;
    for chunk in messages.split_inclusive(|message| message["type"] == "snapshot_complete") {
        end += chunk.len();
        for snapshot in s.hub.on_messages(connector, chunk, version) {
            let reported_later = |id: &str| {
                last_records
                    .get(&(snapshot.kind.as_str(), id))
                    .is_some_and(|index| *index >= end)
            };
            match reconcile(s, lead, connector, &snapshot, reported_later).await {
                Ok(Some(committed)) => version = committed,
                Ok(None) => {}
                Err(error) => {
                    let id = chunk.last().and_then(|m| m["command_id"].as_str());
                    if let Some(id) = id {
                        s.hub.reconciliation_failed(connector, id, &snapshot.kind);
                    }
                    tracing::error!(connector, kind = %snapshot.kind, %error, "could not reconcile connector snapshot");
                }
            }
        }
    }
    version
}

/// After a full read of a kind, delete the records it no longer reports, unless the plan holds
/// the deletes (`seikika_connect::core::reconcile::plan`): too large a share, or a quarantined
/// message hid an id.
async fn reconcile(
    s: &AppState,
    lead: &Lead<'_>,
    connector: &str,
    snapshot: &seikika_connect::hub::Snapshot,
    reported_later: impl Fn(&str) -> bool,
) -> Result<Option<u64>, seikika_store::StoreError> {
    use seikika_connect::core::hub::reads::HeldRemoval;
    use seikika_connect::core::reconcile::{Plan, plan_accepting};
    let snap = s.store.snapshot().await?;
    let kind = snapshot.kind.as_str();
    let existing: Vec<&String> = snap
        .records
        .iter()
        .filter(|r| r.connector == connector && r.kind == kind && !reported_later(&r.external_id))
        .map(|r| &r.external_id)
        .collect();
    let plan = plan_accepting(
        &existing,
        &snapshot.seen,
        snapshot.tainted,
        snapshot.accept_removals,
    );
    let keep = |held| {
        s.hub
            .update(|h| h.note_held_removal(connector, snapshot, held))
    };
    match plan {
        Plan::Nothing => keep(None),
        Plan::Hold {
            missing,
            existing,
            reason,
        } => {
            tracing::warn!(connector = %connector, kind = %kind, missing, existing, reason = %reason, "held resync deletes");
            keep(Some(HeldRemoval {
                missing,
                existing,
                reason,
                at_ms: seikika_connect::hub::now_ms(),
            }));
        }
        Plan::Delete { ids } => {
            let deletes: Vec<Value> = ids
                .iter()
                .map(|id| json!({"type": "delete", "kind": kind, "externalId": id}))
                .collect();
            let version = crate::control::store_batch(s, lead, connector, &deletes).await?;
            keep(None);
            return Ok(Some(version));
        }
    }
    Ok(None)
}

/// The kinds of `c` without a freshness policy. Only the connector itself notices when their source
/// changes, for as long as it runs.
pub(crate) fn unscheduled(c: &seikika_model::manifest::Connector) -> Vec<String> {
    let kinds = c.records.iter();
    kinds
        .filter(|k| !c.freshness.contains_key(*k))
        .cloned()
        .collect()
}

/// A connector that registers gets a resync of its declared kinds that were never read, or are
/// due again ([`seikika_connect::core::hub::HubCore::define`]).
fn initial_resync(s: &Arc<AppState>, connector: &str) {
    let Some(c) = s.manifest.connectors.iter().find(|c| c.name == connector) else {
        return;
    };
    if let Some(said) = s
        .hub
        .registration(connector)
        .and_then(|r| not_offered(c, &r.capabilities))
    {
        tracing::warn!(connector = %connector, "{said}");
    }
    let kinds: Vec<String> = c
        .records
        .iter()
        .filter(|k| s.hub.can_resync(connector, k) && s.hub.read(|h| h.needs_read(connector, k)))
        .cloned()
        .collect();
    let mut grouped: Vec<(Option<usize>, Vec<String>)> = Vec::new();
    for kind in kinds {
        let source = shared_source(c, &kind);
        match grouped
            .iter_mut()
            .find(|(at, _)| at.is_some() && *at == source)
        {
            Some((_, together)) => together.push(kind),
            None => grouped.push((source, vec![kind])),
        }
    }
    for (_, kinds) in grouped {
        s.hub.enqueue(Request {
            connector: connector.into(),
            command: "resync",
            kind: None,
            kinds,
            external_ids: vec![],
            reason: "initial sync".into(),
            priority: "background",
            timeout_ms: s
                .hub
                .registration(connector)
                .map_or(seikika_connect::hub::DEFAULT_TIMEOUT_MS, |r| {
                    r.timeout_ms("resync")
                }),
            selector: None,
            since: None,
            requested_by: "seikika".into(),
            body: None,
            idempotent: false,
            keep_records: false,
            accept_removals: None,
        });
    }
}

/// What to say when `records` lists kinds that a connector which can read others does not offer. A
/// misspelled kind would otherwise bring nothing, without a word.
fn not_offered(c: &seikika_model::manifest::Connector, capabilities: &Value) -> Option<String> {
    let reads: Vec<&str> = capabilities["resync"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let offers = |kind: &str| reads.contains(&kind) || !capabilities["refresh"][kind].is_null();
    let unknown = c.records.iter().filter(|kind| !offers(kind));
    let unknown: Vec<&str> = unknown.map(String::as_str).collect();
    (!unknown.is_empty() && !reads.is_empty()).then(|| {
        format!(
            "`records` lists {}, which the connector does not offer to read. It reads {}",
            unknown.join(", "),
            reads.join(", ")
        )
    })
}

/// What `kind` is read from together with other kinds of `c`, or `None` when it is read alone: the
/// organization of the GitHub reader, or the runner job that prints it. One command then reads them
/// all. Asking for each kind apart would run the job again for each, and a job's kinds fail
/// together anyway.
fn shared_source(c: &seikika_model::manifest::Connector, kind: &str) -> Option<usize> {
    if is_github_org(c) {
        return Some(0);
    }
    if c.package != "builtin:runner" {
        return None;
    }
    let jobs = c.config.as_ref()?["jobs"].as_array()?;
    jobs.iter().position(|job| {
        job["kinds"]
            .as_array()
            .is_some_and(|kinds| kinds.iter().any(|k| k == kind))
    })
}

/// Joins the reads of `c` that are due at once and come from the same place into one.
fn join_reads(c: &seikika_model::manifest::Connector, due: Vec<Request>) -> Vec<Request> {
    let mut joined: Vec<(Option<usize>, Request)> = Vec::new();
    for request in due {
        let source = match request.kinds.as_slice() {
            [kind] => shared_source(c, kind),
            _ => None,
        };
        match joined
            .iter_mut()
            .find(|(at, first)| at.is_some() && *at == source && first.reason == request.reason)
        {
            Some((_, first)) => first.kinds.extend(request.kinds),
            None => joined.push((source, request)),
        }
    }
    joined.into_iter().map(|(_, request)| request).collect()
}

fn parse_duration(s: &str) -> Option<Duration> {
    let (n, unit) = s.split_at(s.len().checked_sub(1)?);
    let n: u64 = n.parse().ok()?;
    Some(Duration::from_secs(match unit {
        "s" => n,
        "m" => n * 60,
        "h" => n * 3600,
        "d" => n * 86_400,
        _ => return None,
    }))
}

/// How old records of `kind` may get before they are read again, if `c` says so.
pub(crate) fn freshness(c: &seikika_model::manifest::Connector, kind: &str) -> Option<Duration> {
    parse_duration(c.freshness.get(kind)?)
}

/// Freshness policies (manifest `connectors[].freshness`): resync a kind when its last full read
/// is older than its policy. A kind without one is read again only until its first read succeeds.
/// Runs every 5 s.
pub async fn freshness_loop(s: Arc<AppState>) {
    loop {
        tokio::time::sleep(Duration::from_secs(5)).await;
        for c in &s.manifest.connectors {
            let mut due = Vec::new();
            for kind in &c.records {
                let policy = c.freshness.get(kind);
                let policy = policy.and_then(|p| Some((p, parse_duration(p)?)));
                let request = match policy {
                    Some((p, max)) => s.hub.freshness_request(&c.name, kind, max.as_secs(), p),
                    None => s.hub.retry_request(&c.name, kind),
                };
                let Some(r) = request else { continue };
                if let Some(f) = s.hub.read(|h| h.failed_read(&c.name, kind).cloned()) {
                    let error = f.error.as_ref().and_then(|e| e["message"].as_str());
                    tracing::warn!(connector = %c.name, kind, status = f.status.as_str(),
                        failures = f.failures, error, "the last read did not succeed; reading again");
                }
                due.push(r);
            }
            for r in join_reads(c, due) {
                let kinds = r.kinds.join(", ");
                if let Err(e) = crate::control::enqueue(&s, r).await {
                    tracing::warn!(connector = %c.name, kinds, error = %e, "could not schedule a read");
                }
            }
        }
    }
}

/// The kinds of `c` whose latest reads did not succeed, for `/v1/connectors`.
pub(crate) fn failed_reads(s: &AppState, c: &seikika_model::manifest::Connector) -> Value {
    let time = |ms: u64| seikika_connect::hub::rfc3339(ms / 1000);
    let failed = c.records.iter().filter_map(|kind| {
        let f = s.hub.read(|h| h.failed_read(&c.name, kind).cloned())?;
        let retry = (f.failures > 0).then(|| time(f.retry_at_ms()));
        Some((
            kind.clone(),
            json!({"failures": f.failures, "status": f.status, "at": time(f.at_ms),
                "retry_after": retry, "error": f.error}),
        ))
    });
    Value::Object(failed.collect())
}

/// Resolve `${env:X}` and `${secret:Y}` in connector config. Unresolvable keys are dropped (with a
/// warning) so connectors can tell "not configured" from "configured". `SEIKIKA_CONNECTOR_CONFIG_OVERRIDES`
/// (JSON: connector → object) is merged on top, for local runs and tests.
///
/// `${secret:…}` walks the [`seikika_secrets::SecretResolver`] chain (env → configured remotes).
/// See `docs/design/secret-vault.md`. Placeholders stay unresolved until this call (D55).
pub fn resolve_config(connector: &str, cfg: &Value) -> Value {
    seikika_secrets::resolve_config(connector, cfg, seikika_secrets::global())
}

/// Build the process-wide secret resolver from the environment before any connector starts.
///
/// Returns the configuration error, such as a refused `SEIKIKA_SECRETS_DIR`
/// (D01M8VTR44WHRZXHKDKCWYZ7JP0), instead of letting [`resolve_config`] fall back to the
/// environment alone.
pub fn init_secrets() -> Result<(), String> {
    let resolver = seikika_secrets::resolver_from_env().map_err(|e| format!("secrets: {e}"))?;
    // Already installed, as in a test that set one, keeps the first.
    let _ = seikika_secrets::set_global(resolver);
    Ok(())
}

/// The binary for a connector package: `builtin:<name>` → `seikika-connector-<name>`, found in
/// `SEIKIKA_CONNECTORS_DIR`, next to the running binary, or on PATH; `github:owner/repo[/app]@version`
/// → the release installed in the cache by `seikika install`. Other packages are paths.
pub fn binary_for(package: &str) -> String {
    program_for(package, "seikika-connector-")
}

/// The executable for a declared connector, including the source-relative path if it has one.
pub fn connector_program(connector: &seikika_model::manifest::Connector) -> String {
    connector
        .resolved_package
        .clone()
        .unwrap_or_else(|| binary_for(&connector.package))
}

/// [`binary_for`] for a program family: `builtin:<name>` is `<prefix><name>`, such as
/// `seikika-surface-backstage` for a surface (crate::surfaces).
pub fn program_for(package: &str, prefix: &str) -> String {
    if let Some(spec) = crate::artifacts::parse(package) {
        // A released executable, unpacked into the cache by `seikika install` (D90).
        return spec.installed().display().to_string();
    }
    let Some(name) = package.strip_prefix("builtin:") else {
        return package.to_owned();
    };
    let program = format!("{prefix}{name}");
    let file = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    // SEIKIKA_CONNECTORS_DIR, then next to seikika, then PATH: release installers put each
    // connector app in the same bin directory, but a separately installed one may live elsewhere.
    // Last, the copy `seikika install` fetched because the machine had none.
    let configured = std::env::var_os("SEIKIKA_CONNECTORS_DIR")
        .map(|dir| std::path::PathBuf::from(dir).join(&file))
        .filter(|candidate| candidate.is_file());
    let fetched = || Some(crate::artifacts::first_party(&program).installed());
    configured
        .or_else(|| crate::artifacts::on_this_machine(&file))
        .or_else(|| fetched().filter(|candidate| candidate.is_file()))
        // The selected connector may start in a component's working directory.
        .map(|candidate| std::path::absolute(&candidate).unwrap_or(candidate))
        .map_or(file, |found| found.display().to_string())
}

pub(crate) fn disabled() -> bool {
    std::env::var("SEIKIKA_CONNECTORS").is_ok_and(|v| v == "off")
}

/// Whether this server reads federation children itself, so their first read is worth waiting for.
pub fn reads_children(s: &AppState) -> bool {
    !disabled()
        && s.manifest
            .federation
            .as_ref()
            .is_some_and(|f| !f.children.is_empty())
}

/// Whether records of `record` from `connector` bring entities into being, rather than only
/// adding fields or check results to them. The kinds every portal has do not count.
fn brings_entities(s: &AppState, connector: &str, record: &str) -> bool {
    s.manifest.kinds.iter().filter(|k| !k.reserved).any(|kind| {
        kind.map.iter().any(|rule| {
            rule.from_parts() == (connector, record)
                && kind.identity_from.contains(&rule.source_label())
        })
    })
}

/// A record's connector, kind and external id.
pub type RecordId = (String, String, String);

/// When a connector entry last read all records of a kind, and whether that is longer ago than its
/// freshness policy allows.
pub fn last_read(
    s: &AppState,
    c: &seikika_model::manifest::Connector,
    kind: &str,
) -> (Option<u64>, bool) {
    let now = seikika_connect::hub::now();
    let last = s.hub.last_read(&c.name, kind);
    let policy = freshness(c, kind);
    // A read is due once the policy has passed; one more period says it did not come.
    let late = policy.is_some_and(|d| {
        last.is_some_and(|at| now.saturating_sub(at) > d.as_secs().saturating_mul(2) + 60)
    });
    (last, late)
}

/// How many connectors did not start, or have record kinds that were never read because every try failed.
pub(crate) fn unreadable(s: &AppState) -> usize {
    let failed = |c: &&seikika_model::manifest::Connector| {
        s.not_started.lock().unwrap().contains_key(&c.name)
            || c.records.iter().any(|kind| {
                s.hub.read(|h| h.failed_read(&c.name, kind).is_some())
                    && s.hub.last_read(&c.name, kind).is_none()
            })
    };
    s.manifest.connectors.iter().filter(failed).count()
}

/// Whether nothing has come back yet for `kind`, not even a failure, although the portal has it
/// read. A remote connector without a `freshness` policy may only push, and so may one that does
/// not offer to read the kind, so nothing is missing then.
pub(crate) fn never_read(
    s: &AppState,
    connector: &seikika_model::manifest::Connector,
    kind: &str,
) -> bool {
    let run_here = connector.runtime == "in-image" && !disabled();
    let offered =
        s.hub.registration(&connector.name).is_none() || s.hub.can_resync(&connector.name, kind);
    (run_here || freshness(connector, kind).is_some())
        && offered
        && s.hub.read(|h| {
            h.last_read(&connector.name, kind).is_none()
                && h.failed_read(&connector.name, kind).is_none()
        })
}

/// How many of the connectors that this portal runs have a first read of entities or documents that is not in
/// the catalog of `input_version` yet. A read that failed counts as done, since a source can be
/// down for long. So does a connector that ended before it registered, and one that confinement
/// refused, since it never runs.
pub(crate) fn reading(s: &AppState, input_version: u64) -> usize {
    if disabled() {
        return 0;
    }
    let waiting = |c: &&seikika_model::manifest::Connector| {
        c.runtime == "in-image"
            && !s.not_started.lock().unwrap().contains_key(&c.name)
            && s.confinement.lock().unwrap().get(&c.name) != Some(&crate::confine::Started::Refused)
            && c.records.iter().any(|kind| {
                let unread = s.hub.read(|h| {
                    h.failed_read(&c.name, kind).is_none()
                        && match h.first_sync(&c.name, kind) {
                            Some(version) => input_version < version,
                            // A restarted portal keeps what an earlier server read.
                            None => h.last_read(&c.name, kind).is_none(),
                        }
                });
                unread
                    && (brings_entities(s, &c.name, kind)
                        || s.config
                            .capabilities
                            .iter()
                            .any(|a| a.fills(&s.manifest, &c.name, kind)))
            })
    };
    s.manifest.connectors.iter().filter(waiting).count()
}

pub(crate) fn is_github_org(connector: &seikika_model::manifest::Connector) -> bool {
    connector.package == "builtin:federation"
        && connector
            .config
            .as_ref()
            .is_some_and(|config| config["githubOrg"].is_object())
}

/// The resolved config an in-image connector starts with.
pub(crate) fn config_of(c: &seikika_model::manifest::Connector) -> Value {
    let mut config = resolve_config(&c.name, c.config.as_ref().unwrap_or(&Value::Null));
    // Forward only the existing GitHub credential, and only to the trusted organization reader.
    if is_github_org(c)
        && let Some(org) = config["githubOrg"].as_object_mut()
        && org.get("token").is_none_or(Value::is_null)
        && let Some(token) = ["GH_TOKEN", "GITHUB_TOKEN"].iter().find_map(|name| {
            std::env::var(name)
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
    {
        org.insert("token".into(), token.into());
    }
    config
}

/// Start a supervisor for every in-image connector (unless `SEIKIKA_CONNECTORS=off`).
pub fn spawn_in_image(s: &Arc<AppState>, tasks: &mut tokio::task::JoinSet<()>) {
    if disabled() {
        tracing::info!("in-image connectors disabled (SEIKIKA_CONNECTORS=off)");
        return;
    }
    let mut in_image = s
        .manifest
        .connectors
        .iter()
        .filter(|c| c.runtime == "in-image")
        .peekable();
    if in_image.peek().is_some() {
        tracing::info!(
            setting = s.config.connector_confinement.as_str(),
            landlock = crate::confine::available(),
            files_protected = s.config.connector_files.protects(&s.config.auth_mode)
                && crate::confine::files_available(),
            "connector confinement"
        );
    }
    for c in in_image {
        let (state, c) = (s.clone(), c.clone());
        tasks.spawn(async move {
            let name = c.name.clone();
            // Finding a secret can call a remote service, so it stays off the async workers.
            let found = tokio::task::spawn_blocking(move || (connector_program(&c), config_of(&c)));
            if let Ok((program, config)) = found.await {
                supervise(state, name, program, config).await;
            }
        });
    }
}

/// What an in-image connector inherits from the server's environment. The server holds
/// `DATABASE_URL`, PATs and every `SEIKIKA_SECRET_*`; a connector gets only process basics, and
/// its own credentials through its config (`${env:…}`, `${secret:…}`). `GITHUB_API_URL` is an
/// endpoint, not a credential: the local simulation's switch (local-simulation.md).
const CONNECTOR_ENV: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LANG",
    "LC_ALL",
    "TZ",
    "TMPDIR",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "http_proxy",
    "https_proxy",
    "no_proxy",
    "RUST_LOG",
    "RUST_BACKTRACE",
    "GITHUB_API_URL",
];

/// The variables of `CONNECTOR_ENV` this process has and a `PATH` with this program, for a
/// supervised connector's environment.
pub fn connector_env() -> Vec<(String, String)> {
    let value = |name: &str| match name {
        "PATH" => seikika_model::artifacts::connector_path()?
            .into_string()
            .ok(),
        _ => std::env::var(name).ok(),
    };
    CONNECTOR_ENV
        .iter()
        .filter_map(|k| value(k).map(|v| ((*k).to_owned(), v)))
        .collect()
}

/// The files that the connector or surface `name` may use. Finding them can take long on a slow
/// disk, so it stays off the async workers, and nothing starts when the caller goes away meanwhile.
pub(crate) async fn files_of(
    s: &AppState,
    name: &str,
    config: &Value,
) -> std::io::Result<Option<Files>> {
    let (setting, mode) = (s.config.connector_files, s.config.auth_mode.clone());
    if !setting.protects(&mode) {
        return Ok(None);
    }
    let root = s.config.report_root.clone();
    let (name, config) = (name.to_owned(), config.clone());
    tokio::task::spawn_blocking(move || Files::of(setting, &mode, root.as_deref(), &name, &config))
        .await
        .map_err(std::io::Error::other)?
        // A connector that asked for a directory it may not use does not start, and a retry would
        // ask the same, so this is surfaced as a refusal, not a transient error.
        .map_err(std::io::Error::other)
}

/// Keep the directory of the process that just started, and remove its predecessor's.
pub(crate) fn keep_files(s: &AppState, name: &str, files: Option<Files>) {
    let mut kept = s.connector_files.lock().unwrap();
    match files {
        Some(files) => kept.insert(name.to_owned(), files),
        None => kept.remove(name),
    };
}

/// Spawn one in-image connector and record how it started. `None`: refused, because confinement
/// is `required` and Landlock is unavailable, which a retry won't change.
pub(crate) async fn start(
    s: &AppState,
    name: &str,
    program: &str,
    config: &Value,
    stderr: Stdio,
) -> Option<std::io::Result<tokio::process::Child>> {
    let files = match files_of(s, name, config).await {
        Ok(files) => files,
        // The connector asked for a directory it may not use; a retry would ask the same, so it
        // does not start, and the reason reaches its status.
        Err(e) => {
            tracing::error!(connector = %name, error = %e, "connector not started");
            not_started(s, name, &e.to_string());
            return None;
        }
    };
    let spawned = crate::confine::spawn(
        tokio::process::Command::new(program)
            .env_clear()
            .envs(connector_env())
            .envs([seikika_connect::STDIO_PROTOCOL])
            .env("SEIKIKA_CONNECTOR_CONFIG", config.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr)
            .kill_on_drop(true),
        s.config.connector_confinement,
        files.as_ref(),
    );
    keep_files(s, name, files);
    let started = match &spawned {
        Ok((_, started)) => *started,
        Err(e) if crate::confine::is_refused(e) => crate::confine::Started::Refused,
        Err(_) => return Some(spawned.map(|(c, _)| c)),
    };
    s.confinement
        .lock()
        .unwrap()
        .insert(name.to_owned(), started);
    if started == crate::confine::Started::Refused {
        let e = spawned.err().map(|e| e.to_string()).unwrap_or_default();
        tracing::error!(connector = %name, error = %e, "connector not started");
        return None;
    }
    Some(spawned.map(|(c, _)| c))
}

async fn supervise(s: Arc<AppState>, name: String, program: String, config: Value) {
    let mut backoff = seikika_connect::core::backoff::Backoff::default();
    let jitter = || {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos();
        u64::from(n).wrapping_mul(0x9E37_79B9_7F4A_7C15)
    };
    loop {
        let mut child = match start(&s, &name, &program, &config, Stdio::piped()).await {
            None => return,
            Some(Ok(c)) => c,
            Some(Err(e)) => {
                tracing::error!(connector = %name, error = %e, program = %program, "cannot start connector");
                not_started(&s, &name, &e.to_string());
                tokio::time::sleep(Duration::from_millis(backoff.next_delay(0, jitter()))).await;
                continue;
            }
        };
        let started = tokio::time::Instant::now();
        let said = tokio::spawn(last_words(
            child.stderr.take().expect("piped connector stderr"),
        ));
        let session = run_session(&s, &name, &mut child).await;
        s.hub.disconnect(&name);
        // Whatever it watched for changes, the next process starts without knowing what it missed.
        let mut declared = s.manifest.connectors.iter();
        if let Some(c) = declared.find(|c| c.name == name) {
            s.hub.update(|h| h.read_again(&name, unscheduled(c)));
        }
        // A process can close a pipe while it is still alive. Reap it before restarting.
        let _ = child.start_kill();
        let status = child.wait().await;
        if let Err(Ended::Unregistered(error)) = &session {
            // A child of the connector can keep the pipe open, and then the error has to do.
            let said = tokio::time::timeout(Duration::from_secs(1), said).await;
            let said = said.ok().and_then(Result::ok).filter(|s| !s.is_empty());
            not_started(&s, &name, &said.unwrap_or_else(|| error.to_string()));
        }
        let wait = Duration::from_millis(
            backoff.next_delay(started.elapsed().as_millis() as u64, jitter()),
        );
        tracing::warn!(connector = %name, ?session, ?status, ?wait, "connector session ended; restarting");
        tokio::time::sleep(wait).await;
    }
}

/// Keep why a connector never registered, for the operator's page. The server's log has it too.
fn not_started(s: &AppState, name: &str, why: &str) {
    let why = (why.chars().take(500).collect(), seikika_connect::hub::now());
    s.not_started.lock().unwrap().insert(name.to_owned(), why);
}

/// Pass a connector's standard error on to the server's own, and return the last line of it.
async fn last_words(mut from: tokio::process::ChildStderr) -> String {
    const KEPT: usize = 4096;
    let (mut tail, mut chunk) = (Vec::new(), [0; KEPT]);
    while let Ok(read @ 1..) = from.read(&mut chunk).await {
        let _ = tokio::io::stderr().write_all(&chunk[..read]).await;
        tail.extend_from_slice(&chunk[..read]);
        let extra = tail.len().saturating_sub(KEPT);
        tail.drain(..extra);
    }
    let text = String::from_utf8_lossy(&tail);
    let last = text.lines().rev().map(str::trim).find(|l| !l.is_empty());
    last.unwrap_or_default().to_owned()
}

/// How a session ended: before the connector registered, or after.
#[derive(Debug)]
enum Ended {
    Unregistered(io::Error),
    #[allow(dead_code)] // Read through `Debug`, in the log.
    Broken(io::Error),
}

type ConnectorFrames = FrameReader<BufReader<ChildStdout>>;

async fn run_session(s: &Arc<AppState>, name: &str, child: &mut Child) -> Result<(), Ended> {
    let stdin = child.stdin.take().expect("piped connector stdin");
    let mut frames = FrameReader::new(BufReader::new(
        child.stdout.take().expect("piped connector stdout"),
    ));
    register(s, name, &mut frames)
        .await
        .map_err(Ended::Unregistered)?;
    s.not_started.lock().unwrap().remove(name);
    s.hub.begin_session(name);
    let mut stdin = stdin;
    let welcome = welcome(s, name).await;
    let session = async {
        stdin.write_all(format!("{welcome}\n").as_bytes()).await?;
        tokio::select! {
            result = watch_deadlines(s, name) => result,
            result = write_commands(s, name, stdin) => result,
            result = read_messages(s, name, &mut frames) => result,
        }
    };
    session.await.map_err(Ended::Broken)
}

async fn register(s: &Arc<AppState>, name: &str, frames: &mut ConnectorFrames) -> io::Result<()> {
    use seikika_connect::core::session;
    let first = tokio::time::timeout(
        Duration::from_millis(session::REGISTER_TIMEOUT_MS),
        frames.next_frame(),
    )
    .await
    .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "registration timed out"))??;
    let Some((mut register, _)) = first else {
        return Err(io::Error::other("expected connector registration"));
    };
    without_nul(name, &mut register);
    session::open(&register).map_err(io::Error::other)?;
    ingest_batch(s, name, vec![register]).await
}

async fn watch_deadlines(s: &AppState, name: &str) -> io::Result<()> {
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let cutoff = seikika_connect::hub::now()
            .saturating_sub(seikika_connect::core::session::DEADLINE_GRACE_SECS);
        if s.hub.session_overdue(name, cutoff) {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "connector command exceeded its deadline",
            ));
        }
    }
}

async fn write_commands(s: &Arc<AppState>, name: &str, mut stdin: ChildStdin) -> io::Result<()> {
    loop {
        for cmd in crate::control::take(s, name, Duration::from_secs(30)).await {
            stdin.write_all(format!("{cmd}\n").as_bytes()).await?;
        }
    }
}

async fn read_messages(
    s: &Arc<AppState>,
    name: &str,
    frames: &mut ConnectorFrames,
) -> io::Result<()> {
    use seikika_connect::core::session::{BATCH_IDLE_MS, Batcher};
    let mut batcher = Batcher::new();
    loop {
        let next = if batcher.is_empty() {
            frames.next_frame().await?
        } else {
            match tokio::time::timeout(Duration::from_millis(BATCH_IDLE_MS), frames.next_frame())
                .await
            {
                Ok(frame) => frame?,
                Err(_) => {
                    ingest_batch(s, name, batcher.flush()).await?;
                    continue;
                }
            }
        };
        let Some((mut message, size)) = next else {
            return ingest_batch(s, name, batcher.flush()).await;
        };
        without_nul(name, &mut message);
        if message["type"] == "open"
            && let Err(e) = s.hub.open(name, &message)
        {
            return Err(io::Error::other(format!(
                "the connector opened a command it may not: {e}"
            )));
        }
        if !s.hub.accepts_session_response(name, &message) {
            return Err(io::Error::other(
                "connector response outside the dispatched command scope",
            ));
        }
        let pushed = batcher.push(message, size).map_err(io::Error::other)?;
        if let Some(log) = pushed.log {
            told(name, &log);
            s.keep_warning(name, &log);
        }
        for batch in pushed.batches {
            ingest_batch(s, name, batch).await?;
        }
    }
}

/// Replaces what the database cannot store in a message that `name` sent, before anything uses it.
pub(crate) fn without_nul(name: &str, message: &mut Value) {
    if seikika_connect::core::check::replace_nul(message) {
        tracing::warn!(connector = %name, kind = message["kind"].as_str(),
            id = message["externalId"].as_str(),
            "replaced NUL characters in a connector's message");
    }
}

/// Repeats a connector's `log` message in the server's own log.
pub(crate) fn told(name: &str, log: &Value) {
    let msg = log["message"].as_str().unwrap_or("");
    match log["level"].as_str() {
        Some("error") => tracing::error!(connector = %name, msg),
        Some("warn") => tracing::warn!(connector = %name, msg),
        _ => tracing::info!(connector = %name, msg),
    }
}

async fn ingest_batch(s: &Arc<AppState>, name: &str, messages: Vec<Value>) -> io::Result<()> {
    if !messages.is_empty()
        && let Err(refusal) = ingest_messages(s, name, messages).await
    {
        let status = refusal.status();
        let body = axum::body::to_bytes(refusal.into_body(), 16 * 1024).await;
        let body: Value = serde_json::from_slice(&body.unwrap_or_default()).unwrap_or_default();
        return Err(io::Error::other(format!(
            "connector batch rejected ({status}): {}",
            body["detail"].as_str().unwrap_or("no reason given")
        )));
    }
    Ok(())
}

/// Query of the long-poll command stream: how long to wait, in seconds.
#[derive(Deserialize)]
pub struct WaitQuery {
    wait: Option<u64>,
}

/// `GET /v1/connectors/{name}/commands?wait=` — the long-poll stream for remote connectors.
pub async fn poll_commands(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(name): Path<String>,
    Query(q): Query<WaitQuery>,
) -> Response {
    match crate::routes::connector_of(&s, &headers) {
        Some(c) if c == name => {}
        _ => {
            return problem(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                format!("needs connector {name}'s token"),
            );
        }
    }
    let until = tokio::time::Instant::now() + Duration::from_secs(q.wait.unwrap_or(25).min(60));
    loop {
        // An instance that is stopping does not keep a connector waiting: another one answers it.
        let left = until.saturating_duration_since(tokio::time::Instant::now());
        let commands = crate::control::take(&s, &name, left.min(Duration::from_secs(1))).await;
        if !commands.is_empty() || left <= Duration::from_secs(1) || s.control.draining() {
            return Json(json!({"commands": commands})).into_response();
        }
    }
}

/// Query of a connector's own records.
#[derive(Deserialize)]
pub struct OwnQuery {
    kind: String,
    #[serde(default)]
    since: u64,
    #[serde(default)]
    after: String,
}

/// `GET /v1/connectors/{name}/records?kind=&since=&after=`: what this connector stored, for that
/// connector only.
pub async fn own_records(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(name): Path<String>,
    query: Result<Query<OwnQuery>, axum::extract::rejection::QueryRejection>,
) -> Response {
    if crate::routes::connector_of(&s, &headers).is_none_or(|c| c != name) {
        return problem(
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
            format!("needs connector {name}'s token"),
        );
    }
    let Query(q) = match query {
        Ok(query) => query,
        Err(e) => return problem(StatusCode::BAD_REQUEST, "bad-request", e.to_string()),
    };
    let query = seikika_store::OwnRecords {
        connector: &name,
        kind: &q.kind,
        since: q.since,
        after: &q.after,
    };
    let read = async {
        let epoch = s.store.epoch().await?;
        // Read before the page, so that the page has everything up to this version.
        let version = s.store.input_version().await?;
        let records = s.store.own_records(query).await?;
        Ok(json!({"epoch": epoch, "version": version, "records": records}))
    };
    match read.await {
        Ok(page) => Json(page).into_response(),
        Err(e) => crate::routes::store_problem(&e),
    }
}

/// `GET /v1/connectors` — registrations and pending commands (operators).
pub async fn list_connectors(State(s): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    crate::graphql::account(
        s,
        headers,
        crate::graphql::documents::CONNECTORS,
        Value::Null,
    )
    .await
}

pub(crate) async fn list_data(
    s: &AppState,
    caller: &crate::access::Caller,
) -> Result<Value, Response> {
    if !caller.reader.admin {
        return Err(problem(
            StatusCode::FORBIDDEN,
            "forbidden",
            format!("{} is not a portal admin", caller.user),
        ));
    }
    let regs = s.hub.registrations();
    let started = s.confinement.lock().unwrap().clone();
    let connectors: Vec<Value> = s
        .manifest
        .connectors
        .iter()
        .map(|c| {
            let last: serde_json::Map<String, Value> =
                c.records.iter().map(|k| (k.clone(), json!(s.hub.last_read(&c.name, k).map(seikika_connect::hub::rfc3339)))).collect();
            json!({"name": c.name, "runtime": c.runtime, "registration": regs.get(&c.name), "last_read": last,
                "failed_reads": failed_reads(s, c), "held_removals": crate::resync::held(s, c),
                "confinement": started.get(&c.name).map(|t| t.as_str())})
        })
        .collect();
    Ok(json!({"connectors": connectors, "pending": s.hub.pending(),
        "control": s.control.describe().await, "confinement": confinement_summary(s)}))
}

/// The confinement setting and the in-image connectors that started without Landlock or were
/// refused, for `/readyz` and `/v1/connectors`.
pub fn confinement_summary(s: &AppState) -> Value {
    let started = s.confinement.lock().unwrap();
    let names = |want| {
        started
            .iter()
            .filter(|(_, t)| **t == want)
            .map(|(n, _)| n.clone())
            .collect::<Vec<_>>()
    };
    json!({"setting": s.config.connector_confinement.as_str(),
        "unconfined": names(crate::confine::Started::Unconfined),
        "refused": names(crate::confine::Started::Refused)})
}

/// How the connector behind a provenance (`connector:<name>`) last started, if it is in-image.
pub fn source_confinement(s: &AppState, source: Option<&String>) -> Option<&'static str> {
    let name = source?.strip_prefix("connector:")?;
    s.confinement.lock().unwrap().get(name).map(|t| t.as_str())
}

/// The external ids to read again for an entity, by connector and record kind.
pub(crate) type Refreshable = std::collections::BTreeMap<(String, String), Vec<String>>;

/// What the registered connectors can read again for `e`. What capabilities show beside the
/// entity is re-read with it, for a caller who may see it.
pub(crate) fn refreshable(
    s: &Arc<AppState>,
    p: &Arc<crate::state::Published>,
    caller: &crate::access::Caller,
    id: &str,
    e: &seikika_derive::Entity,
    vis: crate::access::Visibility,
) -> Refreshable {
    let capabilities = s.config.capabilities.iter();
    let beside = capabilities.flat_map(|c| c.records(s, p, caller, id, vis));
    let beside: Vec<_> = beside.collect();
    let mut groups = Refreshable::new();
    for (connector, kind, ext) in e.records.iter().chain(&beside) {
        if s.hub.can_refresh(connector, kind, "external_ids") {
            let key = (connector.clone(), kind.clone());
            groups.entry(key).or_default().push(ext.clone());
        }
    }
    groups
}

/// Whether the caller may refresh `id`. For a kind without a `can_refresh` relation, anyone who can
/// see the entity may.
pub(crate) async fn may_refresh(
    s: &AppState,
    caller: &crate::access::Caller,
    id: &str,
) -> Result<bool, Response> {
    if s.allowed(caller, "can_refresh", id).await? {
        return Ok(true);
    }
    let ty = id.split(':').next().unwrap_or_default();
    Ok(!s
        .authz
        .as_ref()
        .is_some_and(|a| seikika_authz::fga_dsl::has_relation(a.model(), ty, "can_refresh")))
}

/// `POST /v1/entities/{id}/refresh` — ask the connectors behind an entity to re-read it.
pub async fn refresh_entity(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    // The catalog can be published again while the request arrives. Nothing is queued yet, so it
    // starts over on the new snapshot.
    let mut moves = crate::actions::Moves::default();
    let (caller, p, _guard) = loop {
        let snapshot = s.snapshot();
        let caller = match s.caller(&headers).await {
            Ok(c) => c,
            Err(r) => return r,
        };
        let Some(p) = snapshot else {
            return crate::routes::synchronizing();
        };
        if let Ok(guard) = s.guard_permissions(&p).await {
            break (caller, p, guard);
        }
        if !moves.again(&s, &p).await {
            return crate::routes::synchronizing();
        }
    };
    let visible = match s.visibility(&caller, &[id.as_str()]).await {
        Ok(v) => v[0].view,
        Err(r) => return r,
    };
    // An entity the caller may not see is answered as one that does not exist.
    let Some(e) = p.derived.entities.get(&id).filter(|_| visible) else {
        return crate::routes::missing_entity(&id);
    };
    let allowed = match may_refresh(&s, &caller, &id).await {
        Ok(allowed) => allowed,
        Err(r) => return r,
    };
    if !allowed {
        return problem(
            StatusCode::FORBIDDEN,
            "forbidden",
            format!("{} lacks `can_refresh` on {id}", caller.user),
        );
    }
    let vis = match s.visibility(&caller, &[id.as_str()]).await {
        Ok(v) => v[0],
        Err(r) => return r,
    };
    let groups = refreshable(&s, &p, &caller, &id, e, vis);
    if groups.is_empty() {
        return problem(
            StatusCode::CONFLICT,
            "not-refreshable",
            format!("no registered connector can refresh {id}"),
        );
    }
    let mut commands: Vec<String> = Vec::new();
    for ((connector, kind), ids) in groups {
        let request = Request {
            kind: Some(kind),
            external_ids: ids,
            reason: format!("refresh {id}"),
            requested_by: caller.user.clone(),
            ..Request::new(&connector, "refresh", "interactive", 60_000)
        };
        match crate::control::enqueue(&s, request).await {
            Ok(command) => commands.push(command),
            Err(e) => return problem(StatusCode::SERVICE_UNAVAILABLE, "connector-control", e),
        }
    }
    (
        StatusCode::ACCEPTED,
        Json(json!({"entity": id, "commands": commands})),
    )
        .into_response()
}

/// What anyone signed in may read of a command. Its id can be guessed and other requests can join
/// it, so what it was asked to read, by whom, and what went wrong are for administrators.
const PUBLIC_COMMAND: [&str; 6] = [
    "id",
    "connector",
    "command",
    "status",
    "completed_version",
    "counts",
];

/// `GET /v1/commands/{id}?wait=` — status, and once complete the snapshot that holds the results.
pub async fn command_status(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<WaitQuery>,
) -> Response {
    if let Err(r) = s.person(&headers).await {
        return r;
    }
    let wait = Duration::from_secs(q.wait.unwrap_or(0).min(60));
    let found = s.hub.wait(&id, wait).await;
    // Nothing repeats this read when permissions change while it waits, so ask who may see what
    // only now.
    let caller = match s.caller(&headers).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let Some(c) = found else {
        return problem(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("no command {id}"),
        );
    };
    let snapshot = match c.completed_version {
        Some(v) => s
            .wait_for(
                v,
                Duration::from_secs(10).min(wait.max(Duration::from_millis(1))),
            )
            .await
            .map(|p| p.snapshot_id.clone()),
        None => None,
    };
    let mut body = serde_json::to_value(&c).unwrap();
    if !caller.reader.admin
        && let Some(fields) = body.as_object_mut()
    {
        fields.retain(|name, _| PUBLIC_COMMAND.contains(&name.as_str()));
    }
    body["snapshot"] = json!(snapshot);
    Json(body).into_response()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use seikika_secrets::backends::EnvBackend;
    use seikika_secrets::{SecretResolver, resolve_config as resolve_with};
    use seikika_store::{MemStore, SharedMem};
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::{Arc, Mutex};

    #[test]
    fn a_kind_that_the_connector_does_not_offer_is_named() {
        let files = |records: Value| -> seikika_model::manifest::Connector {
            serde_json::from_value(json!({"name": "files", "package": "builtin:git-files",
                "runtime": "in-image", "records": records}))
            .unwrap()
        };
        let offered = json!({"resync": ["repository"], "refresh": {"alert": ["external_ids"]}});
        let said = |records| not_offered(&files(records), &offered);
        assert_eq!(said(json!(["repository", "alert"])), None);
        let said = said(json!(["repository", "repositry"])).unwrap();
        assert!(said.contains("lists repositry, which"), "{said}");
        assert!(said.ends_with("It reads repository"), "{said}");
        // One that only pushes offers nothing, so nothing can be told.
        assert_eq!(not_offered(&files(json!(["any"])), &json!({})), None);
    }

    /// A connector that is not the federation connector cannot take a directory in the clones
    /// territory: it does not start, and its status says why.
    #[tokio::test]
    async fn a_connector_that_asks_for_the_clones_territory_does_not_start() {
        let portal = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-portal");
        let src = seikika_model::load::load(&portal).unwrap();
        let (manifest, errors) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
        assert!(errors.is_empty(), "{errors:?}");
        let config = crate::Config {
            connector_files: crate::confine::files::FileAccess::Protected,
            ..crate::Config::default()
        };
        let state = crate::app_state(
            manifest.unwrap(),
            &src.document,
            Arc::new(SharedMem(Mutex::new(MemStore::new()))),
            None,
            config,
        );
        // A path in the territory the server keeps its children's clones in.
        let territory = seikika_model::federation::state_dir().join("federation/evil");
        let cfg = json!({ "root": territory });
        let started = start(&state, "github", "/nonexistent", &cfg, Stdio::null()).await;
        assert!(started.is_none(), "it must not start");
        let not_started = state.not_started.lock().unwrap();
        assert!(
            not_started
                .get("github")
                .is_some_and(|w| w.0.contains("federation")),
            "the refusal must reach the connector's status: {not_started:?}"
        );
    }

    /// Only the federation connector's GitHub organization mode is handed a GitHub token
    /// (D01M94HAJTXVYWXFT058HMQYGA6): the workspace connector reads a checkout and nothing else.
    #[test]
    fn only_the_federation_connector_reads_a_github_organization() {
        let connector =
            |package: &str, config: serde_json::Value| seikika_model::manifest::Connector {
                name: "org".into(),
                reserved: false,
                package: package.into(),
                resolved_package: None,
                runtime: "in-image".into(),
                config: Some(config),
                records: vec!["federated-repo".into()],
                refresh: BTreeMap::new(),
                freshness: BTreeMap::new(),
                notify: false,
            };
        let org = serde_json::json!({"githubOrg": {"organization": "acme"}});
        assert!(is_github_org(&connector("builtin:federation", org.clone())));
        assert!(!is_github_org(&connector("builtin:workspace", org)));
        let children = serde_json::json!({"portals": ["*/.seikika/seikika.yaml"]});
        assert!(!is_github_org(&connector("builtin:federation", children)));
    }

    /// A runner job that prints several kinds runs once for all of them, and a kind of another job,
    /// or of another connector, keeps its own read.
    #[test]
    fn kinds_one_job_prints_are_read_together() {
        let connector = |package: &str| seikika_model::manifest::Connector {
            name: "facts".into(),
            reserved: false,
            package: package.into(),
            resolved_package: None,
            runtime: "in-image".into(),
            config: Some(serde_json::json!({"jobs": [
                {"name": "files", "kinds": ["repo", "doc", "file"]},
                {"name": "cargo", "kinds": ["crate"]},
                {"name": "test"},
            ]})),
            records: vec![],
            refresh: BTreeMap::new(),
            freshness: BTreeMap::new(),
            notify: false,
        };
        let joined = |package: &str, kinds: &[(&str, &str)]| -> Vec<Vec<String>> {
            let due = kinds
                .iter()
                .map(|(kind, reason)| {
                    let mut r = Request::new("facts", "resync", "freshness", 1_000);
                    r.kinds = vec![(*kind).to_owned()];
                    r.reason = (*reason).to_owned();
                    r
                })
                .collect();
            join_reads(&connector(package), due)
                .into_iter()
                .map(|r| r.kinds)
                .collect()
        };
        let due = [
            ("repo", "5m"),
            ("crate", "5m"),
            ("doc", "5m"),
            ("test", "5m"),
            ("file", "1h"),
        ];
        assert_eq!(
            joined("builtin:runner", &due),
            [
                vec!["repo", "doc"],
                vec!["crate"],
                vec!["test"],
                vec!["file"]
            ]
        );
        assert_eq!(joined("builtin:http", &due).len(), 5);
    }

    #[tokio::test]
    async fn a_refresh_that_meets_a_publication_waits_for_it() {
        let portal = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-portal");
        let src = seikika_model::load::load(&portal).unwrap();
        let (manifest, errors) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
        assert!(errors.is_empty(), "{errors:?}");
        let state = crate::app_state(
            manifest.unwrap(),
            &src.document,
            Arc::new(SharedMem(Mutex::new(MemStore::new()))),
            None,
            crate::Config::default(),
        );
        tokio::spawn(state.clone().run_snapshot_loop());
        let wait = Duration::from_secs(20);
        assert!(state.wait_for(0, wait).await.is_some());

        let publishing = state.publication.clone().write_owned().await;
        let mut headers = HeaderMap::new();
        headers.insert("x-seikika-user", "alice".parse().unwrap());
        let path = Path("repository:none".to_owned());
        let mut request = Box::pin(refresh_entity(State(state.clone()), headers, path));
        let early = tokio::time::timeout(Duration::from_millis(200), &mut request).await;
        assert!(early.is_err(), "answered {early:?} while publishing");
        drop(publishing);
        let answer = tokio::time::timeout(wait, request).await.unwrap();
        assert_eq!(answer.status(), StatusCode::NOT_FOUND);
    }

    /// A source that nobody has read is being read until its first try ends. One whose only try
    /// failed is unreadable, and stops being so once it answers.
    #[tokio::test]
    async fn a_first_read_is_awaited_then_reported_when_it_fails() {
        let portal = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-portal");
        let src = seikika_model::load::load(&portal).unwrap();
        let (manifest, errors) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
        assert!(errors.is_empty(), "{errors:?}");
        let mut manifest = manifest.unwrap();
        let github = manifest.connectors.iter_mut().find(|c| c.name == "github");
        github.unwrap().records = vec!["repository".into()];
        manifest.connectors.retain(|c| c.name == "github");
        let store = Arc::new(SharedMem(Mutex::new(MemStore::new())));
        let state = crate::app_state(
            manifest,
            &src.document,
            store,
            None,
            crate::Config::default(),
        );
        assert_eq!((reading(&state, 1), unreadable(&state)), (1, 0));
        for (level, message) in [("warn", "a"), ("info", "b"), ("error", "c"), ("warn", "a")] {
            state.keep_warning("github", &json!({"level": level, "message": message}));
        }
        let said = state.warnings_of("github");
        assert_eq!(
            (said[0]["message"].as_str(), said[1]["message"].as_str()),
            (Some("a"), Some("c"))
        );
        assert!(said[2].is_null() && state.warnings_of("jira").as_array().unwrap().is_empty());

        for (status, unread) in [("failed", 1), ("succeeded", 0)] {
            let mut request = Request::new("github", "resync", "background", 30_000);
            request.kinds = vec!["repository".into()];
            let command = state.hub.enqueue(request);
            state.hub.take("github", Duration::ZERO).await;
            let mut batch = vec![];
            if status == "succeeded" {
                batch.push(
                    json!({"type": "snapshot_complete", "kind": "repository", "command_id": command}),
                );
            }
            batch.push(json!({"type": "complete", "command_id": command, "status": status}));
            assert!(ingest_messages(&state, "github", batch).await.is_ok());
            assert_eq!(
                (reading(&state, 100), unreadable(&state)),
                (0, unread),
                "{status}"
            );
        }
    }

    #[tokio::test]
    async fn resync_holds_deletes_at_the_threshold_and_applies_smaller_changes() {
        let portal = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-portal");
        let src = seikika_model::load::load(&portal).unwrap();
        let (manifest, errors) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
        assert!(errors.is_empty(), "{errors:?}");
        let state = crate::app_state(
            manifest.unwrap(),
            &src.document,
            Arc::new(SharedMem(Mutex::new(MemStore::new()))),
            None,
            crate::Config::default(),
        );
        let record = |i| {
            json!({
            "type": "record", "kind": "repository", "externalId": format!("repo:{i}"),
                "data": {}
            })
        };
        assert!(
            ingest_messages(&state, "github", (0..10).map(record).collect())
                .await
                .is_ok()
        );

        for (kept, expected) in [(1, 10), (2, 2)] {
            let command = state.hub.enqueue(Request {
                connector: "github".into(),
                command: "resync",
                kind: None,
                kinds: vec!["repository".into()],
                external_ids: vec![],
                reason: "threshold test".into(),
                priority: "background",
                timeout_ms: 30_000,
                selector: None,
                since: None,
                requested_by: "user:test".into(),
                body: None,
                idempotent: false,
                keep_records: false,
                accept_removals: None,
            });
            let dispatched = state.hub.take("github", Duration::ZERO).await;
            assert_eq!(dispatched[0]["command_id"], command);
            let mut batch: Vec<Value> = (0..kept)
                .map(|i| {
                    let mut msg = record(i);
                    msg["command_id"] = json!(command);
                    msg
                })
                .collect();
            batch.push(
                json!({"type":"snapshot_complete", "kind":"repository", "command_id":command}),
            );
            batch.push(json!({"type":"complete", "command_id":command, "status":"succeeded"}));
            assert!(ingest_messages(&state, "github", batch).await.is_ok());
            let records = state.store.snapshot().await.unwrap().records;
            let ids: BTreeSet<_> = records.into_iter().map(|r| r.external_id).collect();
            assert_eq!(ids, (0..expected).map(|i| format!("repo:{i}")).collect());
        }
        // An invalid result of a known command is quarantined; the rest of its batch is kept.
        let mut r = Request::new("github", "refresh", "interactive", 30_000);
        r.kind = Some("repository".into());
        r.external_ids = vec!["repo:0".into(), "repo:7".into(), "repo:8".into()];
        let command = state.hub.enqueue(r);
        state.hub.take("github", Duration::ZERO).await;
        let mut good = record(7);
        good["command_id"] = json!(command);
        let mut bad = record(8);
        bad["command_id"] = json!(command);
        bad["data"] = json!("not an object");
        let miss = json!({"type":"not_found", "command_id":command, "kind":"repository", "externalId":"repo:0"});
        let done = json!({"type":"complete", "command_id":command, "status":"succeeded"});
        assert!(
            ingest_numbered(
                &state,
                &state.control.lead().await.unwrap(),
                "github",
                vec![good, bad, miss, done],
                None
            )
            .await
            .is_ok()
        );
        let c = state.hub.get(&command).unwrap();
        assert_eq!(c.status, seikika_connect::Status::Partial);
        assert_eq!(c.errors[0]["code"], "invalid_message");
        let ids: BTreeSet<_> = state
            .store
            .snapshot()
            .await
            .unwrap()
            .records
            .into_iter()
            .map(|r| r.external_id)
            .collect();
        assert!(
            ids.contains("repo:0"),
            "a scoped miss preserves an existing record"
        );
        assert!(ids.contains("repo:7") && !ids.contains("repo:8"));
        // An untagged invalid message still rejects its batch.
        let untagged = json!({"type":"record","kind":"repository","externalId":"bad","data":{}});
        assert!(
            ingest_messages(&state, "github", vec![untagged])
                .await
                .is_err()
        );
    }

    /// A server of the reference portal that has read nothing yet.
    pub(crate) fn reference_state(config: crate::Config) -> Arc<AppState> {
        let portal = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-portal");
        let src = seikika_model::load::load(&portal).unwrap();
        let (manifest, _) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
        let store = Arc::new(SharedMem(Mutex::new(MemStore::new())));
        crate::app_state(manifest.unwrap(), &src.document, store, None, config)
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn operations_says_why_a_connector_never_registered() {
        use std::os::unix::fs::PermissionsExt;
        let state = reference_state(crate::Config::default());
        let program = std::env::temp_dir().join(format!("seikika-stops-{}", std::process::id()));
        let script = "#!/bin/sh\necho first >&2\necho 'auth: is its secret set?' >&2\nexit 1\n";
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
        let at = program.display().to_string();
        let task = tokio::spawn(supervise(state.clone(), "github".into(), at, json!({})));
        let mut why = None;
        for _ in 0..200 {
            why = state.not_started.lock().unwrap().get("github").cloned();
            if why.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        task.abort();
        std::fs::remove_file(&program).unwrap();
        assert_eq!(why.unwrap().0, "auth: is its secret set?");
    }

    /// The list above is only a promise: this reads what a started connector really has. Cargo
    /// gives this process its `CARGO_…` variables, which stand for the server's credentials.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_started_connector_has_only_the_listed_variables() {
        assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_some());
        let state = reference_state(crate::Config::default());
        let started = start(
            &state,
            "github",
            "env",
            &json!({"own": "value"}),
            Stdio::inherit(),
        )
        .await;
        let out = started.unwrap().unwrap().wait_with_output().await.unwrap();
        let out = String::from_utf8(out.stdout).unwrap();
        let names: Vec<&str> = out
            .lines()
            .filter_map(|l| Some(l.split_once('=')?.0))
            .collect();
        assert!(
            names.contains(&"PATH") && out.contains(r#"SEIKIKA_CONNECTOR_CONFIG={"own":"value"}"#)
        );
        let own = [
            "SEIKIKA_CONNECTOR_CONFIG",
            seikika_connect::STDIO_PROTOCOL.0,
        ];
        for name in names {
            assert!(
                CONNECTOR_ENV.contains(&name) || own.contains(&name),
                "{name}"
            );
        }
    }

    /// The rules have their own test in `confine::files`. Here a server starts the connector.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_shared_server_starts_a_connector_that_cannot_read_its_files() {
        use crate::confine::files::tests::Probe;
        let probe = Probe::new();
        for (config, allowed) in Probe::servers() {
            let state = reference_state(config);
            let program = probe.program.to_str().unwrap();
            let started = start(&state, "github", program, &json!({}), Stdio::inherit()).await;
            started.unwrap().unwrap().wait().await.unwrap();
            assert_eq!(probe.could(), allowed);
        }
    }

    /// A remote connector that starts again may have missed a change. One that only registers again,
    /// as after a lost answer, has not.
    #[tokio::test]
    async fn a_remote_connector_that_restarted_reads_again_what_only_it_watched() {
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "remote", "owner": "group:maintainers", "seikika": "0.1"},
            "connectors": [{"name": "files", "package": "acme/files", "runtime": "remote",
                "records": ["watched", "planned"], "freshness": {"planned": "1h"}}],
            "kinds": [{"name": "Thing", "identityFrom": ["connector:files"], "fields": {},
                "sources": {"default": ["connector:files"]},
                "map": [{"from": "files/watched", "id": "'thing:a'", "set": "{}"}]}],
        });
        let (manifest, errors) = seikika_model::validate_manifest(&document, "seikika.yaml");
        assert!(errors.is_empty(), "{errors:?}");
        let state = crate::app_state(
            manifest.unwrap(),
            &document,
            Arc::new(SharedMem(Mutex::new(MemStore::new()))),
            None,
            crate::Config::default(),
        );
        // The kinds that the portal asks for after `instance` registers, all of them answered.
        let register = async |instance: &str| {
            let register = json!({"type": "register", "connector": "files", "version": "1",
                "instance": instance, "capabilities": {"resync": ["watched", "planned"]}});
            ingest_messages(&state, "files", vec![register])
                .await
                .unwrap();
            let mut kinds = Vec::new();
            loop {
                let commands = state.hub.take("files", Duration::ZERO).await;
                if commands.is_empty() {
                    break;
                }
                for command in commands {
                    let id = &command["command_id"];
                    let mut answer = Vec::new();
                    for kind in command["kinds"].as_array().unwrap() {
                        kinds.push(kind.as_str().unwrap().to_owned());
                        answer.push(
                            json!({"type": "snapshot_complete", "kind": kind, "command_id": id}),
                        );
                    }
                    answer
                        .push(json!({"type": "complete", "command_id": id, "status": "succeeded"}));
                    ingest_messages(&state, "files", answer).await.unwrap();
                }
            }
            kinds.sort();
            kinds
        };
        assert_eq!(register("one").await, ["planned", "watched"]);
        assert!(register("one").await.is_empty());
        assert_eq!(register("two").await, ["watched"], "its policy says when");
    }

    /// A connector that reads once and then ends. A kind without a freshness policy is read again by
    /// its successor, because the one that would have noticed changes is gone.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_connector_that_ended_reads_again_what_only_it_watched() {
        const ONCE: &str = r#"
say() { printf '%s\n' "$1"; }
say '{"type":"register","connector":"files","version":"1","instance":"i","capabilities":{"resync":["watched","planned"]}}'
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"command_id":"\([^"]*\)".*/\1/p')
  case $line in *'"command":"resync"'*)
    for kind in watched planned; do
      case $line in *"\"$kind\""*) say '{"type":"snapshot_complete","kind":"'$kind'","command_id":"'"$id"'"}' ;; esac
    done
    say '{"type":"complete","command_id":"'"$id"'","status":"succeeded"}'
    exit ;;
  esac
done
"#;
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("seikika-ended-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let program = dir.join("files");
        std::fs::write(&program, format!("#!/bin/sh{ONCE}")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "ended", "owner": "group:maintainers", "seikika": "0.1"},
            "connectors": [{"name": "files", "package": program, "runtime": "in-image",
                "records": ["watched", "planned"], "freshness": {"planned": "1h"}}],
            "kinds": [{"name": "Thing", "identityFrom": ["connector:files"], "fields": {},
                "sources": {"default": ["connector:files"]},
                "map": [{"from": "files/watched", "id": "'thing:a'", "set": "{}"}]}],
        });
        let (manifest, errors) = seikika_model::validate_manifest(&document, "seikika.yaml");
        assert!(errors.is_empty(), "{errors:?}");
        let state = crate::app_state(
            manifest.unwrap(),
            &document,
            Arc::new(SharedMem(Mutex::new(MemStore::new()))),
            None,
            crate::Config::default(),
        );
        let mut connectors = tokio::task::JoinSet::new();
        spawn_in_image(&state, &mut connectors);
        let reads = |kind: &str| {
            state.hub.read(|h| {
                let read = |c: &&seikika_connect::core::hub::Command| {
                    c.status == seikika_connect::Status::Succeeded
                        && c.kinds.iter().any(|k| k == kind)
                };
                h.commands().filter(read).count()
            })
        };
        let again = async {
            while reads("watched") < 3 {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        let seen = tokio::time::timeout(Duration::from_secs(30), again).await;
        std::fs::remove_dir_all(dir).unwrap();
        assert!(seen.is_ok(), "read {} times", reads("watched"));
        // Twice when the first process ended before it answered.
        assert!(reads("planned") < 3, "its policy says when");
    }

    #[test]
    fn connectors_inherit_no_server_credentials() {
        for k in CONNECTOR_ENV {
            let u = k.to_ascii_uppercase();
            assert!(
                ![
                    "DATABASE", "SECRET", "TOKEN", "PATS", "PASSWORD", "KEY", "SEIKIKA_"
                ]
                .iter()
                .any(|bad| u.contains(bad)),
                "{k} looks like a credential"
            );
        }
    }

    #[test]
    fn resolve_config_uses_secret_chain() {
        let resolver =
            SecretResolver::new(vec![Arc::new(EnvBackend::from_map(BTreeMap::from([(
                "github-app-private-key".into(),
                "pem".into(),
            )])))]);
        let cfg = json!({
            "org": "acme",
            "privateKey": "${secret:github-app-private-key}",
            "missing": "${secret:no-such}",
            "nested": { "token": "${secret:github-app-private-key}" }
        });
        let out = resolve_with("github", &cfg, &resolver);
        assert_eq!(out["org"], "acme");
        assert_eq!(out["privateKey"], "pem");
        assert!(out.get("missing").is_none());
        assert_eq!(out["nested"]["token"], "pem");
    }
}
