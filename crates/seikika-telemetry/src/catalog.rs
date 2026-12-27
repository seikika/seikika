//! SemVer metric catalog (v1-spec §10.5). Names, units and required labels are stable.
//!
//! Prometheus exposition uses the exact names in [`names`]. Counters already include `_total`.
//! The instrument accessors require [`crate::init`] to have installed the catalog; they panic if
//! called before initialization. The `record_*` helpers can be called before initialization.

use crate::metrics_prom::{Catalog, global};
use prometheus::{HistogramVec, IntCounter, IntCounterVec, IntGauge, IntGaugeVec};
use std::sync::Arc;

/// Catalog metric names (Prometheus exposition / OTel instrument alignment).
pub mod names {
    /// Accepted connector records.
    pub const INGEST_RECORDS_TOTAL: &str = "seikika_ingest_records_total";
    /// Accepted connector batches.
    pub const INGEST_BATCHES_TOTAL: &str = "seikika_ingest_batches_total";
    /// Completed derived-state recomputations.
    pub const RECOMPUTES_TOTAL: &str = "seikika_recomputes_total";
    /// Last recompute duration (gauge). Histogram migration is a later SemVer minor.
    pub const RECOMPUTE_SECONDS: &str = "seikika_recompute_seconds";
    /// How long the newest input has waited to be published (v1-spec §10.5): 0 when none waits.
    pub const SNAPSHOT_LAG_SECONDS: &str = "seikika_snapshot_lag_seconds";
    /// Time since the last publication, which grows while nothing changes. Exported while
    /// `TELEMETRY_PROM_ALIASES` is on.
    pub const SNAPSHOT_AGE_SECONDS: &str = "seikika_snapshot_age_seconds";
    /// CLI and admin command durations, labelled by status.
    pub const COMMAND_DURATION_SECONDS: &str = "seikika_command_duration_seconds";
    /// Action-run transitions, labelled by state.
    pub const RUN_TRANSITIONS_TOTAL: &str = "seikika_run_transitions_total";
    /// Authorization checks, labelled by decision.
    pub const AUTHZ_CHECKS_TOTAL: &str = "seikika_authz_checks_total";
    /// MCP calls, labelled by tool and outcome.
    pub const MCP_TOOL_CALLS_TOTAL: &str = "seikika_mcp_tool_calls_total";
    /// Connector freshness lag in seconds, labelled by connector and kind.
    pub const CONNECTOR_LAG_SECONDS: &str = "seikika_connector_lag_seconds";
    /// How old records may get before they are read again, by connector and kind. Only for kinds
    /// with a freshness policy.
    pub const CONNECTOR_FRESHNESS_SECONDS: &str = "seikika_connector_freshness_seconds";
    /// Reads that failed since the last successful one, by connector and kind.
    pub const CONNECTOR_FAILED_READS: &str = "seikika_connector_failed_reads";
    /// Whether the last read of a kind left something out.
    pub const CONNECTOR_INCOMPLETE_READ: &str = "seikika_connector_incomplete_read";
    /// How many records a kind keeps although its last complete read left them out.
    pub const CONNECTOR_HELD_REMOVALS: &str = "seikika_connector_held_removals";
    /// Whether a kind that the portal has read has had no answer yet, not even a failure.
    pub const CONNECTOR_NEVER_READ: &str = "seikika_connector_never_read";
    /// Entities waiting for score recomputation.
    pub const SCORING_BACKLOG: &str = "seikika_scoring_backlog";
    /// Action runs, labelled by action and state.
    pub const ACTION_RUNS_TOTAL: &str = "seikika_action_runs_total";
    /// Index freshness in seconds, labelled by index.
    pub const INDEX_FRESHNESS_SECONDS: &str = "seikika_index_freshness_seconds";

    /// Answered HTTP requests and how long each took, by method, route and status.
    pub const HTTP_REQUEST_SECONDS: &str = "seikika_http_request_seconds";
    /// Database connections, by state: `busy`, `idle` or `limit`.
    pub const POSTGRES_CONNECTIONS: &str = "seikika_postgres_connections";
    /// Snapshots that could not be computed or stored.
    pub const PUBLICATION_FAILURES_TOTAL: &str = "seikika_publication_failures_total";

    /// Every v1 required name that must appear in a scrape (stubs included).
    pub const REQUIRED: &[&str] = &[
        INGEST_RECORDS_TOTAL,
        INGEST_BATCHES_TOTAL,
        RECOMPUTES_TOTAL,
        RECOMPUTE_SECONDS,
        SNAPSHOT_LAG_SECONDS,
        COMMAND_DURATION_SECONDS,
        RUN_TRANSITIONS_TOTAL,
        AUTHZ_CHECKS_TOTAL,
        MCP_TOOL_CALLS_TOTAL,
        CONNECTOR_LAG_SECONDS,
        CONNECTOR_FRESHNESS_SECONDS,
        CONNECTOR_FAILED_READS,
        CONNECTOR_INCOMPLETE_READ,
        CONNECTOR_HELD_REMOVALS,
        CONNECTOR_NEVER_READ,
        SCORING_BACKLOG,
        ACTION_RUNS_TOTAL,
        INDEX_FRESHNESS_SECONDS,
        HTTP_REQUEST_SECONDS,
        POSTGRES_CONNECTIONS,
        PUBLICATION_FAILURES_TOTAL,
    ];
}

fn cat() -> Arc<Catalog> {
    global().expect("seikika-telemetry::init must run before catalog metrics")
}

/// Whether `seikika_snapshot_age_seconds` is emitted (default on).
pub fn prom_aliases_enabled() -> bool {
    match std::env::var("TELEMETRY_PROM_ALIASES") {
        Ok(v) => v != "0" && !v.eq_ignore_ascii_case("false"),
        Err(_) => true,
    }
}

/// Return the accepted-record counter.
pub fn ingest_records() -> IntCounter {
    cat().ingest_records.clone()
}

/// Return the accepted-batch counter.
pub fn ingest_batches() -> IntCounter {
    cat().ingest_batches.clone()
}

/// Return the completed-recomputation counter.
pub fn recomputes() -> IntCounter {
    cat().recomputes.clone()
}

/// Return the gauge for the last recomputation duration in seconds.
pub fn recompute_seconds() -> prometheus::Gauge {
    cat().recompute_seconds.clone()
}

/// Return the gauge for how long the newest input has waited, in seconds.
pub fn snapshot_lag_seconds() -> prometheus::Gauge {
    cat().snapshot_lag_seconds.clone()
}

/// Return the gauge for the time since the last publication, when it is emitted.
pub fn snapshot_age_seconds() -> Option<prometheus::Gauge> {
    cat().snapshot_age_seconds.clone()
}

/// Return the command duration histogram, labelled by status.
pub fn command_duration_seconds() -> HistogramVec {
    cat().command_duration_seconds.clone()
}

/// Return the action-run transition counter, labelled by state.
pub fn run_transitions_total() -> IntCounterVec {
    cat().run_transitions_total.clone()
}

/// Return the authorization counter, labelled by decision.
pub fn authz_checks_total() -> IntCounterVec {
    cat().authz_checks_total.clone()
}

/// Return the MCP call counter, labelled by tool and outcome.
pub fn mcp_tool_calls_total() -> IntCounterVec {
    cat().mcp_tool_calls_total.clone()
}

/// Return the connector lag gauge in seconds, labelled by connector and kind.
pub fn connector_lag_seconds() -> IntGaugeVec {
    cat().connector_lag_seconds.clone()
}

/// Return the gauge for entities waiting to be scored.
pub fn scoring_backlog() -> IntGauge {
    cat().scoring_backlog.clone()
}

/// Return the action-run counter, labelled by action and state.
pub fn action_runs_total() -> IntCounterVec {
    cat().action_runs_total.clone()
}

/// Return the index freshness gauge in seconds, labelled by index.
pub fn index_freshness_seconds() -> IntGaugeVec {
    cat().index_freshness_seconds.clone()
}

/// Record ingest acceptance (records + one batch).
pub fn record_ingest(records: u64) {
    if let Some(c) = global() {
        c.ingest_records.inc_by(records);
        c.ingest_batches.inc();
    }
    crate::otlp_meters::record_ingest(records);
}

/// Record a finished recompute: count + last duration seconds.
pub fn record_recompute(duration_secs: f64) {
    if let Some(c) = global() {
        c.recomputes.inc();
        c.recompute_seconds.set(duration_secs);
    }
}

/// Set how long the newest input has waited to be published.
pub fn set_snapshot_lag(seconds: f64) {
    if let Some(c) = global() {
        c.snapshot_lag_seconds.set(seconds);
    }
    crate::otlp_meters::set_snapshot_lag(seconds);
}

/// Set the time since the last publication.
pub fn set_snapshot_age(seconds: f64) {
    if let Some(c) = global()
        && let Some(age) = &c.snapshot_age_seconds
    {
        age.set(seconds);
    }
}

/// Count a snapshot that could not be computed or stored.
pub fn record_publication_failure() {
    if let Some(c) = global() {
        c.publication_failures.inc();
    }
}

/// Count authorization decisions.
pub fn record_authz(allowed: u64, denied: u64) {
    if let Some(c) = global() {
        for (decision, count) in [("allow", allowed), ("deny", denied)] {
            if count > 0 {
                let decided = c.authz_checks_total.with_label_values(&[decision]);
                decided.inc_by(count);
            }
        }
    }
}

/// Count a state that an action run reached.
pub fn record_run(action: &str, state: &str) {
    if let Some(c) = global() {
        c.run_transitions_total.with_label_values(&[state]).inc();
        let runs = c.action_runs_total.with_label_values(&[action, state]);
        runs.inc();
    }
}

/// Set how long ago a connector last read all records of a kind.
pub fn set_connector_lag(connector: &str, kind: &str, seconds: u64) {
    if let Some(c) = global() {
        let lag = c
            .connector_lag_seconds
            .with_label_values(&[connector, kind]);
        lag.set(i64::try_from(seconds).unwrap_or(i64::MAX));
    }
}

/// Set how old records of a kind may get before they are read again.
pub fn set_connector_freshness(connector: &str, kind: &str, seconds: u64) {
    if let Some(c) = global() {
        let policy = c
            .connector_freshness_seconds
            .with_label_values(&[connector, kind]);
        policy.set(i64::try_from(seconds).unwrap_or(i64::MAX));
    }
}

/// Set how many reads of a kind failed since the last successful one.
pub fn set_connector_failed_reads(connector: &str, kind: &str, failures: u32) {
    if let Some(c) = global() {
        c.connector_failed_reads
            .with_label_values(&[connector, kind])
            .set(i64::from(failures));
    }
}

/// Set whether the last read of a kind left something out, such as a file with an error.
pub fn set_connector_incomplete_read(connector: &str, kind: &str, incomplete: bool) {
    if let Some(c) = global() {
        c.connector_incomplete_read
            .with_label_values(&[connector, kind])
            .set(i64::from(incomplete));
    }
}

/// Set how many records of a kind are kept although its last complete read left them out.
pub fn set_connector_held_removals(connector: &str, kind: &str, held: usize) {
    if let Some(c) = global() {
        c.connector_held_removals
            .with_label_values(&[connector, kind])
            .set(i64::try_from(held).unwrap_or(i64::MAX));
    }
}

/// Set whether no read of a kind has ended yet, well or badly, since the connector was configured.
pub fn set_connector_never_read(connector: &str, kind: &str, never: bool) {
    if let Some(c) = global() {
        c.connector_never_read
            .with_label_values(&[connector, kind])
            .set(i64::from(never));
    }
}

/// Set how long the search index has been behind the published snapshot.
pub fn set_index_freshness(index: &str, seconds: u64) {
    if let Some(c) = global() {
        let behind = c.index_freshness_seconds.with_label_values(&[index]);
        behind.set(i64::try_from(seconds).unwrap_or(i64::MAX));
    }
}

/// Observe one answered HTTP request. `route` is the matched pattern, never the path.
pub fn record_http(method: &str, route: &str, status: u16, seconds: f64) {
    if let Some(c) = global() {
        c.http_request_seconds
            .with_label_values(&[method, route, &status.to_string()])
            .observe(seconds);
    }
}

/// Set the database pool's connections.
pub fn set_postgres_connections(busy: u32, idle: u32, limit: u32) {
    if let Some(c) = global() {
        for (state, count) in [("busy", busy), ("idle", idle), ("limit", limit)] {
            let connections = c.postgres_connections.with_label_values(&[state]);
            connections.set(i64::from(count));
        }
    }
}

/// Count an MCP tool invocation.
pub fn record_mcp_tool(tool: &str, outcome: &str) {
    if let Some(c) = global() {
        c.mcp_tool_calls_total
            .with_label_values(&[tool, outcome])
            .inc();
    }
}

/// Observe a CLI/admin command duration.
pub fn record_command(status: &str, seconds: f64) {
    if let Some(c) = global() {
        c.command_duration_seconds
            .with_label_values(&[status])
            .observe(seconds);
    }
}
