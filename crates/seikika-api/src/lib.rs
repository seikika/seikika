//! Hosts a Seikika portal over REST, MCP and the browser UI.
//!
//! The server publishes derived snapshots from the configured store, coordinates connector
//! refreshes, and serves action runs. The caller supplies authentication and an optional
//! authorizer when constructing portal state. See `docs/v1-spec.md` for the server contracts.

pub mod access;
pub mod actions;
pub use seikika_model::artifacts;
pub mod assess;
pub mod confine;
pub mod connectors;
pub mod control;
pub mod decisions;
pub mod documents;
pub mod http_trace;
pub mod identity;
mod live;
pub mod mcp;
pub mod notifications;
pub mod panels;
mod public_catalog;
pub mod reads;
mod rebellion;
pub mod report;
mod rounds;
pub mod routes;
pub mod scope;
pub mod signin;
pub mod state;
pub mod surfaces;
pub mod ui;
pub mod view;
pub mod workloads;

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
        heads: Default::default(),
        changed: tokio::sync::Notify::new(),
        config,
        report_publications,
        confinement: Default::default(),
        outside: Default::default(),
        live: Default::default(),
        panel_answers: Default::default(),
        surfaces: Default::default(),
    });
    // A `connector` executor reaches the connectors through the hub.
    actions::HubLine::install(&s);
    s
}

/// Serve on `listener` until the process exits (the snapshot loop runs alongside).
pub async fn serve(state: Arc<AppState>, listener: tokio::net::TcpListener) -> std::io::Result<()> {
    mcp::trace_declare();
    tokio::spawn(state.clone().run_snapshot_loop());
    tokio::spawn(report::sources_loop(state.clone()));
    match actions::restore(&state).await {
        Ok(0) => {}
        Ok(n) => tracing::info!(runs = n, "restored action runs"),
        Err(e) => return Err(std::io::Error::other(format!("action runs: {e}"))),
    }
    tokio::spawn(actions::runs_loop(state.clone()));
    tokio::spawn(actions::renotify(state.clone()));
    tokio::spawn(notifications::expiry_loop(state.clone()));
    if let Some(k) = actions::approval_key(&state) {
        tracing::info!(
            approval_key = %k,
            "children accept this portal's approvals by pinning {{portal: {}, key: {k}}} in federation.acceptApprovalsFrom",
            state.manifest.portal.name
        );
    }
    control::start(&state).await;
    tokio::spawn(notifications::delivery_loop(state.clone()));
    surfaces::spawn(&state, surfaces::api_url(listener.local_addr()?));
    axum::serve(listener, routes::router(state)).await
}
