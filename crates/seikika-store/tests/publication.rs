//! PostgreSQL isolation contracts. M2 runs these with its own disposable database.
use seikika_store::{NativeValue, PgStore, Store, StoreError};
use serde_json::json;
use sqlx::Connection;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::{sleep, timeout};

/// A database of this run, beside the one that `SEIKIKA_TEST_DATABASE_URL` names. It is made new,
/// because rows of an earlier run fail these tests with duplicate keys. The role needs CREATEDB, and
/// two runs at once need different names in the URL.
fn database_url() -> String {
    static URL: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let given = std::env::var("SEIKIKA_TEST_DATABASE_URL")
            .expect("M2 supplies its disposable PostgreSQL URL");
        // Tests call this inside their own runtime, which cannot wait for another one.
        let made = std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(new_database(&given))
        });
        made.join()
            .expect("a new database, which needs the CREATEDB right")
    });
    URL.clone()
}

async fn new_database(given: &str) -> String {
    let (address, options) = given.split_once('?').unwrap_or((given, ""));
    let (server, name) = address.rsplit_once('/').expect("a database name");
    let name = format!("{name}_publication_tests");
    let mut admin = sqlx::PgConnection::connect(given).await.unwrap();
    for sql in [
        format!("DROP DATABASE IF EXISTS \"{name}\" WITH (FORCE)"),
        format!("CREATE DATABASE \"{name}\""),
    ] {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(&mut admin)
            .await
            .unwrap();
    }
    match options {
        "" => format!("{server}/{name}"),
        options => format!("{server}/{name}?{options}"),
    }
}

async fn writer(name: &str) -> PgStore {
    let options: PgConnectOptions = database_url().parse().unwrap();
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(options.application_name(name))
        .await
        .unwrap();
    PgStore::from_pool(pool)
}

async fn waiting_for_lock(store: &PgStore, application: &str) -> bool {
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM pg_stat_activity WHERE datname = current_database() AND application_name = $1 AND cardinality(pg_blocking_pids(pid)) > 0)")
        .bind(application)
        .fetch_one(&store.pool)
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn watermark_covers_every_committed_writer() {
    let db = PgStore::connect(&database_url()).await.unwrap();
    let ingest_writer = writer("watermark-ingest").await;
    let native_writer = writer("watermark-native").await;
    let mut barrier = db.pool.begin().await.unwrap();
    // Hold only the relation used by ingest. Native values live in another table.
    sqlx::query("LOCK TABLE seikika.raw_records IN SHARE MODE")
        .execute(&mut *barrier)
        .await
        .unwrap();
    let ingest = tokio::spawn(async move {
        let record =
            json!({"type":"record", "kind":"document", "externalId":"watermark-test","data":{}});
        ingest_writer
            .ingest("watermark-test", &[record])
            .await
            .unwrap()
    });
    timeout(Duration::from_secs(10), async {
        while !waiting_for_lock(&db, "watermark-ingest").await {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("ingest must reach the barrier");
    let native = tokio::spawn(async move {
        let value = NativeValue {
            entity: "document:watermark-test".into(),
            field: "marker".into(),
            value: json!(true),
            revision: 0,
            author: None,
            reason: None,
            at: None,
        };
        native_writer.put_native(vec![value]).await.unwrap()
    });
    // A correct implementation may order writers before allocation or assign versions at commit.
    // Observe a finished write or an actual lock wait, independent of machine speed.
    timeout(Duration::from_secs(10), async {
        while !native.is_finished() && !waiting_for_lock(&db, "watermark-native").await {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("native writer must finish or reach the other writer");
    let before_release = db.snapshot().await.unwrap();
    barrier.commit().await.unwrap();
    let ingest_version = ingest.await.unwrap();
    let native_version = native.await.unwrap();
    let after = db.snapshot().await.unwrap();
    assert!(
        after
            .records
            .iter()
            .any(|r| r.connector == "watermark-test")
    );
    assert!(
        after
            .native
            .iter()
            .any(|v| v.entity == "document:watermark-test")
    );
    assert_eq!(after.version, ingest_version.max(native_version));
    assert!(
        before_release.version < ingest_version,
        "a snapshot taken before ingest commit already satisfied its watermark"
    );
}

fn tuple(user: &str) -> seikika_store::pg::Tuple {
    ("repository:demo".into(), "owner".into(), user.into())
}

async fn subjects(db: &PgStore) -> Vec<String> {
    sqlx::query_scalar("SELECT subject FROM seikika.derived_tuples ORDER BY subject")
        .fetch_all(&db.pool)
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn publication_head_and_permissions_advance_atomically() {
    use seikika_store::Publication;
    let db = PgStore::connect(&database_url()).await.unwrap();
    let delayed = writer("publication-delayed").await;
    let summary = json!({});
    let allowed = [tuple("user:current")];
    let prior = [tuple("user:prior")];
    // Upgraded databases can contain tuples from a release that predates
    // publication_head. No predecessor means that delta has no verified base.
    sqlx::query(
        "INSERT INTO seikika.derived_tuples VALUES ('repository:demo', 'owner', 'user:legacy')",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let newer = Publication {
        snapshot_id: "11.main",
        input_version: 11,
        manifest_hash: "main",
        previous_snapshot: None,
        replaces_policy: None,
        new_policy: None,
        summary: &summary,
        all: &allowed,
        added: &allowed,
        removed: &[],
        full: false,
        audit_days: 400,
        audit_readers: &[],
    };
    let older = Publication {
        snapshot_id: "10.main",
        input_version: 10,
        added: &prior,
        all: &prior,
        ..newer
    };
    let first = db.publish(&newer).await.unwrap().unwrap();
    assert_eq!(delayed.publish(&older).await.unwrap(), None);
    assert_eq!(subjects(&db).await, ["user:current"]);

    // A writer whose previous delta was calculated from a stale base repairs the
    // complete materialized set, including tuples absent from that delta.
    let members = [tuple("user:next"), tuple("user:steady")];
    let next = Publication {
        snapshot_id: "12.main",
        input_version: 12,
        previous_snapshot: None,
        all: &members,
        added: &members[..1],
        removed: &prior,
        full: false,
        ..newer
    };
    let main = delayed.publish(&next).await.unwrap().unwrap();
    assert!(main.generation > first.generation);
    assert_eq!(subjects(&db).await, ["user:next", "user:steady"]);
    assert_eq!(db.published_snapshot().await.unwrap(), Some(main.clone()));

    // This guard and the worker lease use different sessions. Keep the guard handle
    // alive while PostgreSQL disconnects its backend, as during an independent connection loss.
    let guard_store = writer("action-authorization-guard").await;
    let mut guard = guard_store
        .lock_publication(&main.snapshot_id, main.generation)
        .await
        .unwrap()
        .unwrap();
    let mut action = db.try_run_lease("run_synthetic").await.unwrap().unwrap();
    let inbox = seikika_store::pg::Inbox {
        portal: "fixture",
        changes: &[],
    };
    let pending = r#"{"portal":"fixture","state":"awaiting_approval"}"#;
    let approved = r#"{"portal":"fixture","state":"approved"}"#;
    assert!(
        action
            .admit(
                "test-token",
                0,
                "run_synthetic",
                pending,
                (&main.snapshot_id, main.generation),
                inbox
            )
            .await
            .unwrap()
    );
    let disconnected: bool = sqlx::query_scalar(
        "SELECT pg_terminate_backend(a.pid, 5000) FROM pg_stat_activity a
         WHERE a.datname=current_database() AND a.application_name='action-authorization-guard'
           AND EXISTS (SELECT 1 FROM pg_locks l WHERE l.pid=a.pid AND l.locktype='advisory')",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert!(disconnected);
    let before_write = db.snapshot().await.unwrap();
    let protected = NativeValue {
        entity: "document:guarded".into(),
        field: "owner".into(),
        value: json!("user:current"),
        revision: 0,
        author: None,
        reason: None,
        at: None,
    };
    assert!(guard.put_native(vec![protected]).await.is_err());
    assert_eq!(db.snapshot().await.unwrap(), before_write);

    // An already accepted snapshot is idempotent, even when another replica
    // carries a delta computed from a different starting point.
    let replay = Publication {
        added: &prior,
        removed: &members,
        ..next
    };
    assert_eq!(db.publish(&replay).await.unwrap(), Some(main.clone()));
    assert_eq!(subjects(&db).await, ["user:next", "user:steady"]);

    // Ordinary input updates under the observed policy do not invalidate a
    // pending operator-approved rollout. A competing policy activation does.
    let changed = Publication {
        snapshot_id: "12.updated",
        manifest_hash: "updated",
        input_version: 12,
        previous_snapshot: Some(&main),
        replaces_policy: Some("main"),
        full: true,
        ..newer
    };
    let competitor = Publication {
        snapshot_id: "12.other",
        manifest_hash: "other",
        all: &prior,
        ..changed
    };
    let unapproved = Publication {
        replaces_policy: None,
        ..changed
    };
    assert_eq!(db.publish(&unapproved).await.unwrap(), None);
    let wrong_predecessor = Publication {
        replaces_policy: Some("another"),
        ..changed
    };
    assert_eq!(db.publish(&wrong_predecessor).await.unwrap(), None);
    let prepared_before_input_advanced = Publication {
        previous_snapshot: Some(&first),
        ..changed
    };
    let updated = db
        .publish(&prepared_before_input_advanced)
        .await
        .unwrap()
        .unwrap();
    assert!(updated.generation > main.generation);
    assert_eq!(delayed.publish(&competitor).await.unwrap(), None);
    let lagging_deployment = Publication {
        snapshot_id: "13.main",
        input_version: 13,
        manifest_hash: "main",
        previous_snapshot: Some(&main),
        ..older
    };
    assert_eq!(delayed.publish(&lagging_deployment).await.unwrap(), None);
    assert_eq!(subjects(&db).await, ["user:current"]);

    // Returning to the same snapshot ID cannot revive the old permission generation.
    let restore_main = Publication {
        previous_snapshot: Some(&updated),
        replaces_policy: Some("updated"),
        ..next
    };
    let restored = db.publish(&restore_main).await.unwrap().unwrap();
    assert_eq!(restored.snapshot_id, main.snapshot_id);
    assert!(restored.generation > updated.generation);
    // Even the same snapshot ID can now identify a different permission generation.
    assert!(
        action
            .save_authorized(
                "run_synthetic",
                approved,
                (&main.snapshot_id, main.generation),
                inbox
            )
            .await
            .is_err()
    );
    let doc = db
        .run_doc("run_synthetic", "fixture")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&doc).unwrap()["state"],
        "awaiting_approval"
    );

    action
        .save_authorized(
            "run_synthetic",
            approved,
            (&restored.snapshot_id, restored.generation),
            inbox,
        )
        .await
        .unwrap();
    assert_eq!(db.publish(&changed).await.unwrap(), None);
    assert_eq!(
        db.published_snapshot().await.unwrap(),
        Some(restored.clone())
    );
    let restore_updated = Publication {
        previous_snapshot: Some(&restored),
        ..changed
    };
    let updated_again = db.publish(&restore_updated).await.unwrap().unwrap();
    assert!(updated_again.generation > restored.generation);

    // Inject a storage failure *after* the prior tuples have been deleted. The entire
    // transaction, including that deletion, must roll back.
    sqlx::query("ALTER TABLE seikika.derived_tuples ADD CONSTRAINT fault_gate CHECK (subject <> 'user:hold')")
        .execute(&db.pool).await.unwrap();
    let held = [tuple("user:hold")];
    let recovering = Publication {
        snapshot_id: "13.updated",
        input_version: 13,
        previous_snapshot: Some(&updated_again),
        added: &held,
        all: &held,
        ..changed
    };
    assert!(db.publish(&recovering).await.is_err());
    assert_eq!(
        delayed.published_snapshot().await.unwrap(),
        Some(updated_again.clone())
    );
    assert_eq!(subjects(&delayed).await, ["user:current"]);
    sqlx::query("ALTER TABLE seikika.derived_tuples DROP CONSTRAINT fault_gate")
        .execute(&db.pool)
        .await
        .unwrap();
    let recovered = delayed.publish(&recovering).await.unwrap().unwrap();
    assert!(recovered.generation > updated_again.generation);
    assert_eq!(recovered.snapshot_id, "13.updated");
    assert_eq!(
        db.published_snapshot().await.unwrap(),
        Some(recovered.clone())
    );
    assert_eq!(subjects(&db).await, ["user:hold"]);

    // Install more memberships than fit in one SQL batch, then remove them.
    // Count statement-level deletes so falling back to one round trip per key fails.
    sqlx::raw_sql(
        "CREATE TABLE delete_calls (marker int);
        CREATE FUNCTION count_delete() RETURNS trigger LANGUAGE plpgsql AS
        'BEGIN INSERT INTO delete_calls VALUES (1); RETURN NULL; END';
        CREATE TRIGGER count_delete_calls AFTER DELETE ON seikika.derived_tuples
        FOR EACH STATEMENT EXECUTE FUNCTION count_delete()",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let removed: Vec<_> = (0..1001)
        .map(|i| tuple(&format!("user:batch{i}")))
        .collect();
    let all: Vec<_> = removed.iter().chain(&held).cloned().collect();
    let full = Publication {
        snapshot_id: "14.updated",
        input_version: 14,
        all: &all,
        removed: &held,
        previous_snapshot: Some(&recovered),
        full: true,
        ..recovering
    };
    let base = db.publish(&full).await.unwrap().unwrap();
    let delta = Publication {
        snapshot_id: "15.updated",
        input_version: 15,
        previous_snapshot: Some(&base),
        full: false,
        added: &[],
        removed: &removed,
        all: &held,
        ..full
    };
    db.publish(&delta).await.unwrap().unwrap();
    assert_eq!(subjects(&db).await, ["user:hold"]);
    let deletes: i64 = sqlx::query_scalar("SELECT count(*) FROM delete_calls")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(
        deletes, 2,
        "two delta batches: nothing had to go for the full one"
    );

    // Another instance published first, so this one's delta has a stale base. What is
    // installed already stays as it is: only the transaction that wrote it is on the row.
    let written = async || -> String {
        sqlx::query_scalar(
            "SELECT xmin::text FROM seikika.derived_tuples WHERE subject = 'user:hold'",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap()
    };
    let before = written().await;
    let both = [tuple("user:hold"), tuple("user:late")];
    let late = Publication {
        snapshot_id: "16.updated",
        input_version: 16,
        previous_snapshot: Some(&recovered),
        added: &[],
        removed: &[],
        all: &both,
        ..delta
    };
    db.publish(&late).await.unwrap().unwrap();
    assert_eq!(subjects(&db).await, ["user:hold", "user:late"]);
    assert_eq!(written().await, before);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn reconciliation_skips_terminal_and_other_portal_records() {
    let db = PgStore::connect(&database_url()).await.unwrap();
    for (id, portal, state) in [
        ("run_local_finished", "history", "succeeded"),
        ("run_local_pending", "history", "awaiting_approval"),
        ("run_local_observe", "history", "verifying"),
        ("run_remote_active", "elsewhere", "running"),
    ] {
        db.put_run(
            id,
            &json!({"id": id, "portal": portal, "state": state}).to_string(),
        )
        .await
        .unwrap();
    }
    let actionable = db.portal_runs("history", true).await.unwrap();
    let ids = actionable
        .iter()
        .map(|doc| serde_json::from_str::<serde_json::Value>(doc).unwrap()["id"].clone())
        .collect::<Vec<_>>();
    assert_eq!(ids, [json!("run_local_observe")]);
    assert_eq!(db.portal_runs("history", false).await.unwrap().len(), 3);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn an_observation_time_round_trips_beside_the_data() {
    let db = PgStore::connect(&database_url()).await.unwrap();
    let observed = json!({"type": "record", "kind": "document", "externalId": "observed-test",
        "data": {"v": 1}, "observed_at": "2026-12-02T12:00:05Z"});
    let unobserved =
        json!({"type": "record", "kind": "document", "externalId": "unobserved-test", "data": {}});
    db.ingest("observed-test", &[observed, unobserved])
        .await
        .unwrap();
    let snapshot = db.snapshot().await.unwrap();
    let find = |id: &str| {
        snapshot
            .records
            .iter()
            .find(|r| r.connector == "observed-test" && r.external_id == id)
            .unwrap()
            .clone()
    };
    let record = find("observed-test");
    assert_eq!(record.observed_at.as_deref(), Some("2026-12-02T12:00:05Z"));
    assert_eq!(record.data, json!({"v": 1}));
    assert_eq!(find("unobserved-test").observed_at, None);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn an_instance_starts_while_a_backup_reads_every_table() {
    let url = database_url();
    let db = PgStore::connect(&url).await.unwrap();
    // `pg_dump` holds this lock on each table until it is done.
    let mut backup = db.pool.begin().await.unwrap();
    sqlx::raw_sql(
        "DO $$ DECLARE t regclass; BEGIN
           FOR t IN SELECT oid FROM pg_class
                    WHERE relkind = 'r' AND relnamespace = 'seikika'::regnamespace
           LOOP EXECUTE format('LOCK TABLE %s IN ACCESS SHARE MODE', t); END LOOP;
         END $$",
    )
    .execute(&mut *backup)
    .await
    .unwrap();
    PgStore::connect(&url).await.unwrap();
    backup.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn startup_bounds_migration_waits_without_changing_pool_settings() {
    let url = database_url();
    let db = PgStore::connect(&url).await.unwrap();
    let mut blocker = db.pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(7462100000)")
        .execute(&mut *blocker)
        .await
        .unwrap();
    let blocked = timeout(Duration::from_secs(4), PgStore::connect(&url))
        .await
        .expect("startup must not wait indefinitely for another migrator");
    let failure = blocked.err().expect("the migration lock is still held");
    assert!(failure.to_string().contains("lock timeout"), "{failure}");
    // A tighter statement deadline must win over our default lock limit.
    let separator = if url.contains('?') { '&' } else { '?' };
    let strict = format!("{url}{separator}options%5Bstatement_timeout%5D=250");
    let failure = PgStore::connect(&strict)
        .await
        .err()
        .expect("the same blocker is present");
    assert!(
        failure.to_string().contains("statement timeout"),
        "{failure}"
    );
    blocker.rollback().await.unwrap();

    let retried = PgStore::connect_with_max_connections(&url, std::num::NonZeroU32::MIN)
        .await
        .unwrap();
    let settings = "SELECT current_setting('lock_timeout'), current_setting('statement_timeout')";
    let defaults = writer("timeout-control").await;
    let before: (String, String) = sqlx::query_as(settings)
        .fetch_one(&defaults.pool)
        .await
        .unwrap();
    let after: (String, String) = sqlx::query_as(settings)
        .fetch_one(&retried.pool)
        .await
        .unwrap();
    assert_eq!(before, after);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn trimming_history_keeps_the_latest_rows_the_published_snapshot_and_every_record() {
    let db = PgStore::connect(&database_url()).await.unwrap();
    let count = async |table: &str| -> i64 {
        let sql = sqlx::AssertSqlSafe(format!("SELECT count(*) FROM seikika.{table}"));
        sqlx::query_scalar(sql).fetch_one(&db.pool).await.unwrap()
    };
    for n in 0..8 {
        let id = format!("history-{n}");
        let record = json!({"type":"record", "kind":"document", "externalId":id, "data":{}});
        db.ingest("history", &[record]).await.unwrap();
        sqlx::query(
            "INSERT INTO seikika.snapshots (snapshot_id, input_version, manifest_hash, published_at, summary)
             VALUES ($1, 1, 'history', now() + make_interval(secs => $2), '{}')",
        )
        .bind(&id)
        .bind(f64::from(n))
        .execute(&db.pool)
        .await
        .unwrap();
    }
    // The published snapshot can be older than those kept: another instance recorded newer ones.
    let head: Option<String> =
        sqlx::query_scalar("SELECT snapshot_id FROM seikika.publication_head")
            .fetch_optional(&db.pool)
            .await
            .unwrap();
    let records = count("raw_records").await;
    db.prune_history(3).await.unwrap();
    assert_eq!(count("input_versions").await, 3);
    let kept: Vec<String> =
        sqlx::query_scalar("SELECT snapshot_id FROM seikika.snapshots ORDER BY published_at DESC")
            .fetch_all(&db.pool)
            .await
            .unwrap();
    assert_eq!(kept[..3], ["history-7", "history-6", "history-5"]);
    assert!(
        kept[3..].iter().all(|id| head.as_ref() == Some(id)),
        "{kept:?}"
    );
    assert_eq!(count("raw_records").await, records);
    // The next version still follows the last, and a record of a trimmed version can change.
    let again =
        json!({"type":"record", "kind":"document", "externalId":"history-0","data":{"a":1}});
    db.ingest("history", &[again]).await.unwrap();
    assert_eq!(count("input_versions").await, 4);
    assert_eq!(count("raw_records").await, records);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn only_a_database_that_may_answer_later_is_unavailable() {
    PgStore::connect(&database_url()).await.unwrap(); // creates the tables
    let db = writer("unavailable").await;
    let ingest = async || {
        let record = json!({"type":"record", "kind":"document", "externalId":"u", "data":{}});
        db.ingest("unavailable", &[record]).await
    };
    sqlx::query("SET default_transaction_read_only = on")
        .execute(&db.pool)
        .await
        .unwrap();
    let read_only = ingest().await.unwrap_err();
    assert!(
        matches!(read_only, StoreError::Unavailable(_)),
        "{read_only:?}"
    );
    sqlx::query("SET default_transaction_read_only = off")
        .execute(&db.pool)
        .await
        .unwrap();
    ingest().await.unwrap();
    // A fault in what was asked does not pass by itself.
    let nul = json!({"type":"record", "kind":"document", "externalId":"u", "data":{"a":"\u{0}"}});
    let wrong = db.ingest("unavailable", &[nul]).await.unwrap_err();
    assert!(!matches!(wrong, StoreError::Unavailable(_)), "{wrong:?}");
    db.pool.close().await;
    let closed = ingest().await.unwrap_err();
    assert!(matches!(closed, StoreError::Unavailable(_)), "{closed:?}");
}

/// A way to the database that can lose what is sent over it, as when a host is gone.
struct Line {
    url: String,
    /// Raised to lose what is sent over the connections that are open.
    cut: tokio::sync::watch::Sender<u32>,
}

impl Line {
    async fn new() -> Self {
        let database = database_url().parse::<PgConnectOptions>().unwrap();
        let to = (database.get_host().to_owned(), database.get_port());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let cut = tokio::sync::watch::Sender::new(0);
        let (cuts, database) = (cut.clone(), to.clone());
        tokio::spawn(async move {
            while let Ok((mut near, _)) = listener.accept().await {
                let (mut cut, to) = (cuts.subscribe(), database.clone());
                tokio::spawn(async move {
                    let mut far = tokio::net::TcpStream::connect(to).await.unwrap();
                    tokio::select! {
                        _ = tokio::io::copy_bidirectional(&mut near, &mut far) => return,
                        _ = cut.changed() => {}
                    }
                    // Nothing says that the other side is gone.
                    let mut lost = [0; 1024];
                    while near.read(&mut lost).await.is_ok_and(|n| n > 0) {}
                    let _ = far.shutdown().await;
                });
            }
        });
        let url = database_url().replace(
            &format!("{}:{}/", to.0, to.1),
            &format!("127.0.0.1:{port}/"),
        );
        assert_ne!(url, database_url());
        Self { url, cut }
    }

    fn cut(&self) {
        self.cut.send_modify(|n| *n += 1);
    }
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn work_in_a_database_that_falls_silent_ends_soon_and_new_work_goes_on() {
    let line = Line::new().await;
    let db = PgStore::connect(&line.url).await.unwrap();
    // Connections that were used just now, which a question may use without a test.
    let ask = || db.input_version();
    tokio::try_join!(ask(), ask(), ask(), ask()).unwrap();
    let begun = std::time::Instant::now();
    let work = db.in_reach(async {
        sqlx::query("SELECT pg_sleep(60)")
            .execute(&db.pool)
            .await
            .map_err(|e| StoreError::Io(e.to_string()))
    });
    let lost = async {
        sleep(Duration::from_millis(300)).await;
        line.cut();
        let asked = std::time::Instant::now();
        let unanswered = db.input_version().await;
        assert!(matches!(unanswered, Err(StoreError::Unavailable(_))));
        assert!(asked.elapsed() < Duration::from_secs(3), "it waits once");
        db.input_version().await.expect("a new connection");
        assert!(asked.elapsed() < Duration::from_secs(3));
    };
    let (ended, ()) = tokio::join!(work, lost);
    assert!(
        matches!(ended, Err(StoreError::Unavailable(_))),
        "{ended:?}"
    );
    assert!(begun.elapsed() < Duration::from_secs(15));
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn work_goes_on_when_the_database_only_stalls() {
    let db = PgStore::connect(&database_url()).await.unwrap();
    let mut lock = db.pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE seikika.input_versions IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *lock)
        .await
        .unwrap();
    let work = db.in_reach(async {
        sqlx::query("SELECT pg_sleep(9)")
            .execute(&db.pool)
            .await
            .map_err(|e| StoreError::Io(e.to_string()))
    });
    let stall = async {
        let unanswered = db.input_version().await;
        assert!(matches!(unanswered, Err(StoreError::Unavailable(_))));
        sleep(Duration::from_secs(1)).await;
        lock.rollback().await.unwrap();
        db.input_version().await.expect("the stall is over");
    };
    let (ended, ()) = tokio::join!(work, stall);
    ended.expect("nothing was lost");
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn questions_are_answered_while_writes_hold_every_connection() {
    let db = PgStore::connect(&database_url()).await.unwrap();
    let mut held = Vec::new();
    for _ in 0..db.pool.options().get_max_connections() {
        held.push(db.pool.acquire().await.unwrap());
    }
    let begun = std::time::Instant::now();
    for _ in 0..3 {
        db.input_version().await.expect("a spare connection");
    }
    assert!(begun.elapsed() < Duration::from_secs(1));
    // Anything else waits for one of them, so writes cannot take the spare ones.
    let refused = db.connections_accepted().await;
    assert!(matches!(refused, Err(StoreError::Unavailable(_))));
}

/// Postgres holds a commit like this while its synchronous standby is away.
#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn a_change_the_database_does_not_confirm_is_refused_in_time() {
    let db = PgStore::connect(&database_url()).await.unwrap();
    sqlx::raw_sql(
        "CREATE FUNCTION hold_commit() RETURNS trigger LANGUAGE plpgsql AS
             $$ BEGIN PERFORM pg_sleep(12); RETURN NULL; END $$;
         CREATE CONSTRAINT TRIGGER hold_commit AFTER INSERT ON seikika.raw_records
             DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.connector = 'held-commit')
             EXECUTE FUNCTION hold_commit();",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let record = json!({"type":"record", "kind":"document", "externalId":"held","data":{}});
    let begun = std::time::Instant::now();
    let answer = db.ingest("held-commit", &[record]).await;
    let took = begun.elapsed();
    // The next writer waits for the one before, which goes on in the database.
    let next = json!({"type":"record", "kind":"document", "externalId":"next","data":{}});
    let after = db.ingest("after-held-commit", &[next]).await;
    let stored: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM seikika.raw_records WHERE connector = 'held-commit'",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    sqlx::raw_sql(
        "DROP TRIGGER hold_commit ON seikika.raw_records; DROP FUNCTION hold_commit;
         DELETE FROM seikika.raw_records WHERE connector LIKE '%held-commit'",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    assert!(
        matches!(&answer, Err(StoreError::Unavailable(why)) if why.contains("did not confirm")),
        "{answer:?}"
    );
    assert!(took < Duration::from_secs(12), "{took:?}");
    after.expect("the next change is stored");
    assert_eq!(stored, 1, "the refused change may be stored even so");
}

/// An approval whose sender must hear in time, and an outcome that nobody can find out again. The
/// share of the connections that the approval's lease had stays taken until the database is done
/// with it.
#[tokio::test]
#[ignore = "requires the disposable database created by scripts/m2-acceptance.sh"]
async fn a_run_the_database_does_not_confirm_is_answered_in_time() {
    let one = std::num::NonZeroU32::new(1).unwrap();
    let db = PgStore::connect(&database_url()).await.unwrap();
    let approver = PgStore::connect_with_max_connections(&database_url(), one)
        .await
        .unwrap();
    sqlx::raw_sql(
        r#"INSERT INTO seikika.runs(id, doc) VALUES
             ('held-approval', '{"portal":"held","state":"awaiting_approval"}'),
             ('held-outcome', '{"portal":"held","state":"running"}');
         INSERT INTO seikika.snapshots(snapshot_id, input_version, manifest_hash, summary)
             VALUES ('held', 0, 'held', '{}');
         INSERT INTO seikika.publication_head(singleton, snapshot_id, generation)
             VALUES (true, 'held', 1) ON CONFLICT DO NOTHING;
         CREATE FUNCTION hold_run() RETURNS trigger LANGUAGE plpgsql AS
             $$ BEGIN PERFORM pg_sleep(12); RETURN NULL; END $$;
         CREATE CONSTRAINT TRIGGER hold_run AFTER UPDATE ON seikika.runs
             DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.id LIKE 'held-%')
             EXECUTE FUNCTION hold_run();"#,
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let inbox = seikika_store::pg::Inbox {
        portal: "held",
        changes: &[],
    };
    let head = db.published_snapshot().await.unwrap().unwrap();
    let approval = async {
        let mut lease = approver.try_run_lease("held-approval").await?.unwrap();
        let begun = std::time::Instant::now();
        let answer = lease
            .save_authorized(
                "held-approval",
                r#"{"portal":"held","state":"approved"}"#,
                (&head.snapshot_id, head.generation),
                inbox,
            )
            .await;
        let took = begun.elapsed();
        drop(lease);
        let another = approver.try_run_lease("another");
        let waits = timeout(Duration::from_millis(500), another).await.is_err();
        Ok::<_, StoreError>((answer, took, waits))
    };
    let outcome = async {
        let mut lease = db.try_run_lease("held-outcome").await?.unwrap();
        lease
            .save_outcome(
                "held-outcome",
                r#"{"portal":"held","state":"failed"}"#,
                inbox,
            )
            .await
    };
    let (approval, outcome) = tokio::join!(approval, outcome);
    let mut again = Err(StoreError::Unavailable("not tried".into()));
    for _ in 0..50 {
        again = approver
            .try_run_lease("held-approval")
            .await
            .map(|l| l.is_some());
        if matches!(again, Ok(true)) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let states: Vec<String> = sqlx::query_scalar(
        "SELECT doc->>'state' FROM seikika.runs WHERE id LIKE 'held-%' ORDER BY id",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    sqlx::raw_sql(
        "DROP TRIGGER hold_run ON seikika.runs; DROP FUNCTION hold_run;
         DELETE FROM seikika.runs WHERE id LIKE 'held-%';
         DELETE FROM seikika.publication_head WHERE snapshot_id = 'held';
         DELETE FROM seikika.snapshots WHERE snapshot_id = 'held'",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let (answer, took, waits) = approval.unwrap();
    assert!(
        matches!(&answer, Err(StoreError::Unavailable(why)) if why.contains("did not confirm")),
        "{answer:?}"
    );
    assert!(took < Duration::from_secs(12), "{took:?}");
    assert!(waits, "the lease's share of the connections is free again");
    outcome.expect("what a run did is stored, however long that takes");
    assert!(matches!(again, Ok(true)), "{again:?}");
    assert_eq!(states, ["approved", "failed"], "the refused one may be");
}

/// An instance can stop going on in the middle of a transaction, when its host is suspended or
/// overloaded. Its locks must not keep the one that takes over waiting.
#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn the_database_ends_a_transaction_that_does_not_go_on() {
    let limit = "SELECT current_setting('idle_in_transaction_session_timeout')";
    let db = PgStore::connect(&database_url()).await.unwrap();
    let applied: String = sqlx::query_scalar(limit).fetch_one(&db.pool).await.unwrap();
    assert_eq!(applied, "10s");

    // The operator's shorter limit stays.
    let name = "idle_in_transaction_session_timeout";
    let given = database_url();
    let separator = if given.contains('?') { '&' } else { '?' };
    let url = format!("{given}{separator}options[{name}]=300ms");
    let frozen = PgStore::connect(&url).await.unwrap();
    let mut held = frozen.pool.begin().await.unwrap();
    let applied: String = sqlx::query_scalar(limit)
        .fetch_one(&mut *held)
        .await
        .unwrap();
    assert_eq!(applied, "300ms");
    sqlx::query("LOCK TABLE seikika.raw_records IN EXCLUSIVE MODE")
        .execute(&mut *held)
        .await
        .unwrap();
    let record = json!({"type":"record", "kind":"document", "externalId":"frozen","data":{}});
    timeout(Duration::from_secs(5), db.ingest("frozen", &[record]))
        .await
        .expect("the lock is free again")
        .unwrap();
    assert!(held.commit().await.is_err());
    // The next transaction has a new connection.
    frozen.pool.begin().await.unwrap().commit().await.unwrap();
}

/// An instance holds a shared guard while it acts on permissions, so they must not change under it.
#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn a_publication_waits_for_work_admitted_under_the_current_one() {
    use seikika_store::Publication;
    let db = PgStore::connect(&database_url()).await.unwrap();
    sqlx::query("DELETE FROM seikika.publication_head")
        .execute(&db.pool)
        .await
        .unwrap();
    let summary = json!({});
    let tuples = [tuple("user:guarded")];
    let first = Publication {
        snapshot_id: "901.guarded",
        input_version: 901,
        manifest_hash: "guarded",
        previous_snapshot: None,
        replaces_policy: None,
        new_policy: None,
        summary: &summary,
        all: &tuples,
        added: &tuples,
        removed: &[],
        full: true,
        audit_days: 400,
        audit_readers: &[],
    };
    let head = db.publish(&first).await.unwrap().unwrap();
    let guard = db.lock_publication(&head.snapshot_id, head.generation);
    let guard = guard.await.unwrap().expect("nothing else is published");
    let next = Publication {
        snapshot_id: "902.guarded",
        input_version: 902,
        previous_snapshot: Some(&head),
        ..first
    };
    let publisher = writer("publication-behind-guard").await;
    let published = async {
        let done = publisher.publish(&next).await.unwrap().unwrap();
        assert_eq!(done.snapshot_id, "902.guarded");
    };
    let guarded = async {
        timeout(Duration::from_secs(10), async {
            while !waiting_for_lock(&db, "publication-behind-guard").await {
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the publication must wait for the guard");
        assert_eq!(db.published_snapshot().await.unwrap(), Some(head.clone()));
        drop(guard);
    };
    tokio::join!(published, guarded);
    // The next test starts from a database that has published nothing.
    sqlx::raw_sql("DELETE FROM seikika.publication_head; DELETE FROM seikika.derived_tuples")
        .execute(&db.pool)
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn ended_sessions_and_revoked_tokens_name_nobody() {
    let db = PgStore::connect(&database_url()).await.unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let hour = 3600;
    for (hash, until) in [("session-open", now + hour), ("session-ended", now - hour)] {
        db.create_session(hash, "ann", until).await.unwrap();
    }
    // Only the next session stored removes the ended one, so its expiry alone must refuse it.
    assert_eq!(db.session_subject("session-ended").await.unwrap(), None);
    let open = db.session_subject("session-open").await.unwrap();
    assert_eq!(open.as_deref(), Some("ann"));

    db.create_token("token-revoked", "ann", None, None, None)
        .await
        .unwrap();
    assert!(db.token_grant("token-revoked").await.unwrap().is_some());
    let revoked = db.revoke_token("token-revoked").await.unwrap();
    assert_eq!(revoked, seikika_store::Revocation::Recorded);
    assert_eq!(db.token_grant("token-revoked").await.unwrap(), None);
}

/// Migrations run again at every start, while other instances answer requests and a backup may read
/// every table for as long as it takes.
#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn an_instance_starts_while_a_backup_reads() {
    let db = PgStore::connect(&database_url()).await.unwrap();
    let mut reader = db.pool.begin().await.unwrap();
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT format('%I.%I', schemaname, tablename) FROM pg_tables WHERE schemaname = 'seikika'",
    )
    .fetch_all(&mut *reader)
    .await
    .unwrap();
    assert!(tables.contains(&"seikika.raw_records".to_owned()));
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "LOCK TABLE {} IN ACCESS SHARE MODE",
        tables.join(", ")
    )))
    .execute(&mut *reader)
    .await
    .unwrap();
    PgStore::connect(&database_url())
        .await
        .expect("a start must not wait for a reader");
    reader.rollback().await.unwrap();
}
