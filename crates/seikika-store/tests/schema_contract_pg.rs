//! Schema contracts against a live Postgres (docs/design/schema-contracts.md): the guard's
//! messages, a migration that ends the migrator's transaction, and `verify` whatever the role's
//! search_path. Ignored unless run with `--ignored` and `SEIKIKA_TEST_DATABASE_URL` naming a
//! disposable database; `scripts/m2-acceptance.sh` does. Each test works in its own schema.
use seikika_store::schema_contract::pg::{self, Error};
use seikika_store::schema_contract::{Contract, Kind, Migration, Relation, Role, checksum};
use sqlx::{Connection, PgConnection};
use std::collections::BTreeMap;

fn database_url() -> String {
    std::env::var("SEIKIKA_TEST_DATABASE_URL").expect("a disposable PostgreSQL URL")
}

async fn connect() -> PgConnection {
    PgConnection::connect(&database_url()).await.unwrap()
}

/// A fresh schema called `name`, empty.
async fn schema(name: &str) {
    let mut c = connect().await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA IF EXISTS {name} CASCADE; CREATE SCHEMA {name}"
    )))
    .execute(&mut c)
    .await
    .unwrap();
}

/// A declared relation: its name, kind, and columns with their types.
type Declared<'a> = (&'a str, Kind, &'a [(&'a str, &'a str)]);

/// A contract built without `Contract::load`, so a test can hold SQL that `check` refuses.
fn contract(schema: &str, sqls: &[&str], relations: &[Declared<'_>]) -> Contract {
    Contract {
        name: "audit".into(),
        schema: schema.into(),
        ledger: "audit_ledger".into(),
        migrations: sqls
            .iter()
            .enumerate()
            .map(|(i, sql)| Migration {
                id: i as u32 + 1,
                description: format!("m{}", i + 1),
                file: format!("m/{}.sql", i + 1),
                sql: (*sql).to_owned(),
                sha256: checksum(sql.as_bytes()),
                min_writer: 1,
                min_reader: 1,
            })
            .collect(),
        relations: relations
            .iter()
            .map(|(name, kind, cols)| {
                (
                    (*name).to_owned(),
                    Relation {
                        kind: *kind,
                        columns: cols
                            .iter()
                            .map(|(c, t)| ((*c).to_owned(), (*t).to_owned()))
                            .collect(),
                    },
                )
            })
            .collect::<BTreeMap<_, _>>(),
    }
}

/// Run the guard in a transaction; the error message, if it refused.
async fn guard(c: &Contract, role: Role) -> Option<String> {
    let mut conn = connect().await;
    let mut tx = conn.begin().await.unwrap();
    let result = sqlx::raw_sql(sqlx::AssertSqlSafe(pg::guard(c, role)))
        .execute(&mut *tx)
        .await;
    result.err().map(|e| e.to_string())
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL (SEIKIKA_TEST_DATABASE_URL)"]
async fn the_guard_names_the_first_problem_in_one_query() {
    schema("guard_audit").await;
    let one = "CREATE TABLE guard_audit.t (id int);";
    let two = "ALTER TABLE guard_audit.t ADD note text;";
    let v1 = contract("guard_audit", &[one], &[]);
    let v2 = contract("guard_audit", &[one, two], &[]);
    let missing = guard(&v1, Role::Writer).await.unwrap();
    assert!(
        missing.contains("guard_audit.audit_ledger does not exist"),
        "{missing}"
    );

    pg::migrate(&database_url(), &v1, "test").await.unwrap();
    assert_eq!(guard(&v1, Role::Writer).await, None);
    let behind = guard(&v2, Role::Writer).await.unwrap();
    assert!(
        behind.contains("audit has fewer migrations than level 2"),
        "{behind}"
    );

    pg::migrate(&database_url(), &v2, "test").await.unwrap();
    assert_eq!(guard(&v2, Role::Reader).await, None);
    let mut drifted = v2.clone();
    drifted.migrations[1].sha256 = checksum(b"something else");
    let drift = guard(&drifted, Role::Writer).await.unwrap();
    assert!(drift.contains("migration 2 of audit drifted"), "{drift}");

    // A newer store that raised minWriter refuses an older writer, and still serves its reads.
    let mut conn = connect().await;
    sqlx::raw_sql(
        "UPDATE guard_audit.audit_ledger SET min_writer = 2 WHERE id = 2; \
         INSERT INTO guard_audit.audit_ledger (contract, id, description, sha256, min_writer, \
         min_reader) VALUES ('audit', 3, 'm3', repeat('a', 64), 3, 1)",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    let newer = guard(&v2, Role::Writer).await.unwrap();
    assert!(
        newer.contains("audit needs a newer writer than level 2"),
        "{newer}"
    );
    assert_eq!(guard(&v2, Role::Reader).await, None);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL (SEIKIKA_TEST_DATABASE_URL)"]
async fn a_migration_that_commits_is_caught_and_writes_no_ledger_row() {
    schema("commit_audit").await;
    let c = contract(
        "commit_audit",
        &[
            "CREATE TABLE commit_audit.ok (id int);",
            "CREATE TABLE commit_audit.half (id int); COMMIT; CREATE TABLE commit_audit.after (id int);",
            "CREATE TABLE commit_audit.never (id int);",
        ],
        &[],
    );
    match pg::migrate(&database_url(), &c, "test").await {
        Err(Error::Refused(p)) => {
            assert_eq!(p.code, "migration.transaction", "{p}");
            assert!(p.message.contains("migration 2"), "{p}");
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
    let mut conn = connect().await;
    let ledger: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM commit_audit.audit_ledger WHERE contract = 'audit' AND id > 1",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap_or(0);
    assert_eq!(
        ledger, 0,
        "no ledger row for the migration that committed, or later ones"
    );
    let never: bool = sqlx::query_scalar("SELECT to_regclass('commit_audit.never') IS NOT NULL")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    assert!(
        !never,
        "no migration runs after one that ended the transaction"
    );
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL (SEIKIKA_TEST_DATABASE_URL)"]
async fn verify_prints_types_the_same_whatever_the_search_path() {
    schema("path_audit").await;
    let c = contract(
        "path_audit",
        &["CREATE DOMAIN path_audit.email AS text; \
           CREATE TABLE path_audit.person (id int, email path_audit.email);"],
        &[(
            "person",
            Kind::Table,
            &[("id", "integer"), ("email", "path_audit.email")],
        )],
    );
    pg::migrate(&database_url(), &c, "test").await.unwrap();
    let on_path = format!(
        "{}{}options=-c%20search_path%3Dpath_audit%2Cpublic",
        database_url(),
        if database_url().contains('?') {
            "&"
        } else {
            "?"
        }
    );
    for url in [database_url(), on_path] {
        assert_eq!(
            pg::verify(&url, &c, Role::Reader).await.unwrap(),
            1,
            "{url}"
        );
    }
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL (SEIKIKA_TEST_DATABASE_URL)"]
async fn the_guard_stays_fast_with_a_thousand_migrations() {
    schema("many_audit").await;
    let sqls: Vec<String> = (1..=1000)
        .map(|i| format!("CREATE TABLE IF NOT EXISTS many_audit.t (id int); -- {i}"))
        .collect();
    let refs: Vec<&str> = sqls.iter().map(String::as_str).collect();
    let c = contract("many_audit", &refs, &[]);
    let started = std::time::Instant::now();
    pg::migrate(&database_url(), &c, "test").await.unwrap();
    let first = started.elapsed();
    let started = std::time::Instant::now();
    pg::migrate(&database_url(), &c, "test").await.unwrap();
    let again = started.elapsed();
    let started = std::time::Instant::now();
    pg::verify(&database_url(), &c, Role::Reader).await.unwrap();
    let verified = started.elapsed();
    eprintln!("1000 migrations: migrate {first:?}, again {again:?}, verify {verified:?}");
    // §8's bar is 1 s each on a local socket; twice that, for a shared CI runner.
    for (what, took) in [
        ("migrate", first),
        ("migrate again", again),
        ("verify", verified),
    ] {
        assert!(took.as_millis() < 2000, "{what} took {took:?}");
    }
    let sql = pg::guard(&c, Role::Writer);
    let mut conn = connect().await;
    let started = std::time::Instant::now();
    for _ in 0..20 {
        let mut tx = conn.begin().await.unwrap();
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql.clone()))
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    let each = started.elapsed() / 20;
    eprintln!("the guard at 1000 migrations: {each:?} a transaction");
    // One SELECT per migration took about 42 ms here; one query takes about 4 ms. The bound is
    // loose so a slow CI runner passes, and tight enough to catch a return to per-migration SQL.
    assert!(
        each.as_millis() < 30,
        "the guard took {each:?} a transaction"
    );
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL (SEIKIKA_TEST_DATABASE_URL)"]
async fn a_failing_migration_leaves_nothing_applied() {
    schema("fail_audit").await;
    let c = contract(
        "fail_audit",
        &[
            "CREATE TABLE fail_audit.one (id int);",
            "CREATE TABLE fail_audit.two (id int); SELECT 1 / 0;",
        ],
        &[],
    );
    assert!(matches!(
        pg::migrate(&database_url(), &c, "test").await,
        Err(Error::Failed(_))
    ));
    let mut conn = connect().await;
    let (one, ledger): (bool, bool) = sqlx::query_as(
        "SELECT to_regclass('fail_audit.one') IS NOT NULL, \
         to_regclass('fail_audit.audit_ledger') IS NOT NULL",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap();
    assert!(
        !one && !ledger,
        "the first migration and the ledger rolled back too"
    );
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL (SEIKIKA_TEST_DATABASE_URL)"]
async fn concurrent_migrations_apply_each_migration_once() {
    schema("race_audit").await;
    let c = contract(
        "race_audit",
        &[
            "CREATE TABLE race_audit.one (id int);",
            "CREATE TABLE race_audit.two (id int);",
        ],
        &[],
    );
    let url = database_url();
    let runs = futures_join(4, || pg::migrate(&url, &c, "test")).await;
    let applied: Vec<Vec<u32>> = runs.into_iter().map(|r| r.unwrap().applied).collect();
    assert_eq!(
        applied.iter().filter(|a| *a == &vec![1, 2]).count(),
        1,
        "{applied:?}"
    );
    assert_eq!(
        applied.iter().filter(|a| a.is_empty()).count(),
        3,
        "{applied:?}"
    );
}

/// Run `n` copies of a future at once.
async fn futures_join<F, T>(n: usize, make: impl Fn() -> F) -> Vec<T>
where
    F: std::future::Future<Output = T>,
{
    let mut all: Vec<std::pin::Pin<Box<F>>> = (0..n).map(|_| Box::pin(make())).collect();
    let mut out: Vec<Option<T>> = (0..n).map(|_| None).collect();
    std::future::poll_fn(|cx| {
        let mut pending = false;
        for (i, f) in all.iter_mut().enumerate() {
            if out[i].is_none() {
                match f.as_mut().poll(cx) {
                    std::task::Poll::Ready(v) => out[i] = Some(v),
                    std::task::Poll::Pending => pending = true,
                }
            }
        }
        if pending {
            std::task::Poll::Pending
        } else {
            std::task::Poll::Ready(())
        }
    })
    .await;
    out.into_iter().map(Option::unwrap).collect()
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL (SEIKIKA_TEST_DATABASE_URL)"]
async fn a_migration_waits_for_guarded_transactions() {
    schema("wait_audit").await;
    let one = "CREATE TABLE wait_audit.t (id int);";
    let v1 = contract("wait_audit", &[one], &[]);
    let v2 = contract(
        "wait_audit",
        &[one, "ALTER TABLE wait_audit.t ADD note text;"],
        &[],
    );
    pg::migrate(&database_url(), &v1, "test").await.unwrap();
    let mut client = connect().await;
    let mut tx = client.begin().await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(pg::guard(&v1, Role::Writer)))
        .execute(&mut *tx)
        .await
        .unwrap();
    let url = database_url();
    let migrating = tokio::spawn(async move { pg::migrate(&url, &v2, "test").await });
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert!(
        !migrating.is_finished(),
        "a migration ran under a guarded transaction"
    );
    tx.commit().await.unwrap();
    let done = migrating.await.unwrap().unwrap();
    assert_eq!(done.applied, vec![2]);
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL (SEIKIKA_TEST_DATABASE_URL)"]
async fn a_missing_database_is_named_with_what_to_run() {
    let url = database_url();
    let (server, _) = url.rsplit_once('/').unwrap();
    let missing = format!("{server}/seikika_no_such_database");
    let said = match seikika_store::PgStore::connect(&missing).await {
        Ok(_) => panic!("connected to a database that does not exist"),
        Err(e) => e.to_string(),
    };
    assert!(said.contains("seikika_no_such_database"), "{said}");
    assert!(said.contains("CREATE DATABASE"), "{said}");
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL (SEIKIKA_TEST_DATABASE_URL)"]
async fn a_server_creates_its_missing_database_once_and_leaves_others_alone() {
    let url = database_url();
    let (server, existing) = url.rsplit_once('/').unwrap();
    // A name that must be quoted.
    let name = format!("seikika-made-{}", std::process::id());
    let missing = format!("{server}/{name}");
    let (one, two) = tokio::join!(
        seikika_store::create_missing_database(&missing),
        seikika_store::create_missing_database(&missing)
    );
    let made: Vec<_> = [one.unwrap(), two.unwrap()].into_iter().flatten().collect();
    assert_eq!(
        made,
        std::slice::from_ref(&name),
        "two instances may start together"
    );
    assert!(seikika_store::PgStore::connect(&missing).await.is_ok());
    let again = seikika_store::create_missing_database(&missing).await;
    assert_eq!(again.unwrap(), None);
    let theirs = seikika_store::create_missing_database(&url).await;
    assert_eq!(theirs.unwrap(), None, "{existing} exists");
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let drop = format!("DROP DATABASE \"{name}\" WITH (FORCE)");
    sqlx::raw_sql(sqlx::AssertSqlSafe(drop))
        .execute(&pool)
        .await
        .unwrap();
}
