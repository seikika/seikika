//! An MCP bridge: `resources/list` pages become one resync, a `resources/read` that answers
//! -32002 (resource not found) becomes `not_found`, `structuredContent` becomes record data, and
//! `notifications/resources/updated` becomes an opened refresh.

use crate::harness::*;
use seikika_connect_core::hub::Status;
use serde_json::json;

fn bridge() -> Portal {
    let mut p = Portal::new("docs-mcp", &["doc"]);
    let caps = json!({"resync": ["doc"], "refresh": {"doc": ["external_ids"]}});
    let welcome = p.ok(vec![register("docs-mcp", "mcp-1", caps)]).unwrap();
    for f in ["open", "progress"] {
        assert!(
            welcome["features"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x == f)
        );
    }
    p
}

#[test]
fn listed_pages_are_one_resync_with_progress_and_misses_are_not_found() {
    let mut p = bridge();
    // A resource the server no longer lists, from before the bridge's first full read.
    p.ok(vec![
        json!({"type": "record", "kind": "doc", "externalId": "mcp:doc/old", "data": {}}),
    ]);
    let r = p.enqueue(p.resync(&["doc"]));
    assert_eq!(id(&p.deliver()[0]), r);
    p.ok(vec![ack(&r)]);
    for page in 0..3 {
        // One `resources/list` page (nextCursor set until the last), each resource read for its
        // structuredContent.
        let mut batch: Vec<_> = (0..2)
            .map(|i| {
                let n = page * 2 + i;
                record(
                    &r,
                    "doc",
                    &format!("mcp:doc/{n}"),
                    json!({"title": format!("Doc {n}")}),
                )
            })
            .collect();
        batch.push(json!({"type": "progress", "command_id": r, "done": page + 1, "total": 3, "unit": "pages"}));
        p.ok(batch);
        assert_eq!(
            p.hub.command(&r).unwrap().progress.as_ref().unwrap()["done"],
            page + 1
        );
    }
    p.ok(vec![done(&r, "doc"), complete(&r, "succeeded")]);
    assert_eq!(p.status(&r), Status::Succeeded);
    assert_eq!(p.ids("doc").len(), 6, "the unlisted resource is gone");

    let f = p.enqueue(p.refresh("doc", &["mcp:doc/1", "mcp:doc/gone"]));
    p.deliver();
    p.ok(vec![
        ack(&f),
        record(&f, "doc", "mcp:doc/1", json!({"title": "Doc 1, edited"})),
        // resources/read answered {"code": -32002, "message": "Resource not found"}.
        json!({"type": "not_found", "command_id": f, "kind": "doc", "externalId": "mcp:doc/gone"}),
        complete(&f, "succeeded"),
    ]);
    assert_eq!(p.status(&f), Status::Succeeded);
    assert_eq!(
        p.store[&("doc".into(), "mcp:doc/1".into())]["title"],
        "Doc 1, edited"
    );
}

#[test]
fn a_subscription_update_is_an_opened_refresh_that_needs_no_slot() {
    let mut p = bridge();
    // A long resync holds the only slot (max_concurrency 1).
    let r = p.enqueue(p.resync(&["doc"]));
    p.deliver();
    p.ok(vec![ack(&r)]);
    let open = json!({"type": "open", "command_id": "cmd_sub3a", "command": "refresh",
                      "kind": "doc", "external_ids": ["mcp:doc/3"], "reason": "resources/updated"});
    p.ok(vec![
        open,
        record("cmd_sub3a", "doc", "mcp:doc/3", json!({"title": "Pushed"})),
        complete("cmd_sub3a", "succeeded"),
    ]);
    assert_eq!(p.status("cmd_sub3a"), Status::Succeeded);
    assert_eq!(p.status(&r), Status::Acked, "the resync is untouched");

    // An update whose read is still running when the bridge goes away fails, and is not
    // delivered to the next session: the bridge opens it again.
    p.hub.begin_session("docs-mcp");
    p.ok(vec![
        json!({"type": "open", "command_id": "cmd_sub4a", "command": "refresh",
                     "kind": "doc", "external_ids": ["mcp:doc/4"]}),
    ]);
    p.hub.disconnect("docs-mcp", p.now);
    let c = p.hub.command("cmd_sub4a").unwrap();
    assert_eq!(
        (c.status.clone(), c.errors[0]["code"].as_str()),
        (Status::Failed, Some("disconnected"))
    );
}

#[test]
fn an_open_the_capabilities_do_not_cover_stores_nothing() {
    let mut p = bridge();
    let refused = p.send(vec![
        json!({"type": "open", "command_id": "cmd_subx", "command": "refresh", "kind": "doc",
               "selector": {"uri": "file:///x"}}),
        record("cmd_subx", "doc", "mcp:doc/x", json!({})),
    ]);
    assert!(refused.unwrap_err().contains("selector"));
    assert!(p.ids("doc").is_empty());
    let numeric = p.send(vec![
        json!({"type": "open", "command_id": "cmd_1234", "command": "refresh",
                                     "kind": "doc", "external_ids": ["mcp:doc/x"]}),
    ]);
    assert!(
        numeric.is_err(),
        "a connector's id needs a letter, so it never takes a portal's"
    );
}
