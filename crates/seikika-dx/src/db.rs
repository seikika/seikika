//! The DX custom tables: publish, read and audit, each in one transaction that starts with the
//! schema contract's guard, so a client the database no longer admits stops before it writes rows
//! a newer reader would misread (docs/design/schema-contracts.md).

use crate::report::{Publication, Rows, parse, publisher, rows, sha256};
use seikika_identity::PortalId;
use seikika_store::schema_contract::{Contract, Role, pg, redact};
use serde_json::Value;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions, PgSslMode};
use sqlx::{PgPool, Row};
use std::str::FromStr;
use std::time::Duration;

/// Why the store did not do what was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Missing, refused or tampered with, or the contract refuses this client (exit 1).
    Refused(String),
    /// The database could not be reached or failed (exit 2).
    Failed(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Refused(m) | Error::Failed(m) => f.write_str(m),
        }
    }
}

/// What a publish did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Published {
    /// Stored, with this many levels and rule outcomes.
    Stored { levels: usize, outcomes: usize },
    /// This attempt already stored these same bytes.
    Already,
    /// A newer run or attempt has already published; nothing was written.
    Stale(String),
}

/// The ledger, named in "nothing is published yet".
const LEDGER: &str = "custom.seikika_dx_migrations";

/// A pool on a DX Data Cloud database, with the contract it is used under.
pub struct Store {
    pool: PgPool,
    url: String,
    contract: Contract,
}

/// Verify the DX server's identity by default, preserving an explicit connection mode.
/// The default checks both hostname and certificate against the system's roots or
/// an `sslrootcert` file. libpq's `sslrootcert=system` means the system's roots, which is what
/// no `sslrootcert` means here, so it is dropped rather than read as a file named `system`.
pub fn with_tls(url: &str) -> String {
    let url = match url.split_once('?') {
        Some((base, query)) => {
            let kept: Vec<&str> = query
                .split('&')
                .filter(|p| *p != "sslrootcert=system")
                .collect();
            if kept.is_empty() {
                base.to_owned()
            } else {
                format!("{base}?{}", kept.join("&"))
            }
        }
        None => url.to_owned(),
    };
    // A password or application name can contain the literal text "sslmode=".
    // Fragments are not sent to PostgreSQL and must not swallow the appended mode.
    let url = url.split('#').next().unwrap_or_default();
    if reqwest::Url::parse(url).is_ok_and(|dsn| dsn.query_pairs().any(|(key, _)| key == "sslmode"))
    {
        url.to_owned()
    } else {
        format!(
            "{url}{}sslmode=verify-full",
            if url.contains('?') { '&' } else { '?' }
        )
    }
}

/// An error without the database's user name, password or host, because a parent may put it in
/// a public report as the source's error.
pub fn scrub(message: &str, url: &str) -> String {
    let mut out = redact(message, url);
    if let Ok(o) = PgConnectOptions::from_str(url) {
        let host = o.get_host();
        if host.len() > 1 {
            out = out.replace(host, "<host>");
        }
    }
    out
}

/// The `seikika-contract: …` message in a guard's error, if that is what failed.
fn contract_refusal(message: &str) -> Option<String> {
    let at = message.find("seikika-contract: ")? + "seikika-contract: ".len();
    let rest = &message[at..];
    Some(rest.split('"').next().unwrap_or(rest).to_owned())
}

impl Store {
    /// Connect with at most `connections` connections. Each statement may run 5 minutes and wait
    /// 1 minute for a lock, so a stuck client cannot hold the database.
    pub async fn connect(url: &str, contract: Contract, connections: u32) -> Result<Self, Error> {
        let url = with_tls(url);
        let options = PgConnectOptions::from_str(&url)
            .map_err(|e| Error::Failed(scrub(&format!("the database URL: {e}"), &url)))?
            .application_name("seikika-dx")
            .options([
                ("statement_timeout", "300000"),
                ("lock_timeout", "60000"),
                ("idle_in_transaction_session_timeout", "300000"),
            ]);
        if matches!(
            options.get_ssl_mode(),
            PgSslMode::Disable | PgSslMode::Allow
        ) && !matches!(options.get_host(), "127.0.0.1" | "localhost" | "::1")
            && !options.get_host().starts_with('/')
        {
            eprintln!(
                "seikika-dx: warning: the database URL turns TLS off for a remote host; \
                 DX serves its database over TLS"
            );
        }
        let pool = PgPoolOptions::new()
            .max_connections(connections.max(1))
            .acquire_timeout(Duration::from_secs(30))
            .connect_with(options)
            .await
            .map_err(|e| Error::Failed(scrub(&format!("connecting: {e}"), &url)))?;
        Ok(Store {
            pool,
            url,
            contract,
        })
    }

    fn failed(&self, what: &str, e: impl std::fmt::Display) -> Error {
        let message = scrub(&e.to_string(), &self.url);
        if message.contains(&format!("{LEDGER} does not exist")) {
            return Error::Refused(format!("nothing is published yet: {LEDGER} does not exist"));
        }
        if let Some(refusal) = contract_refusal(&message) {
            return Error::Refused(format!("the contract refuses this client: {refusal}"));
        }
        Error::Failed(format!("{what}: {message}"))
    }

    /// Apply the contract's missing migrations, in a transaction of their own under the
    /// contract's exclusive lock, then check the database as a writer.
    pub async fn migrate(&self) -> Result<u32, Error> {
        let done = pg::migrate(&self.url, &self.contract, "seikika-dx")
            .await
            .map_err(|e| self.contract_error(e))?;
        pg::verify(&self.url, &self.contract, Role::Writer)
            .await
            .map_err(|e| self.contract_error(e))?;
        Ok(done.store_level)
    }

    /// Check, without changing anything, that the database admits this client as `role`.
    pub async fn verify(&self, role: Role) -> Result<u32, Error> {
        pg::verify(&self.url, &self.contract, role)
            .await
            .map_err(|e| self.contract_error(e))
    }

    fn contract_error(&self, e: pg::Error) -> Error {
        match e {
            pg::Error::Refused(p) => {
                Error::Refused(format!("the contract refuses this client: {p}"))
            }
            pg::Error::Failed(m) => self.failed("seikika contract", m),
        }
    }

    /// A transaction that starts with the contract's guard; `snapshot` makes it see one
    /// snapshot throughout, which must be set before its first query.
    async fn begin(
        &self,
        role: Role,
        snapshot: bool,
    ) -> Result<sqlx::Transaction<'static, sqlx::Postgres>, Error> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| self.failed("connecting", e))?;
        if snapshot {
            sqlx::raw_sql("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
                .execute(&mut *tx)
                .await
                .map_err(|e| self.failed("connecting", e))?;
        }
        sqlx::raw_sql(sqlx::AssertSqlSafe(pg::guard(&self.contract, role)))
            .execute(&mut *tx)
            .await
            .map_err(|e| self.failed("the contract's guard", e))?;
        Ok(tx)
    }

    /// Store a publication and its rows, keeping only the newest `keep` generations of its
    /// publisher's portal when `keep` is not 0.
    pub async fn publish(&self, p: &Publication, keep: u32) -> Result<Published, Error> {
        let db = |e| self.failed("publishing", e);
        let mut tx = self.begin(Role::Writer, false).await?;
        // One writer at a time for each publisher's portal, so ordering checks hold.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(format!("seikika-dx:{}/{}", p.publisher, p.portal))
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        let key = (p.publisher.to_string(), p.portal.clone());
        if let (Some(run), Some(workflow)) = (p.run_number, &p.workflow) {
            let newer: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM custom.seikika_publication WHERE publisher = $1 \
                 AND portal = $2 AND workflow = $3 AND run_number > $4)",
            )
            .bind(&key.0)
            .bind(&key.1)
            .bind(workflow)
            .bind(run)
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
            if newer {
                return Ok(Published::Stale(
                    "a newer run of this workflow has already published".into(),
                ));
            }
        }
        let existing: Option<(i32, String)> = sqlx::query_as(
            "SELECT attempt, report_sha256 FROM custom.seikika_publication WHERE publisher = $1 \
             AND portal = $2 AND generation = $3",
        )
        .bind(&key.0)
        .bind(&key.1)
        .bind(p.generation)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        match existing {
            Some((attempt, _)) if attempt > p.attempt => {
                return Ok(Published::Stale(
                    "a later attempt of this run has already published".into(),
                ));
            }
            Some((attempt, sha)) if attempt == p.attempt && sha != p.sha256 => {
                return Err(Error::Refused(
                    "this attempt already published a different report".into(),
                ));
            }
            Some((attempt, _)) if attempt == p.attempt => {
                prune(&mut tx, &key, keep).await.map_err(db)?;
                tx.commit().await.map_err(db)?;
                return Ok(Published::Already);
            }
            _ => {}
        }
        // A re-run replaces its earlier attempt; the foreign keys remove its rows.
        sqlx::query(
            "DELETE FROM custom.seikika_publication WHERE publisher = $1 AND portal = $2 \
             AND generation = $3",
        )
        .bind(&key.0)
        .bind(&key.1)
        .bind(p.generation)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        insert(&mut tx, p).await.map_err(db)?;
        prune(&mut tx, &key, keep).await.map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(Published::Stored {
            levels: p.rows.levels.len(),
            outcomes: p.rows.outcomes.len(),
        })
    }

    /// A publisher's newest publication of a portal, byte for byte, once its bytes match their
    /// digest and name that publisher: a row relabelled or edited in the database is refused.
    pub async fn read(&self, portal: &str, publisher: &PortalId) -> Result<(i64, Vec<u8>), Error> {
        let db = |e| self.failed("reading", e);
        let mut tx = self.begin(Role::Reader, false).await?;
        let row: Option<(i64, String, Vec<u8>)> = sqlx::query_as(
            "SELECT generation, report_sha256, report FROM custom.seikika_publication \
             WHERE publisher = $1 AND portal = $2 ORDER BY sequence DESC LIMIT 1",
        )
        .bind(publisher.to_string())
        .bind(portal)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        let (generation, digest, bytes) = row.ok_or_else(|| {
            Error::Refused(format!("{publisher} has published no portal {portal}"))
        })?;
        check_bytes(
            &bytes,
            &digest,
            publisher,
            &format!("{portal} generation {generation}"),
        )?;
        Ok((generation, bytes))
    }

    /// Check every current publication, that the rows DX queries match its report, and that no
    /// entity is scored by more than one publisher. Returns what checked out and the problems.
    pub async fn audit(&self) -> Result<(Vec<String>, Vec<String>), Error> {
        let db = |e| self.failed("auditing", e);
        let mut tx = self.begin(Role::Reader, true).await?;
        let current = sqlx::query(
            "SELECT p.publisher, p.portal, p.generation, p.report_sha256, p.report \
             FROM custom.seikika_v1_publications v JOIN custom.seikika_publication p \
             ON (p.publisher, p.portal, p.generation) = (v.publisher, v.portal, v.generation) \
             WHERE v.current ORDER BY p.publisher, p.portal",
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        let (mut ok, mut problems) = (Vec::new(), Vec::new());
        let mut claimed: std::collections::BTreeMap<(String, String), Vec<String>> =
            Default::default();
        for r in &current {
            let get = |i: usize| r.try_get::<String, _>(i);
            let (who, portal, digest) = (
                get(0).map_err(db)?,
                get(1).map_err(db)?,
                get(3).map_err(db)?,
            );
            let generation: i64 = r.try_get(2).map_err(db)?;
            let bytes: Vec<u8> = r.try_get(4).map_err(db)?;
            let name = format!("{who} {portal}");
            let id: PortalId = match who.parse() {
                Ok(id) => id,
                Err(e) => {
                    problems.push(format!("{name}: {e}"));
                    continue;
                }
            };
            if let Err(e) = check_bytes(&bytes, &digest, &id, &format!("generation {generation}")) {
                problems.push(format!("{name}: {e}"));
                continue;
            }
            let report: Value = serde_json::from_slice(&bytes).unwrap_or_default();
            let stored = stored_rows(&mut tx, &who, &portal, generation)
                .await
                .map_err(db)?;
            let expected = rows(&report);
            for table in mismatched(&expected, &stored) {
                problems.push(format!(
                    "{name}: custom.{table} does not match the stored report"
                ));
            }
            for l in &expected.levels {
                claimed
                    .entry((l.scorecard.clone(), l.entity.clone()))
                    .or_default()
                    .push(who.clone());
            }
            ok.push(format!("{name} generation {generation}"));
        }
        tx.commit().await.map_err(db)?;
        problems.extend(overlaps(claimed));
        Ok((ok, problems))
    }

    /// Whether the database answers and its ledger still admits this binary as a writer: a
    /// proxy that can read but no longer write is not ready.
    pub async fn ready(&self) -> Result<(), Error> {
        let tx = self.begin(Role::Writer, false).await?;
        tx.rollback().await.map_err(|e| self.failed("ready", e))
    }
}

/// The tables whose rows differ from the ones the stored report gives.
fn mismatched(expected: &Rows, stored: &Rows) -> Vec<&'static str> {
    [
        (
            "seikika_scorecard",
            normal_scorecards(expected) == normal_scorecards(stored),
        ),
        (
            "seikika_level",
            normal_levels(expected) == normal_levels(stored),
        ),
        (
            "seikika_rule_outcome",
            normal_outcomes(expected) == normal_outcomes(stored),
        ),
    ]
    .into_iter()
    .filter_map(|(table, same)| (!same).then_some(table))
    .collect()
}

/// Entities that more than one publisher's current publication scores.
fn overlaps(claimed: std::collections::BTreeMap<(String, String), Vec<String>>) -> Vec<String> {
    let mut problems = Vec::new();
    for ((scorecard, entity), mut publishers) in claimed {
        publishers.sort();
        publishers.dedup();
        if publishers.len() > 1 {
            problems.push(format!(
                "{entity} in {scorecard} is scored by {}",
                publishers.join(" and ")
            ));
        }
    }
    problems
}

/// Bytes stored for `publisher` must match their digest and name that publisher.
pub fn check_bytes(
    bytes: &[u8],
    digest: &str,
    publisher: &PortalId,
    what: &str,
) -> Result<(), Error> {
    if sha256(bytes) != digest {
        return Err(Error::Refused(format!("{what} does not match its SHA-256")));
    }
    let named = parse(bytes)
        .ok()
        .and_then(|r| publisher_of(&r))
        .ok_or_else(|| Error::Refused(format!("{what} is not a report naming its publisher")))?;
    if &named != publisher {
        return Err(Error::Refused(format!(
            "{what} is stored under {publisher} but its report names {named}"
        )));
    }
    Ok(())
}

fn publisher_of(report: &Value) -> Option<PortalId> {
    publisher(report).ok().flatten().map(|c| c.id)
}

/// Scorecards with their levels compared as JSON, not as text, so rows written by another
/// client's serializer compare equal.
fn normal_scorecards(r: &Rows) -> Vec<(String, Option<String>, Value, i32)> {
    let mut v: Vec<_> = r
        .scorecards
        .iter()
        .map(|s| {
            (
                s.scorecard.clone(),
                s.title.clone(),
                serde_json::from_str(&s.levels).unwrap_or(Value::String(s.levels.clone())),
                s.level_count,
            )
        })
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// Levels in byte order: the database's ORDER BY follows its collation.
fn normal_levels(r: &Rows) -> Vec<crate::report::LevelRow> {
    let mut v = r.levels.clone();
    v.sort_by(|a, b| (&a.scorecard, &a.entity).cmp(&(&b.scorecard, &b.entity)));
    v
}

fn normal_outcomes(r: &Rows) -> Vec<(String, String, String, String, Option<Value>)> {
    let mut v: Vec<_> = r
        .outcomes
        .iter()
        .map(|o| {
            (
                o.scorecard.clone(),
                o.entity.clone(),
                o.rule.clone(),
                o.outcome.clone(),
                o.evidence
                    .as_ref()
                    .map(|e| serde_json::from_str(e).unwrap_or(Value::String(e.clone()))),
            )
        })
        .collect();
    v.sort_by(|a, b| (&a.0, &a.1, &a.2).cmp(&(&b.0, &b.1, &b.2)));
    v
}

async fn stored_rows(
    tx: &mut sqlx::PgConnection,
    publisher: &str,
    portal: &str,
    generation: i64,
) -> Result<Rows, sqlx::Error> {
    let key = "WHERE publisher = $1 AND portal = $2 AND generation = $3";
    let scorecards = sqlx::query_as::<_, (String, Option<String>, String, i32)>(sqlx::AssertSqlSafe(
        format!("SELECT scorecard, title, levels, level_count FROM custom.seikika_scorecard {key} ORDER BY scorecard"),
    ))
    .bind(publisher)
    .bind(portal)
    .bind(generation)
    .fetch_all(&mut *tx)
    .await?;
    let levels = sqlx::query_as::<_, (String, String, String, String, String, i32)>(sqlx::AssertSqlSafe(
        format!("SELECT scorecard, entity, entity_kind, entity_key, level, level_rank FROM custom.seikika_level {key} ORDER BY scorecard, entity"),
    ))
    .bind(publisher)
    .bind(portal)
    .bind(generation)
    .fetch_all(&mut *tx)
    .await?;
    let outcomes = sqlx::query_as::<_, (String, String, String, String, Option<String>)>(sqlx::AssertSqlSafe(
        format!("SELECT scorecard, entity, rule, outcome, evidence FROM custom.seikika_rule_outcome {key} ORDER BY scorecard, entity, rule"),
    ))
    .bind(publisher)
    .bind(portal)
    .bind(generation)
    .fetch_all(&mut *tx)
    .await?;
    Ok(Rows {
        scorecards: scorecards
            .into_iter()
            .map(
                |(scorecard, title, levels, level_count)| crate::report::ScorecardRow {
                    scorecard,
                    title,
                    levels,
                    level_count,
                },
            )
            .collect(),
        levels: levels
            .into_iter()
            .map(
                |(scorecard, entity, entity_kind, entity_key, level, level_rank)| {
                    crate::report::LevelRow {
                        scorecard,
                        entity,
                        entity_kind,
                        entity_key,
                        level,
                        level_rank,
                    }
                },
            )
            .collect(),
        outcomes: outcomes
            .into_iter()
            .map(
                |(scorecard, entity, rule, outcome, evidence)| crate::report::OutcomeRow {
                    scorecard,
                    entity,
                    rule,
                    outcome,
                    evidence,
                },
            )
            .collect(),
    })
}

async fn insert(tx: &mut sqlx::PgConnection, p: &Publication) -> Result<(), sqlx::Error> {
    let (who, portal, generation) = (p.publisher.to_string(), &p.portal, p.generation);
    sqlx::query(
        "INSERT INTO custom.seikika_publication (publisher, portal, generation, attempt, via, \
         repository, ref, workflow, event, run_number, commit_sha, report_sha256, report) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(&who)
    .bind(portal)
    .bind(generation)
    .bind(p.attempt)
    .bind(&p.via)
    .bind(&p.repository)
    .bind(&p.reference)
    .bind(&p.workflow)
    .bind(&p.event)
    .bind(p.run_number)
    .bind(&p.commit_sha)
    .bind(&p.sha256)
    .bind(&p.bytes)
    .execute(&mut *tx)
    .await?;
    // One statement per table, whatever the number of rows.
    let r = &p.rows;
    let col = |f: &dyn Fn(usize) -> String, n: usize| (0..n).map(f).collect::<Vec<_>>();
    let s = &r.scorecards;
    sqlx::query(
        "INSERT INTO custom.seikika_scorecard (publisher, portal, generation, scorecard, title, \
         levels, level_count) SELECT $1, $2, $3, * FROM UNNEST($4::text[], $5::text[], \
         $6::text[], $7::int[])",
    )
    .bind(&who)
    .bind(portal)
    .bind(generation)
    .bind(col(&|i| s[i].scorecard.clone(), s.len()))
    .bind(s.iter().map(|x| x.title.clone()).collect::<Vec<_>>())
    .bind(col(&|i| s[i].levels.clone(), s.len()))
    .bind(s.iter().map(|x| x.level_count).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;
    let l = &r.levels;
    sqlx::query(
        "INSERT INTO custom.seikika_level (publisher, portal, generation, scorecard, entity, \
         entity_kind, entity_key, level, level_rank) SELECT $1, $2, $3, * FROM UNNEST($4::text[], \
         $5::text[], $6::text[], $7::text[], $8::text[], $9::int[])",
    )
    .bind(&who)
    .bind(portal)
    .bind(generation)
    .bind(col(&|i| l[i].scorecard.clone(), l.len()))
    .bind(col(&|i| l[i].entity.clone(), l.len()))
    .bind(col(&|i| l[i].entity_kind.clone(), l.len()))
    .bind(col(&|i| l[i].entity_key.clone(), l.len()))
    .bind(col(&|i| l[i].level.clone(), l.len()))
    .bind(l.iter().map(|x| x.level_rank).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;
    let o = &r.outcomes;
    sqlx::query(
        "INSERT INTO custom.seikika_rule_outcome (publisher, portal, generation, scorecard, \
         entity, rule, outcome, evidence) SELECT $1, $2, $3, * FROM UNNEST($4::text[], \
         $5::text[], $6::text[], $7::text[], $8::text[])",
    )
    .bind(&who)
    .bind(portal)
    .bind(generation)
    .bind(col(&|i| o[i].scorecard.clone(), o.len()))
    .bind(col(&|i| o[i].entity.clone(), o.len()))
    .bind(col(&|i| o[i].rule.clone(), o.len()))
    .bind(col(&|i| o[i].outcome.clone(), o.len()))
    .bind(o.iter().map(|x| x.evidence.clone()).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;
    Ok(())
}

async fn prune(
    tx: &mut sqlx::PgConnection,
    key: &(String, String),
    keep: u32,
) -> Result<(), sqlx::Error> {
    if keep == 0 {
        return Ok(());
    }
    sqlx::query(
        "DELETE FROM custom.seikika_publication WHERE publisher = $1 AND portal = $2 \
         AND generation NOT IN (SELECT generation FROM custom.seikika_publication \
         WHERE publisher = $1 AND portal = $2 ORDER BY sequence DESC LIMIT $3)",
    )
    .bind(&key.0)
    .bind(&key.1)
    .bind(i64::from(keep))
    .execute(&mut *tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_server_identity_unless_the_url_says_otherwise() {
        for url in [
            "postgres://u:sslmode=disable@h/d",
            "postgres://u@h/d?application_name=sslmode=disable",
            "postgres://u@h/d#sslmode=disable",
        ] {
            let opts = PgConnectOptions::from_str(&with_tls(url)).unwrap();
            assert!(matches!(opts.get_ssl_mode(), PgSslMode::VerifyFull));
        }
        assert_eq!(
            with_tls("postgres://u@h/d?sslmode=require"),
            "postgres://u@h/d?sslmode=require"
        );
        assert_eq!(
            with_tls("postgres://u@h/d"),
            "postgres://u@h/d?sslmode=verify-full"
        );
        assert_eq!(
            with_tls("postgres://u@h/d?a=b"),
            "postgres://u@h/d?a=b&sslmode=verify-full"
        );
        assert_eq!(
            with_tls("postgres://u@h/d?sslmode=verify-full"),
            "postgres://u@h/d?sslmode=verify-full"
        );
        assert_eq!(
            with_tls("postgres://u@h/d?sslmode=verify-full&sslrootcert=system"),
            "postgres://u@h/d?sslmode=verify-full"
        );
        assert_eq!(
            with_tls("postgres://u@h/d?sslrootcert=system"),
            "postgres://u@h/d?sslmode=verify-full"
        );
        assert_eq!(
            with_tls("postgres://u@h/d?sslrootcert=/ca.pem&sslmode=verify-ca"),
            "postgres://u@h/d?sslrootcert=/ca.pem&sslmode=verify-ca"
        );
    }

    #[test]
    fn errors_name_no_user_password_or_host() {
        let url = "postgres://dx_rw:s3cret@acme.uid.db.getdx.net:5432/dx";
        assert_eq!(
            scrub(
                "password authentication failed for user \"dx_rw\" at acme.uid.db.getdx.net (s3cret)",
                url
            ),
            "password authentication failed for user \"***\" at <host> (***)"
        );
    }

    #[test]
    fn a_guard_refusal_is_read_from_its_error() {
        assert_eq!(
            contract_refusal(
                "invalid input syntax for type integer: \"seikika-contract: seikika-dx needs a newer writer than level 1\""
            )
            .as_deref(),
            Some("seikika-dx needs a newer writer than level 1")
        );
        assert_eq!(contract_refusal("syntax error"), None);
    }
}
