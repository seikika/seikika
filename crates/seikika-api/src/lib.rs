//! Hosts a Seikika portal over REST, MCP and the browser UI.
//!
//! The server publishes derived snapshots from the configured store, coordinates connector
//! refreshes, and serves action runs. The caller supplies authentication and an optional
//! authorizer when constructing portal state. See `docs/v1-spec.md` for the server contracts.

pub mod access;
pub mod actions;
pub use seikika_model::artifacts;
pub mod assess;
mod audit;
pub mod bundles;
pub mod capability;
pub mod confine;
pub mod connectors;
pub mod contract;
pub mod control;
pub mod decisions;
mod graphql;
mod history;
mod http_server;
pub mod http_trace;
pub mod identity;
mod live;
pub mod mcp;
pub mod notifications;
mod plans;
mod public_catalog;
pub mod reads;
mod rebellion;
pub mod report;
pub mod resync;
mod rounds;
pub mod routes;
pub mod scope;
pub mod signin;
pub mod state;
pub mod surfaces;
mod turns;
pub mod ui;
pub mod view;

pub use state::{AppState, Config, Published};

use seikika_model::Manifest;
use seikika_store::{PgStore, Store};
use std::sync::Arc;

/// Build the shared state for a manifest and a store, with dev authentication and no Authorizer.
pub fn app_state(
    manifest: Manifest,
    manifest_doc: &serde_json::Value,
    store: Arc<dyn Store>,
    pg: Option<PgStore>,
    config: Config,
) -> Arc<AppState> {
    let authn = seikika_authz::authn::Authenticator::new(
        seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
        None,
    );
    app_state_with(manifest, manifest_doc, store, pg, config, authn, None)
}

/// Build the shared state with an explicit authenticator and Authorizer.
pub fn app_state_with(
    manifest: Manifest,
    manifest_doc: &serde_json::Value,
    store: Arc<dyn Store>,
    pg: Option<PgStore>,
    config: Config,
    authn: seikika_authz::authn::Authenticator,
    authz: Option<Arc<dyn seikika_authz::Authorizer>>,
) -> Arc<AppState> {
    let (current, _) = tokio::sync::watch::channel(None);
    let report_publications = config
        .report_root
        .as_deref()
        .map_or_else(report::ReportPublications::default, |root| {
            report::ReportPublications::load(root, &manifest)
        });
    let manifest_hash = state::policy_hash(manifest_doc, authz.as_ref().map(|a| a.model()));
    let connector_ingest = manifest
        .connectors
        .iter()
        .map(|connector| (connector.name.clone(), tokio::sync::Mutex::new(())))
        .collect();
    let s = Arc::new(AppState {
        connector_ingest,
        hub: seikika_connect::Hub::new(),
        control: Default::default(),
        authn,
        authz,
        manifest: Arc::new(manifest),
        manifest_hash,
        store,
        pg,
        current,
        publication: Default::default(),
        behind_since: Default::default(),
        policy_refused: Default::default(),
        served: Default::default(),
        turns: Default::default(),
        pruned: Default::default(),
        heads: Default::default(),
        changed: tokio::sync::Notify::new(),
        config,
        report_publications,
        confinement: Default::default(),
        connector_files: Default::default(),
        warnings: Default::default(),
        not_started: Default::default(),
        outside: Default::default(),
        live: Default::default(),
        planning: Default::default(),
        surfaces: Default::default(),
        audit: Default::default(),
        bundles: Default::default(),
    });
    // Read them now, so that a mistake is in the log at the start and the first page does not wait.
    bundles::of(&s);
    // A `connector` executor reaches the connectors through the hub.
    actions::HubLine::install(&s);
    s
}

/// How long a background task that failed waits before it starts again.
const START_AGAIN: std::time::Duration = std::time::Duration::from_secs(1);

/// Run a background task for as long as the server does. One that panics starts again: without it
/// the portal would go on answering, from a catalog that no longer changes.
fn keep_running<F>(
    name: &'static str,
    state: &Arc<AppState>,
    task: impl Fn(Arc<AppState>) -> F + Send + 'static,
) where
    F: Future<Output = ()> + Send + 'static,
{
    let state = state.clone();
    tokio::spawn(async move {
        while let Err(error) = tokio::spawn(task(state.clone())).await {
            tracing::error!(task = name, %error, "a background task failed; starting it again");
            tokio::time::sleep(START_AGAIN).await;
        }
    });
}

/// Serve on `listener` until the process exits (the snapshot loop runs alongside).
pub async fn serve(state: Arc<AppState>, listener: tokio::net::TcpListener) -> std::io::Result<()> {
    serve_until(state, listener, std::future::pending()).await
}

/// Serve on `listener` until `stop` resolves and the requests that arrived by then are answered.
pub async fn serve_until(
    state: Arc<AppState>,
    listener: tokio::net::TcpListener,
    stop: impl Future<Output = ()>,
) -> std::io::Result<()> {
    mcp::trace_declare(&state.config.capabilities);
    keep_running("audit log", &state, audit::write_loop);
    keep_running("audit log expiry", &state, audit::expiry_loop);
    keep_running("snapshots", &state, AppState::run_snapshot_loop);
    keep_running("report sources", &state, report::sources_loop);
    keep_running("measurements", &state, AppState::measure_loop);
    match actions::restore(&state).await {
        Ok(0) => {}
        Ok(n) => tracing::info!(runs = n, "restored action runs"),
        Err(e) if state.pg.is_none() => {
            return Err(std::io::Error::other(format!(
                "action runs: {e}, in {}; set SEIKIKA_STATE_DIR to a directory this server can write",
                seikika_model::federation::state_dir().display()
            )));
        }
        Err(e) => return Err(std::io::Error::other(format!("action runs: {e}"))),
    }
    keep_running("action runs", &state, actions::runs_loop);
    tokio::spawn(actions::renotify(state.clone()));
    keep_running("notification expiry", &state, notifications::expiry_loop);
    keep_running("score history", &state, history::record_loop);
    keep_running("campaign reminders", &state, notifications::reminder_loop);
    if let Some(said) = actions::missing_signing_key(&state.manifest, &state.config.auth_mode) {
        tracing::error!("{said}");
    }
    if let Some(k) = actions::approval_key(&state) {
        tracing::info!(
            approval_key = %k,
            "children accept this portal's approvals by pinning {{portal: {}, key: {k}}} in federation.acceptApprovalsFrom",
            state.manifest.portal.name
        );
    }
    control::start(&state).await;
    keep_running(
        "notification delivery",
        &state,
        notifications::delivery_loop,
    );
    surfaces::spawn(&state, surfaces::api_url(listener.local_addr()?));
    http_server::serve(listener, routes::router(state.clone()), stop).await?;
    audit::finish(&state).await;
    Ok(())
}
