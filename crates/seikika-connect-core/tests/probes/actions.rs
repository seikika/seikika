//! A deploy tool that also reads what it deploys (decision D01M93WWPNRQ4ZACJ7HX61CPY54): it
//! syncs `deployment` records, previews a deploy with a plan (as `terraform plan` saves one),
//! runs it once, hands the long part to its own queue and names the record that tracks it (as
//! GitHub's `workflow_dispatch` answers with a run id), and stops it on `cancel`.

use crate::harness::*;
use seikika_connect_core::hub::{Request, Status};
use serde_json::{Value, json};

fn deployer() -> Portal {
    let mut p = Portal::new("deployer", &["deployment"]);
    let caps = json!({"resync": ["deployment"], "refresh": {"deployment": ["external_ids"]},
        "actions": {"deploy": {"preview": true, "cancel": true}}});
    let welcome = p.ok(vec![register("deployer", "dep-1", caps)]).unwrap();
    assert!(
        welcome["features"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "actions")
    );
    p
}

fn body(run_id: Option<&str>) -> Value {
    let mut b = json!({"action": "deploy", "action_version": "sha256:1",
        "entity": {"id": "service:api"}, "inputs": {"version": "1.4.0"},
        "identity": {"mode": "user", "principal": "user:ana"}});
    if let Some(r) = run_id {
        b["run_id"] = json!(r);
        b["confirmed_effects"] = json!([{"resource": "deployment:api", "operation": "update"}]);
        b["plan"] = json!({"from": "1.3.2", "to": "1.4.0"});
    }
    b
}

#[test]
fn a_preview_carries_a_plan_and_effects_and_reports_no_records() {
    let mut p = deployer();
    let id = p.enqueue(Request::action("deployer", "preview", body(None), 60_000));
    let cmd = p.deliver().remove(0);
    assert_eq!(cmd["command"], "preview");
    assert_eq!(cmd["inputs"]["version"], "1.4.0");
    assert!(cmd.get("credentials").is_none() && cmd["identity"].get("credentials").is_none());
    p.ok(vec![
        ack(&id),
        json!({"type": "complete", "command_id": id, "status": "succeeded",
            "effects": [{"resource": "deployment:api", "operation": "update",
                "before": {"version": "1.3.2"}, "after": {"version": "1.4.0"}}],
            "plan": {"from": "1.3.2", "to": "1.4.0"}}),
    ]);
    let c = p.hub.command(&id).unwrap();
    assert_eq!(c.status, Status::Succeeded);
    assert_eq!(c.result.as_ref().unwrap()["plan"]["to"], "1.4.0");

    // A record in reply to a preview is held back: a preview does not read.
    let id = p.enqueue(Request::action("deployer", "preview", body(None), 60_000));
    p.deliver();
    p.ok(vec![ack(&id)]);
    let r = record(
        &id,
        "deployment",
        "deployment:api",
        json!({"version": "1.4.0"}),
    );
    assert!(!p.hub.accepts_session_response("deployer", &r));
    // Over HTTP, where no session ends, the record is held back and reported on the preview.
    let kept = p.hub.hold_back_preview_results("deployer", vec![r]);
    assert!(kept.is_empty());
    p.ok(vec![complete(&id, "succeeded")]);
    let c = p.hub.command(&id).unwrap();
    assert_eq!(c.status, Status::Partial);
    assert!(c.records.is_empty());
    assert!(
        c.errors[0]["message"]
            .as_str()
            .unwrap()
            .contains("a preview reports no records")
    );
}

#[test]
fn a_run_is_delivered_once_and_carries_on_in_a_tracked_record() {
    let mut p = deployer();
    // A supervised stdio session, which checks every reply against what it was sent.
    p.hub.begin_session("deployer");
    let id = p.enqueue(Request::action(
        "deployer",
        "run",
        body(Some("run_7")),
        600_000,
    ));
    let cmd = p.deliver().remove(0);
    assert_eq!(
        (cmd["run_id"].as_str(), cmd["plan"]["from"].as_str()),
        (Some("run_7"), Some("1.3.2"))
    );
    // The tool queues the deploy and says where it carries on.
    p.ok(vec![
        json!({"type": "ack", "command_id": id,
            "external": {"id": "dep_88", "url": "https://deploy.example/runs/88"}}),
        record(
            &id,
            "deployment",
            "deployment:88",
            json!({"state": "running"}),
        ),
        json!({"type": "complete", "command_id": id, "status": "succeeded",
            "tracks": {"kind": "deployment", "externalId": "deployment:88"},
            "outputs": {"queued": true}}),
    ]);
    let c = p.hub.command(&id).unwrap();
    assert_eq!(c.status, Status::Succeeded);
    assert_eq!(c.external.as_ref().unwrap()["id"], "dep_88");
    assert_eq!(c.records.len(), 1);
    assert_eq!(
        p.store[&("deployment".into(), "deployment:88".into())]["state"],
        "running"
    );

    // Seikika follows the tracked record with ordinary refreshes, at verification priority.
    let mut r = p.refresh("deployment", &["deployment:88"]);
    r.priority = "verification";
    r.keep_records = true;
    let f = p.enqueue(r);
    p.deliver();
    p.ok(vec![
        ack(&f),
        record(
            &f,
            "deployment",
            "deployment:88",
            json!({"state": "succeeded", "outputs": {"url": "https://api"}}),
        ),
        complete(&f, "succeeded"),
    ]);
    assert_eq!(
        p.hub.command(&f).unwrap().records[0]["data"]["state"],
        "succeeded"
    );

    // While it carries on, a cancel for the finished run still goes to the tool.
    assert!(p.hub.cancel(&id, "stop the deploy", p.now));
    let out = p.deliver();
    assert!(
        out.iter()
            .any(|m| m["command"] == "cancel" && m["target"] == id.as_str()),
        "{out:?}"
    );
    // The cancel's own reply is in scope, though no lease covers it; a record under it is not.
    let cancel = format!("{id}x");
    assert!(p.hub.accepts_session_response("deployer", &ack(&cancel)));
    assert!(
        p.hub
            .accepts_session_response("deployer", &complete(&cancel, "succeeded"))
    );
    let stray = record(&cancel, "deployment", "deployment:88", json!({}));
    assert!(!p.hub.accepts_session_response("deployer", &stray));
}

#[test]
fn a_tracked_run_the_hub_forgot_can_still_be_cancelled() {
    // After a restart the hub holds no command for the run, but the connector still runs it.
    let mut p = deployer();
    p.hub.begin_session("deployer");
    assert!(
        p.hub
            .cancel_unknown("deployer", "cmd_0000000700042", "cancel run run_7")
    );
    let out = p.deliver();
    assert!(
        out.iter()
            .any(|m| m["command"] == "cancel" && m["target"] == "cmd_0000000700042"),
        "{out:?}"
    );
    assert!(
        p.hub
            .accepts_session_response("deployer", &ack("cmd_0000000700042x"))
    );
    assert!(!p.hub.cancel_unknown("nobody", "cmd_1", "no such connector"));
}

#[test]
fn a_lost_session_fails_a_run_rather_than_deliver_it_twice() {
    let mut p = deployer();
    let id = p.enqueue(Request::action(
        "deployer",
        "run",
        body(Some("run_8")),
        600_000,
    ));
    p.deliver();
    p.ok(vec![ack(&id)]);
    p.hub.disconnect("deployer", p.now);
    let c = p.hub.command(&id).unwrap();
    assert_eq!(c.status, Status::Failed);
    assert!(
        c.errors[0]["message"]
            .as_str()
            .unwrap()
            .contains("delivered once")
    );
    assert!(p.deliver().is_empty());
}
