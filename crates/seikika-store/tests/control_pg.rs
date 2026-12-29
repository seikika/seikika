//! The lease and fences of connector control. M2 runs these with its own disposable database.
use seikika_store::control::{Candidate, ControlChanges};
use seikika_store::notifications::{Change, Notification, Query};
use seikika_store::{PgStore, Store, StoreError};
use serde_json::json;
use std::time::Duration;

const LONG: Duration = Duration::from_secs(60);
const POLICY: &str = "sha256:control-policy";

/// A store whose published permissions carry `POLICY`, and no lease or record of `portal`.
async fn store(portal: &str) -> PgStore {
    let url =
        std::env::var("SEIKIKA_TEST_DATABASE_URL").expect("M2 supplies its disposable Postgres");
    let db = PgStore::connect(&url).await.unwrap();
    publish(&db, POLICY).await;
    for table in [
        "connector_calls",
        "connector_commands",
        "connector_state",
        "connector_control",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM seikika.{table} WHERE portal = $1"
        )))
        .bind(portal)
        .execute(&db.pool)
        .await
        .unwrap();
    }
    db
}

/// Make `policy` the published one.
async fn publish(db: &PgStore, policy: &str) {
    sqlx::query(
        "INSERT INTO seikika.snapshots (snapshot_id, input_version, manifest_hash, summary)
         VALUES ('1.' || $1, 1, $1, '{}') ON CONFLICT DO NOTHING",
    )
    .bind(policy)
    .execute(&db.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO seikika.publication_head (singleton, snapshot_id) VALUES (true, '1.' || $1)
         ON CONFLICT (singleton) DO UPDATE SET snapshot_id = EXCLUDED.snapshot_id",
    )
    .bind(policy)
    .execute(&db.pool)
    .await
    .unwrap();
}

fn candidate<'a>(portal: &'a str, holder: &'a str, ttl: Duration) -> Candidate<'a> {
    Candidate {
        portal,
        holder,
        policy: POLICY,
        format: 1,
        ttl,
    }
}

fn is_conflict<T>(r: &Result<T, StoreError>) -> bool {
    matches!(r, Err(StoreError::Conflict(_)))
}

/// Let the lease of `portal` run out now.
async fn expire(db: &PgStore, portal: &str) {
    sqlx::query(
        "UPDATE seikika.connector_control SET expires_at = clock_timestamp() - interval '1 second'
         WHERE portal = $1",
    )
    .bind(portal)
    .execute(&db.pool)
    .await
    .unwrap();
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn one_candidate_leads_until_its_lease_ends() {
    let db = store("lease").await;
    let (a, b) = (candidate("lease", "a", LONG), candidate("lease", "b", LONG));
    let (first, second) = tokio::join!(db.claim_control(a), db.claim_control(b));
    let (first, second) = (first.unwrap(), second.unwrap());
    assert!(first.is_some() ^ second.is_some(), "{first:?} {second:?}");
    let (leader, other) = if first.is_some() { (a, b) } else { (b, a) };
    let term = first.or(second).unwrap();
    assert!(db.renew_control(leader, term).await.unwrap());
    let view = db.control_view("lease").await.unwrap();
    assert_eq!(view.holder.as_deref(), Some(leader.holder));

    expire(&db, "lease").await;
    assert_eq!(db.control_view("lease").await.unwrap().holder, None);
    let next = db.claim_control(other).await.unwrap().unwrap();
    assert!(next > term);
    assert!(!db.renew_control(leader, term).await.unwrap());
    // Giving up a lease that has moved on takes nothing from the new leader.
    db.release_control("lease", term).await.unwrap();
    let view = db.control_view("lease").await.unwrap();
    assert_eq!(view.holder.as_deref(), Some(other.holder));

    db.release_control("lease", next).await.unwrap();
    assert!(db.claim_control(leader).await.unwrap().is_some());
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn a_former_leader_stores_nothing() {
    let db = store("fence").await;
    let old = db.claim_control(candidate("fence", "a", LONG)).await;
    let old = old.unwrap().unwrap();
    let record = |id: &str| json!({"type": "record", "kind": "doc", "externalId": id, "data": {}});
    db.ingest_as_leader("fence", old, "fence", &[record("before")])
        .await
        .unwrap();
    expire(&db, "fence").await;
    // Nobody else leads yet, so what the old leader has is still current.
    let late = [record("late")];
    let kept = db.ingest_as_leader("fence", old, "fence", &late).await;
    let base = kept.unwrap();
    let new = db.claim_control(candidate("fence", "b", LONG)).await;
    let new = new.unwrap().unwrap();

    let after = [record("after")];
    let refused = db.ingest_as_leader("fence", old, "fence", &after).await;
    assert!(is_conflict(&refused));
    assert!(is_conflict(&db.begin_control("fence", old).await));
    // Nor may it put an older notification over the one the new leader stored.
    let titled = |title: &str| {
        [Change::Put(Notification {
            source: "connector:fence".into(),
            key: "incident".into(),
            recipients: vec!["user:ann".into()],
            excluded: vec![],
            entity: "service:web".into(),
            message: json!({"title": title}),
            kept: false,
        })]
    };
    let newer = db.notify_as_leader("fence", new, &titled("newer")).await;
    newer.unwrap();
    let older = db.notify_as_leader("fence", old, &titled("older")).await;
    assert!(is_conflict(&older));
    let ann = Query {
        reader: "user:ann".into(),
        limit: 9,
        ..Default::default()
    };
    let inbox = db.notifications("fence", &ann).await.unwrap();
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox[0].message["title"], "newer");
    assert_eq!(db.snapshot().await.unwrap().version, base);
    db.ingest_as_leader("fence", new, "fence", &[record("next")])
        .await
        .unwrap();
    let since = db.records_since("fence", "doc", base).await.unwrap();
    assert_eq!(since, ["next"]);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn a_claim_waits_for_a_write_the_former_leader_began() {
    let db = store("begun").await;
    let old = db.claim_control(candidate("begun", "a", LONG)).await;
    let old = old.unwrap().unwrap();
    expire(&db, "begun").await;
    let mut tx = db.begin_control("begun", old).await.unwrap();
    let changes = ControlChanges {
        seq: 4,
        connectors: vec![("github".into(), json!({"n": 1}), None)],
        commands: vec![("cmd_4".into(), json!({"id": "cmd_4"}))],
        forgotten: vec![],
    };
    tx.save(&changes).await.unwrap();
    let other = db.clone();
    let claim =
        tokio::spawn(async move { other.claim_control(candidate("begun", "b", LONG)).await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!claim.is_finished(), "the claim must wait for the write");
    tx.commit().await.unwrap();
    claim.await.unwrap().unwrap().unwrap();
    let state = db.control_state("begun", 0).await.unwrap();
    assert_eq!((state.rev, state.seq), (1, 4));
    assert_eq!(state.connectors.len(), 1);
    assert_eq!(state.commands, [json!({"id": "cmd_4"})]);
    let unchanged = db.control_state("begun", 1).await.unwrap();
    assert!(unchanged.connectors.is_empty() && unchanged.commands.is_empty());
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn only_the_published_policy_and_a_current_format_may_lead() {
    let db = store("eligible").await;
    let mine = candidate("eligible", "a", LONG);
    let other = Candidate {
        policy: "sha256:next-policy",
        ..mine
    };
    assert_eq!(db.claim_control(other).await.unwrap(), None);
    let newer = Candidate { format: 2, ..mine };
    let term = db.claim_control(newer).await.unwrap().unwrap();
    publish(&db, other.policy).await;
    assert!(
        !db.renew_control(newer, term).await.unwrap(),
        "its policy was replaced"
    );
    db.release_control("eligible", term).await.unwrap();
    let older = Candidate { format: 1, ..other };
    assert_eq!(
        db.claim_control(older).await.unwrap(),
        None,
        "an older release must not misread newer state"
    );
    let ready = Candidate { format: 2, ..other };
    assert!(db.claim_control(ready).await.unwrap().is_some());
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn a_call_is_answered_or_withdrawn_never_both() {
    let db = store("calls").await;
    let leader = candidate("calls", "a", LONG);
    let term = db.claim_control(leader).await.unwrap().unwrap();
    for id in ["call_answered", "call_withdrawn"] {
        db.put_call(id, "calls", &json!({"n": 1}), LONG)
            .await
            .unwrap();
    }
    assert_eq!(db.open_calls("calls", &[]).await.unwrap().len(), 2);
    let busy = ["call_answered".to_owned()];
    assert_eq!(db.open_calls("calls", &busy).await.unwrap().len(), 1);

    assert!(db.withdraw_call("call_withdrawn").await.unwrap());
    let mut tx = db.begin_control("calls", term).await.unwrap();
    tx.reply("call_answered", &json!({"ok": true}))
        .await
        .unwrap();
    // The caller gives up while the leader is committing: it must find the reply instead.
    let caller = db.clone();
    let withdraw = tokio::spawn(async move { caller.withdraw_call("call_answered").await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!withdraw.is_finished(), "the withdrawal must wait");
    tx.commit().await.unwrap();
    assert!(!withdraw.await.unwrap().unwrap());
    let reply = db.take_reply("call_answered").await.unwrap();
    assert_eq!(reply, Some(json!({"ok": true})));
    assert_eq!(db.take_reply("call_answered").await.unwrap(), None);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn a_lease_about_to_end_is_not_free() {
    let db = store("ending").await;
    let ending = Duration::from_secs(5);
    let a = db.claim_control(candidate("ending", "a", ending)).await;
    assert!(a.unwrap().is_some());
    let b = db.claim_control(candidate("ending", "b", LONG)).await;
    assert_eq!(b.unwrap(), None);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn a_claim_waits_for_records_the_former_leader_is_storing() {
    let db = store("storing").await;
    let old = db.claim_control(candidate("storing", "a", LONG)).await;
    let old = old.unwrap().unwrap();
    // Holds the records back after the leader's term was checked.
    let mut barrier = db.pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE seikika.raw_records IN SHARE MODE")
        .execute(&mut *barrier)
        .await
        .unwrap();
    let writer = db.clone();
    let storing = tokio::spawn(async move {
        let record = json!({"type": "record", "kind": "doc", "externalId": "begun", "data": {}});
        let batch = [record];
        writer
            .ingest_as_leader("storing", old, "storing", &batch)
            .await
    });
    tokio::time::timeout(Duration::from_secs(10), async {
        let waits = "SELECT EXISTS (SELECT FROM pg_locks
             WHERE NOT granted AND relation = 'seikika.raw_records'::regclass)";
        while !sqlx::query_scalar::<_, bool>(waits)
            .fetch_one(&db.pool)
            .await
            .unwrap()
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the leader must reach the records");
    expire(&db, "storing").await;
    let other = db.clone();
    let claim =
        tokio::spawn(async move { other.claim_control(candidate("storing", "b", LONG)).await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!claim.is_finished(), "the claim must wait for the records");
    barrier.rollback().await.unwrap();
    storing.await.unwrap().unwrap();
    assert!(claim.await.unwrap().unwrap().unwrap() > old);
}
