//! A [`Contract`] against Postgres: the ledger, migrations under an exclusive advisory lock,
//! verification of the live schema, and guard SQL a client runs in its own transaction.

use super::{Applied, Contract, Kind, Problem, Role, admits, problem};
use sqlx::{Connection, PgConnection, Row};

/// Why the database could not be used.
#[derive(Debug)]
pub enum Error {
    /// The contract refuses this client or this store: drift, a newer store, missing relations.
    Refused(Problem),
    /// The database could not be reached or answered with an error.
    Failed(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Refused(p) => write!(f, "{p}"),
            Error::Failed(e) => f.write_str(e),
        }
    }
}

fn failed(e: sqlx::Error) -> Error {
    Error::Failed(e.to_string())
}

/// What a migration run did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migrated {
    /// The ids applied now, in order.
    pub applied: Vec<u32>,
    /// The ledger's newest migration afterwards; above the contract's level when a newer client
    /// migrated first.
    pub store_level: u32,
}

/// The ledger table's definition. Its columns are part of every contract and never change.
pub fn ledger_ddl(c: &Contract) -> String {
    format!(
        "CREATE TABLE IF NOT EXISTS {s}.{l} (\n  \
           contract    TEXT        NOT NULL,\n  \
           id          INTEGER     NOT NULL CHECK (id > 0),\n  \
           description TEXT        NOT NULL,\n  \
           sha256      TEXT        NOT NULL CHECK (sha256 ~ '^[0-9a-f]{{64}}$'),\n  \
           min_writer  INTEGER     NOT NULL CHECK (min_writer BETWEEN 1 AND id),\n  \
           min_reader  INTEGER     NOT NULL CHECK (min_reader BETWEEN 1 AND id),\n  \
           applied_at  TIMESTAMPTZ NOT NULL DEFAULT now(),\n  \
           applied_by  TEXT        NOT NULL DEFAULT current_user,\n  \
           PRIMARY KEY (contract, id)\n)",
        s = c.schema,
        l = c.ledger
    )
}

fn literal(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

async fn connect(url: &str) -> Result<PgConnection, Error> {
    let mut conn = PgConnection::connect(url).await.map_err(failed)?;
    sqlx::raw_sql("SET statement_timeout = '120s'; SET lock_timeout = '30s'")
        .execute(&mut conn)
        .await
        .map_err(failed)?;
    Ok(conn)
}

async fn ledger_exists(conn: &mut PgConnection, c: &Contract) -> Result<bool, Error> {
    sqlx::query_scalar::<_, bool>("SELECT to_regclass($1) IS NOT NULL")
        .bind(format!("{}.{}", c.schema, c.ledger))
        .fetch_one(conn)
        .await
        .map_err(failed)
}

async fn applied(conn: &mut PgConnection, c: &Contract) -> Result<Vec<Applied>, Error> {
    if !ledger_exists(&mut *conn, c).await? {
        return Ok(Vec::new());
    }
    let sql = format!(
        "SELECT id, sha256, min_writer, min_reader FROM {}.{} WHERE contract = $1 ORDER BY id",
        c.schema, c.ledger
    );
    // schema and ledger are checked unquoted identifiers (`Contract::load`).
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(&c.name)
        .fetch_all(conn)
        .await
        .map_err(failed)?;
    rows.iter()
        .map(|r| {
            let n = |col: &str| r.try_get::<i32, _>(col).map(|v| v.max(0) as u32);
            Ok(Applied {
                id: n("id")?,
                sha256: r.try_get("sha256")?,
                min_writer: n("min_writer")?,
                min_reader: n("min_reader")?,
            })
        })
        .collect::<Result<_, sqlx::Error>>()
        .map_err(failed)
}

/// Apply this contract's missing migrations, each with its ledger row, in one transaction under
/// the contract's exclusive advisory lock. A store already ahead of the contract is left alone if
/// it still admits this level as a writer. Refuses on drift or a gap in the ledger.
pub async fn migrate(url: &str, c: &Contract, by: &str) -> Result<Migrated, Error> {
    let mut conn = connect(url).await?;
    let mut tx = conn.begin().await.map_err(failed)?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(c.lock_key())
        .execute(&mut *tx)
        .await
        .map_err(failed)?;
    let schema_exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_namespace WHERE nspname = $1)")
            .bind(&c.schema)
            .fetch_one(&mut *tx)
            .await
            .map_err(failed)?;
    if !schema_exists {
        return Err(Error::Refused(problem(
            "schema.missing",
            format!("schema {} does not exist; its owner creates it", c.schema),
        )));
    }
    // Only when missing: CREATE … IF NOT EXISTS still needs CREATE on the schema.
    if !ledger_exists(&mut tx, c).await? {
        sqlx::raw_sql(sqlx::AssertSqlSafe(ledger_ddl(c)))
            .execute(&mut *tx)
            .await
            .map_err(failed)?;
    }
    let before = applied(&mut tx, c).await?;
    // A migration that ends the transaction (a COMMIT hidden in a procedure, say: `check` refuses
    // the statements it can see) would commit half a run and release the lock. Notice it, and
    // write no ledger row for that migration or any after it.
    let xact = || sqlx::query_scalar::<_, String>("SELECT pg_current_xact_id()::text");
    let ours = xact().fetch_one(&mut *tx).await.map_err(failed)?;
    // Every applied migration this file knows must match it; a newer store must still take us.
    match admits(c, &before, Role::Writer) {
        Ok(()) => {}
        Err(p) if p.code == "ledger.behind" => {}
        Err(p) => return Err(Error::Refused(p)),
    }
    let mut done = Vec::new();
    for m in c.migrations.iter().skip(before.len()) {
        sqlx::raw_sql(sqlx::AssertSqlSafe(m.sql.clone()))
            .execute(&mut *tx)
            .await
            .map_err(|e| Error::Failed(format!("migration {} ({}): {e}", m.id, m.file)))?;
        if xact().fetch_one(&mut *tx).await.map_err(failed)? != ours {
            return Err(Error::Refused(problem(
                "migration.transaction",
                format!(
                    "migration {} ({}) ended the migrator's transaction, so what it ran before \
                     then may be committed, without its ledger row; repair the schema by hand \
                     and remove the transaction control from the migration",
                    m.id, m.file
                ),
            )));
        }
        let insert = format!(
            "INSERT INTO {}.{} (contract, id, description, sha256, min_writer, min_reader, \
             applied_by) VALUES ($1, $2, $3, $4, $5, $6, $7)",
            c.schema, c.ledger
        );
        sqlx::query(sqlx::AssertSqlSafe(insert))
            .bind(&c.name)
            .bind(m.id as i32)
            .bind(&m.description)
            .bind(&m.sha256)
            .bind(m.min_writer as i32)
            .bind(m.min_reader as i32)
            .bind(by)
            .execute(&mut *tx)
            .await
            .map_err(failed)?;
        done.push(m.id);
    }
    tx.commit().await.map_err(failed)?;
    Ok(Migrated {
        store_level: (before.len() as u32).max(c.level()),
        applied: done,
    })
}

/// Check that a client at this contract's level may act as `role`: the ledger matches, the store
/// admits the level, and every declared relation exists with its declared columns and types.
pub async fn verify(url: &str, c: &Contract, role: Role) -> Result<u32, Error> {
    let mut conn = connect(url).await?;
    let mut tx = conn.begin().await.map_err(failed)?;
    // format_type leaves out the schema of a type on the search path: pin it, so a domain or
    // enum prints as `custom.email` whatever the role's search_path.
    sqlx::raw_sql(
        "SET TRANSACTION ISOLATION LEVEL REPEATABLE READ; SET LOCAL search_path = pg_catalog",
    )
    .execute(&mut *tx)
    .await
    .map_err(failed)?;
    if !ledger_exists(&mut tx, c).await? {
        return Err(Error::Refused(problem(
            "ledger.missing",
            format!("{}.{} does not exist: migrate first", c.schema, c.ledger),
        )));
    }
    let ledger = applied(&mut tx, c).await?;
    admits(c, &ledger, role).map_err(Error::Refused)?;
    let rows = sqlx::query(
        "SELECT c.relname, c.relkind::text, a.attname, format_type(a.atttypid, a.atttypmod) \
         FROM pg_class c \
         JOIN pg_namespace n ON n.oid = c.relnamespace \
         JOIN pg_attribute a ON a.attrelid = c.oid \
         WHERE n.nspname = $1 AND a.attnum > 0 AND NOT a.attisdropped",
    )
    .bind(&c.schema)
    .fetch_all(&mut *tx)
    .await
    .map_err(failed)?;
    let mut live: std::collections::BTreeMap<String, (String, Vec<(String, String)>)> =
        Default::default();
    for r in &rows {
        let get = |i: usize| r.try_get::<String, _>(i).map_err(failed);
        let entry = live
            .entry(get(0)?)
            .or_insert_with(|| (String::new(), Vec::new()));
        entry.0 = get(1)?;
        entry.1.push((get(2)?, get(3)?));
    }
    let mut missing = Vec::new();
    for (name, rel) in &c.relations {
        let want = match rel.kind {
            Kind::Table => ["r", "p"],
            Kind::View => ["v", "m"],
        };
        let Some((kind, columns)) = live.get(name) else {
            missing.push(format!(
                "{} {}.{name} is missing",
                rel.kind.name(),
                c.schema
            ));
            continue;
        };
        if !want.contains(&kind.as_str()) {
            missing.push(format!("{}.{name} is not a {}", c.schema, rel.kind.name()));
            continue;
        }
        for (column, ty) in &rel.columns {
            match columns.iter().find(|(n, _)| n == column) {
                None => missing.push(format!("{name}.{column} is missing")),
                Some((_, t)) if t != ty => {
                    missing.push(format!("{name}.{column} is {t}, not {ty}"))
                }
                Some(_) => {}
            }
        }
    }
    if !missing.is_empty() {
        return Err(Error::Refused(problem(
            "relation.drift",
            missing.join("; "),
        )));
    }
    Ok(ledger.len() as u32)
}

/// SQL a client runs at the start of its own transaction, before it reads or writes: it takes the
/// contract's lock shared, so no migration runs underneath it, and fails with an error whose
/// message starts `seikika-contract:` unless the ledger admits this contract's level for `role`.
/// It needs no procedural language, so it runs wherever plain SQL does.
pub fn guard(c: &Contract, role: Role) -> String {
    let ledger = format!("{}.{}", c.schema, c.ledger);
    let column = match role {
        Role::Writer => "min_writer",
        Role::Reader => "min_reader",
    };
    let name = literal(&c.name);
    let fail = |cond: String, msg: String| {
        format!(
            "SELECT (CASE WHEN {cond} THEN NULL ELSE {} END)::integer;\n",
            literal(&format!("seikika-contract: {msg}").replace('"', ""))
        )
    };
    let mut sql = format!(
        "SELECT pg_advisory_xact_lock_shared(hashtextextended({}, 0));\n",
        literal(&c.lock_key())
    );
    // A statement of its own, first: the next one names the ledger, and Postgres resolves names
    // per statement, so a store never migrated fails with this message, not "does not exist".
    sql.push_str(&fail(
        format!("to_regclass({}) IS NOT NULL", literal(&ledger)),
        format!("{ledger} does not exist: migrate first"),
    ));
    // Then one query, whatever the number of migrations: the first problem, or none. One SELECT
    // per migration cost 42 ms a transaction at 1000 migrations; a VALUES list costs 4 ms.
    let level = c.level();
    let expected = c
        .migrations
        .iter()
        .map(|m| format!("({}, {})", m.id, literal(&m.sha256)))
        .chain(std::iter::once("(0, NULL)".to_owned()))
        .collect::<Vec<_>>()
        .join(", ");
    let message = |text: String| literal(&format!("seikika-contract: {text}").replace('"', ""));
    let fewer = message(format!(
        "{} has fewer migrations than level {level}: migrate first",
        c.name
    ));
    let drifted = (
        message("migration ".into()),
        literal(&format!(" of {} drifted from this contract", c.name).replace('"', "")),
    );
    let newer = message(format!(
        "{} needs a newer {} than level {level}",
        c.name,
        role.name()
    ));
    sql.push_str(&format!(
        "SELECT (COALESCE(\n  \
           (SELECT {fewer} WHERE (SELECT count(*) FROM {ledger} WHERE contract = {name} \
             AND id <= {level}) <> {level}),\n  \
           (SELECT {} || e.id || {} FROM (VALUES {expected}) AS e(id, sha256) \
             WHERE e.id > 0 AND NOT EXISTS (SELECT 1 FROM {ledger} l WHERE l.contract = {name} \
             AND l.id = e.id AND l.sha256 = e.sha256) ORDER BY e.id LIMIT 1),\n  \
           (SELECT {newer} WHERE COALESCE((SELECT max({column}) FROM {ledger} \
             WHERE contract = {name}), 1) > {level})\n\
         ))::integer;\n",
        drifted.0, drifted.1
    ));
    sql
}
