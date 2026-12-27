//! The inbox contract, held by both backends: the file kept without a database and, in
//! `scripts/m2-acceptance.sh`, a disposable PostgreSQL. One script must read the same from each.
use seikika_store::notifications::delivery::{Channel, Delivery, Outcome};
use seikika_store::notifications::{
    Change, Entry, FileInbox, Notification, Query, RETENTION_DAYS, Settings, SettingsChange,
};
use seikika_store::{PgStore, StoreError};
use serde_json::{Value, json};
use std::time::Duration;

enum Inbox {
    File(FileInbox),
    Postgres(Box<PgStore>),
}

impl Inbox {
    async fn send(&self, changes: &[Change]) {
        match self {
            Self::File(f) => f.notify("org", changes),
            Self::Postgres(p) => p.notify("org", changes).await,
        }
        .unwrap();
    }

    async fn read(&self, q: &Query) -> Vec<Entry> {
        match self {
            Self::File(f) => f.list(q),
            Self::Postgres(p) => p.notifications("org", q).await,
        }
        .unwrap()
    }

    async fn mark(&self, reader: &str, seen: &[Entry], read: bool) {
        let seen: Vec<_> = seen.iter().map(|e| (e.id.clone(), e.revision)).collect();
        match self {
            Self::File(f) => f.mark(reader, &seen, read),
            Self::Postgres(p) => p.mark_notifications("org", reader, &seen, read).await,
        }
        .unwrap();
    }
}

fn put(key: &str, to: &[&str], title: &str) -> Notification {
    Notification {
        source: "connector:pager".into(),
        key: key.into(),
        recipients: to.iter().map(|t| (*t).to_owned()).collect(),
        excluded: vec![],
        entity: format!("service:{key}"),
        message: json!({"title": title}),
        kept: false,
    }
}

fn reader(user: &str) -> Query {
    Query {
        reader: user.into(),
        limit: 50,
        ..Default::default()
    }
}

fn titles(entries: &[Entry]) -> Vec<&str> {
    entries
        .iter()
        .map(|e| e.message["title"].as_str().unwrap())
        .collect()
}

async fn muting(inbox: &Inbox) {
    let change = |mute: &[&str], unmute: &[&str], email| {
        let list = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect();
        SettingsChange {
            mute: list(mute),
            unmute: list(unmute),
            email,
        }
    };
    let set = async |c: &SettingsChange| {
        match inbox {
            Inbox::File(f) => f.change_settings("user:Ann", c),
            Inbox::Postgres(p) => p.change_notification_settings("org", "user:Ann", c).await,
        }
        .unwrap()
    };
    let get = async |reader: &str| {
        match inbox {
            Inbox::File(f) => f.settings(reader),
            Inbox::Postgres(p) => p.notification_settings("org", reader).await,
        }
        .unwrap()
    };
    assert_eq!(get("user:ann").await, Settings::default());
    assert!(Settings::default().email);
    set(&change(&["connector:pager", "connector:a"], &[], None)).await;
    let after = set(&change(&["connector:pager"], &["connector:a"], Some(false))).await;
    assert_eq!(after.muted, ["connector:pager"]);
    assert!(!after.email);
    // What a change leaves out stays, whatever the case of the reader's id.
    assert_eq!(set(&SettingsChange::default()).await, after);
    assert_eq!(get("user:ANN").await, after);
    assert_eq!(get("user:bob").await, Settings::default());

    let noisy = ["m1", "m2"].map(|key| Change::Put(put(key, &["user:ann"], key)));
    inbox.send(&noisy).await;
    let all = inbox.read(&reader("user:ann")).await;
    let one = Query {
        only: Some(all[0].id.clone()),
        ..reader("user:ann")
    };
    assert_eq!(inbox.read(&one).await, all[..1]);
    let mut announced = put("m3", &["user:ann"], "m3");
    announced.message["event"] = json!("announcement");
    inbox.send(&[Change::Put(announced)]).await;
    let announcements = Query {
        event: Some("announcement".into()),
        ..reader("user:ann")
    };
    assert_eq!(titles(&inbox.read(&announcements).await), ["m3"]);
    let quiet = Query {
        muted: after.muted,
        ..one
    };
    assert_eq!(inbox.read(&quiet).await, []);
}

async fn addressing(inbox: &Inbox) {
    let hidden = Notification {
        excluded: vec!["user:Ann".into()],
        ..put("d", &["everyone"], "not ann")
    };
    inbox
        .send(&[
            Change::Put(put("a", &["user:Ann"], "ann")),
            Change::Put(put("b", &["group:sre"], "sre")),
            Change::Put(put("c", &["owner"], "owner")),
            Change::Put(hidden),
        ])
        .await;
    let addressed = match inbox {
        Inbox::File(f) => f.addresses(),
        Inbox::Postgres(p) => p.notification_addresses("org").await,
    }
    .unwrap();
    assert_eq!(addressed.groups, ["group:sre"]);
    assert_eq!(addressed.owned, ["service:c"]);

    assert_eq!(titles(&inbox.read(&reader("user:ann")).await), ["ann"]);
    let bob = Query {
        groups: vec!["group:sre".into()],
        owned: vec!["service:c".into(), "service:a".into()],
        ..reader("user:bob")
    };
    let all = inbox.read(&bob).await;
    assert_eq!(
        titles(&all),
        ["not ann", "owner", "sre"],
        "owning service:a does not reach a notification addressed to ann"
    );
    let one = Query {
        limit: 1,
        before: Some(all[0].revision),
        ..bob
    };
    assert_eq!(titles(&inbox.read(&one).await), ["owner"]);
}

async fn reading(inbox: &Inbox) {
    let unread = Query {
        unread_only: true,
        ..reader("user:ann")
    };
    let first = inbox.read(&unread).await;
    inbox.mark("user:ANN", &first, true).await;
    assert!(inbox.read(&unread).await.is_empty());
    assert!(inbox.read(&reader("user:ann")).await[0].read);

    // The same message again, and a new address for it, say nothing new.
    inbox
        .send(&[Change::Put(put("a", &["user:ann", "user:cat"], "ann"))])
        .await;
    assert!(inbox.read(&unread).await.is_empty());
    let cat = inbox.read(&reader("user:cat")).await;
    assert_eq!(cat[1].revision, first[0].revision);
    assert!(!cat[1].read, "a read mark is one person's");

    // A changed message is unread again, and an old page cannot mark it.
    inbox
        .send(&[Change::Put(put("a", &["user:ann"], "ann, worse"))])
        .await;
    inbox.mark("user:ann", &first, true).await;
    let changed = inbox.read(&unread).await;
    assert_eq!(titles(&changed), ["ann, worse"]);
    assert_eq!(changed[0].id, first[0].id);
    // Nor can a revision that does not exist yet.
    let mut ahead = changed.clone();
    ahead[0].revision += 1_000_000;
    inbox.mark("user:ann", &ahead, true).await;
    inbox
        .send(&[Change::Put(put("a", &["user:ann"], "ann, over"))])
        .await;
    assert_eq!(titles(&inbox.read(&unread).await), ["ann, over"]);

    let last = inbox.read(&unread).await;
    inbox.mark("user:ann", &last, true).await;
    inbox.mark("user:ann", &last, false).await;
    assert_eq!(inbox.read(&unread).await.len(), 1, "marked unread again");

    let gone = Change::Withdraw {
        source: "connector:pager".into(),
        key: "a".into(),
    };
    let other = Change::Withdraw {
        source: "connector:other".into(),
        key: "a".into(),
    };
    inbox.send(&[other]).await;
    assert_eq!(inbox.read(&unread).await.len(), 1, "another sender's key");
    inbox.send(&[gone]).await;
    assert!(inbox.read(&unread).await.is_empty());
}

#[tokio::test]
async fn the_file_inbox_keeps_the_contract() {
    let dir = tempfile::tempdir().unwrap();
    let inbox = Inbox::File(FileInbox::new(dir.path()));
    addressing(&inbox).await;
    reading(&inbox).await;
    muting(&inbox).await;
}

#[test]
fn processes_sharing_the_file_lose_nothing_and_send_once() {
    let dir = tempfile::tempdir().unwrap();
    std::thread::scope(|scope| {
        for worker in 0..4 {
            let inbox = FileInbox::new(dir.path());
            scope.spawn(move || {
                for n in 0..5 {
                    let own = put(&format!("{worker}-{n}"), &["everyone"], "own");
                    let shared = put("shared", &["everyone"], "shared");
                    inbox
                        .notify("org", &[Change::Put(own), Change::Put(shared)])
                        .unwrap();
                }
            });
        }
    });
    let all = FileInbox::new(dir.path())
        .list(&reader("user:ann"))
        .unwrap();
    assert_eq!(all.len(), 21);
}

#[test]
fn old_notifications_are_dropped_unless_they_are_held_open() {
    let dir = tempfile::tempdir().unwrap();
    let inbox = FileInbox::new(dir.path());
    let held = Notification {
        kept: true,
        ..put("held", &["everyone"], "held")
    };
    let sent = [put("old", &["everyone"], "old"), held].map(Change::Put);
    inbox.notify("org", &sent).unwrap();
    let path = dir.path().join("notifications.json");
    let mut doc: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    for n in doc["notifications"].as_object_mut().unwrap().values_mut() {
        let at = n["at"].as_i64().unwrap();
        n["at"] = json!(at - i64::from(RETENTION_DAYS + 1) * 86_400);
    }
    std::fs::write(&path, doc.to_string()).unwrap();
    inbox
        .notify("org", &[Change::Put(put("new", &["everyone"], "new"))])
        .unwrap();
    inbox.expire().unwrap();
    let left = inbox.list(&reader("user:ann")).unwrap();
    assert_eq!(titles(&left), ["new", "held"]);
}

#[test]
fn a_damaged_file_is_an_error_not_an_empty_inbox() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("notifications.json"), "{").unwrap();
    let inbox = FileInbox::new(dir.path());
    assert!(matches!(
        inbox.list(&reader("user:ann")),
        Err(StoreError::Io(_))
    ));
    let sent = [Change::Put(put("a", &["everyone"], "a"))];
    assert!(inbox.notify("org", &sent).is_err());
}

async fn database() -> PgStore {
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL").expect("a disposable PostgreSQL URL");
    let db = PgStore::connect(&url).await.unwrap();
    sqlx::raw_sql(
        "DELETE FROM seikika.notifications; DELETE FROM seikika.notification_channels;
         DELETE FROM seikika.notification_settings",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    db
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn the_postgres_inbox_keeps_the_contract() {
    let db = database().await;
    // Another portal in the same database shares nothing, though its sender uses the same key.
    let theirs = [Change::Put(put("a", &["everyone"], "theirs"))];
    db.notify("other", &theirs).await.unwrap();
    let inbox = Inbox::Postgres(Box::new(db));
    addressing(&inbox).await;
    reading(&inbox).await;
    muting(&inbox).await;
    let Inbox::Postgres(db) = inbox else {
        unreachable!()
    };
    let left = db.notifications("other", &reader("user:ann")).await;
    assert_eq!(titles(&left.unwrap()), ["theirs"]);

    let held = Notification {
        kept: true,
        ..put("held", &["everyone"], "held")
    };
    db.notify(
        "expiry",
        &[put("old", &["everyone"], "old"), held].map(Change::Put),
    )
    .await
    .unwrap();
    sqlx::query("UPDATE seikika.notifications SET at = at - make_interval(days => 91)")
        .execute(&db.pool)
        .await
        .unwrap();
    assert_eq!(db.expire_notifications("expiry").await.unwrap(), 1);
    let left = db.notifications("expiry", &reader("user:ann")).await;
    assert_eq!(titles(&left.unwrap()), ["held"]);
}

/// Instances that report the same thing at once leave one notification, and revisions become
/// visible in order, so a reader who has seen one revision has seen every lower one.
#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn instances_sending_together_send_once_and_in_order() {
    let db = database().await;
    let senders: Vec<_> = (0..4)
        .map(|worker| {
            let db = PgStore::from_pool(db.pool.clone());
            tokio::spawn(async move {
                for n in 0..25 {
                    let own = put(&format!("{worker}-{n}"), &["everyone"], "own");
                    let shared = put("shared", &["everyone"], "shared");
                    db.notify("org", &[Change::Put(own), Change::Put(shared)])
                        .await
                        .unwrap();
                }
            })
        })
        .collect();
    let all = Query {
        limit: 1000,
        ..reader("user:ann")
    };
    let mut seen = std::collections::BTreeSet::new();
    while !senders.iter().all(tokio::task::JoinHandle::is_finished) {
        let newest = seen.last().copied().unwrap_or(0);
        for e in db.notifications("org", &all).await.unwrap() {
            assert!(
                seen.contains(&e.revision) || e.revision > newest,
                "{} appeared after {newest}",
                e.revision
            );
            seen.insert(e.revision);
        }
    }
    for sender in senders {
        sender.await.unwrap();
    }
    assert_eq!(db.notifications("org", &all).await.unwrap().len(), 101);
}

fn channel(name: &str, repeatable: bool) -> Channel {
    Channel {
        name: name.into(),
        repeatable,
    }
}

const LEASE: Duration = Duration::from_secs(60);

/// Queue everything new for one reader, as a channel's worker would.
async fn queue(db: &PgStore, name: &str) -> bool {
    let unsent = db
        .unsent_notifications("org", name, Duration::ZERO)
        .await
        .unwrap();
    let to: Vec<_> = unsent
        .notifications
        .iter()
        .map(|n| (n.id.clone(), n.revision, "user:ann".to_owned()))
        .collect();
    db.queue_deliveries("org", name, &unsent, &to)
        .await
        .unwrap()
}

/// The claims of an instance that died come to an end.
async fn end_claims(db: &PgStore) {
    sqlx::query("UPDATE seikika.notification_deliveries SET due = now() WHERE state = 'sending'")
        .execute(&db.pool)
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn instances_share_each_delivery_once() {
    let db = database().await;
    let before = [Change::Put(put("before", &["user:ann"], "before"))];
    db.notify("org", &before).await.unwrap();
    let start = db
        .unsent_notifications("org", "webhook:w", Duration::ZERO)
        .await
        .unwrap();
    assert_eq!(start.notifications, [], "a new channel sends no history");

    db.start_channel("org", "email").await.unwrap();
    db.notify("org", &[Change::Put(put("early", &["user:ann"], "early"))])
        .await
        .unwrap();
    db.start_channel("org", "email").await.unwrap();
    let early = db
        .unsent_notifications("org", "email", Duration::ZERO)
        .await
        .unwrap();
    assert_eq!(
        early.notifications.len(),
        1,
        "sent after the channel started"
    );
    let looked_at = db
        .unsent_notifications("org", "webhook:w", Duration::ZERO)
        .await
        .unwrap();
    db.queue_deliveries("org", "webhook:w", &looked_at, &[])
        .await
        .unwrap();

    let sent: Vec<_> = (0..40)
        .map(|n| Change::Put(put(&format!("n{n}"), &["user:ann"], "t")))
        .collect();
    db.notify("org", &sent).await.unwrap();
    let hour = Duration::from_secs(3600);
    let resting = db.unsent_notifications("org", "webhook:w", hour).await;
    assert_eq!(resting.unwrap().notifications, [], "too new to send");
    let workers: Vec<_> = (0..4)
        .map(|_| {
            let db = PgStore::from_pool(db.pool.clone());
            tokio::spawn(async move {
                let mut claimed = Vec::new();
                let webhook = [channel("webhook:w", true)];
                queue(&db, "webhook:w").await;
                while let [first, rest @ ..] = &db
                    .claim_deliveries("org", &webhook, 3, LEASE)
                    .await
                    .unwrap()[..]
                {
                    for d in std::iter::once(first).chain(rest) {
                        db.finish_delivery(d, &Outcome::Sent).await.unwrap();
                        claimed.push(d.id.clone());
                    }
                }
                claimed
            })
        })
        .collect();
    let mut claimed = Vec::new();
    for worker in workers {
        claimed.extend(worker.await.unwrap());
    }
    let distinct: std::collections::BTreeSet<_> = claimed.iter().collect();
    assert_eq!((claimed.len(), distinct.len()), (40, 40));
    // Withdrawing a message does not take it out of the hourly limit.
    let withdrawn = Change::Withdraw {
        source: "connector:alerts".into(),
        key: "n0".into(),
    };
    db.notify("org", &[withdrawn]).await.unwrap();
    let hour = async || db.sent_last_hour("org", "webhook:w", "user:ann").await;
    assert_eq!(hour().await.unwrap(), 40);
    let days = "UPDATE seikika.notification_deliveries SET changed = now() - interval '3 days'
                WHERE id = (SELECT min(id) FROM seikika.notification_deliveries)";
    let aged = sqlx::query(days).execute(&db.pool).await.unwrap();
    assert!(aged.rows_affected() > 0);
    db.expire_notifications("org").await.unwrap();
    let old = "SELECT count(*) FROM seikika.notification_deliveries
               WHERE changed < now() - interval '1 day'";
    let old: i64 = sqlx::query_scalar(old).fetch_one(&db.pool).await.unwrap();
    assert_eq!(old, 0, "two days are enough");
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn an_interrupted_delivery_repeats_only_where_the_receiver_can_tell() {
    let db = database().await;
    let both = [channel("webhook:w", true), channel("email", false)];
    for c in &both {
        db.unsent_notifications("org", &c.name, Duration::ZERO)
            .await
            .unwrap();
    }
    db.notify("org", &[Change::Put(put("a", &["user:ann"], "a"))])
        .await
        .unwrap();
    for c in &both {
        assert!(queue(&db, &c.name).await);
    }
    let claim = async || {
        let mut found: Vec<Delivery> = db.claim_deliveries("org", &both, 9, LEASE).await.unwrap();
        found.sort_by(|a, b| a.channel.cmp(&b.channel));
        found
    };
    let first = claim().await;
    assert_eq!(first.len(), 2);
    assert_eq!(claim().await, [], "claimed");
    end_claims(&db).await;
    let again = claim().await;
    assert_eq!(again.len(), 1);
    assert_eq!(
        (again[0].channel.as_str(), again[0].attempt),
        ("webhook:w", 2)
    );

    // The first instance's late result does not end the second one's claim.
    db.finish_delivery(&first[1], &Outcome::Sent).await.unwrap();
    let retry = Outcome::Retry("no connection".into(), Duration::ZERO);
    db.finish_delivery(&again[0], &retry).await.unwrap();
    let status = db.delivery_status("org").await.unwrap();
    assert_eq!(
        (status[0].channel.as_str(), status[0].unknown),
        ("email", 1)
    );
    assert_eq!((status[1].waiting, status[1].sent), (1, 0));
    assert_eq!(status[1].problem.as_deref(), Some("no connection"));

    // Withdrawn before it was sent, so there is nothing left to send.
    db.notify(
        "org",
        &[Change::Withdraw {
            source: "connector:pager".into(),
            key: "a".into(),
        }],
    )
    .await
    .unwrap();
    assert_eq!(claim().await, []);
}
