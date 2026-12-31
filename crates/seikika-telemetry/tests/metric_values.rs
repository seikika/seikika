//! What each recorder writes, by label and value: a metric that counts the wrong thing is worse than
//! a missing one. The catalog belongs to the process, so this file holds one test.

use seikika_telemetry::catalog::{self, names};
use seikika_telemetry::{TelemetryMode, TelemetryOptions, init, metrics_served, metrics_text};

/// Metrics that METRIC_CATALOG.md lists as not recorded yet.
const NOT_RECORDED: [&str; 2] = [names::COMMAND_DURATION_SECONDS, names::SCORING_BACKLOG];

fn start(prometheus: bool) {
    let options = TelemetryOptions {
        mode: Some(TelemetryMode::Local),
        service_name: Some("seikika-values-test".into()),
        prometheus: Some(prometheus),
        log_format: Some("pretty".into()),
    };
    drop(init(options).expect("init"));
}

#[test]
fn each_recorder_writes_its_own_metric_with_its_own_value() {
    start(true);
    catalog::record_ingest(41);
    catalog::record_ingest(1);
    catalog::record_recompute(0.25);
    catalog::set_snapshot_lag(3.5);
    catalog::set_snapshot_age(7.5);
    catalog::record_publication_failure();
    catalog::record_audit_lost(4);
    catalog::record_authz(5, 2);
    catalog::record_run("deploy", "succeeded");
    catalog::record_mcp_tool("search", "error");
    catalog::record_graphql_operation("EntityTools", "ok");
    catalog::record_graphql_operation("EntityHistory", "not_found");
    catalog::set_connector_lag("git", "doc", 11);
    catalog::set_connector_freshness("git", "doc", 12);
    catalog::set_connector_failed_reads("git", "doc", 13);
    catalog::set_connector_incomplete_read("git", "doc", true);
    catalog::set_connector_held_removals("git", "doc", 14);
    catalog::set_connector_never_read("git", "doc", true);
    catalog::set_index_freshness("documents", 15);
    catalog::record_http("GET", "/v1/entities/{id}", 503, 0.2);
    catalog::set_postgres_connections(16, 17, 18);

    let text = metrics_text();
    let expected = r#"
seikika_ingest_records_total 42
seikika_ingest_batches_total 2
seikika_recomputes_total 1
seikika_recompute_seconds 0.25
seikika_snapshot_lag_seconds 3.5
seikika_snapshot_age_seconds 7.5
seikika_publication_failures_total 1
seikika_audit_lost_total 4
seikika_authz_checks_total{decision="allow"} 5
seikika_authz_checks_total{decision="deny"} 2
seikika_run_transitions_total{state="succeeded"} 1
seikika_action_runs_total{action="deploy",state="succeeded"} 1
seikika_mcp_tool_calls_total{outcome="error",tool="search"} 1
seikika_graphql_operations_total{operation="EntityTools",outcome="ok"} 1
seikika_graphql_operations_total{operation="EntityHistory",outcome="not_found"} 1
seikika_connector_lag_seconds{connector="git",kind="doc"} 11
seikika_connector_freshness_seconds{connector="git",kind="doc"} 12
seikika_connector_failed_reads{connector="git",kind="doc"} 13
seikika_connector_incomplete_read{connector="git",kind="doc"} 1
seikika_connector_held_removals{connector="git",kind="doc"} 14
seikika_connector_never_read{connector="git",kind="doc"} 1
seikika_index_freshness_seconds{index="documents"} 15
seikika_http_request_seconds_bucket{method="GET",route="/v1/entities/{id}",status="503",le="0.1"} 0
seikika_http_request_seconds_bucket{method="GET",route="/v1/entities/{id}",status="503",le="0.25"} 1
seikika_http_request_seconds_sum{method="GET",route="/v1/entities/{id}",status="503"} 0.2
seikika_postgres_connections{state="busy"} 16
seikika_postgres_connections{state="idle"} 17
seikika_postgres_connections{state="limit"} 18
"#;
    for line in expected.trim().lines() {
        assert!(text.lines().any(|l| l == line), "no line {line}:\n{text}");
    }
    for name in names::REQUIRED {
        assert!(
            expected.contains(&format!("\n{name}")) != NOT_RECORDED.contains(name),
            "say above what {name} is after its recorder ran, or that nothing records it"
        );
    }

    // The labels that the last release documented are the ones a scrape returns.
    for row in include_str!("released/metrics.txt").lines() {
        let cells: Vec<&str> = row.split(['`', '|']).map(str::trim).collect();
        let mut cells = cells.into_iter().filter(|c| !c.is_empty());
        let (name, kind) = (cells.next().unwrap(), cells.next().unwrap());
        let mut labels: Vec<&str> = cells.skip(1).filter(|c| !["—", ","].contains(c)).collect();
        labels.sort_unstable();
        if NOT_RECORDED.contains(&name) {
            continue;
        }
        let series = if kind == "histogram" { "_sum" } else { "" };
        let line = text
            .lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(series))
            .filter(|l| l.starts_with(['{', ' ']))
            .unwrap_or_else(|| panic!("no series of {name}:\n{text}"));
        let mut found: Vec<&str> = line
            .split("=\"")
            .filter_map(|part| part.rsplit(['{', ',']).next())
            .filter(|l| l.chars().all(|c| c.is_ascii_lowercase() || c == '_') && !l.is_empty())
            .collect();
        found.sort_unstable();
        assert_eq!(found, labels, "labels of {name}: {line}");
    }

    catalog::set_connector_incomplete_read("git", "doc", false);
    catalog::set_connector_never_read("git", "doc", false);
    let text = metrics_text();
    for name in [
        names::CONNECTOR_INCOMPLETE_READ,
        names::CONNECTOR_NEVER_READ,
    ] {
        let line = format!("{name}{{connector=\"git\",kind=\"doc\"}} 0");
        assert!(text.contains(&line), "no line {line}:\n{text}");
    }

    start(false);
    catalog::record_ingest(1);
    assert!(!metrics_served());
    assert_eq!(metrics_text(), "");
}
