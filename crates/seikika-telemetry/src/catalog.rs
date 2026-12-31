//! SemVer metric catalog (v1-spec §10.5). Names, units and required labels are stable.
//!
//! Prometheus exposition uses the exact names in [`names`]. Counters already include `_total`.
//! Values go in through the `record_*` and `set_*` helpers, which do nothing before
//! [`crate::init`]. [`crate::metrics_text`] reads them back.

use crate::metrics_prom::global;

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
    /// Completed registered portal operations, labelled by operation and outcome.
    pub const GRAPHQL_OPERATIONS_TOTAL: &str = "seikika_graphql_operations_total";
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

    /// Audit events that no database keeps, because it was out of reach for too long.
    pub const AUDIT_LOST_TOTAL: &str = "seikika_audit_lost_total";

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
        GRAPHQL_OPERATIONS_TOTAL,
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
        AUDIT_LOST_TOTAL,
    ];
}

/// Whether `seikika_snapshot_age_seconds` is emitted (default on).
pub fn prom_aliases_enabled() -> bool {
    match std::env::var("TELEMETRY_PROM_ALIASES") {
        Ok(v) => v != "0" && !v.eq_ignore_ascii_case("false"),
        Err(_) => true,
    }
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

/// Count audit events that are given up.
pub fn record_audit_lost(events: u64) {
    if let Some(c) = global() {
        c.audit_lost.inc_by(events);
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

/// Count one completed portal operation, including each member of a batch.
/// Use only registered operation names and fixed outcome categories as labels.
pub fn record_graphql_operation(operation: &str, outcome: &'static str) {
    if let Some(c) = global() {
        c.graphql_operations_total
            .with_label_values(&[operation, outcome])
            .inc();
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
