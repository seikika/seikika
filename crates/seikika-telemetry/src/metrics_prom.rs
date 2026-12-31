//! Prometheus registry owned by this crate; `/metrics` scrapes [`metrics_text`].

use crate::catalog::{names, prom_aliases_enabled};
use prometheus::{
    Encoder, Gauge, HistogramOpts, HistogramVec, IntCounter, IntCounterVec, IntGauge, IntGaugeVec,
    Opts, Registry, TextEncoder,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

static STATE: OnceLock<RwLock<Option<Arc<Catalog>>>> = OnceLock::new();

/// Whether the catalog is given to a scraper.
static SERVED: AtomicBool = AtomicBool::new(true);

fn slot() -> &'static RwLock<Option<Arc<Catalog>>> {
    STATE.get_or_init(|| RwLock::new(None))
}

/// Install the catalog (called from `init`). Replaces any previous catalog (tests).
pub(crate) fn install(catalog: Arc<Catalog>, served: bool) {
    SERVED.store(served, Ordering::Relaxed);
    *slot().write().expect("catalog lock") = Some(catalog);
}

pub(crate) fn global() -> Option<Arc<Catalog>> {
    slot().read().expect("catalog lock").clone()
}

#[cfg(test)]
pub(crate) fn clear_for_tests() {
    *slot().write().expect("catalog lock") = None;
}

/// Instruments + the registry they belong to.
pub struct Catalog {
    pub registry: Registry,
    pub ingest_records: IntCounter,
    pub ingest_batches: IntCounter,
    pub recomputes: IntCounter,
    pub recompute_seconds: Gauge,
    pub snapshot_lag_seconds: Gauge,
    pub snapshot_age_seconds: Option<Gauge>,
    pub command_duration_seconds: HistogramVec,
    pub run_transitions_total: IntCounterVec,
    pub authz_checks_total: IntCounterVec,
    pub mcp_tool_calls_total: IntCounterVec,
    pub graphql_operations_total: IntCounterVec,
    pub connector_lag_seconds: IntGaugeVec,
    pub connector_freshness_seconds: IntGaugeVec,
    pub connector_failed_reads: IntGaugeVec,
    pub connector_incomplete_read: IntGaugeVec,
    pub connector_held_removals: IntGaugeVec,
    pub connector_never_read: IntGaugeVec,
    pub scoring_backlog: IntGauge,
    pub action_runs_total: IntCounterVec,
    pub index_freshness_seconds: IntGaugeVec,
    pub http_request_seconds: HistogramVec,
    pub postgres_connections: IntGaugeVec,
    pub publication_failures: IntCounter,
    pub audit_lost: IntCounter,
}

/// Labelled instrument families, created together before registration.
struct Labelled {
    command_duration_seconds: HistogramVec,
    run_transitions_total: IntCounterVec,
    authz_checks_total: IntCounterVec,
    mcp_tool_calls_total: IntCounterVec,
    graphql_operations_total: IntCounterVec,
    connector_lag_seconds: IntGaugeVec,
    connector_freshness_seconds: IntGaugeVec,
    connector_failed_reads: IntGaugeVec,
    connector_incomplete_read: IntGaugeVec,
    connector_held_removals: IntGaugeVec,
    connector_never_read: IntGaugeVec,
    action_runs_total: IntCounterVec,
    index_freshness_seconds: IntGaugeVec,
    http_request_seconds: HistogramVec,
    postgres_connections: IntGaugeVec,
}

/// What each connector's reads look like, by connector and record kind: lag, freshness, failed
/// reads, whether the last one was incomplete, the removals held back and whether there was no read yet.
fn connector_gauges() -> Result<[IntGaugeVec; 6], prometheus::Error> {
    let connector = |name, help| IntGaugeVec::new(Opts::new(name, help), &["connector", "kind"]);
    Ok([
        connector(
            names::CONNECTOR_LAG_SECONDS,
            "Connector freshness lag in seconds",
        )?,
        connector(
            names::CONNECTOR_FRESHNESS_SECONDS,
            "How old records may get before they are read again, in seconds",
        )?,
        connector(
            names::CONNECTOR_FAILED_READS,
            "Reads that failed since the last successful one",
        )?,
        connector(
            names::CONNECTOR_INCOMPLETE_READ,
            "1 while the last read left something out, such as a file with an error",
        )?,
        connector(
            names::CONNECTOR_HELD_REMOVALS,
            "Records that the last complete read left out and that are kept",
        )?,
        connector(
            names::CONNECTOR_NEVER_READ,
            "1 until a first read of the kind has ended, well or badly",
        )?,
    ])
}

fn http_requests() -> Result<HistogramVec, prometheus::Error> {
    HistogramVec::new(
        HistogramOpts::new(
            names::HTTP_REQUEST_SECONDS,
            "Answered HTTP requests and how long each took",
        )
        .buckets(vec![
            0.001, 0.005, 0.025, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
        ]),
        &["method", "route", "status"],
    )
}

impl Labelled {
    fn new() -> Result<Self, prometheus::Error> {
        let command_duration_seconds = HistogramVec::new(
            HistogramOpts::new(
                names::COMMAND_DURATION_SECONDS,
                "CLI / admin command duration in seconds",
            ),
            &["status"],
        )?;
        let run_transitions_total = IntCounterVec::new(
            Opts::new(names::RUN_TRANSITIONS_TOTAL, "Action-run state transitions"),
            &["state"],
        )?;
        let authz_checks_total = IntCounterVec::new(
            Opts::new(names::AUTHZ_CHECKS_TOTAL, "Authorization check outcomes"),
            &["decision"],
        )?;
        let graphql_operations_total = IntCounterVec::new(
            Opts::new(
                names::GRAPHQL_OPERATIONS_TOTAL,
                "Completed registered portal reads",
            ),
            &["operation", "outcome"],
        )?;
        let mcp_tool_calls_total = IntCounterVec::new(
            Opts::new(names::MCP_TOOL_CALLS_TOTAL, "MCP tool invocations"),
            &["tool", "outcome"],
        )?;
        let [
            connector_lag_seconds,
            connector_freshness_seconds,
            connector_failed_reads,
            connector_incomplete_read,
            connector_held_removals,
            connector_never_read,
        ] = connector_gauges()?;
        let action_runs_total = IntCounterVec::new(
            Opts::new(names::ACTION_RUNS_TOTAL, "Action runs by action and state"),
            &["action", "state"],
        )?;
        let index_freshness_seconds = IntGaugeVec::new(
            Opts::new(
                names::INDEX_FRESHNESS_SECONDS,
                "Search/index freshness in seconds",
            ),
            &["index"],
        )?;
        let postgres_connections = IntGaugeVec::new(
            Opts::new(
                names::POSTGRES_CONNECTIONS,
                "Database pool connections that are busy or idle, and the limit",
            ),
            &["state"],
        )?;

        Ok(Self {
            command_duration_seconds,
            run_transitions_total,
            authz_checks_total,
            mcp_tool_calls_total,
            graphql_operations_total,
            connector_lag_seconds,
            connector_freshness_seconds,
            connector_failed_reads,
            connector_incomplete_read,
            connector_held_removals,
            connector_never_read,
            action_runs_total,
            index_freshness_seconds,
            http_request_seconds: http_requests()?,
            postgres_connections,
        })
    }
}

fn snapshot_age() -> Result<Option<Gauge>, prometheus::Error> {
    let age = Opts::new(
        names::SNAPSHOT_AGE_SECONDS,
        "Time since the last publication in seconds",
    );
    prom_aliases_enabled()
        .then(|| Gauge::with_opts(age))
        .transpose()
}

fn counter(name: &str, help: &str) -> Result<IntCounter, prometheus::Error> {
    IntCounter::with_opts(Opts::new(name, help))
}

fn gauge(name: &str, help: &str) -> Result<Gauge, prometheus::Error> {
    Gauge::with_opts(Opts::new(name, help))
}

impl Catalog {
    /// Create a registry with the catalog instruments and initialized labelled stubs.
    ///
    /// Returns an error if an instrument cannot be created or registered.
    pub fn new() -> Result<Self, prometheus::Error> {
        let registry = Registry::new();
        let scoring_backlog = IntGauge::with_opts(Opts::new(
            names::SCORING_BACKLOG,
            "Entities waiting for score recomputation",
        ))?;
        let Labelled {
            command_duration_seconds,
            run_transitions_total,
            authz_checks_total,
            mcp_tool_calls_total,
            graphql_operations_total,
            connector_lag_seconds,
            connector_freshness_seconds,
            connector_failed_reads,
            connector_incomplete_read,
            connector_held_removals,
            connector_never_read,
            action_runs_total,
            index_freshness_seconds,
            http_request_seconds,
            postgres_connections,
        } = Labelled::new()?;
        let catalog = Self {
            registry,
            ingest_records: counter(
                names::INGEST_RECORDS_TOTAL,
                "Connector ingest records accepted",
            )?,
            ingest_batches: counter(
                names::INGEST_BATCHES_TOTAL,
                "Connector ingest batches accepted",
            )?,
            recomputes: counter(
                names::RECOMPUTES_TOTAL,
                "Derived-state recomputes completed",
            )?,
            recompute_seconds: gauge(
                names::RECOMPUTE_SECONDS,
                "Duration of the last recompute in seconds",
            )?,
            snapshot_lag_seconds: gauge(
                names::SNAPSHOT_LAG_SECONDS,
                "How long the newest input has waited to be published, in seconds",
            )?,
            snapshot_age_seconds: snapshot_age()?,
            command_duration_seconds,
            run_transitions_total,
            authz_checks_total,
            mcp_tool_calls_total,
            graphql_operations_total,
            connector_lag_seconds,
            connector_freshness_seconds,
            connector_failed_reads,
            connector_incomplete_read,
            connector_held_removals,
            connector_never_read,
            scoring_backlog,
            action_runs_total,
            index_freshness_seconds,
            http_request_seconds,
            postgres_connections,
            publication_failures: counter(
                names::PUBLICATION_FAILURES_TOTAL,
                "Snapshots that could not be computed or stored",
            )?,
            audit_lost: counter(
                names::AUDIT_LOST_TOTAL,
                "Audit events that no database keeps",
            )?,
        };
        catalog.register()?;
        Ok(catalog)
    }
    /// Register and initialize the constructed instruments in the catalog's registry.
    fn register(&self) -> Result<(), prometheus::Error> {
        self.registry
            .register(Box::new(self.ingest_records.clone()))?;
        self.registry
            .register(Box::new(self.ingest_batches.clone()))?;
        self.registry.register(Box::new(self.recomputes.clone()))?;
        self.registry
            .register(Box::new(self.recompute_seconds.clone()))?;
        self.registry
            .register(Box::new(self.snapshot_lag_seconds.clone()))?;
        if let Some(age) = &self.snapshot_age_seconds {
            self.registry.register(Box::new(age.clone()))?;
        }
        self.registry
            .register(Box::new(self.command_duration_seconds.clone()))?;
        self.registry
            .register(Box::new(self.run_transitions_total.clone()))?;
        self.registry
            .register(Box::new(self.authz_checks_total.clone()))?;
        self.registry
            .register(Box::new(self.mcp_tool_calls_total.clone()))?;
        self.registry
            .register(Box::new(self.graphql_operations_total.clone()))?;
        self.registry
            .register(Box::new(self.connector_lag_seconds.clone()))?;
        self.registry
            .register(Box::new(self.connector_freshness_seconds.clone()))?;
        self.registry
            .register(Box::new(self.connector_failed_reads.clone()))?;
        self.registry
            .register(Box::new(self.connector_incomplete_read.clone()))?;
        self.registry
            .register(Box::new(self.connector_held_removals.clone()))?;
        self.registry
            .register(Box::new(self.connector_never_read.clone()))?;
        self.registry
            .register(Box::new(self.scoring_backlog.clone()))?;
        self.registry
            .register(Box::new(self.action_runs_total.clone()))?;
        self.registry
            .register(Box::new(self.index_freshness_seconds.clone()))?;
        self.registry
            .register(Box::new(self.http_request_seconds.clone()))?;
        self.registry
            .register(Box::new(self.postgres_connections.clone()))?;
        self.registry
            .register(Box::new(self.publication_failures.clone()))?;
        self.registry.register(Box::new(self.audit_lost.clone()))?;

        // Touch labelled stubs so scrape lists the metric families even at zero.
        let _ = self.run_transitions_total.with_label_values(&["pending"]);
        let _ = self.authz_checks_total.with_label_values(&["allow"]);
        let _ = self.mcp_tool_calls_total.with_label_values(&["get", "ok"]);
        let _ = self
            .graphql_operations_total
            .with_label_values(&["PortalStatus", "ok"]);
        let _ = self.command_duration_seconds.with_label_values(&["ok"]);
        let _ = self.connector_lag_seconds.with_label_values(&["_", "_"]);
        let _ = self
            .connector_freshness_seconds
            .with_label_values(&["_", "_"]);
        let _ = self.connector_failed_reads.with_label_values(&["_", "_"]);
        let _ = self
            .connector_incomplete_read
            .with_label_values(&["_", "_"]);
        let _ = self.connector_held_removals.with_label_values(&["_", "_"]);
        let _ = self.connector_never_read.with_label_values(&["_", "_"]);
        let _ = self.action_runs_total.with_label_values(&["_", "pending"]);
        let _ = self
            .index_freshness_seconds
            .with_label_values(&["documents"]);
        let _ = self
            .http_request_seconds
            .with_label_values(&["GET", "/healthz", "200"]);
        let _ = self.postgres_connections.with_label_values(&["limit"]);

        Ok(())
    }
}

/// Whether `GET /metrics` has an answer. `SEIKIKA_METRICS_PROMETHEUS=false` and
/// [`TelemetryOptions::prometheus`](crate::TelemetryOptions::prometheus) turn it off.
pub fn metrics_served() -> bool {
    SERVED.load(Ordering::Relaxed)
}

/// Prometheus text exposition for `GET /metrics`. Empty when it is turned off.
pub fn metrics_text() -> String {
    let Some(cat) = global().filter(|_| metrics_served()) else {
        return String::new();
    };
    let encoder = TextEncoder::new();
    let families = cat.registry.gather();
    let mut buf = Vec::new();
    if encoder.encode(&families, &mut buf).is_err() {
        return String::new();
    }
    String::from_utf8(buf).unwrap_or_default()
}
