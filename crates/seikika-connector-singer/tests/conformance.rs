//! L3 (docs/design/connector-adapters.md §4): the built adapter passes the connector conformance
//! kit as a scan-only connector, with a replay tap that prints a committed transcript.

#![cfg(unix)]

mod common;

use common::{Adapter, BIN, complete, fixture, of_type};
use serde_json::{Value, json};
use std::time::Duration;

fn replay_config() -> Value {
    json!({
        "name": "shop",
        "source": {
            "command": ["sh", fixture("taps/replay.sh"), fixture("taps/shop.ndjson"), fixture("taps/shop-catalog.json")],
            "version": "replay"
        },
        "sourceConfig": {"api_url": "https://shop.invalid"},
        "streams": {"orders": {"kind": "order"}, "customers": {"kind": "customer"}}
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn the_adapter_passes_the_conformance_kit() {
    let envs = vec![(
        "SEIKIKA_CONNECTOR_CONFIG".to_owned(),
        replay_config().to_string(),
    )];
    let records = vec!["order".to_owned(), "customer".to_owned()];
    let results = seikika_connect::conformance::run(BIN, &[], &envs, &records).await;
    for r in &results {
        println!(
            "{} {}: {}",
            if r.passed { "pass" } else { "FAIL" },
            r.name,
            r.detail
        );
    }
    assert!(results.len() > 5, "{results:#?}");
    let failed: Vec<_> = results.iter().filter(|r| !r.passed).collect();
    assert!(failed.is_empty(), "failed checks: {failed:#?}");
}

/// Registration comes from `--discover`: `resync` for each mapped kind, `since` only where the
/// catalog lists a replication key and does not force FULL_TABLE, and no `external_ids` or
/// `actions`.
#[tokio::test]
async fn it_registers_what_the_catalog_allows() {
    let (a, register) = Adapter::start(&replay_config(), None).await;
    assert_eq!(register["connector"], "shop");
    assert_eq!(
        register["capabilities"],
        json!({"resync": ["customer", "order"], "max_concurrency": 1,
               "refresh": {"order": ["since"]}})
    );
    let (_, stderr) = a.close().await;
    assert!(
        stderr.contains("`customers` is forced to FULL_TABLE"),
        "{stderr}"
    );
}

/// A resync of one kind reads only its stream, closes its snapshot, and keeps its stream's
/// bookmark as the kind's cursor and in the connector-wide state.
#[tokio::test]
async fn a_resync_closes_its_snapshot_and_keeps_its_cursor() {
    let (mut a, _) = Adapter::start(&replay_config(), None).await;
    a.command("cmd_r1", json!({"command": "resync", "kinds": ["order"]}))
        .await;
    let msgs = a.until_complete("cmd_r1", Duration::from_secs(30)).await;
    let ids: Vec<&str> = of_type(&msgs, "record")
        .iter()
        .map(|m| m["externalId"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["shop:orders/1", "shop:orders/2"]);
    assert_eq!(
        of_type(&msgs, "record")[0]["observed_at"],
        "2026-12-05T10:00:00Z"
    );
    assert_eq!(of_type(&msgs, "snapshot_complete").len(), 1);
    let states = of_type(&msgs, "state");
    assert_eq!(states.len(), 2, "{msgs:#?}");
    assert_eq!(states[0]["kind"], "order");
    assert_eq!(states[0]["command_id"], "cmd_r1");
    assert_eq!(
        states[1]["cursor"],
        r#"{"bookmarks":{"orders":{"version":1764930000000}}}"#
    );
    assert_eq!(complete(&msgs)["status"], "succeeded");
    a.close().await;
}

/// Without `--discover`, a catalog file from config is used, and an `external_ids` refresh is
/// refused because the adapter never declares it.
#[tokio::test]
async fn a_catalog_file_replaces_discovery_and_id_refresh_is_refused() {
    let mut config = replay_config();
    config["source"]["catalog"] = json!(fixture("taps/shop-catalog.json"));
    config["source"]["command"] = json!([
        "sh",
        fixture("taps/replay.sh"),
        fixture("taps/shop.ndjson"),
        "/nonexistent"
    ]);
    let (mut a, register) = Adapter::start(&config, None).await;
    assert!(register["capabilities"]["resync"].is_array());
    a.command(
        "cmd_ids",
        json!({"command": "refresh", "kind": "order", "external_ids": ["shop:orders/1"]}),
    )
    .await;
    let msgs = a.until_complete("cmd_ids", Duration::from_secs(30)).await;
    assert_eq!(complete(&msgs)["status"], "failed");
    assert!(of_type(&msgs, "record").is_empty());
    a.close().await;
}
