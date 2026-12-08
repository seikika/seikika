use super::*;

const V1: &str = "contract: demo
schema: custom
ledger: demo_migrations
migrations:
  - {id: 1, file: m/1.sql, description: first, minWriter: 1, minReader: 1}
relations:
  demo_row: {kind: table, columns: [id bigint, name text]}
  demo_v1_rows: {kind: view, columns: [id bigint, name text]}
";

fn files(path: &str) -> Result<Vec<u8>, String> {
    match path {
        "m/1.sql" => Ok(b"CREATE TABLE custom.demo_row (id bigint, name text);".to_vec()),
        "m/2.sql" => Ok(b"ALTER TABLE custom.demo_row ADD note text;".to_vec()),
        "m/1b.sql" => Ok(b"CREATE TABLE custom.demo_row (id bigint);".to_vec()),
        other => Err(format!("{other} not found")),
    }
}

fn load(text: &str) -> Contract {
    Contract::load(text, files).unwrap_or_else(|p| panic!("{p:?}"))
}

fn codes(problems: &[Problem]) -> Vec<&'static str> {
    problems.iter().map(|p| p.code).collect()
}

fn with_second(extra_relations: &str, writer: u32, reader: u32) -> String {
    let base = V1.split("relations:").next().unwrap();
    format!(
        "{base}  - {{id: 2, file: m/2.sql, description: second, minWriter: {writer}, minReader: {reader}}}\nrelations:\n{extra_relations}"
    )
}

#[test]
fn loads_and_checksums_each_migration() {
    let c = load(V1);
    assert_eq!(c.level(), 1);
    assert_eq!(c.migrations[0].sha256, checksum(&files("m/1.sql").unwrap()));
    assert_eq!(
        c.relations["demo_row"].columns[1],
        ("name".into(), "text".into())
    );
}

#[test]
fn reports_every_problem_in_a_bad_contract() {
    let bad = "contract: Demo
schema: Custom
ledger: x
migrations:
  - {id: 2, file: ../m.sql, description: d, minWriter: 3, minReader: 1}
relations:
  r: {kind: table, columns: [id, 'x bigint', 'x text']}
";
    let problems = Contract::load(bad, files).unwrap_err();
    let got = codes(&problems);
    for code in [
        "contract.name",
        "contract.identifier",
        "migration.id",
        "migration.level",
        "migration.file",
        "relation.column",
    ] {
        assert!(got.contains(&code), "{code} missing from {problems:?}");
    }
}

#[test]
fn additive_change_is_compatible() {
    let rel = "  demo_row: {kind: table, columns: [id bigint, name text, note text]}\n  demo_v1_rows: {kind: view, columns: [id bigint, name text]}\n";
    let new = load(&with_second(rel, 1, 1));
    assert_eq!(new.compatible_with(&load(V1)), vec![]);
}

#[test]
fn editing_an_applied_migration_is_refused() {
    let edited = V1.replace("m/1.sql", "m/1b.sql");
    assert_eq!(
        codes(&load(&edited).compatible_with(&load(V1))),
        ["migration.changed"]
    );
}

#[test]
fn removing_a_migration_or_renaming_the_contract_is_refused() {
    let two = load(&with_second(
        "  demo_row: {kind: table, columns: [id bigint, name text]}\n  demo_v1_rows: {kind: view, columns: [id bigint, name text]}\n",
        1,
        1,
    ));
    assert_eq!(
        codes(&load(V1).compatible_with(&two)),
        ["migration.removed"]
    );
    let renamed = load(&V1.replace("contract: demo", "contract: other"));
    assert_eq!(
        codes(&renamed.compatible_with(&load(V1))),
        ["contract.renamed"]
    );
}

#[test]
fn breaking_a_view_needs_a_higher_reader_level() {
    let dropped = "  demo_row: {kind: table, columns: [id bigint, name text]}\n  demo_v1_rows: {kind: view, columns: [id bigint]}\n";
    let silent = load(&with_second(dropped, 1, 1));
    let problems = silent.compatible_with(&load(V1));
    assert_eq!(codes(&problems), ["relation.breaking"]);
    assert!(problems[0].message.contains("demo_v1_rows.name is gone"));
    assert!(problems[0].message.contains("readers"));
    assert!(
        load(&with_second(dropped, 1, 2))
            .compatible_with(&load(V1))
            .is_empty()
    );
}

#[test]
fn retyping_a_table_column_needs_a_higher_writer_level() {
    let retyped = "  demo_row: {kind: table, columns: [id bigint, name varchar]}\n  demo_v1_rows: {kind: view, columns: [id bigint, name text]}\n";
    let problems = load(&with_second(retyped, 1, 1)).compatible_with(&load(V1));
    assert_eq!(codes(&problems), ["relation.breaking"]);
    assert!(problems[0].message.contains("writers"));
    assert!(
        load(&with_second(retyped, 2, 1))
            .compatible_with(&load(V1))
            .is_empty()
    );
}

#[test]
fn relations_change_only_with_a_migration() {
    let changed = V1.replace("name text]}\n  demo_v1", "name text, x int]}\n  demo_v1");
    assert_eq!(
        codes(&load(&changed).compatible_with(&load(V1))),
        ["relation.unmigrated"]
    );
}

fn applied(c: &Contract) -> Vec<Applied> {
    c.migrations
        .iter()
        .map(|m| Applied {
            id: m.id,
            sha256: m.sha256.clone(),
            min_writer: m.min_writer,
            min_reader: m.min_reader,
        })
        .collect()
}

#[test]
fn a_store_admits_older_clients_until_a_migration_raises_their_floor() {
    let v1 = load(V1);
    let rel = "  demo_row: {kind: table, columns: [id bigint]}\n  demo_v1_rows: {kind: view, columns: [id bigint, name text]}\n";
    let v2 = load(&with_second(rel, 2, 1));
    let store = applied(&v2);
    assert_eq!(admits(&v1, &store, Role::Reader), Ok(()));
    assert_eq!(
        admits(&v1, &store, Role::Writer).unwrap_err().code,
        "ledger.newer"
    );
    assert_eq!(admits(&v2, &store, Role::Writer), Ok(()));
    assert_eq!(
        admits(&v2, &applied(&v1), Role::Reader).unwrap_err().code,
        "ledger.behind"
    );
}

#[test]
fn drift_and_gaps_in_the_ledger_are_refused() {
    let v1 = load(V1);
    let mut drifted = applied(&v1);
    drifted[0].sha256 = "0".repeat(64);
    assert_eq!(
        admits(&v1, &drifted, Role::Reader).unwrap_err().code,
        "ledger.drift"
    );
    let mut gap = applied(&v1);
    gap[0].id = 2;
    assert_eq!(
        admits(&v1, &gap, Role::Reader).unwrap_err().code,
        "ledger.gap"
    );
}

#[cfg(feature = "postgres")]
#[test]
fn guard_sql_quotes_and_checks_every_known_migration() {
    let c = load(V1);
    let sql = pg::guard(&c, Role::Writer);
    assert!(sql.starts_with("SELECT pg_advisory_xact_lock_shared"));
    assert!(sql.contains(&c.migrations[0].sha256));
    assert!(sql.contains("max(min_writer)"));
    // The ledger's existence, then one query for every migration: the guard's cost stays flat.
    assert_eq!(sql.matches("::integer;").count(), 2);
    assert!(sql.contains("to_regclass('custom.demo_migrations')"));
}

/// The store's own schema is declared as a contract, and lists the same files `PgStore` applies.
#[cfg(feature = "postgres")]
#[test]
fn the_store_declares_its_own_migrations_as_a_contract() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(dir.join("schema-contract.yaml")).unwrap();
    let c = Contract::load(&text, |p| {
        std::fs::read(dir.join(p)).map_err(|e| e.to_string())
    })
    .unwrap_or_else(|p| panic!("{p:?}"));
    let files: Vec<String> = c.migrations.iter().map(|m| m.file.clone()).collect();
    let applied: Vec<String> = crate::pg::MIGRATIONS
        .iter()
        .map(|(name, _)| format!("migrations/{name}.sql"))
        .collect();
    assert_eq!(files, applied);
}

#[test]
fn refuses_reserved_words_that_would_need_quoting() {
    let text = V1
        .replace("schema: custom", "schema: user")
        .replace("ledger: demo_migrations", "ledger: order");
    let problems = Contract::load(&text, files).unwrap_err();
    assert_eq!(
        codes(&problems),
        ["contract.identifier", "contract.identifier"],
        "{problems:?}"
    );
    assert!(identifier("custom") && identifier("user_v1") && !identifier("select"));
}

#[test]
fn refuses_a_migration_that_controls_the_transaction() {
    let read = |path: &str| match path {
        "m/1.sql" => {
            Ok(b"BEGIN;\nCREATE TABLE custom.demo_row (id bigint, name text);\nCOMMIT;\n".to_vec())
        }
        other => files(other),
    };
    let problems = Contract::load(V1, read).unwrap_err();
    assert_eq!(codes(&problems), ["migration.transaction"], "{problems:?}");
    assert!(problems[0].message.contains("BEGIN"), "{problems:?}");
    let concurrent = |path: &str| match path {
        "m/1.sql" => Ok(b"CREATE TABLE custom.demo_row (id bigint, name text);\n\
            CREATE INDEX CONCURRENTLY demo_row_id ON custom.demo_row (id);"
            .to_vec()),
        other => files(other),
    };
    let problems = Contract::load(V1, concurrent).unwrap_err();
    assert_eq!(codes(&problems), ["migration.transaction"], "{problems:?}");
}

#[cfg(feature = "postgres")]
#[test]
fn the_guard_is_one_query_after_the_lock_and_the_ledger_check() {
    let c = load(&with_second("", 1, 1));
    let sql = pg::guard(&c, Role::Writer);
    assert_eq!(sql.matches(";\n").count(), 3, "{sql}");
    for m in &c.migrations {
        assert!(
            sql.contains(&format!("({}, '{}')", m.id, m.sha256)),
            "{sql}"
        );
    }
    assert!(sql.contains("needs a newer writer than level 2"), "{sql}");
}

#[test]
fn refuses_carriage_returns_and_byte_order_marks() {
    for bytes in [
        b"CREATE TABLE custom.demo_row (id bigint, name text);\r\n".to_vec(),
        b"\xef\xbb\xbfCREATE TABLE custom.demo_row (id bigint, name text);".to_vec(),
    ] {
        let read = |path: &str| match path {
            "m/1.sql" => Ok(bytes.clone()),
            other => files(other),
        };
        let problems = Contract::load(V1, read).unwrap_err();
        assert_eq!(codes(&problems), ["migration.bytes"], "{problems:?}");
    }
}
