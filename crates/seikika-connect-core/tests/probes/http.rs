//! A remote connector over HTTP with `batch_sequence`: lost responses, reordered batches, a
//! rejected batch, a connector restart and a portal restart.

use crate::harness::*;
use seikika_connect_core::hub::{Batch, HubCore, Status};
use serde_json::{Value, json};

/// What `POST /v1/ingest` answers for batch `seq` of `instance`.
fn post(p: &mut Portal, instance: &str, seq: u64, batch: Vec<Value>) -> u16 {
    let connector = p.connector.clone();
    match p.hub.batch(&connector, instance, seq) {
        Batch::Duplicate => 200,
        Batch::Gap { .. } => 409,
        Batch::Busy => 503,
        Batch::Apply => {
            let status = if p.send(batch).is_ok() { 202 } else { 422 };
            p.hub.commit_batch(&connector, instance, seq);
            status
        }
    }
}

fn caps() -> Value {
    json!({"resync": ["ticket"], "refresh": {"ticket": ["external_ids"]}})
}

fn tickets() -> Portal {
    let mut p = Portal::new("tickets", &["ticket"]);
    assert_eq!(
        post(&mut p, "t-a", 1, vec![register("tickets", "t-a", caps())]),
        202
    );
    p
}

fn ticket(ext: &str, title: &str) -> Value {
    json!({"type": "record", "kind": "ticket", "externalId": ext, "data": {"title": title}})
}

#[test]
fn a_batch_resent_after_a_lost_response_applies_once() {
    let mut p = tickets();
    let batch = vec![ticket("t:1", "one")];
    assert_eq!(post(&mut p, "t-a", 2, batch.clone()), 202);
    let version = p.version;
    assert_eq!(
        post(&mut p, "t-a", 2, batch),
        200,
        "the resend is a duplicate"
    );
    assert_eq!(p.version, version, "no second input version");
}

#[test]
fn batches_apply_in_their_order_whatever_order_they_arrive_in() {
    let mut p = tickets();
    let create = vec![ticket("t:1", "one")];
    let remove = vec![json!({"type": "delete", "kind": "ticket", "externalId": "t:1"})];
    assert_eq!(
        post(&mut p, "t-a", 3, remove.clone()),
        409,
        "batch 2 is missing"
    );
    assert!(p.ids("ticket").is_empty());
    assert_eq!(post(&mut p, "t-a", 2, create), 202);
    assert_eq!(post(&mut p, "t-a", 3, remove), 202);
    assert!(
        p.ids("ticket").is_empty(),
        "the delete came last, as it was sent"
    );
}

#[test]
fn a_rejected_batch_uses_its_number() {
    let mut p = tickets();
    let bad = vec![json!({"type": "record", "kind": "ticket", "external_id": "t:1", "data": {}})];
    assert_eq!(post(&mut p, "t-a", 2, bad.clone()), 422);
    assert_eq!(
        post(&mut p, "t-a", 2, bad),
        200,
        "resending it changes nothing"
    );
    assert_eq!(post(&mut p, "t-a", 3, vec![ticket("t:1", "fixed")]), 202);
}

#[test]
fn a_restarted_connector_numbers_from_one_and_gets_its_work_again() {
    let mut p = tickets();
    let r = p.enqueue(p.resync(&["ticket"]));
    p.deliver();
    assert_eq!(post(&mut p, "t-a", 2, vec![ack(&r)]), 202);
    // The process dies; a new instance registers.
    assert_eq!(
        post(&mut p, "t-b", 1, vec![register("tickets", "t-b", caps())]),
        202
    );
    let again = p.deliver();
    assert_eq!(
        (id(&again[0]), again[0]["attempt"].as_u64()),
        (r.clone(), Some(2))
    );
    assert_eq!(
        post(
            &mut p,
            "t-b",
            2,
            vec![ack(&r), done(&r, "ticket"), complete(&r, "succeeded")]
        ),
        202
    );
    assert_eq!(p.status(&r), Status::Succeeded);
}

#[test]
fn after_a_portal_restart_the_next_batch_applies() {
    let mut p = tickets();
    assert_eq!(post(&mut p, "t-a", 2, vec![ticket("t:1", "one")]), 202);
    p.hub = HubCore::new();
    assert_eq!(post(&mut p, "t-a", 7, vec![ticket("t:2", "two")]), 202);
    assert_eq!(post(&mut p, "t-a", 7, vec![ticket("t:2", "two")]), 200);
}

#[test]
fn a_restarted_connectors_first_batches_apply_in_order_too() {
    let mut p = tickets();
    // The new instance's batch 2 overtakes its registration, batch 1.
    let records = vec![ticket("t:9", "nine")];
    assert_eq!(post(&mut p, "t-b", 2, records.clone()), 409);
    assert_eq!(
        post(&mut p, "t-b", 1, vec![register("tickets", "t-b", caps())]),
        202
    );
    assert_eq!(post(&mut p, "t-b", 2, records), 202);
    assert_eq!(p.ids("ticket"), vec!["t:9"]);
}
