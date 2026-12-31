//! `PgStore`: inputs in Postgres (docs/v1-spec.md §8). Every committed batch gets an input version
//! from a sequence; snapshots are `REPEATABLE READ` reads of all inputs at one version.

use crate::{
    InputSnapshot, MEMORY_KIND, NativeValue, OWN_PAGE, OWN_PAGE_BYTES, OwnRecord, OwnRecords,
    Record, Store, StoreError,
};
use serde_json::Value;
use sqlx::pool::PoolConnection;
use sqlx::postgres::{PgPool, PgPoolOptions};
use sqlx::{ConnectOptions, Connection, Postgres, Row, Transaction};
use std::collections::BTreeSet;
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

/// States for which a served worker can recover an abandoned run or observe its outcome.
pub const RECONCILABLE_STATES: &[&str] = &[
    "previewed",
    "confirmed",
    "approved",
    "running",
    "proposed",
    "dispatched",
    "executor_succeeded",
    "verifying",
];

/// How long a query waits for a pooled connection, connecting included. sqlx's default is 30 s,
/// so while Postgres is unreachable every read waited that long before failing; with this a read
/// answers 503 within a couple of seconds, and a saturated pool sheds load instead of queueing.
pub const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(2);
/// How long a connection on which a question got no answer has to show that it still works.
const LAST_CHANCE: Duration = Duration::from_secs(5);
/// How long a commit waits for the database to confirm it. Postgres holds every commit while a
/// synchronous standby is away.
const CONFIRM_TIMEOUT: Duration = Duration::from_secs(10);
/// Connections kept for questions, for when writes that wait hold all of the pool's.
const SPARE: u32 = 2;
/// How long `connect` waits for a database that doesn't answer yet.
const STARTUP_WAIT: Duration = Duration::from_secs(30);

const TOKEN_SCOPE: &str = "0006_token_scope";
const AUDIT: &str = "0016_audit";

/// Migrations, applied in order at start-up under an advisory lock. Each is idempotent
/// (expand-only, `IF NOT EXISTS`), so re-running is safe.
pub const MIGRATIONS: &[(&str, &str)] = &[
    ("0001_inputs", include_str!("../migrations/0001_inputs.sql")),
    ("0002_tokens", include_str!("../migrations/0002_tokens.sql")),
    ("0003_runs", include_str!("../migrations/0003_runs.sql")),
    (
        "0004_publication_head",
        include_str!("../migrations/0004_publication_head.sql"),
    ),
    (
        "0005_store_epoch",
        include_str!("../migrations/0005_store_epoch.sql"),
    ),
    (
        TOKEN_SCOPE,
        include_str!("../migrations/0006_token_scope.sql"),
    ),
    (
        "0007_sessions",
        include_str!("../migrations/0007_sessions.sql"),
    ),
    (
        "0008_connector_control",
        include_str!("../migrations/0008_connector_control.sql"),
    ),
    (
        "0009_notifications",
        include_str!("../migrations/0009_notifications.sql"),
    ),
    (
        "0010_notification_delivery",
        include_str!("../migrations/0010_notification_delivery.sql"),
    ),
    (
        "0011_history",
        include_str!("../migrations/0011_history.sql"),
    ),
    (
        "0012_served_policies",
        include_str!("../migrations/0012_served_policies.sql"),
    ),
    (
        "0013_kept_deliveries",
        include_str!("../migrations/0013_kept_deliveries.sql"),
    ),
    (
        "0014_token_holder",
        include_str!("../migrations/0014_token_holder.sql"),
    ),
    (
        "0015_score_history",
        include_str!("../migrations/0015_score_history.sql"),
    ),
    (AUDIT, include_str!("../migrations/0016_audit.sql")),
];

/// How long a request waits for one of the sessions that hold locks. Actions keep theirs while they run.
const LEASE_TURN: Duration = Duration::from_secs(5);

#[derive(Clone)]
/// PostgreSQL inputs, publication state and served action storage.
pub struct PgStore {
    pub pool: PgPool,
    /// Used by [`PgStore::ask`] alone, once `pool` is full. It opens no connection before.
    spare: PgPool,
    lease_slots: std::sync::Arc<tokio::sync::Semaphore>,
    losses: Losses,
}

/// What a question put to a connection gives, once it does.
type Answer<'c, T> = std::pin::Pin<Box<dyn Future<Output = Result<T, sqlx::Error>> + Send + 'c>>;

tokio::task_local! {
    /// Set while [`PgStore::ask`] takes a connection. It waits for an answer only so long, so the
    /// connection may be one that is not known to work.
    static BOUNDED: ();
}

/// What questions to the database found out about its connections, shared with the pool's checks.
#[derive(Clone, Default)]
struct Losses {
    /// When a connection was last found broken.
    last: std::sync::Arc<std::sync::Mutex<Option<Instant>>>,
    /// When a question last got no answer.
    silence: std::sync::Arc<std::sync::Mutex<Option<Instant>>>,
    /// The last such time after which its connection stayed silent.
    gone: std::sync::Arc<tokio::sync::watch::Sender<Option<Instant>>>,
    /// Held while a silent connection is tested: one tells enough.
    testing: std::sync::Arc<tokio::sync::Mutex<()>>,
}

impl Losses {
    /// How long after a connection broke the others are suspect too.
    const SUSPECT: Duration = Duration::from_secs(30);
    /// A connection is tested as it returns to the pool, so one that did so just now needs no
    /// other test. Testing costs a round trip, as much as most questions asked here.
    const FRESH: Duration = Duration::from_secs(1);

    /// `connection` gave `error`.
    fn note(&self, error: &sqlx::Error, mut connection: sqlx::PgConnection) {
        let now = Instant::now();
        *self.last.lock().unwrap() = Some(now);
        if !is_silence(error) {
            return;
        }
        *self.silence.lock().unwrap() = Some(now);
        let Ok(testing) = self.testing.clone().try_lock_owned() else {
            return;
        };
        let gone = self.gone.clone();
        // A database that only stalls answers in the end.
        tokio::spawn(async move {
            let answer = tokio::time::timeout(LAST_CHANCE, connection.ping()).await;
            if answer.is_err() {
                gone.send_replace(Some(now));
            }
            drop(testing);
        });
    }

    /// See [`PgStore::in_reach`].
    async fn in_reach<T>(
        &self,
        work: impl Future<Output = Result<T, StoreError>>,
    ) -> Result<T, StoreError> {
        let mut gone = self.gone.subscribe();
        let begun = Instant::now();
        // Work that began later has a connection that was opened or tested since.
        let lost = gone.wait_for(|at| at.is_some_and(|at| at > begun));
        tokio::select! {
            done = work => done,
            _ = lost => Err(err(silent())),
        }
    }

    fn suspect(&self) -> bool {
        let last = *self.last.lock().unwrap();
        last.is_some_and(|last| last.elapsed() < Self::SUSPECT)
    }

    /// A pool whose idle connections are tested when that is worth a round trip.
    fn watch(&self, options: PgPoolOptions) -> PgPoolOptions {
        let (before, after) = (self.clone(), self.clone());
        options
            .test_before_acquire(false)
            .after_connect(|connection, _| Box::pin(let_go(connection)))
            .before_acquire(move |connection, meta| {
                let bounded = BOUNDED.try_with(|()| ()).is_ok();
                let test = !bounded || meta.idle_for >= Self::FRESH || before.suspect();
                // One that has not been used since is as silent, and a test would only take long.
                let lost = before
                    .silence
                    .lock()
                    .unwrap()
                    .is_some_and(|at| meta.idle_for >= at.elapsed());
                Box::pin(async move {
                    if lost {
                        return Err(silent());
                    }
                    if test {
                        connection.ping().await?;
                    }
                    Ok(true)
                })
            })
            // The pool tests a connection that returns without a limit, and counts it as in use
            // meanwhile.
            .after_release(move |connection, _| {
                let test = after.suspect();
                Box::pin(async move {
                    if test {
                        let answer = tokio::time::timeout(ACQUIRE_TIMEOUT, connection.ping());
                        answer.await.map_err(|_| silent())??;
                    }
                    Ok(true)
                })
            })
    }
}

/// Have the database end a transaction whose instance has stopped going on with it, and the session
/// of a host that is gone. Either keeps its locks until then, and another instance that takes over
/// waits for them. A shorter limit that the operator set stays.
async fn let_go(connection: &mut sqlx::PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query(
        "SELECT set_config(s.name, b.cap::text, false)
         FROM pg_catalog.pg_settings s
         JOIN (VALUES ('idle_in_transaction_session_timeout', 10000),
                      ('tcp_keepalives_idle', 10),
                      ('tcp_keepalives_interval', 5),
                      ('tcp_keepalives_count', 3)) b(name, cap) ON s.name = b.name
         WHERE CASE WHEN s.setting ~ '^[0-9]+$'
                    THEN s.setting = '0' OR s.setting::bigint > b.cap END",
    )
    .execute(connection)
    .await
    .map(drop)
}

/// No answer came in time.
fn silent() -> sqlx::Error {
    sqlx::Error::Io(std::io::ErrorKind::TimedOut.into())
}

/// Commit `tx`, or say that the database does not confirm it. The change may be stored even so, once
/// the database goes on. Its connection stays in use until then.
pub(crate) async fn commit(tx: Transaction<'_, Postgres>) -> Result<(), StoreError> {
    confirmed(async { tx.commit().await.map_err(err) }).await
}

/// What `work` gives, or that the database did not confirm it in time.
pub(crate) async fn confirmed<T>(
    work: impl Future<Output = Result<T, StoreError>>,
) -> Result<T, StoreError> {
    let answer = tokio::time::timeout(CONFIRM_TIMEOUT, work).await;
    answer.unwrap_or_else(|_| {
        Err(StoreError::Unavailable(
            "the database did not confirm a change in time; a synchronous standby may be away"
                .into(),
        ))
    })
}

fn is_silence(error: &sqlx::Error) -> bool {
    matches!(error, sqlx::Error::Io(e) if e.kind() == std::io::ErrorKind::TimedOut)
}

pub(crate) fn err<E: std::fmt::Display + 'static>(e: E) -> StoreError {
    match (&e as &dyn std::any::Any).downcast_ref::<sqlx::Error>() {
        Some(cause) if passes(cause) => StoreError::Unavailable(e.to_string()),
        _ => StoreError::Io(e.to_string()),
    }
}

/// Whether the same statement may succeed later, with nothing changed about it.
fn passes(e: &sqlx::Error) -> bool {
    use sqlx::Error as E;
    match e {
        E::Io(_) | E::PoolTimedOut | E::PoolClosed | E::WorkerCrashed => true,
        // <https://www.postgresql.org/docs/16/errcodes-appendix.html>
        E::Database(e) => e.code().is_some_and(|code| {
            // Connection lost, transaction rolled back, out of resources, operator intervention;
            // then a standby that accepts no writes, and a lock that is taken.
            ["08", "40", "53", "57"]
                .iter()
                .any(|class| code.starts_with(class))
                || matches!(&*code, "25006" | "55P03")
        }),
        _ => false,
    }
}

/// What to do when the server answers but has no such database (SQLSTATE 3D000).
fn no_database(e: &sqlx::Error) -> Option<String> {
    let e = e.as_database_error()?;
    (e.code()? == "3D000").then(|| {
        format!(
            "{}; run `CREATE DATABASE …` on this server first, or name a database that exists. \
             `seikika serve` creates it when its user may",
            e.message()
        )
    })
}

/// Create the database that `url` names if the server has none of that name, and say whether it
/// did. Only `seikika serve` asks for this: a command that reads must not leave a database behind
/// when its address is mistyped. Every other failure is left for the connection itself to report.
pub async fn create_missing_database(url: &str) -> Result<Option<String>, StoreError> {
    let Ok(options) = url.parse::<sqlx::postgres::PgConnectOptions>() else {
        return Ok(None);
    };
    let first = tokio::time::timeout(ACQUIRE_TIMEOUT, options.connect()).await;
    let missing = match first {
        Ok(Err(e)) => no_database(&e),
        Ok(Ok(open)) => {
            let _ = open.close().await;
            None
        }
        Err(_) => None,
    };
    let (Some(advice), Some(name)) = (missing, options.get_database()) else {
        return Ok(None);
    };
    let refused = |e: sqlx::Error| err(format!("{advice}. Creating it failed: {e}"));
    let maintenance = options.clone().database("postgres");
    let mut server = maintenance.connect().await.map_err(refused)?;
    let create = format!("CREATE DATABASE \"{}\"", name.replace('"', "\"\""));
    let created = sqlx::raw_sql(sqlx::AssertSqlSafe(create))
        .execute(&mut server)
        .await;
    let _ = server.close().await;
    match created {
        Ok(_) => Ok(Some(name.to_owned())),
        // Another instance that starts at the same time was first: a duplicate name, or the
        // unique index behind it.
        Err(sqlx::Error::Database(e)) if matches!(e.code().as_deref(), Some("42P04" | "23505")) => {
            Ok(None)
        }
        Err(e) => Err(refused(e)),
    }
}

impl PgStore {
    /// Reserve bounded capacity for lease sessions independently from ordinary queries.
    pub fn from_pool(pool: PgPool) -> Self {
        Self::with_losses(pool, Losses::default())
    }

    fn with_losses(pool: PgPool, losses: Losses) -> Self {
        let capacity = pool.options().get_max_connections() as usize;
        let spare = PgPoolOptions::new()
            .max_connections(SPARE)
            .acquire_timeout(ACQUIRE_TIMEOUT);
        let spare = losses
            .watch(spare)
            .connect_lazy_with((*pool.connect_options()).clone());
        Self {
            pool,
            spare,
            lease_slots: std::sync::Arc::new(tokio::sync::Semaphore::new(capacity)),
            losses,
        }
    }

    /// A connection for a question. Writes can hold all of the pool's for as long as the database
    /// makes them wait, and reads must go on meanwhile.
    async fn for_question(&self) -> Result<PoolConnection<Postgres>, sqlx::Error> {
        let full = self.pool.size() >= self.pool.options().get_max_connections();
        if !full || self.pool.num_idle() > 0 {
            return self.pool.acquire().await;
        }
        tokio::select! {
            connection = self.pool.acquire() => connection,
            connection = self.spare.acquire() => connection,
        }
    }

    /// What `question` gives. It only reads, so it is put again when its connection broke. When no
    /// answer came, its caller has waited long enough: a host that was lost says nothing.
    async fn ask<T>(
        &self,
        question: impl for<'c> Fn(&'c mut sqlx::PgConnection) -> Answer<'c, T>,
    ) -> Result<T, StoreError> {
        let mut again = false;
        loop {
            let mut connection = BOUNDED.scope((), self.for_question()).await.map_err(err)?;
            let answer = tokio::time::timeout(ACQUIRE_TIMEOUT, question(&mut connection))
                .await
                .unwrap_or_else(|_| Err(silent()));
            match answer {
                Err(e) if passes(&e) => {
                    // Returned to the pool, it would first be tested, which can wait as long.
                    self.losses.note(&e, connection.detach());
                    if again || is_silence(&e) {
                        return Err(err(e));
                    }
                    again = true;
                }
                answer => return answer.map_err(err),
            }
        }
    }

    /// What `work` gives, unless the database is lost meanwhile. When its host is, the connections
    /// stay open and `work` would wait for many minutes. Another question finds that out, two
    /// seconds and [`LAST_CHANCE`] after it was asked. Whether what `work` was writing is stored
    /// is not known, as with any connection that breaks.
    pub async fn in_reach<T>(
        &self,
        work: impl Future<Output = Result<T, StoreError>>,
    ) -> Result<T, StoreError> {
        self.losses.in_reach(work).await
    }

    async fn lease_session(&self) -> Result<LeaseSession, StoreError> {
        // Most are held for moments, so many requests at once take turns.
        let slot = self.lease_slots.clone().acquire_owned();
        let slot = tokio::time::timeout(LEASE_TURN, slot).await;
        let slot = slot.ok().and_then(Result::ok).ok_or_else(|| {
            StoreError::Unavailable("all database lease sessions are busy".into())
        })?;
        let mut connection = self.pool.connect_options().connect().await.map_err(err)?;
        let_go(&mut connection).await.map_err(err)?;
        Ok(LeaseSession {
            open: Some((connection, slot)),
            unanswered: false,
            losses: self.losses.clone(),
        })
    }

    /// How many connections the database accepts from ordinary users, all clients together.
    pub async fn connections_accepted(&self) -> Result<u32, StoreError> {
        let accepted: i32 = sqlx::query_scalar(
            "SELECT current_setting('max_connections')::int
                    - current_setting('superuser_reserved_connections')::int",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(err)?;
        Ok(accepted.unsigned_abs())
    }

    /// How many connections this store opens at most: its pool, as many for leases, and the spare
    /// ones.
    pub fn connections_used(&self) -> u32 {
        2 * self.pool.options().get_max_connections() + SPARE
    }

    /// Connect and apply migrations.
    pub async fn connect(url: &str) -> Result<Self, StoreError> {
        Self::connect_with_max_connections(url, NonZeroU32::new(10).unwrap()).await
    }

    /// Connect and apply migrations with a limit that includes the publisher's advisory-lock session.
    pub async fn connect_with_max_connections(
        url: &str,
        max_connections: NonZeroU32,
    ) -> Result<Self, StoreError> {
        // At start, wait for a database that is still coming up (as sqlx's 30 s default did),
        // though each request later waits only ACQUIRE_TIMEOUT.
        let deadline = Instant::now() + STARTUP_WAIT;
        let losses = Losses::default();
        let pool = loop {
            let options = PgPoolOptions::new()
                .max_connections(max_connections.get())
                .acquire_timeout(ACQUIRE_TIMEOUT);
            let attempt = losses.watch(options).connect(url).await;
            match attempt {
                Ok(pool) => break pool,
                Err(sqlx::Error::Io(_) | sqlx::Error::PoolTimedOut)
                    if Instant::now() < deadline =>
                {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
                Err(e) => return Err(err(no_database(&e).unwrap_or_else(|| e.to_string()))),
            }
        };
        let mut tx = pool.begin().await.map_err(err)?;
        // A pool acquisition deadline cannot bound a queued DDL or advisory lock.
        // pg_settings reports these values in milliseconds. Preserve tighter limits
        // and restore the caller's settings on commit or rollback.
        sqlx::query(
            "SELECT set_config(s.name, b.cap::text, true)
             FROM pg_catalog.pg_settings s
             JOIN (VALUES ('lock_timeout', 1000), ('statement_timeout', 30000)) b(name, cap)
               ON s.name = b.name
             WHERE CASE WHEN s.name IN ('lock_timeout', 'statement_timeout')
                        THEN s.setting = '0' OR s.setting::int > b.cap END",
        )
        .execute(&mut *tx)
        .await
        .map_err(err)?;
        sqlx::query("SELECT pg_advisory_xact_lock(7462100000)")
            .execute(&mut *tx)
            .await
            .map_err(err)?;
        for (name, sql) in MIGRATIONS {
            if (*name == TOKEN_SCOPE && Self::has_token_scope(&mut tx).await?)
                || (*name == AUDIT && Self::has_audit(&mut tx).await?)
            {
                continue;
            }
            // include_str! is &'static; iterating the slice yields &&str — deref for SqlSafeStr.
            sqlx::raw_sql(*sql).execute(&mut *tx).await.map_err(err)?;
        }
        tx.commit().await.map_err(err)?;
        Ok(Self::with_losses(pool, losses))
    }

    /// Whether [`TOKEN_SCOPE`] has run. It would lock the tokens again, and so wait for all who
    /// read them, such as a backup. Its text may not change once a database has applied it.
    async fn has_token_scope(tx: &mut Transaction<'_, Postgres>) -> Result<bool, StoreError> {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM pg_attribute WHERE attrelid = 'seikika.tokens'::regclass
                            AND attname = 'scope' AND NOT attisdropped)",
        )
        .fetch_one(&mut **tx)
        .await
        .map_err(err)
    }

    /// Whether [`AUDIT`] has run. Its indexes would lock a table that is written all the time, and
    /// that the database cleans for minutes once many old events are removed.
    async fn has_audit(tx: &mut Transaction<'_, Postgres>) -> Result<bool, StoreError> {
        // The migration's last statement makes this one, and all of it is one transaction.
        sqlx::query_scalar("SELECT to_regclass('seikika.audit_target') IS NOT NULL")
            .fetch_one(&mut **tx)
            .await
            .map_err(err)
    }

    async fn write_native(
        mut tx: Transaction<'_, Postgres>,
        values: Vec<NativeValue>,
    ) -> Result<u64, StoreError> {
        let version = Self::new_version(&mut tx, None, "native").await?;
        for v in values {
            let current: Option<i64> = sqlx::query_scalar(
                "SELECT max(revision) FROM seikika.native_values WHERE entity_id = $1 AND field = $2",
            )
            .bind(&v.entity)
            .bind(&v.field)
            .fetch_one(&mut *tx)
            .await
            .map_err(err)?;
            let next = current.unwrap_or(0) + 1;
            if v.revision != 0 && v.revision as i64 != next {
                return Err(StoreError::Conflict(format!(
                    "{}.{}: expected revision {next}, got {}",
                    v.entity, v.field, v.revision
                )));
            }
            sqlx::query(
                "INSERT INTO seikika.native_values (entity_id, field, revision, value, author, reason, version)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(&v.entity)
            .bind(&v.field)
            .bind(next)
            .bind(&v.value)
            .bind(&v.author)
            .bind(&v.reason)
            .bind(version)
            .execute(&mut *tx)
            .await
            .map_err(err)?;
        }
        commit(tx).await?;
        Ok(version as u64)
    }

    async fn new_version(
        tx: &mut Transaction<'_, Postgres>,
        connector: Option<&str>,
        kind: &str,
    ) -> Result<i64, StoreError> {
        // PostgreSQL sequences order allocations, not commits. All input writers
        // acquire this transaction lock before taking a version, including empty batches.
        // The one before may hold it for as long as its commit is not confirmed, so this waits only
        // so long, or as the operator has set. With CONFIRM_TIMEOUT for its own commit, the sender
        // still hears before the 30 s after which many give up.
        sqlx::query(
            "WITH patience AS MATERIALIZED (SELECT set_config('lock_timeout',
                 coalesce(nullif(current_setting('lock_timeout'), '0'), '15s'), true))
             SELECT pg_advisory_xact_lock(7462100002) FROM patience",
        )
        .execute(&mut **tx)
        .await
        .map_err(err)?;
        sqlx::query_scalar("INSERT INTO seikika.input_versions (connector, kind) VALUES ($1, $2) RETURNING version")
            .bind(connector)
            .bind(kind)
            .fetch_one(&mut **tx)
            .await
            .map_err(err)
    }

    /// Store one batch of connector messages as one input version, and commit `tx`.
    pub(crate) async fn write_batch(
        mut tx: Transaction<'_, Postgres>,
        connector: &str,
        batch: &[Value],
    ) -> Result<u64, StoreError> {
        let version = Self::new_version(&mut tx, Some(connector), "ingest").await?;
        // `new_version` holds the lock every writer takes, so what this finds stays so.
        for msg in batch {
            let field = |k: &str| msg[k].as_str().unwrap_or_default();
            let Some(expected) = msg["if_version"].as_u64() else {
                continue;
            };
            let found: Option<i64> = sqlx::query_scalar(
                "SELECT version FROM seikika.raw_records
                 WHERE connector = $1 AND kind = $2 AND external_id = $3",
            )
            .bind(connector)
            .bind(field("kind"))
            .bind(field("externalId"))
            .fetch_optional(&mut *tx)
            .await
            .map_err(err)?;
            let found = found.unwrap_or(0).cast_unsigned();
            crate::unchanged(field("externalId"), expected, found)?;
        }
        let (mut records, mut deletes) = (0i32, 0i32);
        let mut command: Option<String> = None;
        for msg in batch {
            let s = |k: &str| msg.get(k).and_then(Value::as_str).unwrap_or_default();
            if command.is_none() {
                command = msg
                    .get("command_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
            }
            match s("type") {
                "record" => {
                    records += 1;
                    sqlx::query(
                        "INSERT INTO seikika.raw_records (connector, kind, external_id, data, observed_at, version)
                         VALUES ($1, $2, $3, $4, $5::timestamptz, $6)
                         ON CONFLICT (connector, kind, external_id)
                         DO UPDATE SET data = EXCLUDED.data, observed_at = EXCLUDED.observed_at, version = EXCLUDED.version",
                    )
                    .bind(connector)
                    .bind(s("kind"))
                    .bind(s("externalId"))
                    .bind(msg.get("data").cloned().unwrap_or(Value::Null))
                    .bind(msg.get("observed_at").and_then(Value::as_str))
                    .bind(version)
                    .execute(&mut *tx)
                    .await
                    .map_err(err)?;
                }
                "delete" => {
                    deletes += 1;
                    sqlx::query("DELETE FROM seikika.raw_records WHERE connector = $1 AND kind = $2 AND external_id = $3")
                        .bind(connector)
                        .bind(s("kind"))
                        .bind(s("externalId"))
                        .execute(&mut *tx)
                        .await
                        .map_err(err)?;
                }
                _ => {}
            }
        }
        sqlx::query("UPDATE seikika.input_versions SET records = $2, deletes = $3, command_id = $4 WHERE version = $1")
            .bind(version)
            .bind(records)
            .bind(deletes)
            .bind(command)
            .execute(&mut *tx)
            .await
            .map_err(err)?;
        commit(tx).await?;
        Ok(version as u64)
    }
}

#[async_trait::async_trait]
impl Store for PgStore {
    async fn ingest(&self, connector: &str, batch: &[Value]) -> Result<u64, StoreError> {
        let tx = self.pool.begin().await.map_err(err)?;
        Self::write_batch(tx, connector, batch).await
    }

    async fn put_native(&self, values: Vec<NativeValue>) -> Result<u64, StoreError> {
        Self::write_native(self.pool.begin().await.map_err(err)?, values).await
    }

    async fn input_version(&self) -> Result<u64, StoreError> {
        let v: Option<i64> = self
            .ask(|connection| {
                Box::pin(
                    sqlx::query_scalar("SELECT max(version) FROM seikika.input_versions")
                        .fetch_one(connection),
                )
            })
            .await?;
        Ok(v.unwrap_or(0) as u64)
    }

    async fn snapshot(&self) -> Result<InputSnapshot, StoreError> {
        let begin = "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY";
        let mut tx = self.pool.begin_with(begin).await.map_err(err)?;
        let version: Option<i64> =
            sqlx::query_scalar("SELECT max(version) FROM seikika.input_versions")
                .fetch_one(&mut *tx)
                .await
                .map_err(err)?;
        let rows = sqlx::query(
            "SELECT connector, kind, external_id, data,
                    to_char(observed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             FROM seikika.raw_records WHERE kind <> $1 ORDER BY connector, kind, external_id",
        )
        .bind(MEMORY_KIND)
        .fetch_all(&mut *tx)
        .await
        .map_err(err)?;
        let records = rows
            .into_iter()
            .map(|r| Record {
                connector: r.get(0),
                kind: r.get(1),
                external_id: r.get(2),
                data: r.get(3),
                observed_at: r.get(4),
            })
            .collect();
        let rows = sqlx::query(
            "SELECT DISTINCT ON (entity_id, field) entity_id, field, value, revision, author, reason, at::text
             FROM seikika.native_values ORDER BY entity_id, field, revision DESC",
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(err)?;
        let native = rows
            .into_iter()
            .map(|r| NativeValue {
                entity: r.get(0),
                field: r.get(1),
                value: r.get(2),
                revision: r.get::<i64, _>(3) as u64,
                author: r.get(4),
                reason: r.get(5),
                at: r.get(6),
            })
            .collect();
        // Nothing to commit: the transaction ends as its connection returns to the pool.
        drop(tx);
        Ok(InputSnapshot {
            version: version.unwrap_or(0) as u64,
            records,
            native,
        })
    }

    async fn own_records(&self, query: OwnRecords<'_>) -> Result<Vec<OwnRecord>, StoreError> {
        // The first record of a page is given whatever its size, so each page gets further.
        let rows = self
            .ask(|connection| {
                Box::pin(
                    sqlx::query(
                        "SELECT external_id, version, data FROM (
                             SELECT external_id, version, data,
                                    sum(octet_length(data::text)) OVER (ORDER BY external_id)
                                        - octet_length(data::text) AS before
                             FROM (SELECT external_id, version, data FROM seikika.raw_records
                                   WHERE connector = $1 AND kind = $2 AND version > $3
                                     AND external_id > $4
                                   ORDER BY external_id LIMIT $5) page
                         ) sized WHERE before < $6 ORDER BY external_id",
                    )
                    .bind(query.connector.to_owned())
                    .bind(query.kind.to_owned())
                    .bind(i64::try_from(query.since).unwrap_or(i64::MAX))
                    .bind(query.after.to_owned())
                    .bind(OWN_PAGE as i64)
                    .bind(OWN_PAGE_BYTES as i64)
                    .fetch_all(connection),
                )
            })
            .await?;
        let record = |r: sqlx::postgres::PgRow| OwnRecord {
            external_id: r.get(0),
            version: r.get::<i64, _>(1).cast_unsigned(),
            data: r.get(2),
        };
        Ok(rows.into_iter().map(record).collect())
    }

    fn keeps_memory(&self) -> bool {
        true
    }

    /// The schema's identity, drawn at random when it was created (`0005_store_epoch`). A restore
    /// from a backup of the schema keeps it, so a reader sees its lower version as a rollback; a
    /// schema created anew, on this cluster or another, starts a new epoch.
    async fn epoch(&self) -> Result<String, StoreError> {
        let epoch: String = self
            .ask(|connection| {
                Box::pin(
                    sqlx::query_scalar("SELECT epoch FROM seikika.store_epoch WHERE singleton")
                        .fetch_one(connection),
                )
            })
            .await?;
        Ok(format!("postgres-{epoch}"))
    }

    fn kind(&self) -> &'static str {
        "postgres"
    }
}

/// A tuple triple: (object, relation, subject).
pub type Tuple = (String, String, String);

/// A personal access token as stored. The token itself is not kept, only its hash.
#[derive(Clone, Debug)]
pub struct StoredToken {
    pub hash: String,
    pub subject: String,
    pub label: Option<String>,
    pub scope: Option<String>,
    /// Unix seconds, like `expires_at`.
    pub created_at: u64,
    pub expires_at: Option<u64>,
    pub revoked: bool,
    /// The `user:` id of the person it belongs to, as the catalog first knew them.
    pub holder: Option<String>,
}

/// What an unrevoked token gives, and to whom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenGrant {
    pub subject: String,
    pub scope: Option<String>,
    /// Unix seconds.
    pub expires_at: Option<i64>,
    /// The `user:` id of the person it belongs to. `None` while no catalog user had its name.
    pub holder_user: Option<String>,
    /// The external ids that this person had.
    pub holder_ids: Option<Vec<String>>,
}

/// Durable identity of one installation of a snapshot's permissions. Reinstalling an
/// earlier snapshot after a policy change advances the generation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicationHead {
    pub snapshot_id: String,
    pub generation: i64,
}

impl PublicationHead {
    /// Effective policy digest embedded in the snapshot identifier.
    pub fn policy_hash(&self) -> Option<&str> {
        self.snapshot_id.split_once('.').map(|(_, hash)| hash)
    }
}

/// One snapshot to record, with the tuple delta since the last one (`full` replaces all tuples).
#[derive(Debug, Clone, Copy)]
pub struct Publication<'a> {
    pub snapshot_id: &'a str,
    pub input_version: u64,
    pub manifest_hash: &'a str,
    /// Digest the operator authorizes this deployment to replace.
    pub replaces_policy: Option<&'a str>,
    /// Every digest of this policy, if it may replace any other one that the database serves, as
    /// long as the database never served this one. `None` if that needs an approval too.
    pub new_policy: Option<&'a [String]>,
    pub summary: &'a Value,
    pub added: &'a [Tuple],
    pub removed: &'a [Tuple],
    pub full: bool,
    pub previous_snapshot: Option<&'a PublicationHead>,
    pub all: &'a [Tuple],
    /// For how many days the audit log is kept. With 0, only a change of the policy is stored in it.
    pub audit_days: u16,
    /// The groups that may read the audit log, as `group:name`.
    pub audit_readers: &'a [String],
}

/// What [`PgStore::publish_installing`] did.
#[derive(Debug, Clone, PartialEq)]
pub struct Installation {
    pub head: PublicationHead,
    /// Whether this call installed the candidate's tuples. It did not when the same snapshot was
    /// already published, possibly by a release that derives other tuples.
    pub installed: bool,
    /// What there is to print about it for the audit log. It is stored, if it has to be.
    pub audited: Vec<crate::audit::Event>,
    /// Events that the audit log did not take. The publication went on without them.
    pub unrecorded: Vec<crate::audit::Event>,
}

/// What [`PgStore::revoke_token`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Revocation {
    /// Nothing: the token is unknown, or was revoked before.
    NotActive,
    /// It is revoked, and the audit log says so.
    Recorded,
    /// It is revoked, and the audit log could not be written.
    Unrecorded,
}

impl Installation {
    fn elsewhere(head: PublicationHead) -> Self {
        Self {
            head,
            installed: false,
            audited: Vec::new(),
            unrecorded: Vec::new(),
        }
    }
}

/// Whether the database ever served a policy under one of the digests `$1`. Releases that do not
/// know `served_policies` record a policy with its snapshots only.
const SERVED_BEFORE: &str =
    "SELECT EXISTS (SELECT 1 FROM seikika.served_policies WHERE digest = ANY($1))
         OR EXISTS (SELECT 1 FROM seikika.snapshots WHERE manifest_hash = ANY($1))";

/// Publishing derived results (only the instance holding the advisory lock calls these).
impl PgStore {
    /// Serialize migrations, store discovery and view installation across OpenFGA replicas.
    pub async fn authz_bootstrap(&self) -> Result<Transaction<'_, Postgres>, StoreError> {
        loop {
            let mut tx = self.pool.begin().await.map_err(err)?;
            let acquired: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock(7462100004)")
                .fetch_one(&mut *tx)
                .await
                .map_err(err)?;
            if acquired {
                return Ok(tx);
            }
            // A waiting SQL statement would retain its snapshot while the winner
            // runs OpenFGA migrations. CREATE INDEX CONCURRENTLY waits for that
            // snapshot to finish, so release it before waiting for the next attempt.
            tx.rollback().await.map_err(err)?;
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// Check this database's portal identity under the OpenFGA bootstrap lock.
    pub async fn authz_store(
        tx: &mut Transaction<'_, Postgres>,
        portal: &str,
    ) -> Result<Option<String>, StoreError> {
        let binding: Option<(String, String)> = sqlx::query_as(
            "SELECT portal, store_id FROM seikika.authorization_store WHERE singleton",
        )
        .fetch_optional(&mut **tx)
        .await
        .map_err(err)?;
        match binding {
            Some((owner, _)) if owner != portal => Err(StoreError::Conflict(format!(
                "the database's OpenFGA store is bound to portal {owner}, so it cannot serve \
                 {portal}; keep portal.name, or use another database"
            ))),
            Some((_, id)) => Ok(Some(id)),
            None => Ok(None),
        }
    }

    /// Establish the immutable binding alongside installation of the tuple view.
    pub async fn bind_authz_store(
        tx: &mut Transaction<'_, Postgres>,
        portal: &str,
        store: &str,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO seikika.authorization_store (singleton, portal, store_id)
                     VALUES (true,$1,$2) ON CONFLICT DO NOTHING",
        )
        .bind(portal)
        .bind(store)
        .execute(&mut **tx)
        .await
        .map_err(err)?;
        if Self::authz_store(tx, portal).await?.as_deref() != Some(store) {
            return Err(StoreError::Conflict(
                "the database already has a different OpenFGA store".into(),
            ));
        }
        Ok(())
    }

    /// Identity of the permission publication currently installed in Postgres.
    pub async fn published_snapshot(&self) -> Result<Option<PublicationHead>, StoreError> {
        let head: Option<(String, i64)> = self
            .ask(|connection| {
                Box::pin(sqlx::query_as(
                    "SELECT snapshot_id, generation FROM seikika.publication_head WHERE singleton",
                )
                .fetch_optional(connection))
            })
            .await?;
        Ok(head.map(|(snapshot_id, generation)| PublicationHead {
            snapshot_id,
            generation,
        }))
    }

    /// Whether this database ever served a policy under one of these digests.
    pub async fn served_before(&self, digests: &[String]) -> Result<bool, StoreError> {
        self.ask(|connection| {
            Box::pin(
                sqlx::query_scalar(SERVED_BEFORE)
                    .bind(digests.to_vec())
                    .fetch_one(connection),
            )
        })
        .await
    }

    /// Whether `p` may replace the policy that `installed` serves since generation `since`.
    async fn may_replace(
        tx: &mut sqlx::PgConnection,
        p: &Publication<'_>,
        installed: &PublicationHead,
        since: i64,
    ) -> Result<bool, StoreError> {
        let current = installed.policy_hash();
        // Input writes can advance the head while an upgrade is preparing. Only a
        // policy activation invalidates that deployment's observed predecessor.
        let observed = p.previous_snapshot.is_some_and(|p| {
            p.policy_hash() == current && (since..=installed.generation).contains(&p.generation)
        });
        if observed && current == p.replaces_policy {
            return Ok(true);
        }
        let Some(digests) = p.new_policy else {
            return Ok(false);
        };
        let served: bool = sqlx::query_scalar(SERVED_BEFORE)
            .bind(digests)
            .fetch_one(tx)
            .await
            .map_err(err)?;
        Ok(!served)
    }

    /// Remember the policies of the stored snapshots as served. The one that was just replaced is
    /// among them, also when a release without the table served it.
    async fn remember_policies(tx: &mut sqlx::PgConnection) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO seikika.served_policies (digest)
             SELECT DISTINCT manifest_hash FROM seikika.snapshots ON CONFLICT DO NOTHING",
        )
        .execute(tx)
        .await
        .map_err(err)?;
        Ok(())
    }

    /// The `(object, relation, subject)` tuples installed by the publication at `generation`,
    /// read in one statement with the head. None are returned once another has replaced it.
    pub async fn installed_tuples(&self, generation: i64) -> Result<BTreeSet<Tuple>, StoreError> {
        let rows: Vec<Tuple> = sqlx::query_as(
            "SELECT t.object, t.relation, t.subject
             FROM seikika.derived_tuples t, seikika.publication_head h
             WHERE h.singleton AND h.generation = $1",
        )
        .bind(generation)
        .fetch_all(&self.pool)
        .await
        .map_err(err)?;
        Ok(rows.into_iter().collect())
    }

    /// Serialize the watermark and tuple update on the same transaction and connection.
    /// Returns the installed generation, or None if another publication superseded the candidate.
    pub async fn publish(
        &self,
        p: &Publication<'_>,
    ) -> Result<Option<PublicationHead>, StoreError> {
        Ok(self.publish_installing(p).await?.map(|done| done.head))
    }

    /// [`Self::publish`], and what this call did for it.
    pub async fn publish_installing(
        &self,
        p: &Publication<'_>,
    ) -> Result<Option<Installation>, StoreError> {
        // An instance that follows another needs no lock, nor does it wait for a publisher.
        let head = self.published_snapshot().await?;
        if let Some(head) = head.filter(|head| head.snapshot_id == p.snapshot_id) {
            return Ok(Some(Installation::elsewhere(head)));
        }
        let mut tx = self.pool.begin().await.map_err(err)?;
        sqlx::query("SELECT pg_advisory_xact_lock(7462100001)")
            .execute(&mut *tx)
            .await
            .map_err(err)?;
        let row: Option<(String, i64, i64, i64)> = sqlx::query_as(
            "SELECT h.snapshot_id, h.generation, h.policy_since, s.input_version FROM seikika.publication_head h JOIN seikika.snapshots s USING (snapshot_id) WHERE h.singleton"
        ).fetch_optional(&mut *tx).await.map_err(err)?;
        let mut generation = 1;
        let mut same_base = false;
        let mut policy_since = generation;
        let mut replaced = None;
        if let Some((id, installed, installed_since, version)) = row {
            let head = PublicationHead {
                snapshot_id: id,
                generation: installed,
            };
            if head.snapshot_id == p.snapshot_id {
                return Ok(Some(Installation::elsewhere(head)));
            }
            same_base = Some(&head) == p.previous_snapshot;
            let switching = head.policy_hash() != Some(p.manifest_hash);
            if version > p.input_version as i64
                || (switching && !Self::may_replace(&mut tx, p, &head, installed_since).await?)
            {
                return Ok(None);
            }
            generation = installed
                .checked_add(1)
                .ok_or_else(|| err("publication generation exhausted"))?;
            policy_since = if switching {
                generation
            } else {
                installed_since
            };
            replaced = head.policy_hash().map(str::to_owned);
        }
        let access = Self::install_tuples(&mut tx, p, same_base).await?;
        Self::store_snapshot(&mut tx, p).await?;
        sqlx::query(
            "INSERT INTO seikika.publication_head(singleton, snapshot_id, generation, policy_since) VALUES (true,$1,$2,$3)
            ON CONFLICT (singleton) DO UPDATE SET snapshot_id = EXCLUDED.snapshot_id, generation = EXCLUDED.generation, policy_since = EXCLUDED.policy_since",
        )
        .bind(p.snapshot_id)
        .bind(generation)
        .bind(policy_since)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
        if policy_since == generation {
            Self::remember_policies(&mut tx).await?;
        }
        let policy = (policy_since == generation).then(|| Self::policy_change(p, replaced));
        let (audited, unrecorded) = Self::audit_change(&mut tx, p, policy, access).await?;
        tx.commit().await.map_err(err)?;
        let head = PublicationHead {
            snapshot_id: p.snapshot_id.to_owned(),
            generation,
        };
        Ok(Some(Installation {
            head,
            installed: true,
            audited,
            unrecorded,
        }))
    }

    async fn store_snapshot(
        tx: &mut sqlx::PgConnection,
        p: &Publication<'_>,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO seikika.snapshots (snapshot_id, input_version, manifest_hash, summary)
             VALUES ($1, $2, $3, $4) ON CONFLICT (snapshot_id) DO NOTHING",
        )
        .bind(p.snapshot_id)
        .bind(p.input_version as i64)
        .bind(p.manifest_hash)
        .bind(p.summary)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
        Ok(())
    }

    /// Store what this publication changed for the audit log. Returns the events, and those that
    /// should be stored and are not.
    async fn audit_change(
        tx: &mut sqlx::PgConnection,
        p: &Publication<'_>,
        policy: Option<crate::audit::Event>,
        access: Vec<crate::audit::Event>,
    ) -> Result<(Vec<crate::audit::Event>, Vec<crate::audit::Event>), StoreError> {
        let changes = policy.into_iter().chain(access);
        let changes = changes.map(crate::audit::Event::bounded);
        // The policy that ends the log is the last thing in it.
        let (mut stored, printed): (Vec<_>, Vec<_>) =
            changes.partition(|event| p.audit_days > 0 || event.event == "policy.change");
        if !crate::audit::insert_aside(tx, &stored).await? {
            return Ok((printed, stored));
        }
        stored.extend(printed);
        Ok((stored, Vec::new()))
    }

    /// The event for a manifest and access model that take over from `replaced`.
    fn policy_change(p: &Publication<'_>, replaced: Option<String>) -> crate::audit::Event {
        use crate::audit::{Event, Outcome};
        let mut event = Event::new("policy.change", Outcome::Success);
        let approved = replaced.is_some() && replaced.as_deref() == p.replaces_policy;
        event.target = Some(p.manifest_hash.to_owned());
        event.detail.insert("replaced".into(), replaced.into());
        event.detail.insert("approved".into(), approved.into());
        let days = p.audit_days.into();
        event.detail.insert("audit_days".into(), days);
        let release = env!("CARGO_PKG_VERSION");
        event.detail.insert("release".into(), release.into());
        event
    }

    /// Remove all but the newest `keep` input versions and snapshots. Records and native values
    /// keep the version they came with, and the snapshot that is served always stays. A long history
    /// goes in parts, so that no statement runs for long and what is removed stays removed.
    pub async fn prune_history(&self, keep: u32) -> Result<(), StoreError> {
        const PART: i64 = 10_000;
        let keep = i64::from(keep);
        let (first, last): (Option<i64>, Option<i64>) =
            sqlx::query_as("SELECT min(version), max(version) - $1 FROM seikika.input_versions")
                .bind(keep)
                .fetch_one(&self.pool)
                .await
                .map_err(err)?;
        let (mut next, last) = (first.unwrap_or(0), last.unwrap_or(-1));
        while next <= last {
            sqlx::query("DELETE FROM seikika.input_versions WHERE version BETWEEN $1 AND $2")
                .bind(next)
                .bind(last.min(next + PART - 1))
                .execute(&self.pool)
                .await
                .map_err(err)?;
            next += PART;
        }
        let until: Option<String> = sqlx::query_scalar(
            "SELECT published_at::text FROM seikika.snapshots
             ORDER BY published_at DESC OFFSET $1 LIMIT 1",
        )
        .bind(keep)
        .fetch_optional(&self.pool)
        .await
        .map_err(err)?;
        while let Some(until) = &until {
            let removed = sqlx::query(
                "DELETE FROM seikika.snapshots WHERE snapshot_id = ANY(ARRAY(
                     SELECT snapshot_id FROM seikika.snapshots s WHERE published_at <= $1::timestamptz
                       AND NOT EXISTS (SELECT 1 FROM seikika.publication_head h
                                       WHERE h.snapshot_id = s.snapshot_id)
                     LIMIT $2))",
            )
            .bind(until)
            .bind(PART)
            .execute(&self.pool)
            .await
            .map_err(err)?;
            if removed.rows_affected() < PART as u64 {
                break;
            }
        }
        Ok(())
    }

    async fn install_tuples(
        tx: &mut sqlx::PgConnection,
        p: &Publication<'_>,
        same_base: bool,
    ) -> Result<Vec<crate::audit::Event>, StoreError> {
        // A delta from other tuples than the installed ones says nothing, as when another instance
        // published first. Everyone waits for this transaction, so read what is there and write
        // the difference: writing every tuple again takes a round trip for each thousand of them.
        let rows: Vec<Tuple>;
        let (added, removed): (Vec<&Tuple>, Vec<&Tuple>) = if same_base && !p.full {
            (p.added.iter().collect(), p.removed.iter().collect())
        } else {
            rows = sqlx::query_as("SELECT object, relation, subject FROM seikika.derived_tuples")
                .fetch_all(&mut *tx)
                .await
                .map_err(err)?;
            let wanted: BTreeSet<&Tuple> = p.all.iter().collect();
            let installed: BTreeSet<&Tuple> = rows.iter().collect();
            (
                wanted.difference(&installed).copied().collect(),
                installed.difference(&wanted).copied().collect(),
            )
        };
        let access = crate::audit::access_change(p.all, &added, &removed, p.audit_readers);
        for (tuples, statement) in [
            (removed, "DELETE FROM seikika.derived_tuples t USING unnest($1::text[], $2::text[], $3::text[]) AS d(object, relation, subject)
                   WHERE (t.object,t.relation,t.subject) = (d.object,d.relation,d.subject)"),
            (added, "INSERT INTO seikika.derived_tuples (object, relation, subject)
                     SELECT * FROM unnest($1::text[], $2::text[], $3::text[]) ON CONFLICT DO NOTHING"),
        ] {
            for chunk in tuples.chunks(1000) {
                let (objects, (relations, subjects)): (Vec<&str>, (Vec<&str>, Vec<&str>)) = chunk
                    .iter()
                    .map(|&(o, r, s)| (o.as_str(), (r.as_str(), s.as_str())))
                    .unzip();
                sqlx::query(statement)
                    .bind(objects)
                    .bind(relations)
                    .bind(subjects)
                    .execute(&mut *tx)
                    .await
                    .map_err(err)?;
            }
        }
        Ok(access)
    }

    /// Store a token's hash for a subject, narrowed to a scope and expiring at a Unix second
    /// when given.
    pub async fn create_token(
        &self,
        hash: &str,
        subject: &str,
        label: Option<&str>,
        scope: Option<&str>,
        expires_at: Option<u64>,
    ) -> Result<(), StoreError> {
        let mut detail = serde_json::Map::from_iter([("subject".to_owned(), subject.into())]);
        detail.extend(scope.map(|scope| ("scope".to_owned(), scope.into())));
        detail.extend(expires_at.map(|at| ("expires_at".to_owned(), at.into())));
        let expires_at = expires_at.map(|s| i64::try_from(s).unwrap_or(i64::MAX));
        let mut tx = self.pool.begin().await.map_err(err)?;
        sqlx::query(
            "INSERT INTO seikika.tokens (token_hash, subject, label, scope, expires_at)
             VALUES ($1, $2, $3, $4, to_timestamp($5))",
        )
        .bind(hash)
        .bind(subject)
        .bind(label)
        .bind(scope)
        .bind(expires_at)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
        // A token that nobody could find in the log is not made.
        let event = crate::audit::token(&mut tx, "token.create", hash, detail).await?;
        if !crate::audit::insert_aside(&mut tx, &[event]).await? {
            let refused = "the audit log could not be written, so no token was created";
            return Err(StoreError::Unavailable(refused.into()));
        }
        commit(tx).await
    }

    /// Every stored token, or those with one subject or holder, oldest first.
    pub async fn tokens(&self, subject: Option<&str>) -> Result<Vec<StoredToken>, StoreError> {
        let rows = sqlx::query(
            "SELECT token_hash, subject, label, scope,
                    EXTRACT(EPOCH FROM created_at)::bigint AS created,
                    EXTRACT(EPOCH FROM expires_at)::bigint AS expires,
                    revoked_at IS NOT NULL AS revoked, holder_user
             FROM seikika.tokens
             WHERE $1::text IS NULL OR lower(subject) = lower($1)
                OR lower(holder_user) IN (lower($1), 'user:' || lower($1))
             ORDER BY created_at, token_hash",
        )
        .bind(subject)
        .fetch_all(&self.pool)
        .await
        .map_err(err)?;
        let seconds = |at: i64| u64::try_from(at).unwrap_or(0);
        rows.iter()
            .map(|row| {
                Ok(StoredToken {
                    hash: row.try_get("token_hash")?,
                    subject: row.try_get("subject")?,
                    label: row.try_get("label")?,
                    scope: row.try_get("scope")?,
                    created_at: seconds(row.try_get("created")?),
                    expires_at: row.try_get::<Option<i64>, _>("expires")?.map(seconds),
                    revoked: row.try_get("revoked")?,
                    holder: row.try_get("holder_user")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(err)
    }

    /// Refuse a token from the next request on, also when the audit log cannot say so.
    pub async fn revoke_token(&self, hash: &str) -> Result<Revocation, StoreError> {
        let mut tx = self.pool.begin().await.map_err(err)?;
        let subject: Option<String> = sqlx::query_scalar(
            "UPDATE seikika.tokens SET revoked_at = now()
             WHERE token_hash = $1 AND revoked_at IS NULL RETURNING subject",
        )
        .bind(hash)
        .fetch_optional(&mut *tx)
        .await
        .map_err(err)?;
        let Some(subject) = subject else {
            return Ok(Revocation::NotActive);
        };
        let detail = serde_json::Map::from_iter([("subject".to_owned(), subject.into())]);
        let event = crate::audit::token(&mut tx, "token.revoke", hash, detail).await?;
        let recorded = crate::audit::insert_aside(&mut tx, &[event]).await?;
        commit(tx).await?;
        Ok(match recorded {
            true => Revocation::Recorded,
            false => Revocation::Unrecorded,
        })
    }

    /// The unrevoked, unexpired tokens whose holder is not known, or has no external id yet: hash
    /// and subject.
    pub async fn tokens_without_holder(&self) -> Result<Vec<(String, String)>, StoreError> {
        sqlx::query_as(
            "SELECT token_hash, subject FROM seikika.tokens
             WHERE coalesce(cardinality(holder_ids), 0) = 0 AND revoked_at IS NULL
               AND (expires_at IS NULL OR expires_at > now())",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(err)
    }

    /// Record who a token belongs to. A holder who is known by an external id stays, and one who
    /// is not only gains the ids of the same user.
    pub async fn hold_token(
        &self,
        hash: &str,
        user: &str,
        ids: &[String],
    ) -> Result<(), StoreError> {
        sqlx::query(
            "UPDATE seikika.tokens SET holder_user = $2, holder_ids = $3
             WHERE token_hash = $1 AND coalesce(cardinality(holder_ids), 0) = 0
               AND (holder_user IS NULL OR holder_user = $2)",
        )
        .bind(hash)
        .bind(user)
        .bind(ids)
        .execute(&self.pool)
        .await
        .map_err(err)?;
        Ok(())
    }

    /// What an unrevoked token hash gives. An expired
    /// token is returned too, so it is refused as expired rather than as unknown. An error means
    /// the database could not say, which is not the same as an unknown token.
    pub async fn token_grant(&self, hash: &str) -> Result<Option<TokenGrant>, StoreError> {
        let hash = hash.to_owned();
        self.ask(|connection| {
            Box::pin(
                sqlx::query(
                    "SELECT subject, scope, EXTRACT(EPOCH FROM expires_at)::bigint AS expires_at,
                            holder_user, holder_ids
                     FROM seikika.tokens WHERE token_hash = $1 AND revoked_at IS NULL",
                )
                .bind(hash.clone())
                .map(|row: sqlx::postgres::PgRow| TokenGrant {
                    subject: row.get("subject"),
                    scope: row.get("scope"),
                    expires_at: row.get("expires_at"),
                    holder_user: row.get("holder_user"),
                    holder_ids: row.get("holder_ids"),
                })
                .fetch_optional(connection),
            )
        })
        .await
    }

    /// Keep a browser session by the hash of its cookie, and drop the ones that have ended.
    pub async fn create_session(
        &self,
        hash: &str,
        subject: &str,
        expires_at: u64,
    ) -> Result<(), StoreError> {
        sqlx::query("DELETE FROM seikika.sessions WHERE expires_at <= now()")
            .execute(&self.pool)
            .await
            .map_err(err)?;
        sqlx::query(
            "INSERT INTO seikika.sessions (session_hash, subject, expires_at)
             VALUES ($1, $2, to_timestamp($3))",
        )
        .bind(hash)
        .bind(subject)
        .bind(i64::try_from(expires_at).unwrap_or(i64::MAX))
        .execute(&self.pool)
        .await
        .map_err(err)?;
        Ok(())
    }

    /// The subject of a live browser session, by the hash of its cookie. An error means the
    /// database could not say, which is not the same as a session that has ended.
    pub async fn session_subject(&self, hash: &str) -> Result<Option<String>, StoreError> {
        sqlx::query_scalar(
            "SELECT subject FROM seikika.sessions WHERE session_hash = $1 AND expires_at > now()",
        )
        .bind(hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(err)
    }

    /// End a browser session.
    pub async fn delete_session(&self, hash: &str) -> Result<(), StoreError> {
        sqlx::query("DELETE FROM seikika.sessions WHERE session_hash = $1")
            .bind(hash)
            .execute(&self.pool)
            .await
            .map_err(err)?;
        Ok(())
    }

    /// Store an action run's record (a JSON document), replacing the one with its id.
    pub async fn put_run(&self, id: &str, doc: &str) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO seikika.runs (id, doc) VALUES ($1, $2::jsonb)
             ON CONFLICT (id) DO UPDATE SET doc = EXCLUDED.doc, updated_at = now()",
        )
        .bind(id)
        .bind(doc)
        .execute(&self.pool)
        .await
        .map_err(err)?;
        Ok(())
    }

    /// Every stored run record.
    pub async fn runs(&self) -> Result<Vec<String>, StoreError> {
        sqlx::query_scalar("SELECT doc::text FROM seikika.runs ORDER BY id")
            .fetch_all(&self.pool)
            .await
            .map_err(err)
    }

    /// Read records in one portal. Background reconciliation can omit terminal states.
    pub async fn portal_runs(
        &self,
        portal: &str,
        unfinished_only: bool,
    ) -> Result<Vec<String>, StoreError> {
        sqlx::query_scalar(
            "SELECT doc::text FROM seikika.runs WHERE doc->>'portal' = $1
            AND (NOT $2 OR doc->>'state' = ANY($3)) ORDER BY id",
        )
        .bind(portal)
        .bind(unfinished_only)
        .bind(RECONCILABLE_STATES)
        .fetch_all(&self.pool)
        .await
        .map_err(err)
    }

    /// Record a spent confirm token.
    pub async fn put_spent(&self, token: &str, issued: i64) -> Result<(), StoreError> {
        sqlx::query("INSERT INTO seikika.spent_tokens (token, issued) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(token)
            .bind(issued)
            .execute(&self.pool)
            .await
            .map_err(err)?;
        Ok(())
    }

    /// Confirm tokens spent since `since` (seconds since the epoch).
    pub async fn spent(&self, since: i64) -> Result<Vec<(String, i64)>, StoreError> {
        sqlx::query_as("SELECT token, issued FROM seikika.spent_tokens WHERE issued >= $1")
            .bind(since)
            .fetch_all(&self.pool)
            .await
            .map_err(err)
    }
}

/// A connection outside the pool, and its share of how many there may be.
struct LeaseSession {
    /// Taken when dropped.
    open: Option<(sqlx::PgConnection, tokio::sync::OwnedSemaphorePermit)>,
    /// A change was begun and is not known to have ended.
    unanswered: bool,
    losses: Losses,
}

impl LeaseSession {
    fn connection(&mut self) -> &mut sqlx::PgConnection {
        &mut self.open.as_mut().expect("open until dropped").0
    }

    /// The connection, for a change. Call [`LeaseSession::answered`] once it has ended.
    fn change(&mut self) -> &mut sqlx::PgConnection {
        self.unanswered = true;
        self.connection()
    }

    fn answered(&mut self) {
        self.unanswered = false;
    }
}

impl Drop for LeaseSession {
    /// The database keeps the session of a change it has not answered, and its locks, however the
    /// connection is closed. The share is given back only when that ends, or changes that nobody
    /// waits for any more would use up the connections the database accepts.
    fn drop(&mut self) {
        let Some((mut connection, slot)) = self.open.take() else {
            return;
        };
        if !self.unanswered {
            return;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let losses = self.losses.clone();
        runtime.spawn(async move {
            let _ = losses
                .in_reach(async { connection.ping().await.map_err(err) })
                .await;
            drop((connection, slot));
        });
    }
}

/// A dedicated session holds a shared publication lock until the guarded effect completes.
/// Closing the connection releases the lock, including when the request is cancelled.
pub struct PublicationGuard {
    session: LeaseSession,
}

impl PublicationGuard {
    /// Commit on the same connection that admitted the permission check.
    pub async fn put_native(&mut self, values: Vec<NativeValue>) -> Result<u64, StoreError> {
        let tx = self.session.change().begin().await.map_err(err)?;
        let written = PgStore::write_native(tx, values).await?;
        self.session.answered();
        Ok(written)
    }
}

impl PgStore {
    /// Acquire a shared fence only if the expected snapshot and generation are current.
    pub async fn lock_publication(
        &self,
        expected: &str,
        generation: i64,
    ) -> Result<Option<PublicationGuard>, StoreError> {
        let mut session = self.lease_session().await?;
        let locked: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock_shared(7462100001)")
            .fetch_one(session.connection())
            .await
            .map_err(err)?;
        if !locked {
            return Ok(None);
        }
        let current: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM seikika.publication_head WHERE singleton AND snapshot_id = $1 AND generation = $2)")
            .bind(expected).bind(generation).fetch_one(session.connection()).await.map_err(err)?;
        Ok(current.then_some(PublicationGuard { session }))
    }
}

/// An exclusive session for transitions of one run. Closing the connection releases
/// the advisory lock. Writes use this same connection so losing it fences the owner.
pub struct PgRunLease {
    session: LeaseSession,
}

impl PgStore {
    /// Acquire exclusive ownership of a run transition or return None if another worker owns it.
    pub async fn try_run_lease(&self, id: &str) -> Result<Option<PgRunLease>, StoreError> {
        let mut session = self.lease_session().await?;
        let locked: bool =
            sqlx::query_scalar("SELECT pg_try_advisory_lock(hashtextextended($1,7462100003))")
                .bind(id)
                .fetch_one(session.connection())
                .await
                .map_err(err)?;
        Ok(locked.then_some(PgRunLease { session }))
    }

    /// Read the persisted document for one run in the requested portal.
    pub async fn run_doc(&self, id: &str, portal: &str) -> Result<Option<String>, StoreError> {
        sqlx::query_scalar("SELECT doc::text FROM seikika.runs WHERE id=$1 AND doc->>'portal'=$2")
            .bind(id)
            .bind(portal)
            .fetch_optional(&self.pool)
            .await
            .map_err(err)
    }
}

/// Lock and verify the expected permission publication on the same transaction as a write.
pub(crate) async fn require_publication(
    tx: &mut Transaction<'_, Postgres>,
    snapshot: &str,
    generation: i64,
) -> Result<(), StoreError> {
    let head: Option<(String, i64)> = sqlx::query_as(
        "SELECT snapshot_id,generation FROM seikika.publication_head WHERE singleton FOR SHARE",
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(err)?;
    if head.is_some_and(|(id, current)| id == snapshot && current == generation) {
        Ok(())
    } else {
        Err(StoreError::Conflict("permission snapshot changed".into()))
    }
}

/// The notifications that commit with a run transition, so neither exists without the other.
#[derive(Debug, Clone, Copy)]
pub struct Inbox<'a> {
    pub portal: &'a str,
    pub changes: &'a [crate::notifications::Change],
}

impl PgRunLease {
    /// Spend the token and insert its first audit record, and send the notifications the run
    /// calls for, in one transaction.
    pub async fn admit(
        &mut self,
        token: &str,
        issued: i64,
        id: &str,
        doc: &str,
        (snapshot, generation): (&str, i64),
        inbox: Inbox<'_>,
    ) -> Result<bool, StoreError> {
        let connection = self.session.change();
        let admitted = confirmed(async {
            let mut tx = connection.begin().await.map_err(err)?;
            require_publication(&mut tx, snapshot, generation).await?;
            let claimed = sqlx::query("INSERT INTO seikika.spent_tokens (token, issued) VALUES ($1,$2) ON CONFLICT DO NOTHING")
                .bind(token).bind(issued).execute(&mut *tx).await.map_err(err)?.rows_affected();
            if claimed == 0 {
                tx.rollback().await.map_err(err)?;
                return Ok(false);
            }
            sqlx::query("INSERT INTO seikika.runs(id,doc) VALUES ($1,$2::jsonb)")
                .bind(id)
                .bind(doc)
                .execute(&mut *tx)
                .await
                .map_err(err)?;
            crate::notifications::write(&mut tx, inbox.portal, inbox.changes).await?;
            tx.commit().await.map_err(err)?;
            Ok(true)
        })
        .await?;
        self.session.answered();
        Ok(admitted)
    }

    /// Commit an authorized run transition only while the expected publication is installed.
    /// When the database doesn't confirm it in time, it may be stored even so.
    pub async fn save_authorized(
        &mut self,
        id: &str,
        doc: &str,
        publication: (&str, i64),
        inbox: Inbox<'_>,
    ) -> Result<(), StoreError> {
        confirmed(self.store(id, doc, Some(publication), inbox)).await
    }

    /// Persist worker progress on the connection that owns this run. When the database doesn't
    /// confirm it in time, it may be stored even so.
    pub async fn save(&mut self, id: &str, doc: &str, inbox: Inbox<'_>) -> Result<(), StoreError> {
        confirmed(self.store(id, doc, None, inbox)).await
    }

    /// Persist what a run did, however long the database takes. Nobody waits for the answer, and
    /// the run could not be looked at again to find out.
    pub async fn save_outcome(
        &mut self,
        id: &str,
        doc: &str,
        inbox: Inbox<'_>,
    ) -> Result<(), StoreError> {
        let losses = self.session.losses.clone();
        losses.in_reach(self.store(id, doc, None, inbox)).await
    }

    async fn store(
        &mut self,
        id: &str,
        doc: &str,
        publication: Option<(&str, i64)>,
        inbox: Inbox<'_>,
    ) -> Result<(), StoreError> {
        let mut tx = self.session.change().begin().await.map_err(err)?;
        if let Some((snapshot, generation)) = publication {
            require_publication(&mut tx, snapshot, generation).await?;
        }
        Self::write_doc(&mut tx, id, doc).await?;
        crate::notifications::write(&mut tx, inbox.portal, inbox.changes).await?;
        tx.commit().await.map_err(err)?;
        self.session.answered();
        Ok(())
    }

    async fn write_doc(
        conn: &mut sqlx::PgConnection,
        id: &str,
        doc: &str,
    ) -> Result<(), StoreError> {
        let written =
            sqlx::query("UPDATE seikika.runs SET doc=$2::jsonb, updated_at=now() WHERE id=$1")
                .bind(id)
                .bind(doc)
                .execute(conn)
                .await
                .map_err(err)?
                .rows_affected();
        if written != 1 {
            return Err(StoreError::Conflict("run no longer exists".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::MIGRATIONS;

    #[test]
    fn every_migration_file_is_applied_in_order() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
        let mut files: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| {
                e.ok()?
                    .file_name()
                    .to_str()?
                    .strip_suffix(".sql")
                    .map(str::to_owned)
            })
            .collect();
        files.sort();
        let listed: Vec<&str> = MIGRATIONS.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            listed, files,
            "list every file in migrations/ in MIGRATIONS, in order"
        );
    }
}
