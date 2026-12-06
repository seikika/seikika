//! A Singer adapter. A tap's `RECORD` becomes a record, `ACTIVATE_VERSION` a snapshot marker,
//! `STATE` a cursor; `key_properties` make the external id. A target, fed by a pipe, opens the
//! work itself.

use crate::harness::*;
use seikika_connect_core::hub::Status;
use serde_json::{Value, json};

fn tap() -> Portal {
    let mut p = Portal::new("tap-shop", &["order-line"]);
    p.ok(vec![register(
        "tap-shop",
        "tap-1",
        json!({"resync": ["order-line"]}),
    )]);
    p
}

/// The external id from `key_properties: ["order_id", "line"]`.
fn line(cmd: &str, order: u64, n: u64) -> Value {
    record(
        cmd,
        "order-line",
        &format!("shop:order-line/{order}-{n}"),
        json!({"order_id": order, "line": n}),
    )
}

/// A full-table sync: RECORDs then ACTIVATE_VERSION.
fn full(p: &mut Portal, lines: &[(u64, u64)]) -> String {
    let r = p.enqueue(p.resync(&["order-line"]));
    p.deliver();
    let mut batch: Vec<Value> = lines.iter().map(|&(o, n)| line(&r, o, n)).collect();
    batch.push(done(&r, "order-line"));
    batch.push(complete(&r, "succeeded"));
    p.ok(batch);
    r
}

#[test]
fn activate_version_ends_a_full_table_sync_and_removes_what_it_left_out() {
    let mut p = tap();
    full(&mut p, &[(42, 1), (42, 2), (43, 1)]);
    assert_eq!(p.ids("order-line").len(), 3, "composite keys stay distinct");
    full(&mut p, &[(42, 1), (43, 1)]);
    assert_eq!(
        p.ids("order-line"),
        vec!["shop:order-line/42-1", "shop:order-line/43-1"]
    );
}

#[test]
fn an_incremental_sync_without_activate_version_deletes_nothing() {
    let mut p = tap();
    full(&mut p, &[(42, 1), (42, 2)]);
    let r = p.enqueue(p.resync(&["order-line"]));
    p.deliver();
    p.ok(vec![line(&r, 44, 1), complete(&r, "succeeded")]);
    assert_eq!(p.ids("order-line").len(), 3);
    let c = p.hub.command(&r).unwrap();
    assert_eq!(
        c.errors[0]["code"], "incomplete_snapshot",
        "the missing marker is reported"
    );
}

#[test]
fn state_before_a_cancel_is_not_kept() {
    let mut p = tap();
    let r = p.enqueue(p.resync(&["order-line"]));
    p.deliver();
    p.ok(vec![
        line(&r, 42, 1),
        json!({"type": "state", "command_id": r, "kind": "order-line",
               "cursor": "{\"bookmarks\":{\"order_lines\":{\"updated_at\":\"2026-12-05\"}}}"}),
        json!({"type": "complete", "command_id": r, "status": "cancelled"}),
    ]);
    assert_eq!(p.hub.cursor("tap-shop", "order-line"), None);
}

#[test]
fn a_target_opens_the_sync_it_is_fed() {
    let mut p = tap();
    p.ok(vec![
        json!({"type": "open", "command_id": "cmd_pipea", "command": "resync", "kinds": ["order-line"],
               "reason": "tap-shop | target-seikika"}),
        line("cmd_pipea", 50, 1),
        done("cmd_pipea", "order-line"),
        complete("cmd_pipea", "succeeded"),
    ]);
    assert_eq!(p.status("cmd_pipea"), Status::Succeeded);
    assert_eq!(p.ids("order-line"), vec!["shop:order-line/50-1"]);
}
