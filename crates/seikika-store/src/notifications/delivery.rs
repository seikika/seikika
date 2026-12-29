//! The outbox of notifications sent outside the portal, by email or webhook
//! (docs/design/notifications.md §9). It needs Postgres: instances share it, and each message to
//! each person on each channel is one row that one instance claims at a time.
//!
//! A claim that ends without a result means the instance died while sending, and nobody knows
//! whether the message left. It is claimed again only on a channel whose receiver can recognize a
//! repeat; elsewhere it is recorded as `unknown` and not sent again.

use crate::pg::err;
use crate::{PgStore, StoreError};
use serde_json::Value;
use sqlx::Row;
use std::time::Duration;

/// Hours after which a notification is no longer news outside the portal.
pub const FRESH_HOURS: i32 = 24;
/// Notifications one pass over a channel reads.
const BATCH: i64 = 200;

/// A channel, and whether its receiver can recognize a message it already has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    /// `email`, or `webhook:<name>`.
    pub name: String,
    /// Whether to send again when nobody knows if the last attempt arrived.
    pub repeatable: bool,
}

/// A notification a channel has not looked at yet.
#[derive(Debug, Clone, PartialEq)]
pub struct Fresh {
    pub id: String,
    pub revision: i64,
    pub source: String,
    pub recipients: Vec<String>,
    pub entity: String,
    pub message: Value,
}

/// What a channel has not looked at yet, and where it stands.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Unsent {
    pub cursor: i64,
    /// Where the channel stands once `notifications` are queued.
    pub next: i64,
    pub notifications: Vec<Fresh>,
}

/// One message this instance claimed and may send until its claim ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub id: String,
    pub revision: i64,
    pub channel: String,
    /// `user:<id>` in lower case.
    pub reader: String,
    /// 1 for the first attempt. Also proves the claim when the result is recorded.
    pub attempt: i32,
}

/// How an attempt ended. The text is for operators and must hold no secret or address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    /// It should not be sent (any more).
    Skipped(String),
    /// It certainly did not arrive; try again after this long.
    Retry(String, Duration),
    /// It will not arrive.
    Failed(String),
    /// It may have arrived, so it is not sent again.
    Unknown(String),
}

/// One channel's last day, for operators.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChannelStatus {
    pub channel: String,
    pub waiting: i64,
    pub sent: i64,
    pub skipped: i64,
    pub failed: i64,
    pub unknown: i64,
    /// The newest problem, if there was one.
    pub problem: Option<String>,
}

impl PgStore {
    /// Let a new channel start with what is sent from now on. One that has started stays as it is.
    pub async fn start_channel(&self, portal: &str, channel: &str) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO seikika.notification_channels (portal, channel, cursor)
             SELECT $1, $2, coalesce(max(revision), 0) FROM seikika.notifications WHERE portal = $1
             ON CONFLICT DO NOTHING",
        )
        .bind(portal)
        .bind(channel)
        .execute(&self.pool)
        .await
        .map_err(err)?;
        Ok(())
    }

    /// The notifications `channel` has not looked at and that have not changed for `settle`, oldest
    /// first. A new channel starts now ([`Self::start_channel`]).
    pub async fn unsent_notifications(
        &self,
        portal: &str,
        channel: &str,
        settle: Duration,
    ) -> Result<Unsent, StoreError> {
        self.start_channel(portal, channel).await?;
        let cursor: i64 = sqlx::query_scalar(
            "SELECT cursor FROM seikika.notification_channels WHERE portal = $1 AND channel = $2",
        )
        .bind(portal)
        .bind(channel)
        .fetch_one(&self.pool)
        .await
        .map_err(err)?;
        let rows = sqlx::query(
            "SELECT id, revision, source, recipients, entity, message,
                    at > now() - make_interval(hours => $3)
             FROM seikika.notifications WHERE portal = $1 AND revision > $2
               AND revision < coalesce((SELECT min(revision) FROM seikika.notifications
                       WHERE portal = $1 AND revision > $2
                         AND at > now() - make_interval(secs => $5)), 9223372036854775807)
             ORDER BY revision LIMIT $4",
        )
        .bind(portal)
        .bind(cursor)
        .bind(FRESH_HOURS)
        .bind(BATCH)
        .bind(settle.as_secs_f64())
        .fetch_all(&self.pool)
        .await
        .map_err(err)?;
        let next = rows.last().map_or(cursor, |r| r.get(1));
        let notifications = rows
            .iter()
            .filter(|r| r.get(6))
            .map(|r| Fresh {
                id: r.get(0),
                revision: r.get(1),
                source: r.get(2),
                recipients: r.get(3),
                entity: r.get(4),
                message: r.get(5),
            })
            .collect();
        Ok(Unsent {
            cursor,
            next,
            notifications,
        })
    }

    /// Queue `(id, revision, reader)` on `channel` and move it from `unsent.cursor` to
    /// `unsent.next`. `false`, with nothing queued, when another instance moved it first.
    pub async fn queue_deliveries(
        &self,
        portal: &str,
        channel: &str,
        unsent: &Unsent,
        to: &[(String, i64, String)],
    ) -> Result<bool, StoreError> {
        let mut tx = self.pool.begin().await.map_err(err)?;
        let moved = sqlx::query(
            "UPDATE seikika.notification_channels SET cursor = $4
             WHERE portal = $1 AND channel = $2 AND cursor = $3",
        )
        .bind(portal)
        .bind(channel)
        .bind(unsent.cursor)
        .bind(unsent.next)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
        if moved.rows_affected() == 0 {
            return Ok(false);
        }
        let ids: Vec<&str> = to.iter().map(|t| t.0.as_str()).collect();
        let revisions: Vec<i64> = to.iter().map(|t| t.1).collect();
        let readers: Vec<&str> = to.iter().map(|t| t.2.as_str()).collect();
        sqlx::query(
            "INSERT INTO seikika.notification_deliveries (id, revision, channel, reader, portal)
             SELECT n.id, n.revision, $2, t.reader, $1
             FROM unnest($3::text[], $4::bigint[], $5::text[]) AS t(id, revision, reader)
             JOIN seikika.notifications n
               ON n.id = t.id AND n.revision = t.revision AND n.portal = $1
             ON CONFLICT DO NOTHING",
        )
        .bind(portal)
        .bind(channel)
        .bind(ids)
        .bind(revisions)
        .bind(readers)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
        tx.commit().await.map_err(err)?;
        Ok(true)
    }

    /// Claim up to `limit` messages that are due on `channels`, for `lease`.
    pub async fn claim_deliveries(
        &self,
        portal: &str,
        channels: &[Channel],
        limit: i64,
        lease: Duration,
    ) -> Result<Vec<Delivery>, StoreError> {
        let names: Vec<&str> = channels.iter().map(|c| c.name.as_str()).collect();
        let repeatable: Vec<&str> = channels
            .iter()
            .filter(|c| c.repeatable)
            .map(|c| c.name.as_str())
            .collect();
        sqlx::query(
            "UPDATE seikika.notification_deliveries
             SET state = 'unknown', changed = now(),
                 detail = 'an instance stopped while it was sending'
             WHERE portal = $1 AND channel = ANY($2) AND channel <> ALL($3)
               AND state = 'sending' AND due <= now()",
        )
        .bind(portal)
        .bind(&names)
        .bind(&repeatable)
        .execute(&self.pool)
        .await
        .map_err(err)?;
        let rows = sqlx::query(
            "UPDATE seikika.notification_deliveries d
             SET state = 'sending', attempts = d.attempts + 1, changed = now(),
                 due = now() + make_interval(secs => $5)
             FROM (SELECT id, revision, channel, reader FROM seikika.notification_deliveries
                   WHERE portal = $1 AND due <= now()
                     AND (state = 'pending' AND channel = ANY($2)
                          OR state = 'sending' AND channel = ANY($3))
                   ORDER BY due, revision LIMIT $4 FOR UPDATE SKIP LOCKED) c
             WHERE (d.id, d.revision, d.channel, d.reader)
                 = (c.id, c.revision, c.channel, c.reader)
             RETURNING d.id, d.revision, d.channel, d.reader, d.attempts",
        )
        .bind(portal)
        .bind(&names)
        .bind(&repeatable)
        .bind(limit)
        .bind(lease.as_secs_f64())
        .fetch_all(&self.pool)
        .await
        .map_err(err)?;
        Ok(rows
            .into_iter()
            .map(|r| Delivery {
                id: r.get(0),
                revision: r.get(1),
                channel: r.get(2),
                reader: r.get(3),
                attempt: r.get(4),
            })
            .collect())
    }

    /// Record how an attempt ended, unless its claim has passed to another instance.
    pub async fn finish_delivery(&self, d: &Delivery, outcome: &Outcome) -> Result<(), StoreError> {
        let (state, detail, after) = match outcome {
            Outcome::Sent => ("sent", None, Duration::ZERO),
            Outcome::Skipped(why) => ("skipped", Some(why), Duration::ZERO),
            Outcome::Retry(why, after) => ("pending", Some(why), *after),
            Outcome::Failed(why) => ("failed", Some(why), Duration::ZERO),
            Outcome::Unknown(why) => ("unknown", Some(why), Duration::ZERO),
        };
        sqlx::query(
            "UPDATE seikika.notification_deliveries
             SET state = $6, detail = $7, changed = now(), due = now() + make_interval(secs => $8)
             WHERE id = $1 AND revision = $2 AND channel = $3 AND reader = $4 AND attempts = $5
               AND state = 'sending'",
        )
        .bind(&d.id)
        .bind(d.revision)
        .bind(&d.channel)
        .bind(&d.reader)
        .bind(d.attempt)
        .bind(state)
        .bind(detail)
        .bind(after.as_secs_f64())
        .execute(&self.pool)
        .await
        .map_err(err)?;
        Ok(())
    }

    /// How many messages `reader` was sent on `channel` in the last hour.
    pub async fn sent_last_hour(
        &self,
        portal: &str,
        channel: &str,
        reader: &str,
    ) -> Result<i64, StoreError> {
        sqlx::query_scalar(
            "SELECT count(*) FROM seikika.notification_deliveries
             WHERE portal = $1 AND channel = $2 AND reader = $3
               AND state IN ('sent', 'unknown') AND changed > now() - interval '1 hour'",
        )
        .bind(portal)
        .bind(channel)
        .bind(reader)
        .fetch_one(&self.pool)
        .await
        .map_err(err)
    }

    /// What each channel did in the last day, by name.
    pub async fn delivery_status(&self, portal: &str) -> Result<Vec<ChannelStatus>, StoreError> {
        let rows = sqlx::query(
            "SELECT channel,
                    count(*) FILTER (WHERE state IN ('pending', 'sending')),
                    count(*) FILTER (WHERE state = 'sent'),
                    count(*) FILTER (WHERE state = 'skipped'),
                    count(*) FILTER (WHERE state = 'failed'),
                    count(*) FILTER (WHERE state = 'unknown'),
                    (array_agg(detail ORDER BY changed DESC)
                        FILTER (WHERE detail IS NOT NULL AND state <> 'skipped'))[1]
             FROM seikika.notification_deliveries
             WHERE portal = $1 AND changed > now() - interval '1 day'
             GROUP BY channel ORDER BY channel",
        )
        .bind(portal)
        .fetch_all(&self.pool)
        .await
        .map_err(err)?;
        Ok(rows
            .into_iter()
            .map(|r| ChannelStatus {
                channel: r.get(0),
                waiting: r.get(1),
                sent: r.get(2),
                skipped: r.get(3),
                failed: r.get(4),
                unknown: r.get(5),
                problem: r.get(6),
            })
            .collect())
    }
}
