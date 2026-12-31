//! The audit log in PostgreSQL. M2 runs these with its own disposable database.
use seikika_store::audit::{Actor, Event, Outcome, Select, Stored};
use seikika_store::{PgStore, Publication, Revocation, StoreError};
use serde_json::json;

async fn store() -> PgStore {
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL")
        .expect("M2 supplies its disposable PostgreSQL URL");
    PgStore::connect(&url).await.unwrap()
}

/// The tests share a database, so each has a target of its own.
fn event(target: &str, name: &str, who: &str) -> Event {
    let mut event = Event::new(name, Outcome::Success);
    event.target = Some(target.into());
    event.actor = Some(Actor {
        user: Some(who.into()),
        method: "session".into(),
        ..Actor::default()
    });
    event
}

/// A database of its own, for what others would notice.
async fn alone(name: &str) -> PgStore {
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL").unwrap();
    let db = store().await;
    for sql in [
        format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"),
        format!("CREATE DATABASE {name}"),
    ] {
        run(&db, &sql).await;
    }
    let (server, _) = url.rsplit_once('/').unwrap();
    PgStore::connect(&format!("{server}/{name}")).await.unwrap()
}

async fn run(db: &PgStore, sql: &str) {
    let sql = sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_owned()));
    sql.execute(&db.pool).await.unwrap();
}

type Tuple = (String, String, String);

/// Make `all` what holds, as snapshot `version` of `policy`.
async fn publish(
    db: &PgStore,
    version: u64,
    policy: &str,
    days: u16,
    all: &[Tuple],
) -> Result<Option<seikika_store::Installation>, StoreError> {
    let head = db.published_snapshot().await.unwrap();
    let replaces = head.as_ref().and_then(|head| head.policy_hash());
    let publication = Publication {
        snapshot_id: &format!("{version}.{policy}"),
        input_version: version,
        manifest_hash: policy,
        replaces_policy: replaces,
        new_policy: None,
        summary: &json!({}),
        added: &[],
        removed: &[],
        full: true,
        previous_snapshot: head.as_ref(),
        all,
        audit_days: days,
        audit_readers: &[],
    };
    db.publish_installing(&publication).await
}

fn admin(who: &str) -> Tuple {
    ("portal:p".into(), "admin".into(), format!("user:{who}"))
}

async fn newest(db: &PgStore) -> Vec<Stored> {
    let select = Select {
        limit: 100,
        ..Select::default()
    };
    db.audit(&select).await.unwrap()
}

fn names(stored: &[Stored]) -> Vec<&str> {
    let names = stored.iter().map(|s| s.doc["event"].as_str());
    names.map(Option::unwrap).collect()
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn events_are_read_by_what_they_say_and_from_a_place() {
    let db = alone("audit_select_tests").await;
    let target = "thing:selected";
    let mut refused = event(target, "c", "user:ann");
    refused.outcome = Outcome::Refused;
    refused.at = "2020-01-01T00:00:00.000Z".into();
    let events = [
        refused,
        event(target, "a", "user:ann"),
        event(target, "b", "user:bo"),
    ];
    db.add_audit(&events).await.unwrap();
    // A retry whose first try was stored after all.
    db.add_audit(&events[1..]).await.unwrap();

    let all = Select {
        target: Some(target),
        limit: 10,
        ..Select::default()
    };
    let read = async |select: &Select<'_>| db.audit(select).await.unwrap();
    let newest = read(&all).await;
    assert_eq!(names(&newest), ["b", "a", "c"]);
    let stored: Event = serde_json::from_value(newest[2].doc.clone()).unwrap();
    assert_eq!(stored, events[0]);

    let first = newest[2].seq;
    let after = Select {
        after: Some(first),
        ..all.clone()
    };
    assert_eq!(names(&read(&after).await), ["a", "b"]);
    let before = Select {
        before: Some(newest[0].seq),
        limit: 1,
        ..all.clone()
    };
    assert_eq!(names(&read(&before).await), ["a"]);
    let hers = Select {
        actor: Some("user:ann"),
        outcome: Some("refused"),
        ..all.clone()
    };
    assert_eq!(names(&read(&hers).await), ["c"]);
    let old = Select {
        since: Some("2020-01-01T00:00:00Z"),
        until: Some("2020-01-02T00:00:00Z"),
        ..all.clone()
    };
    assert_eq!(names(&read(&old).await), ["c"]);
    let named = Select {
        event: Some("a"),
        ..all
    };
    assert_eq!(names(&read(&named).await), ["a"]);
}

/// Somebody who reads on from the last place they saw must not miss an event of a slower writer.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn a_reader_who_goes_on_from_a_place_misses_nothing() {
    let db = store().await;
    let target = "thing:followed";
    const WRITERS: usize = 6;
    const EACH: usize = 40;
    let writers: Vec<_> = (0..WRITERS)
        .map(|n| {
            let db = db.clone();
            tokio::spawn(async move {
                for _ in 0..EACH {
                    let of = [
                        event(target, "a", &format!("user:{n}")),
                        event(target, "b", "x"),
                    ];
                    db.add_audit(&of).await.unwrap();
                }
            })
        })
        .collect();
    let (mut place, mut seen) = (0, 0);
    let wanted = WRITERS * EACH * 2;
    let follow = async {
        while seen < wanted {
            let select = Select {
                after: Some(place),
                target: Some(target),
                limit: 7,
                ..Select::default()
            };
            let found = db.audit(&select).await.unwrap();
            seen += found.len();
            place = found.last().map_or(place, |last| last.seq);
        }
    };
    let ended = tokio::time::timeout(std::time::Duration::from_secs(30), follow).await;
    assert!(ended.is_ok(), "saw {seen} of {wanted}");
    for writer in writers {
        writer.await.unwrap();
    }
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn an_access_token_leaves_who_made_it_and_never_itself() {
    let db = store().await;
    let hash = "0123456789abcdef0123456789abcdef";
    db.create_token(
        hash,
        "ann",
        Some("a private label"),
        Some("read"),
        Some(4_102_444_800),
    )
    .await
    .unwrap();
    let revoked = db.revoke_token(hash).await.unwrap();
    assert_eq!(revoked, Revocation::Recorded);
    // It is revoked already, so nothing happens.
    let revoked = db.revoke_token(hash).await.unwrap();
    assert_eq!(revoked, Revocation::NotActive);
    let select = Select {
        target: Some("token:0123456789ab"),
        limit: 10,
        ..Select::default()
    };
    let found = db.audit(&select).await.unwrap();
    assert_eq!(names(&found), ["token.revoke", "token.create"]);
    let created = &found[1].doc;
    assert_eq!(created["actor"]["method"], "database");
    assert_eq!(created["actor"]["subject"], "postgres");
    let detail = &created["detail"];
    let told = [&detail["subject"], &detail["scope"], &detail["expires_at"]];
    assert_eq!(
        told,
        [&json!("ann"), &json!("read"), &json!(4_102_444_800_u64)]
    );
    let text = json!([found[0].doc, found[1].doc]).to_string();
    assert!(!text.contains(hash) && !text.contains("private"), "{text}");

    // A token that could not be stored was not created.
    assert!(db.create_token(hash, "bo", None, None, None).await.is_err());
    assert_eq!(db.audit(&select).await.unwrap().len(), 2);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn old_events_are_removed_and_the_places_stay() {
    // Another test's events would be removed too.
    let db = alone("audit_expiry_tests").await;
    let mut old = event("thing:expired", "old", "user:ann");
    old.at = "2020-01-01T00:00:00.000Z".into();
    let events = ["new", "token.create"];
    let events = events.map(|name| event("thing:expired", name, "user:ann"));
    db.add_audit(&[old]).await.unwrap();
    db.add_audit(&events).await.unwrap();
    // An instance whose policy is not served has no say in how long the log is kept.
    assert_eq!(db.expire_audit(0, "ours").await.unwrap(), 0);
    publish(&db, 1, "ours", 30, &[]).await.unwrap().unwrap();
    assert_eq!(db.expire_audit(0, "another").await.unwrap(), 0);

    assert_eq!(db.expire_audit(30, "ours").await.unwrap(), 1);
    let left = newest(&db).await;
    assert_eq!(names(&left), ["policy.change", "token.create", "new"]);
    // A portal that keeps no log still has these two.
    assert_eq!(db.expire_audit(0, "ours").await.unwrap(), 1);
    assert_eq!(names(&newest(&db).await), ["policy.change", "token.create"]);
    db.add_audit(&[event("thing:expired", "newer", "user:ann")])
        .await
        .unwrap();
    assert!(newest(&db).await[0].seq > left[0].seq);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn rights_are_taken_away_also_when_the_log_cannot_be_written() {
    let db = alone("audit_broken_tests").await;
    let both = [admin("ann"), admin("bo")];
    publish(&db, 1, "p", 400, &both).await.unwrap().unwrap();
    db.create_token("0123456789abcdef", "ann", None, None, None)
        .await
        .unwrap();
    let before = newest(&db).await.len();

    run(&db, "ALTER TABLE seikika.audit RENAME TO audit_away").await;
    let done = publish(&db, 2, "p", 400, &both[..1]).await.unwrap();
    let done = done.unwrap();
    assert!(done.installed && done.audited.is_empty());
    assert_eq!(
        done.unrecorded[0].detail["withdrawn"],
        json!(["user:bo admin portal:p"])
    );
    let head = db.published_snapshot().await.unwrap().unwrap();
    assert_eq!(head.snapshot_id, "2.p");
    let revoked = db.revoke_token("0123456789abcdef").await.unwrap();
    assert_eq!(revoked, Revocation::Unrecorded);
    // Nothing is given that the log could not name.
    let created = db.create_token("fedcba9876543210", "bo", None, None, None);
    assert!(created.await.is_err());
    assert_eq!(db.tokens(None).await.unwrap().len(), 1);
    run(&db, "ALTER TABLE seikika.audit_away RENAME TO audit").await;

    // The same while somebody holds the table, and nobody waits long for it.
    let mut holder = db.pool.begin().await.unwrap();
    sqlx::raw_sql("LOCK TABLE seikika.audit")
        .execute(&mut *holder)
        .await
        .unwrap();
    let waited = std::time::Instant::now();
    let done = publish(&db, 3, "p", 400, &both).await.unwrap().unwrap();
    assert_eq!(done.unrecorded.len(), 1);
    assert!(waited.elapsed() < std::time::Duration::from_secs(5));
    // Another instance or command can start meanwhile.
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL").unwrap();
    let (server, _) = url.rsplit_once('/').unwrap();
    let url = format!("{server}/audit_broken_tests");
    PgStore::connect(&url).await.unwrap();
    holder.rollback().await.unwrap();
    assert_eq!(newest(&db).await.len(), before);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn switching_the_log_off_is_the_last_thing_in_it() {
    let db = alone("audit_off_tests").await;
    publish(&db, 1, "on", 400, &[]).await.unwrap().unwrap();
    let done = publish(&db, 2, "off", 0, &[admin("ann")]).await.unwrap();
    // Both are printed, and one is stored.
    assert_eq!(done.unwrap().audited.len(), 2);
    let stored = newest(&db).await;
    assert_eq!(names(&stored), ["policy.change", "policy.change"]);
    assert_eq!(stored[0].doc["detail"]["audit_days"], 0);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn one_event_that_the_database_refuses_does_not_hold_up_the_others() {
    let db = alone("audit_refused_tests").await;
    run(
        &db,
        "ALTER TABLE seikika.audit ADD CHECK (event <> 'poison')",
    )
    .await;
    let mut events = ["a", "poison", "b"].map(|name| event("thing:x", name, "user:ann"));
    events[1].count = 3;
    assert_eq!(db.add_audit(&events).await.unwrap(), 3);
    assert_eq!(names(&newest(&db).await), ["b", "a"]);
}
