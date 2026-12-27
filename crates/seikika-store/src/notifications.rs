//! The portal's inbox (docs/design/notifications.md §8): what a sender may write, and what a
//! reader's addresses select, in Postgres ([`crate::PgStore`]) or in one file ([`FileInbox`]).
//!
//! A notification is one row per `(portal, source, key)`. Writing the same one again changes
//! nothing, so a retry, a resent batch or a second instance never notifies twice. Rows are addressed,
//! not copied per person: the host resolves a reader's groups and owned entities, and checks what
//! they may see, on each read.

use crate::StoreError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[cfg(feature = "postgres")]
pub mod delivery;
mod settings;
pub use settings::{Settings, SettingsChange};

/// Addressed to everyone who may view the entity.
pub const EVERYONE: &str = "everyone";
/// Addressed to whoever owns the entity when the notification is read.
pub const OWNER: &str = "owner";
/// The newest notifications kept for one connector. Older ones are dropped.
pub const KEPT_PER_CONNECTOR: i64 = 2000;
/// Days a notification is kept, unless its sender still holds it open (`kept`).
pub const RETENTION_DAYS: i32 = 90;

/// One notification as its sender writes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Notification {
    /// `portal`, or `connector:<name>`.
    pub source: String,
    /// The sender's own key: the same key is the same notification.
    pub key: String,
    /// `user:<id>`, `group:<id>`, [`OWNER`] or [`EVERYONE`].
    pub recipients: Vec<String>,
    /// People who are not notified though an address covers them.
    pub excluded: Vec<String>,
    /// The entity it is about; only people who may view it see the notification.
    pub entity: String,
    /// What the reader sees. A change makes the notification new again; a change of address alone
    /// does not.
    pub message: Value,
    /// Kept past the retention period, until the sender withdraws it.
    pub kept: bool,
}

/// One write to the inbox.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Send, or replace the notification with the same source and key.
    Put(Notification),
    /// Take back the notification with this source and key, if there is one.
    Withdraw { source: String, key: String },
}

/// A stored notification, as one reader finds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: String,
    pub source: String,
    /// Orders notifications, newest highest, and names the version that was read.
    pub revision: i64,
    pub recipients: Vec<String>,
    pub entity: String,
    pub message: Value,
    /// When this revision was sent, in seconds since the epoch.
    pub at: i64,
    pub read: bool,
}

/// Who asks, and for which part of the inbox.
#[derive(Debug, Clone, Default)]
pub struct Query {
    /// `user:<id>`, in any case.
    pub reader: String,
    /// The groups the reader is in, as `group:<id>`.
    pub groups: Vec<String>,
    /// The entities the reader owns, among those [`Addressed::owned`] names.
    pub owned: Vec<String>,
    pub unread_only: bool,
    /// Sources to leave out.
    pub muted: Vec<String>,
    /// Only the notification with this id.
    pub only: Option<String>,
    /// Only messages of this event, such as an announcement.
    pub event: Option<String>,
    /// Only revisions below this one.
    pub before: Option<i64>,
    pub limit: i64,
}

/// The addresses in use, for the host to match a reader against.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Addressed {
    /// `group:<id>` recipients.
    pub groups: Vec<String>,
    /// Entities with a notification addressed to [`OWNER`].
    pub owned: Vec<String>,
}

/// The public id of a notification: a digest, so ids say nothing about who sent what.
pub fn id(portal: &str, source: &str, key: &str) -> String {
    let mut h = Sha256::new();
    for part in [portal, source, key] {
        h.update((part.len() as u64).to_be_bytes());
        h.update(part.as_bytes());
    }
    let hex: String = h
        .finalize()
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("ntf_{hex}")
}

/// People compare without regard to case, as approvals do; groups and entities are exact.
fn address(a: &str) -> String {
    if a.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("user:")) {
        a.to_lowercase()
    } else {
        a.to_owned()
    }
}

fn addresses(list: &[String]) -> Vec<String> {
    list.iter().map(|a| address(a)).collect()
}

impl Query {
    /// Every address that reaches the reader, apart from [`OWNER`].
    fn reaches(&self) -> Vec<String> {
        let mut all = vec![address(&self.reader), EVERYONE.to_owned()];
        all.extend(self.groups.iter().cloned());
        all
    }
}

#[cfg(feature = "postgres")]
mod postgres {
    use super::*;
    use crate::PgStore;
    use crate::pg::err;
    use sqlx::Row;

    /// Write `changes` on the caller's transaction, so they commit with what they report.
    ///
    /// Writers queue on one lock until they commit, so revisions become visible in order: a
    /// reader who marks everything up to a revision as read cannot cover one still to come.
    pub(crate) async fn write(
        conn: &mut sqlx::PgConnection,
        portal: &str,
        changes: &[Change],
    ) -> Result<(), StoreError> {
        if changes.is_empty() {
            return Ok(());
        }
        sqlx::query("SELECT pg_advisory_xact_lock(7462100005)")
            .execute(&mut *conn)
            .await
            .map_err(err)?;
        for change in changes {
            match change {
                Change::Withdraw { source, key } => {
                    // What was sent stays on record, for the hourly limits.
                    for statement in [
                        "DELETE FROM seikika.notifications WHERE id = $1",
                        "DELETE FROM seikika.notification_deliveries
                         WHERE id = $1 AND state = 'pending'",
                    ] {
                        sqlx::query(statement)
                            .bind(id(portal, source, key))
                            .execute(&mut *conn)
                            .await
                            .map_err(err)?;
                    }
                }
                Change::Put(n) => put(&mut *conn, portal, n).await?,
            }
        }
        Ok(())
    }

    async fn put(
        conn: &mut sqlx::PgConnection,
        portal: &str,
        n: &Notification,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO seikika.notifications AS n
                 (id, portal, source, revision, recipients, excluded, entity, message, kept)
             VALUES ($1, $2, $3, nextval('seikika.notification_revisions'), $4, $5, $6, $7, $8)
             ON CONFLICT (id) DO UPDATE SET
                 recipients = EXCLUDED.recipients, excluded = EXCLUDED.excluded,
                 entity = EXCLUDED.entity, message = EXCLUDED.message, kept = EXCLUDED.kept,
                 revision = CASE WHEN n.message = EXCLUDED.message AND n.entity = EXCLUDED.entity
                                 THEN n.revision ELSE EXCLUDED.revision END,
                 at = CASE WHEN n.message = EXCLUDED.message AND n.entity = EXCLUDED.entity
                           THEN n.at ELSE EXCLUDED.at END
             WHERE (n.recipients, n.excluded, n.entity, n.message, n.kept) IS DISTINCT FROM
                   (EXCLUDED.recipients, EXCLUDED.excluded, EXCLUDED.entity, EXCLUDED.message,
                    EXCLUDED.kept)",
        )
        .bind(id(portal, &n.source, &n.key))
        .bind(portal)
        .bind(&n.source)
        .bind(addresses(&n.recipients))
        .bind(addresses(&n.excluded))
        .bind(&n.entity)
        .bind(&n.message)
        .bind(n.kept)
        .execute(conn)
        .await
        .map_err(err)?;
        Ok(())
    }

    impl PgStore {
        /// Write notifications in one transaction, and drop a connector's oldest past its limit.
        pub async fn notify(&self, portal: &str, changes: &[Change]) -> Result<(), StoreError> {
            let tx = self.pool.begin().await.map_err(err)?;
            Self::notify_in(tx, portal, changes).await
        }

        /// [`Self::notify`] on behalf of the instance that leads connector control for `term`, so
        /// one that was overtaken cannot put an older message over a newer one.
        ///
        /// # Errors
        ///
        /// [`StoreError::Conflict`] once another instance leads: nothing was stored.
        pub async fn notify_as_leader(
            &self,
            portal: &str,
            term: i64,
            changes: &[Change],
        ) -> Result<(), StoreError> {
            let tx = self.begin_as_leader(portal, term).await?;
            Self::notify_in(tx, portal, changes).await
        }

        async fn notify_in(
            mut tx: sqlx::Transaction<'static, sqlx::Postgres>,
            portal: &str,
            changes: &[Change],
        ) -> Result<(), StoreError> {
            write(&mut tx, portal, changes).await?;
            let mut sources: Vec<&str> = changes
                .iter()
                .filter_map(|c| match c {
                    Change::Put(n) if n.source.starts_with("connector:") => Some(&*n.source),
                    _ => None,
                })
                .collect();
            sources.sort_unstable();
            sources.dedup();
            for source in sources {
                sqlx::query(
                    "DELETE FROM seikika.notifications WHERE id IN (
                         SELECT id FROM seikika.notifications WHERE portal = $1 AND source = $2
                         ORDER BY revision DESC OFFSET $3)",
                )
                .bind(portal)
                .bind(source)
                .bind(KEPT_PER_CONNECTOR)
                .execute(&mut *tx)
                .await
                .map_err(err)?;
            }
            crate::pg::commit(tx).await
        }

        /// The addresses this portal's notifications use.
        pub async fn notification_addresses(&self, portal: &str) -> Result<Addressed, StoreError> {
            let groups = sqlx::query_scalar(
                "SELECT DISTINCT a FROM seikika.notifications, unnest(recipients) a
                 WHERE portal = $1 AND a LIKE 'group:%' ORDER BY a",
            )
            .bind(portal)
            .fetch_all(&self.pool)
            .await
            .map_err(err)?;
            let owned = sqlx::query_scalar(
                "SELECT DISTINCT entity FROM seikika.notifications
                 WHERE portal = $1 AND $2 = ANY(recipients) ORDER BY entity",
            )
            .bind(portal)
            .bind(OWNER)
            .fetch_all(&self.pool)
            .await
            .map_err(err)?;
            Ok(Addressed { groups, owned })
        }

        /// The notifications that reach a reader, newest first.
        pub async fn notifications(
            &self,
            portal: &str,
            q: &Query,
        ) -> Result<Vec<Entry>, StoreError> {
            let rows = sqlx::query(
                "SELECT n.id, n.source, n.revision, n.recipients, n.entity, n.message,
                        extract(epoch FROM n.at)::bigint,
                        coalesce(r.revision >= n.revision, false)
                 FROM seikika.notifications n
                 LEFT JOIN seikika.notification_reads r ON r.id = n.id AND r.reader = $2
                 WHERE n.portal = $1
                   AND (n.recipients && $3 OR ($4 = ANY(n.recipients) AND n.entity = ANY($5)))
                   AND NOT ($2 = ANY(n.excluded))
                   AND ($6::bigint IS NULL OR n.revision < $6)
                   AND NOT ($7 AND coalesce(r.revision >= n.revision, false))
                   AND n.source <> ALL($9)
                   AND ($10::text IS NULL OR n.id = $10)
                   AND ($11::text IS NULL OR n.message->>'event' = $11)
                 ORDER BY n.revision DESC LIMIT $8",
            )
            .bind(portal)
            .bind(address(&q.reader))
            .bind(q.reaches())
            .bind(OWNER)
            .bind(&q.owned)
            .bind(q.before)
            .bind(q.unread_only)
            .bind(q.limit)
            .bind(&q.muted)
            .bind(&q.only)
            .bind(&q.event)
            .fetch_all(&self.pool)
            .await
            .map_err(err)?;
            Ok(rows
                .into_iter()
                .map(|r| Entry {
                    id: r.get(0),
                    source: r.get(1),
                    revision: r.get(2),
                    recipients: r.get(3),
                    entity: r.get(4),
                    message: r.get(5),
                    at: r.get(6),
                    read: r.get(7),
                })
                .collect())
        }

        /// Record that a reader has read (or, with `read: false`, not read) each notification at
        /// the revision they saw. A later revision stays unread.
        pub async fn mark_notifications(
            &self,
            portal: &str,
            reader: &str,
            seen: &[(String, i64)],
            read: bool,
        ) -> Result<(), StoreError> {
            let (ids, revisions): (Vec<&str>, Vec<i64>) =
                seen.iter().map(|(id, r)| (id.as_str(), *r)).unzip();
            let sql = if read {
                "INSERT INTO seikika.notification_reads AS r (id, reader, revision)
                 SELECT n.id, $2, max(least(s.revision, n.revision))
                 FROM unnest($3::text[], $4::bigint[]) AS s(id, revision)
                 JOIN seikika.notifications n ON n.id = s.id AND n.portal = $1
                 GROUP BY n.id
                 ON CONFLICT (id, reader)
                 DO UPDATE SET revision = greatest(r.revision, EXCLUDED.revision)"
            } else {
                "DELETE FROM seikika.notification_reads r
                 USING seikika.notifications n, unnest($3::text[], $4::bigint[]) AS s(id, revision)
                 WHERE r.id = s.id AND r.reader = $2 AND n.id = r.id AND n.portal = $1"
            };
            sqlx::query(sql)
                .bind(portal)
                .bind(address(reader))
                .bind(ids)
                .bind(revisions)
                .execute(&self.pool)
                .await
                .map_err(err)?;
            Ok(())
        }

        /// Drop notifications past [`RETENTION_DAYS`], and what is known of messages sent outside the
        /// portal after two days: limits and counts look back one day at most. Every instance may
        /// run this.
        pub async fn expire_notifications(&self, portal: &str) -> Result<u64, StoreError> {
            sqlx::query(
                "DELETE FROM seikika.notification_deliveries
                 WHERE portal = $1 AND changed < now() - interval '2 days'",
            )
            .bind(portal)
            .execute(&self.pool)
            .await
            .map_err(err)?;
            sqlx::query(
                "DELETE FROM seikika.notifications
                 WHERE portal = $1 AND NOT kept AND at < now() - make_interval(days => $2)",
            )
            .bind(portal)
            .bind(RETENTION_DAYS)
            .execute(&self.pool)
            .await
            .map(|r| r.rows_affected())
            .map_err(err)
        }
    }
}

#[cfg(feature = "postgres")]
pub(crate) use postgres::write;

/// The inbox of a server without a database: one JSON file, read and replaced whole under a lock.
#[derive(Debug, Clone)]
pub struct FileInbox {
    directory: PathBuf,
}

#[derive(Default, Serialize, Deserialize)]
struct Document {
    revision: i64,
    notifications: BTreeMap<String, Row>,
    /// Reader → what they set.
    #[serde(default)]
    settings: BTreeMap<String, Settings>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Row {
    source: String,
    revision: i64,
    recipients: Vec<String>,
    excluded: Vec<String>,
    entity: String,
    message: Value,
    kept: bool,
    at: i64,
    /// Reader → the revision they read.
    #[serde(default)]
    reads: BTreeMap<String, i64>,
}

fn io(e: impl std::fmt::Display) -> StoreError {
    StoreError::Io(format!("notifications: {e}"))
}

fn now() -> i64 {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
}

impl FileInbox {
    /// The inbox kept in `directory`, which the caller has created.
    pub fn new(directory: &Path) -> Self {
        Self {
            directory: directory.to_owned(),
        }
    }

    fn load(&self) -> Result<Document, StoreError> {
        match std::fs::read(self.directory.join("notifications.json")) {
            Ok(doc) => serde_json::from_slice(&doc).map_err(io),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Document::default()),
            Err(e) => Err(io(e)),
        }
    }

    /// Change the document while no other process does. `edit` says whether anything changed.
    fn update(&self, edit: impl FnOnce(&mut Document) -> bool) -> Result<(), StoreError> {
        use std::io::Write;
        let mut private = std::fs::File::options();
        private.create(true).truncate(false).write(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut private, 0o600);
        let lock = private
            .open(self.directory.join(".notifications.lock"))
            .map_err(io)?;
        lock.lock().map_err(io)?;
        let mut doc = self.load()?;
        if !edit(&mut doc) {
            return Ok(());
        }
        let next = self.directory.join(".notifications.next");
        let mut file = private.truncate(true).open(&next).map_err(io)?;
        file.write_all(&serde_json::to_vec(&doc).map_err(io)?)
            .and_then(|()| file.sync_all())
            .map_err(io)?;
        std::fs::rename(next, self.directory.join("notifications.json")).map_err(io)
    }

    /// Write notifications, and drop a connector's oldest past its limit.
    pub fn notify(&self, portal: &str, changes: &[Change]) -> Result<(), StoreError> {
        if changes.is_empty() {
            return Ok(());
        }
        self.update(|doc| {
            let mut changed = false;
            for change in changes {
                changed |= match change {
                    Change::Withdraw { source, key } => {
                        doc.notifications.remove(&id(portal, source, key)).is_some()
                    }
                    Change::Put(n) => doc.put(id(portal, &n.source, &n.key), n),
                };
            }
            if changed {
                doc.trim();
            }
            changed
        })
    }

    /// The addresses these notifications use.
    pub fn addresses(&self) -> Result<Addressed, StoreError> {
        let doc = self.load()?;
        let rows = || doc.notifications.values();
        let sorted = |mut v: Vec<String>| {
            v.sort();
            v.dedup();
            v
        };
        Ok(Addressed {
            groups: sorted(
                rows()
                    .flat_map(|n| &n.recipients)
                    .filter(|a| a.starts_with("group:"))
                    .cloned()
                    .collect(),
            ),
            owned: sorted(
                rows()
                    .filter(|n| n.recipients.iter().any(|a| a == OWNER))
                    .map(|n| n.entity.clone())
                    .collect(),
            ),
        })
    }

    /// The notifications that reach a reader, newest first.
    pub fn list(&self, q: &Query) -> Result<Vec<Entry>, StoreError> {
        let reader = address(&q.reader);
        let reaches = q.reaches();
        let mut found: Vec<Entry> = self
            .load()?
            .notifications
            .into_iter()
            .filter(|(id, n)| {
                q.only.as_ref().is_none_or(|only| only == id)
                    && q.event
                        .as_ref()
                        .is_none_or(|event| n.message["event"] == **event)
                    && !q.muted.contains(&n.source)
                    && n.recipients
                        .iter()
                        .any(|a| reaches.contains(a) || (a == OWNER && q.owned.contains(&n.entity)))
                    && !n.excluded.contains(&reader)
                    && q.before.is_none_or(|b| n.revision < b)
            })
            .map(|(id, n)| Entry {
                id,
                read: n.reads.get(&reader).is_some_and(|r| *r >= n.revision),
                source: n.source,
                revision: n.revision,
                recipients: n.recipients,
                entity: n.entity,
                message: n.message,
                at: n.at,
            })
            .filter(|n| !(q.unread_only && n.read))
            .collect();
        found.sort_by_key(|n| std::cmp::Reverse(n.revision));
        found.truncate(usize::try_from(q.limit).unwrap_or(0));
        Ok(found)
    }

    /// As [`crate::PgStore::mark_notifications`].
    pub fn mark(&self, reader: &str, seen: &[(String, i64)], read: bool) -> Result<(), StoreError> {
        let reader = address(reader);
        self.update(|doc| {
            let mut changed = false;
            for (id, revision) in seen {
                let Some(n) = doc.notifications.get_mut(id) else {
                    continue;
                };
                changed = true;
                if read {
                    let at = n.reads.entry(reader.clone()).or_default();
                    *at = (*at).max((*revision).min(n.revision));
                } else {
                    n.reads.remove(&reader);
                }
            }
            changed
        })
    }

    /// Whether nothing is stored.
    pub fn is_empty(&self) -> Result<bool, StoreError> {
        Ok(self.load()?.notifications.is_empty())
    }

    /// Drop notifications past [`RETENTION_DAYS`].
    pub fn expire(&self) -> Result<(), StoreError> {
        let oldest = now() - i64::from(RETENTION_DAYS) * 86_400;
        self.update(|doc| {
            let before = doc.notifications.len();
            doc.notifications.retain(|_, n| n.kept || n.at >= oldest);
            doc.notifications.len() != before
        })
    }
}

impl Document {
    fn put(&mut self, id: String, n: &Notification) -> bool {
        let old = self.notifications.get(&id);
        let same = old.filter(|o| o.message == n.message && o.entity == n.entity);
        let mut row = Row {
            source: n.source.clone(),
            revision: 0,
            recipients: addresses(&n.recipients),
            excluded: addresses(&n.excluded),
            entity: n.entity.clone(),
            message: n.message.clone(),
            kept: n.kept,
            at: now(),
            reads: old.map(|o| o.reads.clone()).unwrap_or_default(),
        };
        if let Some(o) = same {
            if (&o.recipients, &o.excluded, o.kept) == (&row.recipients, &row.excluded, row.kept) {
                return false;
            }
            (row.revision, row.at) = (o.revision, o.at);
        } else {
            self.revision += 1;
            row.revision = self.revision;
        }
        self.notifications.insert(id, row);
        true
    }

    /// Keep each connector's newest [`KEPT_PER_CONNECTOR`].
    fn trim(&mut self) {
        let mut newest: BTreeMap<&str, Vec<(i64, &String)>> = BTreeMap::new();
        for (id, n) in &self.notifications {
            if n.source.starts_with("connector:") {
                newest.entry(&n.source).or_default().push((n.revision, id));
            }
        }
        let mut drop = Vec::new();
        for list in newest.values_mut() {
            list.sort_unstable_by(|a, b| b.cmp(a));
            let past = list.iter().skip(KEPT_PER_CONNECTOR as usize);
            drop.extend(past.map(|(_, id)| (*id).clone()));
        }
        for id in drop {
            self.notifications.remove(&id);
        }
    }
}
