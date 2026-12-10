//! L7 (docs/design/connector-adapters.md §4): no guarantee breaks under a misbehaving tap. Each
//! test runs the built adapter with `fixtures/taps/fault-tap.sh` in one fault mode.
//!
//! The invariants checked: no snapshot and no cursor from a run that failed or that the adapter
//! signalled, even when the tap writes state on SIGTERM and exits 0; no tap process outlives its
//! command by more than the grace period; and no configured secret appears in the adapter's
//! stdout or stderr.

#![cfg(unix)]

mod common;

use common::{Adapter, complete, fault_config, of_type, wait_for};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(30);

/// Neither a snapshot marker nor any cursor.
fn closes_nothing(msgs: &[Value]) {
    assert!(of_type(msgs, "snapshot_complete").is_empty(), "{msgs:#?}");
    assert!(of_type(msgs, "state").is_empty(), "{msgs:#?}");
}

async fn resync(mode: &str) -> (Vec<Value>, String) {
    let marks = tempfile::tempdir().unwrap();
    let (mut a, _) = Adapter::start(&fault_config(mode, marks.path(), json!({})), None).await;
    a.command("cmd_r", json!({"command": "resync", "kinds": ["order"]}))
        .await;
    let msgs = a.until_complete("cmd_r", WAIT).await;
    let (_, stderr) = a.close().await;
    (msgs, stderr)
}

#[tokio::test]
async fn a_clean_run_closes_the_snapshot_and_keeps_the_cursor() {
    let (msgs, _) = resync("clean").await;
    assert_eq!(complete(&msgs)["status"], "succeeded");
    assert_eq!(of_type(&msgs, "snapshot_complete").len(), 1);
    assert_eq!(of_type(&msgs, "state").len(), 2);
}

#[tokio::test]
async fn a_tap_that_exits_non_zero_mid_stream_fails_and_keeps_nothing() {
    let (msgs, _) = resync("exit-mid-stream").await;
    let done = complete(&msgs);
    assert_eq!(done["status"], "failed");
    assert!(
        done["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("status 3")
    );
    assert_eq!(of_type(&msgs, "record").len(), 1, "records read are kept");
    closes_nothing(&msgs);
}

#[tokio::test]
async fn a_tap_killed_by_a_signal_fails_and_keeps_nothing() {
    let (msgs, _) = resync("killed").await;
    assert_eq!(complete(&msgs)["status"], "failed");
    assert!(
        complete(&msgs)["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("killed by a signal")
    );
    closes_nothing(&msgs);
}

#[tokio::test]
async fn a_malformed_line_keeps_no_cursor_and_closes_no_snapshot() {
    let (msgs, _) = resync("malformed").await;
    let done = complete(&msgs);
    assert_eq!(done["status"], "partial");
    assert_eq!(done["errors"][0]["code"], "invalid_message");
    closes_nothing(&msgs);
}

/// What Singer SDK taps do: on SIGTERM, write STATE and exit 0. The run was signalled, so it ends
/// `cancelled` and keeps neither the state nor a snapshot.
#[tokio::test]
async fn a_cancelled_tap_that_writes_state_and_exits_0_keeps_nothing() {
    let marks = tempfile::tempdir().unwrap();
    let config = fault_config("term-state", marks.path(), json!({}));
    let (mut a, _) = Adapter::start(&config, None).await;
    a.command("cmd_r", json!({"command": "resync", "kinds": ["order"]}))
        .await;
    assert!(
        wait_for(&marks.path().join("ready"), WAIT).await,
        "the tap started"
    );
    a.send(
        &json!({"type": "command", "command_id": "cmd_x", "command": "cancel", "target": "cmd_r"}),
    )
    .await;
    let msgs = a.until_complete("cmd_r", WAIT).await;
    assert_eq!(complete(&msgs)["status"], "cancelled");
    closes_nothing(&msgs);
    assert!(
        wait_for(&marks.path().join("terminated"), Duration::from_secs(3)).await,
        "the tap got SIGTERM and ran its handler"
    );
    // The adapter keeps serving, and the next command is unaffected.
    a.command(
        "cmd_after",
        json!({"command": "refresh", "kind": "order", "external_ids": ["x:y"]}),
    )
    .await;
    let after = a.until_complete("cmd_after", WAIT).await;
    assert_eq!(complete(&after)["status"], "failed");
    let (stdout, _) = a.close().await;
    assert!(
        !stdout.contains("\"pos\":99"),
        "the state written on SIGTERM never leaves the adapter"
    );
}

/// The same at the command's deadline.
#[tokio::test]
async fn a_tap_past_its_deadline_is_terminated_and_keeps_nothing() {
    let marks = tempfile::tempdir().unwrap();
    let config = fault_config("term-state", marks.path(), json!({}));
    let (mut a, _) = Adapter::start(&config, None).await;
    let soon = seikika_connect_core::time::rfc3339(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            + 2,
    );
    a.command(
        "cmd_d",
        json!({"command": "resync", "kinds": ["order"], "deadline": soon}),
    )
    .await;
    let msgs = a.until_complete("cmd_d", WAIT).await;
    let done = complete(&msgs);
    assert_eq!(done["status"], "cancelled");
    assert_eq!(done["errors"][0]["code"], "deadline_exceeded");
    closes_nothing(&msgs);
    assert!(wait_for(&marks.path().join("terminated"), Duration::from_secs(3)).await);
    a.close().await;
}

fn alive(pid: &str) -> bool {
    let process = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", pid])
        .output()
        .expect("ps reports whether the tap is still running");
    // A container's init may leave an exited child as a zombie. It cannot run again.
    let state = String::from_utf8_lossy(&process.stdout);
    process.status.success() && !state.trim().is_empty() && !state.trim().starts_with('Z')
}

/// A tap that ignores SIGTERM gets SIGKILL after the grace period: no tap outlives its command
/// by more than five seconds (L7 invariant 3).
#[tokio::test]
async fn a_tap_that_ignores_sigterm_is_killed_after_the_grace_period() {
    let marks = tempfile::tempdir().unwrap();
    let config = fault_config("ignore-term", marks.path(), json!({}));
    let (mut a, _) = Adapter::start(&config, None).await;
    a.command("cmd_r", json!({"command": "resync", "kinds": ["order"]}))
        .await;
    assert!(wait_for(&marks.path().join("ready"), WAIT).await);
    let pid = std::fs::read_to_string(marks.path().join("pid")).unwrap();
    let pid = pid.trim().to_owned();
    assert!(alive(&pid));
    a.send(
        &json!({"type": "command", "command_id": "cmd_x", "command": "cancel", "target": "cmd_r"}),
    )
    .await;
    let msgs = a.until_complete("cmd_r", WAIT).await;
    let cancelled = Instant::now();
    assert_eq!(complete(&msgs)["status"], "cancelled");
    closes_nothing(&msgs);
    while alive(&pid) && cancelled.elapsed() < Duration::from_secs(10) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let lived = cancelled.elapsed();
    assert!(!alive(&pid), "the tap still runs after {lived:?}");
    assert!(
        lived >= Duration::from_secs(4),
        "it had the grace period: {lived:?}"
    );
    assert!(
        lived <= Duration::from_secs(7),
        "killed soon after the grace period: {lived:?}"
    );
    a.close().await;
}

/// A tap that closes stdout and keeps running is still terminated as a group when its command
/// is cancelled while the adapter waits for it to exit: the child it started does not survive.
#[tokio::test]
async fn a_tap_that_closes_stdout_early_is_terminated_with_its_group() {
    let marks = tempfile::tempdir().unwrap();
    let config = fault_config("close-stdout", marks.path(), json!({}));
    let (mut a, _) = Adapter::start(&config, None).await;
    a.command("cmd_r", json!({"command": "resync", "kinds": ["order"]}))
        .await;
    assert!(wait_for(&marks.path().join("ready"), WAIT).await);
    let child = std::fs::read_to_string(marks.path().join("child")).unwrap();
    let child = child.trim().to_owned();
    assert!(alive(&child));
    a.send(
        &json!({"type": "command", "command_id": "cmd_x", "command": "cancel", "target": "cmd_r"}),
    )
    .await;
    let msgs = a.until_complete("cmd_r", WAIT).await;
    let cancelled = Instant::now();
    assert_eq!(complete(&msgs)["status"], "cancelled");
    closes_nothing(&msgs);
    while alive(&child) && cancelled.elapsed() < Duration::from_secs(10) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(!alive(&child), "the tap's child still runs");
    a.close().await;
}

/// `since` gives the tap the kept bookmarks with the kind's cursor in place, selects only its
/// stream for INCREMENTAL reads, never puts a credential on argv, and keeps the new bookmark.
#[tokio::test]
async fn a_since_refresh_hands_the_tap_merged_state_and_keeps_its_cursor() {
    let marks = tempfile::tempdir().unwrap();
    let config = fault_config("since", marks.path(), json!({"token": "argv-canary-9b1d"}));
    let kept =
        r#"{"bookmarks":{"orders":{"replication_key_value":"2026-01-01"},"customers":{"x":1}}}"#;
    let (mut a, register) = Adapter::start(&config, Some(kept)).await;
    assert_eq!(
        register["capabilities"]["refresh"],
        json!({"order": ["since"]})
    );
    a.command(
        "cmd_s",
        json!({"command": "refresh", "kind": "order",
               "since": r#"{"replication_key_value":"2026-12-01"}"#}),
    )
    .await;
    let msgs = a.until_complete("cmd_s", WAIT).await;
    assert_eq!(complete(&msgs)["status"], "succeeded");
    let given: Value =
        serde_json::from_str(&std::fs::read_to_string(marks.path().join("state.json")).unwrap())
            .unwrap();
    assert_eq!(
        given,
        json!({"bookmarks": {"orders": {"replication_key_value": "2026-12-01"}, "customers": {"x": 1}}})
    );
    let catalog: Value =
        serde_json::from_str(&std::fs::read_to_string(marks.path().join("catalog.json")).unwrap())
            .unwrap();
    let meta = &catalog["streams"][0]["metadata"][0]["metadata"];
    assert_eq!(meta["selected"], true);
    assert_eq!(meta["replication-method"], "INCREMENTAL");
    assert_eq!(meta["replication-key"], "updated_at");
    let argv = std::fs::read_to_string(marks.path().join("argv")).unwrap();
    assert!(!argv.contains("argv-canary"), "argv: {argv}");
    assert!(argv.contains("--state"), "argv: {argv}");
    assert!(
        of_type(&msgs, "snapshot_complete").is_empty(),
        "an incremental read closes no snapshot"
    );
    let states = of_type(&msgs, "state");
    assert_eq!(states[0]["kind"], "order");
    assert_eq!(
        states[0]["cursor"],
        r#"{"replication_key_value":"2026-12-06"}"#
    );
    assert_eq!(
        states[1]["cursor"],
        r#"{"bookmarks":{"customers":{"x":1},"orders":{"replication_key_value":"2026-12-06"}}}"#
    );
    a.close().await;
}

/// L7 invariant 4, the canary probe for Singer: a unique value in `sourceConfig`, and another
/// the tap writes into a rewritten config file, appear nowhere in the adapter's stdout or stderr.
/// The tap echoes the first to stderr, into an unmapped stream's record, into a quarantined
/// record, as a message type and inside a malformed line; then it rotates its credential by
/// rewriting its config, which the adapter refuses.
#[tokio::test]
async fn configured_secrets_never_leave_the_adapter() {
    const CANARY: &str = "canary-sourceconfig-5f0c2e";
    const ROTATED: &str = "canary-rotated-a91d7b";
    let marks = tempfile::tempdir().unwrap();
    std::fs::write(marks.path().join("rotated"), ROTATED).unwrap();
    let config = fault_config("canary", marks.path(), json!({"token": CANARY}));
    let (mut a, _) = Adapter::start(&config, None).await;
    a.command("cmd_c", json!({"command": "resync", "kinds": ["order"]}))
        .await;
    let msgs = a.until_complete("cmd_c", WAIT).await;
    let done = complete(&msgs);
    assert_eq!(done["status"], "failed", "{done}");
    let codes: Vec<&str> = done["errors"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["code"].as_str())
        .collect();
    assert!(
        codes.contains(&"invalid_message") && codes.contains(&"unsupported_message"),
        "{codes:?}"
    );
    assert!(done.to_string().contains("rewrote its config"), "{done}");
    closes_nothing(&msgs);
    let (stdout, stderr) = a.close().await;
    for canary in [CANARY, ROTATED] {
        assert!(!stdout.contains(canary), "{canary} on stdout:\n{stdout}");
        assert!(!stderr.contains(canary), "{canary} on stderr:\n{stderr}");
    }
    assert!(
        stderr.contains("connecting with token [redacted]"),
        "{stderr}"
    );
    assert!(
        stdout.contains("unknown message type `[redacted]`"),
        "{stdout}"
    );
}

/// A tap that cannot start fails the command with a reason, and the adapter keeps serving.
#[tokio::test]
async fn a_missing_tap_fails_the_command() {
    let mut config = fault_config("clean", std::path::Path::new("/nonexistent"), json!({}));
    config["source"]["command"] = json!(["/nonexistent/tap-nothing"]);
    config["source"]["catalog"] = json!(common::fixture("taps/shop-catalog.json"));
    let (mut a, _) = Adapter::start(&config, None).await;
    a.command("cmd_m", json!({"command": "resync", "kinds": ["order"]}))
        .await;
    let msgs = a.until_complete("cmd_m", WAIT).await;
    assert_eq!(complete(&msgs)["status"], "failed");
    assert!(complete(&msgs).to_string().contains("cannot start the tap"));
    a.close().await;
}
