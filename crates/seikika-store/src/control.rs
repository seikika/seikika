//! Connector control shared by several instances of one portal
//! (docs/design/connector-control.md §9): the lease that names the leader, the state it stores
//! for the others and for its successor, and the calls the others pass to it.
//!
//! Each lease has a term, and every write a leader makes checks its term in the same
//! transaction. A leader that was paused or cut off can therefore change nothing once another
//! instance has taken over, whatever its own clock says. Expiry is judged by the database's clock.

use crate::StoreError;
use crate::pg::{PgStore, RECONCILABLE_STATES, err};
use serde_json::Value;
use sqlx::{Postgres, Transaction};
use std::time::Duration;

/// The lease as every instance sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlView {
    pub term: i64,
    pub rev: i64,
    /// The leading instance; `None` when the lease was released or has expired.
    pub holder: Option<String>,
}

/// Who asks for the lease, and on what conditions.
#[derive(Debug, Clone, Copy)]
pub struct Candidate<'a> {
    pub portal: &'a str,
    pub holder: &'a str,
    /// The digest of this instance's policy. Only an instance whose policy is the published one
    /// may lead, so an upgrade moves connector control along with the permissions.
    pub policy: &'a str,
    /// The newest state format this instance reads.
    pub format: i32,
    pub ttl: Duration,
}

/// One connector's stored document and how its process last started.
pub type StoredConnector = (String, Value, Option<String>);

/// What changed after some revision.
#[derive(Debug, Default)]
pub struct ControlState {
    pub rev: i64,
    pub seq: i64,
    pub connectors: Vec<StoredConnector>,
    pub commands: Vec<Value>,
}

/// What a leader stores in one transaction.
#[derive(Debug, Default)]
pub struct ControlChanges {
    pub seq: i64,
    pub connectors: Vec<StoredConnector>,
    pub commands: Vec<(String, Value)>,
    /// Commands to delete.
    pub forgotten: Vec<String>,
}

/// The condition that the published permissions carry policy `$n`.
macro_rules! policy_is_current {
    ($n:literal) => {
        concat!(
            "EXISTS (SELECT 1 FROM seikika.publication_head h WHERE h.singleton AND split_part(h.snapshot_id, '.', 2) = $",
            $n,
            ")"
        )
    };
}

impl PgStore {
    /// Take the lease if it is free. Returns the new term.
    ///
    /// Waits for writes a former leader has already begun, so whoever holds the new term sees
    /// everything stored under earlier ones.
    pub async fn claim_control(&self, c: Candidate<'_>) -> Result<Option<i64>, StoreError> {
        sqlx::query(
            "INSERT INTO seikika.connector_control (portal) VALUES ($1) ON CONFLICT DO NOTHING",
        )
        .bind(c.portal)
        .execute(&self.pool)
        .await
        .map_err(err)?;
        sqlx::query_scalar(concat!(
            "WITH free AS (
                 SELECT portal FROM seikika.connector_control
                 WHERE portal = $1 AND format <= $4 AND ",
            policy_is_current!("3"),
            "    AND (expires_at IS NULL OR expires_at < clock_timestamp())
                 FOR UPDATE)
             UPDATE seikika.connector_control c
             SET holder = $2, term = c.term + 1, format = $4,
                 expires_at = clock_timestamp() + make_interval(secs => $5)
             FROM free WHERE c.portal = free.portal RETURNING c.term"
        ))
        .bind(c.portal)
        .bind(c.holder)
        .bind(c.policy)
        .bind(c.format)
        .bind(c.ttl.as_secs_f64())
        .fetch_optional(&self.pool)
        .await
        .map_err(err)
    }

    /// Extend the lease. `false`: another instance leads, or this one's policy was replaced.
    pub async fn renew_control(&self, c: Candidate<'_>, term: i64) -> Result<bool, StoreError> {
        let renewed = sqlx::query(concat!(
            "UPDATE seikika.connector_control
             SET expires_at = clock_timestamp() + make_interval(secs => $4)
             WHERE portal = $1 AND term = $2 AND ",
            policy_is_current!("3")
        ))
        .bind(c.portal)
        .bind(term)
        .bind(c.policy)
        .bind(c.ttl.as_secs_f64())
        .execute(&self.pool)
        .await
        .map_err(err)?;
        Ok(renewed.rows_affected() == 1)
    }

    /// Give the lease up, so another instance need not wait for it to expire.
    pub async fn release_control(&self, portal: &str, term: i64) -> Result<(), StoreError> {
        sqlx::query(
            "UPDATE seikika.connector_control SET holder = NULL, expires_at = NULL
             WHERE portal = $1 AND term = $2",
        )
        .bind(portal)
        .bind(term)
        .execute(&self.pool)
        .await
        .map_err(err)?;
        Ok(())
    }

    /// The lease now. A portal nobody has led yet has term 0.
    pub async fn control_view(&self, portal: &str) -> Result<ControlView, StoreError> {
        let row: Option<(i64, i64, Option<String>)> = sqlx::query_as(
            "SELECT term, rev, CASE WHEN expires_at > clock_timestamp() THEN holder END
             FROM seikika.connector_control WHERE portal = $1",
        )
        .bind(portal)
        .fetch_optional(&self.pool)
        .await
        .map_err(err)?;
        let (term, rev, holder) = row.unwrap_or_default();
        Ok(ControlView { term, rev, holder })
    }

    /// What the leader stored after revision `since`, read as one snapshot.
    pub async fn control_state(
        &self,
        portal: &str,
        since: i64,
    ) -> Result<ControlState, StoreError> {
        let mut tx = self.pool.begin().await.map_err(err)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(err)?;
        let head: Option<(i64, i64)> =
            sqlx::query_as("SELECT rev, seq FROM seikika.connector_control WHERE portal = $1")
                .bind(portal)
                .fetch_optional(&mut *tx)
                .await
                .map_err(err)?;
        let (rev, seq) = head.unwrap_or_default();
        let connectors = sqlx::query_as(
            "SELECT connector, state, confinement FROM seikika.connector_state
             WHERE portal = $1 AND rev > $2 ORDER BY connector",
        )
        .bind(portal)
        .bind(since)
        .fetch_all(&mut *tx)
        .await
        .map_err(err)?;
        let commands = sqlx::query_scalar(
            "SELECT state FROM seikika.connector_commands
             WHERE portal = $1 AND rev > $2 ORDER BY id",
        )
        .bind(portal)
        .bind(since)
        .fetch_all(&mut *tx)
        .await
        .map_err(err)?;
        tx.commit().await.map_err(err)?;
        Ok(ControlState {
            rev,
            seq,
            connectors,
            commands,
        })
    }

    /// Ids of `connector`'s records of `kind` stored after input version `base`.
    pub async fn records_since(
        &self,
        connector: &str,
        kind: &str,
        base: u64,
    ) -> Result<Vec<String>, StoreError> {
        sqlx::query_scalar(
            "SELECT external_id FROM seikika.raw_records
             WHERE connector = $1 AND kind = $2 AND version > $3",
        )
        .bind(connector)
        .bind(kind)
        .bind(i64::try_from(base).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(err)
    }

    /// [`crate::Store::ingest`] on behalf of the leader of `term`.
    ///
    /// # Errors
    ///
    /// [`StoreError::Conflict`] once another instance leads: nothing was stored.
    pub async fn ingest_as_leader(
        &self,
        portal: &str,
        term: i64,
        connector: &str,
        batch: &[Value],
    ) -> Result<u64, StoreError> {
        let tx = self.begin_as_leader(portal, term).await?;
        Self::write_batch(tx, connector, batch).await
    }

    /// A transaction that commits only while `term` leads.
    ///
    /// # Errors
    ///
    /// [`StoreError::Conflict`] once another instance leads.
    pub(crate) async fn begin_as_leader(
        &self,
        portal: &str,
        term: i64,
    ) -> Result<sqlx::Transaction<'static, sqlx::Postgres>, StoreError> {
        // Holds off a new leader until this commits, but not this leader's own renewals.
        let (tx, current) = self
            .lock_control::<i32>(
                "SELECT 1 FROM seikika.connector_control
                 WHERE portal = $1 AND term = $2 FOR KEY SHARE",
                portal,
                term,
            )
            .await?;
        if current.is_none() {
            return Err(superseded());
        }
        Ok(tx)
    }

    /// Begin a transaction with `question`, which locks the row of the lease. Whoever holds that
    /// lock may wait for the database to confirm a commit, so this waits only so long.
    async fn lock_control<T>(
        &self,
        question: &'static str,
        portal: &str,
        term: i64,
    ) -> Result<(sqlx::Transaction<'static, sqlx::Postgres>, Option<T>), StoreError>
    where
        T: for<'r> sqlx::Decode<'r, sqlx::Postgres> + sqlx::Type<sqlx::Postgres> + Send + Unpin,
    {
        // In a box: what awaits this is nested so deep that the compiler gives up on its layout.
        let locking = Box::pin(async {
            let mut tx = self.pool.begin().await.map_err(err)?;
            let row = sqlx::query_scalar(question)
                .bind(portal)
                .bind(term)
                .fetch_optional(&mut *tx)
                .await
                .map_err(err)?;
            Ok((tx, row))
        });
        crate::pg::confirmed(locking).await
    }

    /// Start a change to the shared state as the leader of `term`. Changes by one leader follow
    /// one another.
    ///
    /// # Errors
    ///
    /// [`StoreError::Conflict`] once another instance leads.
    pub async fn begin_control(
        &self,
        portal: &str,
        term: i64,
    ) -> Result<ControlTx<'_>, StoreError> {
        let (tx, rev) = self
            .lock_control(
                "SELECT rev FROM seikika.connector_control
                 WHERE portal = $1 AND term = $2 FOR NO KEY UPDATE",
                portal,
                term,
            )
            .await?;
        Ok(ControlTx {
            tx,
            portal: portal.to_owned(),
            rev: rev.ok_or_else(superseded)?,
        })
    }

    /// Hand the leader a request. It is dropped unanswered after `ttl`.
    pub async fn put_call(
        &self,
        id: &str,
        portal: &str,
        request: &Value,
        ttl: Duration,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO seikika.connector_calls (id, portal, request, expires_at)
             VALUES ($1, $2, $3, clock_timestamp() + make_interval(secs => $4))",
        )
        .bind(id)
        .bind(portal)
        .bind(request)
        .bind(ttl.as_secs_f64())
        .execute(&self.pool)
        .await
        .map_err(err)?;
        Ok(())
    }

    /// The reply to a call, removing the call once it has one.
    pub async fn take_reply(&self, id: &str) -> Result<Option<Value>, StoreError> {
        sqlx::query_scalar(
            "DELETE FROM seikika.connector_calls WHERE id = $1 AND reply IS NOT NULL RETURNING reply",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(err)
    }

    /// Take a call back. `true`: the leader never answered it and now cannot, so it had no effect
    /// that is recorded with a reply.
    pub async fn withdraw_call(&self, id: &str) -> Result<bool, StoreError> {
        let gone =
            sqlx::query("DELETE FROM seikika.connector_calls WHERE id = $1 AND reply IS NULL")
                .bind(id)
                .execute(&self.pool)
                .await
                .map_err(err)?;
        Ok(gone.rows_affected() == 1)
    }

    /// Unanswered calls, oldest first, without those in `serving`.
    pub async fn open_calls(
        &self,
        portal: &str,
        serving: &[String],
    ) -> Result<Vec<(String, Value)>, StoreError> {
        sqlx::query_as(
            "SELECT id, request FROM seikika.connector_calls
             WHERE portal = $1 AND reply IS NULL AND expires_at > clock_timestamp()
               AND id <> ALL($2)
             ORDER BY created_at LIMIT 64",
        )
        .bind(portal)
        .bind(serving)
        .fetch_all(&self.pool)
        .await
        .map_err(err)
    }

    /// Delete calls whose caller stopped waiting over a minute ago.
    pub async fn drop_stale_calls(&self, portal: &str) -> Result<(), StoreError> {
        sqlx::query(
            "DELETE FROM seikika.connector_calls
             WHERE portal = $1 AND expires_at < clock_timestamp() - interval '1 minute'",
        )
        .bind(portal)
        .execute(&self.pool)
        .await
        .map_err(err)?;
        Ok(())
    }
}

fn superseded() -> StoreError {
    StoreError::Conflict("another instance leads connector control".into())
}

/// One change to the shared state by its leader. Dropping it changes nothing.
pub struct ControlTx<'a> {
    tx: Transaction<'a, Postgres>,
    portal: String,
    rev: i64,
}

impl ControlTx<'_> {
    /// Whether the caller of `call` still waits, holding its answer open until this commits.
    pub async fn waits(&mut self, call: &str) -> Result<bool, StoreError> {
        let open: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM seikika.connector_calls WHERE id = $1 AND reply IS NULL FOR UPDATE",
        )
        .bind(call)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(err)?;
        Ok(open.is_some())
    }

    /// Those of the action runs `ids` that have ended. The others cannot end until this commits.
    pub async fn ended_runs(&mut self, ids: &[String]) -> Result<Vec<String>, StoreError> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT id, coalesce(doc->>'state', '') FROM seikika.runs
             WHERE id = ANY($1) ORDER BY id FOR SHARE",
        )
        .bind(ids)
        .fetch_all(&mut *self.tx)
        .await
        .map_err(err)?;
        Ok(rows
            .into_iter()
            .filter(|(_, state)| !RECONCILABLE_STATES.contains(&state.as_str()))
            .map(|(id, _)| id)
            .collect())
    }

    /// The latest committed input version.
    pub async fn input_version(&mut self) -> Result<u64, StoreError> {
        let v: Option<i64> = sqlx::query_scalar("SELECT max(version) FROM seikika.input_versions")
            .fetch_one(&mut *self.tx)
            .await
            .map_err(err)?;
        Ok(v.unwrap_or(0) as u64)
    }

    /// Store `changes` as the next revision.
    pub async fn save(&mut self, changes: &ControlChanges) -> Result<(), StoreError> {
        self.rev += 1;
        sqlx::query(
            "UPDATE seikika.connector_control SET rev = $2, seq = greatest(seq, $3)
             WHERE portal = $1",
        )
        .bind(&self.portal)
        .bind(self.rev)
        .bind(changes.seq)
        .execute(&mut *self.tx)
        .await
        .map_err(err)?;
        for (connector, state, confinement) in &changes.connectors {
            sqlx::query(
                "INSERT INTO seikika.connector_state (portal, connector, state, confinement, rev)
                 VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (portal, connector) DO UPDATE
                 SET state = EXCLUDED.state, confinement = EXCLUDED.confinement, rev = EXCLUDED.rev",
            )
            .bind(&self.portal)
            .bind(connector)
            .bind(state)
            .bind(confinement)
            .bind(self.rev)
            .execute(&mut *self.tx)
            .await
            .map_err(err)?;
        }
        for (id, state) in &changes.commands {
            sqlx::query(
                "INSERT INTO seikika.connector_commands (portal, id, state, rev)
                 VALUES ($1, $2, $3, $4)
                 ON CONFLICT (portal, id) DO UPDATE SET state = EXCLUDED.state, rev = EXCLUDED.rev",
            )
            .bind(&self.portal)
            .bind(id)
            .bind(state)
            .bind(self.rev)
            .execute(&mut *self.tx)
            .await
            .map_err(err)?;
        }
        if !changes.forgotten.is_empty() {
            sqlx::query(
                "DELETE FROM seikika.connector_commands WHERE portal = $1 AND id = ANY($2)",
            )
            .bind(&self.portal)
            .bind(&changes.forgotten)
            .execute(&mut *self.tx)
            .await
            .map_err(err)?;
        }
        Ok(())
    }

    /// Answer `call`. A caller that stopped waiting is not an error.
    pub async fn reply(&mut self, call: &str, reply: &Value) -> Result<(), StoreError> {
        sqlx::query(
            "UPDATE seikika.connector_calls SET reply = $2 WHERE id = $1 AND reply IS NULL",
        )
        .bind(call)
        .bind(reply)
        .execute(&mut *self.tx)
        .await
        .map_err(err)?;
        Ok(())
    }

    /// Make the change durable and visible to the other instances.
    pub async fn commit(self) -> Result<(), StoreError> {
        crate::pg::commit(self.tx).await
    }
}
