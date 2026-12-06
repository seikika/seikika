//! The Store contract, held by every backend: the in-memory store, an adapter process (the
//! reference SQLite adapter) and, when `SEIKIKA_TEST_DATABASE_URL` names a disposable database,
//! Postgres. One script of writes must leave each with the same inputs, so federation above the
//! store can't tell which one a portal uses.
use seikika_store::{ExecStore, InputSnapshot, NativeValue, PgStore, SharedMem, Store, StoreError};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn adapter() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/federated-storage/adapters/sqlite_store.py")
}

async fn sqlite(db: &Path) -> ExecStore {
    ExecStore::start(vec![
        "python3".into(),
        adapter().display().to_string(),
        db.display().to_string(),
    ])
    .await
    .expect("the adapter starts")
}

fn native(field: &str, value: i64, revision: u64) -> NativeValue {
    serde_json::from_value(
        json!({"entity": "service:a", "field": field, "value": value, "revision": revision}),
    )
    .unwrap()
}

/// The same writes for every backend; returns the versions each write reported.
async fn script(store: &dyn Store) -> Vec<u64> {
    let start = store.input_version().await.unwrap();
    let mut versions = vec![
        store
            .ingest(
                "gitlab",
                &[
                    json!({"type": "record", "kind": "project", "externalId": "b", "data": {"n": 2}, "observed_at": "2026-12-01T10:00:00Z"}),
                    json!({"type": "record", "kind": "project", "externalId": "a", "data": {"n": 1}, "observed_at": "2026-12-01T09:00:00Z"}),
                    json!({"type": "register", "name": "ignored"}),
                ],
            )
            .await
            .unwrap(),
        store
            .ingest(
                "gitlab",
                &[
                    json!({"type": "record", "kind": "project", "externalId": "c", "data": {}}),
                    json!({"type": "delete", "kind": "project", "externalId": "c"}),
                    json!({"type": "record", "kind": "project", "externalId": "b", "data": {"n": 3}, "observed_at": "2026-12-01T11:00:00Z"}),
                ],
            )
            .await
            .unwrap(),
        store.put_native(vec![native("tier", 1, 0)]).await.unwrap(),
        store.put_native(vec![native("tier", 2, 2)]).await.unwrap(),
    ];
    let conflict = store
        .put_native(vec![native("tier", 9, 2), native("owner", 1, 0)])
        .await;
    assert!(
        matches!(conflict, Err(StoreError::Conflict(_))),
        "{conflict:?}"
    );
    versions.push(store.input_version().await.unwrap());
    versions.iter().map(|v| v - start).collect()
}

fn comparable(s: &InputSnapshot) -> Value {
    json!({
        "records": s.records.iter().map(|r| json!([r.connector, r.kind, r.external_id, r.data, r.observed_at])).collect::<Vec<_>>(),
        "native": s.native.iter().map(|v| json!([v.entity, v.field, v.value, v.revision])).collect::<Vec<_>>(),
    })
}

async fn holds(store: &dyn Store) -> Value {
    let versions = script(store).await;
    assert_eq!(
        versions,
        [1, 2, 3, 4, 4],
        "each write advances the version by one; a conflict by none"
    );
    let snapshot = store.snapshot().await.unwrap();
    assert_eq!(
        seikika_store::oldest_observation(&snapshot).as_deref(),
        Some("2026-12-01T09:00:00Z")
    );
    comparable(&snapshot)
}

#[tokio::test]
async fn every_backend_keeps_the_same_inputs() {
    let memory = holds(&SharedMem::default()).await;
    let dir = tempfile::tempdir().unwrap();
    let exec = holds(&sqlite(&dir.path().join("inputs.sqlite")).await).await;
    assert_eq!(memory, exec);
    if let Ok(url) = std::env::var("SEIKIKA_TEST_DATABASE_URL") {
        let pg = PgStore::connect(&url).await.unwrap();
        sqlx::query("TRUNCATE seikika.raw_records, seikika.native_values")
            .execute(&pg.pool)
            .await
            .unwrap();
        assert_eq!(memory, holds(&pg).await);
        assert!(pg.epoch().await.unwrap().starts_with("postgres-"));
    }
}

#[tokio::test]
async fn an_adapter_keeps_its_epoch_across_restarts_and_a_new_database_starts_a_new_one() {
    let dir = tempfile::tempdir().unwrap();
    let first = sqlite(&dir.path().join("a.sqlite")).await;
    first
        .ingest(
            "c",
            &[json!({"type": "record", "kind": "k", "externalId": "1", "data": {}})],
        )
        .await
        .unwrap();
    let epoch = first.epoch().await.unwrap();
    drop(first);
    let again = sqlite(&dir.path().join("a.sqlite")).await;
    assert_eq!(again.epoch().await.unwrap(), epoch);
    assert_eq!(
        again.input_version().await.unwrap(),
        1,
        "durable across restarts"
    );
    let other = sqlite(&dir.path().join("b.sqlite")).await;
    assert_ne!(other.epoch().await.unwrap(), epoch);
}

/// A wrapper that answers `hello`, takes one more request and exits without answering it, then
/// (on its next start) runs the real adapter.
async fn flaky(dir: &Path) -> ExecStore {
    let marker = dir.join("crashed");
    let wrapper = dir.join("flaky.sh");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nif [ ! -e '{m}' ]; then read -r hello; echo '{{\"protocol\":1}}'; read -r next; touch '{m}'; exit 1; fi\nexec python3 '{a}' '{d}'\n",
            m = marker.display(),
            a = adapter().display(),
            d = dir.join("x.sqlite").display()
        ),
    )
    .unwrap();
    ExecStore::start(vec!["sh".into(), wrapper.display().to_string()])
        .await
        .unwrap()
}

#[tokio::test]
async fn a_read_the_adapter_died_on_is_asked_again_of_a_fresh_one() {
    let dir = tempfile::tempdir().unwrap();
    let store = flaky(dir.path()).await;
    assert_eq!(store.input_version().await.unwrap(), 0);
}

#[tokio::test]
async fn a_write_the_adapter_may_have_applied_is_not_sent_twice() {
    let dir = tempfile::tempdir().unwrap();
    let store = flaky(dir.path()).await;
    let lost = store
        .ingest(
            "c",
            &[json!({"type": "record", "kind": "k", "externalId": "1", "data": {}})],
        )
        .await;
    assert!(
        matches!(&lost, Err(StoreError::Io(e)) if e.contains("exited")),
        "{lost:?}"
    );
    assert_eq!(
        store.input_version().await.unwrap(),
        0,
        "a fresh adapter, nothing applied twice"
    );
}

#[tokio::test]
async fn a_write_to_an_adapter_that_already_exited_goes_to_a_fresh_one() {
    let dir = tempfile::tempdir().unwrap();
    let store = sqlite(&dir.path().join("y.sqlite")).await;
    let pid = std::process::Command::new("pgrep")
        .args(["-f", &dir.path().join("y.sqlite").display().to_string()])
        .output()
        .unwrap();
    let pid = String::from_utf8_lossy(&pid.stdout)
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned();
    std::process::Command::new("kill")
        .args(["-9", &pid])
        .status()
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let version = store
        .ingest(
            "c",
            &[json!({"type": "record", "kind": "k", "externalId": "1", "data": {}})],
        )
        .await
        .unwrap();
    assert_eq!(version, 1);
}

#[tokio::test]
async fn an_adapter_on_another_protocol_is_refused() {
    let refused = ExecStore::start(vec![
        "sh".into(),
        "-c".into(),
        "read -r line; echo '{\"protocol\":2}'".into(),
    ])
    .await;
    let message = refused.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(
        message.contains("protocol 2, Seikika speaks 1"),
        "{message}"
    );
}

#[tokio::test]
async fn a_call_cancelled_before_its_answer_does_not_hand_that_answer_to_the_next_call() {
    // Answers `version` at once with 7, and `snapshot` a second later with version 99.
    let slow = "read -r hello; echo '{\"protocol\":1}'; while read -r line; do case \"$line\" in \
                *snapshot*) sleep 1; echo '{\"version\":99,\"records\":[],\"native\":[]}';; \
                *) echo '{\"version\":7}';; esac; done";
    let store = ExecStore::start(vec!["sh".into(), "-c".into(), slow.into()])
        .await
        .unwrap();
    let cancelled =
        tokio::time::timeout(std::time::Duration::from_millis(100), store.snapshot()).await;
    assert!(cancelled.is_err(), "the snapshot was still waiting");
    assert_eq!(
        store.input_version().await.unwrap(),
        7,
        "not the snapshot's late answer"
    );
}

#[tokio::test]
async fn a_snapshot_answer_without_its_inputs_is_refused() {
    let partial = "read -r hello; echo '{\"protocol\":1}'; while read -r line; do echo '{\"version\":3}'; done";
    let store = ExecStore::start(vec!["sh".into(), "-c".into(), partial.into()])
        .await
        .unwrap();
    let refused = store
        .snapshot()
        .await
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(refused.contains("has no records"), "{refused}");
}
