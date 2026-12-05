//! A Postgres reader: a snapshot read of a large table with progress, incremental reads by an
//! `updated_at` watermark with a lookback, logical replication with one connector-wide LSN, a
//! serialization failure (SQLSTATE 40001) that asks for a retry, and a query past its deadline.

use crate::harness::*;
use seikika_connect_core::hub::{MAX_ATTEMPTS, Status};
use serde_json::{Value, json};

fn reader() -> (Portal, Value) {
    let mut p = Portal::new("orders-pg", &["order"]);
    let caps = json!({"resync": ["order"], "refresh": {"order": ["external_ids", "since"]},
                      "durations": {"resync": 3600, "refresh": 120}});
    let welcome = p.ok(vec![register("orders-pg", "pg-1", caps)]).unwrap();
    (p, welcome)
}

fn row(cmd: &str, n: u64) -> Value {
    record(
        cmd,
        "order",
        &format!("pg:order/{n}"),
        json!({"id": n, "total": n % 97}),
    )
}

#[test]
fn a_large_table_reads_as_one_snapshot_with_progress_and_its_declared_duration() {
    const ROWS: u64 = 50_000;
    const PAGE: u64 = 500;
    let (mut p, _) = reader();
    // The portal starts the first full read with the duration the reader declared.
    let declared = p
        .hub
        .registration("orders-pg")
        .unwrap()
        .timeout_ms("resync");
    assert_eq!(declared, 3_600_000);
    let mut first = p.resync(&["order"]);
    first.timeout_ms = declared;
    let r = p.enqueue(first);
    p.deliver();
    assert_eq!(
        p.hub.command(&r).unwrap().deadline,
        (p.now + declared) / 1000
    );
    for start in (0..ROWS).step_by(PAGE as usize) {
        let mut batch: Vec<Value> = (start..start + PAGE).map(|n| row(&r, n)).collect();
        // reltuples gives the estimate; a keyset page is 500 rows.
        batch.push(
            json!({"type": "progress", "command_id": r, "done": start + PAGE,
                          "total": ROWS, "unit": "rows"}),
        );
        p.ok(batch);
    }
    let progress = p.hub.command(&r).unwrap().progress.clone().unwrap();
    assert_eq!(
        (progress["done"].as_u64(), progress["total"].as_u64()),
        (Some(ROWS), Some(ROWS))
    );
    p.ok(vec![done(&r, "order"), complete(&r, "succeeded")]);
    assert_eq!(p.status(&r), Status::Succeeded);
    assert_eq!(p.ids("order").len() as u64, ROWS);
}

#[test]
fn a_watermark_with_lookback_comes_back_as_since_and_rereads_are_harmless() {
    let (mut p, _) = reader();
    let r = p.enqueue(p.resync(&["order"]));
    p.deliver();
    let mark = "2026-12-05T10:00:00Z";
    p.ok(vec![
        row(&r, 1),
        json!({"type": "state", "command_id": r, "kind": "order", "cursor": mark}),
        done(&r, "order"),
        complete(&r, "succeeded"),
    ]);
    p.advance(301_000);
    let fresh = p
        .hub
        .freshness_request("orders-pg", "order", 300, "max-staleness", p.now)
        .expect("stale after 300 s");
    assert_eq!(fresh.since.as_deref(), Some(mark));
    let f = p.enqueue(fresh);
    p.deliver();
    // The query reads `updated_at >= mark - 5 min`, so row 1 comes again, unchanged.
    let before = p.store.clone();
    p.ok(vec![row(&f, 1), complete(&f, "succeeded")]);
    assert_eq!(p.store, before);
}

#[test]
fn replication_keeps_one_lsn_for_the_connector_and_hands_it_back() {
    let (mut p, welcome) = reader();
    assert!(welcome.get("state").is_none());
    // pgoutput delivers a transaction; the reader opens a refresh for the rows it touched.
    let tx = |p: &mut Portal, id: &str, lsn: &str, ok: bool| {
        p.ok(vec![
            json!({"type": "open", "command_id": id, "command": "refresh", "kind": "order",
                   "external_ids": ["pg:order/7"]}),
            row(id, 7),
            json!({"type": "state", "command_id": id, "cursor": lsn}),
            complete(id, if ok { "succeeded" } else { "failed" }),
        ]);
    };
    tx(&mut p, "cmd_wal16b3748", "0/16B3748", true);
    tx(&mut p, "cmd_wal16b3790", "0/16B3790", false);
    assert_eq!(
        p.hub.connector_state("orders-pg"),
        Some("0/16B3748"),
        "a failed batch earns nothing"
    );
    // The reader restarts and resumes the slot from the kept LSN.
    p.hub.disconnect("orders-pg", p.now);
    let caps = json!({"resync": ["order"], "refresh": {"order": ["external_ids", "since"]}});
    let again = p.ok(vec![register("orders-pg", "pg-2", caps)]).unwrap();
    assert_eq!(again["state"], "0/16B3748");
}

#[test]
fn a_serialization_failure_is_retried_and_its_cursor_is_not_kept() {
    let (mut p, _) = reader();
    let r = p.enqueue(p.resync(&["order"]));
    p.deliver();
    p.ok(vec![
        row(&r, 1),
        json!({"type": "state", "command_id": r, "kind": "order", "cursor": "too-early"}),
        retry(&r, "40001", 2),
    ]);
    assert_eq!(p.status(&r), Status::Pending);
    assert!(p.deliver().is_empty(), "it waits the two seconds asked");
    p.advance(2_000);
    let again = p.deliver();
    assert_eq!(
        (id(&again[0]), again[0]["attempt"].as_u64()),
        (r.clone(), Some(2))
    );
    p.ok(vec![
        row(&r, 2),
        done(&r, "order"),
        complete(&r, "succeeded"),
    ]);
    assert_eq!(
        p.ids("order").len(),
        2,
        "the scan kept what the failed attempt saw"
    );
    assert_eq!(p.hub.cursor("orders-pg", "order"), None);
}

#[test]
fn retries_stop_after_the_last_attempt() {
    let (mut p, _) = reader();
    let r = p.enqueue(p.resync(&["order"]));
    for _ in 0..MAX_ATTEMPTS {
        assert_eq!(id(&p.deliver()[0]), r);
        p.ok(vec![retry(&r, "40001", 1)]);
        p.advance(1_000);
    }
    assert_eq!(p.status(&r), Status::Failed);
}

#[test]
fn a_query_past_its_deadline_times_out_and_is_cancelled() {
    let (mut p, _) = reader();
    let f = p.enqueue(p.refresh("order", &["pg:order/1"]));
    p.deliver();
    p.ok(vec![ack(&f)]);
    p.advance(61_000);
    assert_eq!(p.status(&f), Status::TimedOut);
    let cancel = p.deliver();
    assert_eq!(
        (cancel[0]["command"].as_str(), cancel[0]["target"].as_str()),
        (Some("cancel"), Some(f.as_str()))
    );
    // pg_cancel_backend ended the query; the reader says so.
    p.ok(vec![json!({"type": "complete", "command_id": f, "status": "cancelled",
                     "errors": [{"code": "deadline_exceeded", "message": "canceling statement due to user request"}]})]);
    assert_eq!(p.status(&f), Status::TimedOut);
}
