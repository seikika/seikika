//! Which policy may take over a database by itself (docs/design/policy-rollouts.md). M2 runs this
//! with a disposable PostgreSQL. Each case makes a database of its own there.
use seikika_store::{PgStore, Publication, pg::PublicationHead};
use serde_json::json;

async fn database(name: &str) -> PgStore {
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL").expect("M2 supplies its PostgreSQL URL");
    let admin = sqlx::PgPool::connect(&url).await.unwrap();
    // A constant of this file.
    for statement in ["DROP DATABASE IF EXISTS", "CREATE DATABASE"] {
        let statement = format!("{statement} {name}");
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(&admin)
            .await
            .unwrap();
    }
    let (server, _) = url.rsplit_once('/').unwrap();
    PgStore::connect(&format!("{server}/{name}")).await.unwrap()
}

/// How an instance publishes its policy.
#[derive(Clone, Copy)]
enum By<'a> {
    /// It may take over when its policy is new.
    Itself,
    /// The operator approved the replacement of this policy.
    Approval(&'a str),
}

/// An instance with `policy` starts, sees what is served and publishes. Returns what is then
/// served.
async fn start(db: &PgStore, policy: &str, by: By<'_>) -> String {
    let seen = db.published_snapshot().await.unwrap();
    publish(db, policy, by, seen.as_ref()).await
}

async fn publish(db: &PgStore, policy: &str, by: By<'_>, seen: Option<&PublicationHead>) -> String {
    let digests = [policy.to_owned()];
    let (new_policy, replaces_policy) = match by {
        By::Itself => (Some(&digests[..]), None),
        By::Approval(replaced) => (None, Some(replaced)),
    };
    db.publish(&Publication {
        snapshot_id: &format!("1.{policy}"),
        input_version: 1,
        manifest_hash: policy,
        replaces_policy,
        new_policy,
        summary: &json!({}),
        added: &[],
        removed: &[],
        full: true,
        previous_snapshot: seen,
        all: &[],
        audit_days: 400,
        audit_readers: &[],
    })
    .await
    .unwrap();
    let head = db.published_snapshot().await.unwrap().unwrap();
    head.policy_hash().unwrap().to_owned()
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn a_replaced_policy_returns_only_with_an_approval() {
    let db = database("served_policies").await;
    assert_eq!(start(&db, "a", By::Itself).await, "a");
    assert_eq!(start(&db, "b", By::Itself).await, "b");
    // Old instances restart in every order, among those of a newer version.
    for old in ["a", "a", "b"] {
        assert_eq!(start(&db, old, By::Itself).await, "b");
    }
    assert_eq!(start(&db, "c", By::Itself).await, "c");
    for old in ["b", "a", "b", "c"] {
        assert_eq!(start(&db, old, By::Itself).await, "c");
    }
    assert_eq!(start(&db, "a", By::Approval("b")).await, "c");
    assert_eq!(start(&db, "a", By::Approval("c")).await, "a");
    // What was served before that return stays replaced too.
    for old in ["b", "c"] {
        assert_eq!(start(&db, old, By::Itself).await, "a");
    }
    assert!(db.served_before(&["c".into()]).await.unwrap());
    assert!(!db.served_before(&["d".into()]).await.unwrap());
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn new_policies_that_start_together_do_not_alternate() {
    let db = database("served_together").await;
    start(&db, "a", By::Itself).await;
    let seen = db.published_snapshot().await.unwrap();
    assert_eq!(publish(&db, "b", By::Itself, seen.as_ref()).await, "b");
    // It prepared while `a` was served, and is new all the same.
    assert_eq!(publish(&db, "c", By::Itself, seen.as_ref()).await, "c");
    assert_eq!(start(&db, "b", By::Itself).await, "c");
    let mut racing = tokio::task::JoinSet::new();
    for n in 0..8 {
        let db = db.clone();
        racing.spawn(async move {
            for _ in 0..3 {
                start(&db, &format!("racer{n}"), By::Itself).await;
            }
        });
    }
    racing.join_all().await;
    let last = start(&db, "c", By::Itself).await;
    assert!(last.starts_with("racer"));
    for n in 0..8 {
        assert_eq!(start(&db, &format!("racer{n}"), By::Itself).await, last);
    }
}

/// An older release approves its way back and writes nothing to the table of served policies.
#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn what_an_older_release_served_counts_as_served() {
    let db = database("served_by_older").await;
    start(&db, "a", By::Itself).await;
    start(&db, "b", By::Itself).await;
    start(&db, "older", By::Approval("b")).await;
    sqlx::query("DELETE FROM seikika.served_policies")
        .execute(&db.pool)
        .await
        .unwrap();
    // Instances of `b` still run. They leave the older release alone.
    assert_eq!(start(&db, "b", By::Itself).await, "older");
    assert_eq!(start(&db, "c", By::Itself).await, "c");
    // Its snapshots are gone some day, and it stays known.
    db.prune_history(1).await.unwrap();
    for old in ["a", "b", "older"] {
        assert_eq!(start(&db, old, By::Itself).await, "c");
    }
}
