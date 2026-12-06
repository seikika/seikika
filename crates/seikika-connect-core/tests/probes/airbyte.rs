//! An Airbyte adapter: `STREAM_STATUS COMPLETE` becomes a snapshot marker, a `TRACE` error's
//! `failure_type` decides whether to retry, `GLOBAL` state becomes the connector-wide cursor,
//! and an `ESTIMATE` becomes progress.

use crate::harness::*;
use seikika_connect_core::hub::Status;
use serde_json::{Value, json};

fn source() -> Portal {
    let mut p = Portal::new("source-crm", &["contact"]);
    p.ok(vec![register(
        "source-crm",
        "ab-1",
        json!({"resync": ["contact"]}),
    )]);
    p
}

fn contact(cmd: &str, n: u64) -> Value {
    record(
        cmd,
        "contact",
        &format!("crm:contact/{n}"),
        json!({"id": n}),
    )
}

/// A `TRACE` error mapped to a completion: only `transient_error` asks for a retry.
fn trace_error(cmd: &str, failure_type: &str) -> Value {
    let mut e = json!({"code": failure_type, "message": "from the source's TRACE message"});
    if failure_type == "transient_error" {
        e["retryable"] = json!(true);
        e["retry_after"] = json!(5);
    }
    json!({"type": "complete", "command_id": cmd, "status": "failed", "errors": [e]})
}

#[test]
fn stream_status_complete_closes_the_snapshot_and_an_estimate_shows_progress() {
    let mut p = source();
    p.ok(vec![
        json!({"type": "record", "kind": "contact", "externalId": "crm:contact/0", "data": {}}),
    ]);
    let r = p.enqueue(p.resync(&["contact"]));
    p.deliver();
    p.ok(vec![
        // {"type": "TRACE", "trace": {"type": "ESTIMATE", "estimate": {"row_estimate": 2}}}
        json!({"type": "progress", "command_id": r, "done": 0, "total": 2, "unit": "rows"}),
    ]);
    assert_eq!(
        p.hub.command(&r).unwrap().progress.as_ref().unwrap()["total"],
        2
    );
    p.ok(vec![
        contact(&r, 1),
        contact(&r, 2),
        // STREAM_STATUS COMPLETE
        done(&r, "contact"),
        complete(&r, "succeeded"),
    ]);
    assert_eq!(p.ids("contact"), vec!["crm:contact/1", "crm:contact/2"]);
}

#[test]
fn a_stream_that_ends_incomplete_deletes_nothing() {
    let mut p = source();
    let r = p.enqueue(p.resync(&["contact"]));
    p.deliver();
    p.ok(vec![
        contact(&r, 1),
        contact(&r, 2),
        complete(&r, "succeeded"),
    ]);
    let r2 = p.enqueue(p.resync(&["contact"]));
    p.deliver();
    // STREAM_STATUS INCOMPLETE: no marker.
    p.ok(vec![contact(&r2, 1), trace_error(&r2, "system_error")]);
    assert_eq!(p.ids("contact").len(), 2);
    assert_eq!(p.status(&r2), Status::Failed);
}

#[test]
fn only_a_transient_error_is_retried() {
    let mut p = source();
    let a = p.enqueue(p.resync(&["contact"]));
    p.deliver();
    p.ok(vec![trace_error(&a, "transient_error")]);
    assert_eq!(p.status(&a), Status::Pending);
    p.advance(5_000);
    p.deliver();
    p.ok(vec![trace_error(&a, "config_error")]);
    assert_eq!(
        p.status(&a),
        Status::Failed,
        "a wrong configuration fails at once"
    );
}

#[test]
fn global_state_is_the_connectors_and_stream_state_the_kinds() {
    let mut p = source();
    let r = p.enqueue(p.resync(&["contact"]));
    p.deliver();
    p.ok(vec![
        contact(&r, 1),
        // {"type": "STATE", "state": {"type": "STREAM", "stream": {"stream_descriptor": {"name": "contacts"}, ...}}}
        json!({"type": "state", "command_id": r, "kind": "contact", "cursor": "{\"updated_at\":\"2026-12-05\"}"}),
        // {"type": "STATE", "state": {"type": "GLOBAL", "global": {"shared_state": {"cdc_lsn": 812}}}}
        json!({"type": "state", "command_id": r, "cursor": "{\"cdc_lsn\":812}"}),
        done(&r, "contact"),
        complete(&r, "succeeded"),
    ]);
    assert_eq!(
        p.hub.cursor("source-crm", "contact"),
        Some("{\"updated_at\":\"2026-12-05\"}")
    );
    assert_eq!(
        p.hub.connector_state("source-crm"),
        Some("{\"cdc_lsn\":812}")
    );
}
