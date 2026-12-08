//! `seikika contract check --against`: a contract file compared with its version at a git revision.

use std::path::Path;
use std::process::{Command, Output};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn check(dir: &Path, against: Option<&str>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_seikika"));
    cmd.args(["contract", "check"])
        .arg(dir.join("db/schema-contract.yaml"));
    if let Some(rev) = against {
        cmd.args(["--against", rev]);
    }
    cmd.output().unwrap()
}

const CONTRACT: &str = "contract: demo
schema: custom
ledger: demo_migrations
migrations:
  - {id: 1, file: m/1.sql, description: first, minWriter: 1, minReader: 1}
relations:
  demo_v1_rows: {kind: view, columns: [id bigint, name text]}
";

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("db/m")).unwrap();
    std::fs::write(dir.path().join("db/schema-contract.yaml"), CONTRACT).unwrap();
    std::fs::write(
        dir.path().join("db/m/1.sql"),
        "CREATE VIEW custom.demo_v1_rows AS SELECT 1::bigint AS id, ''::text AS name;\n",
    )
    .unwrap();
    git(dir.path(), &["init", "-q"]);
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-qm", "v1"]);
    dir
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn an_unchanged_or_additive_contract_passes() {
    let dir = repo();
    let out = check(dir.path(), Some("HEAD"));
    assert!(out.status.success(), "{}", stderr(&out));
    std::fs::write(dir.path().join("db/m/2.sql"), "ALTER VIEW x RENAME TO y;\n").unwrap();
    let added = CONTRACT.replace(
        "relations:",
        "  - {id: 2, file: m/2.sql, description: second, minWriter: 1, minReader: 1}\nrelations:",
    );
    std::fs::write(dir.path().join("db/schema-contract.yaml"), added).unwrap();
    let out = check(dir.path(), Some("HEAD"));
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(String::from_utf8_lossy(&out.stdout).contains("level 1 -> 2"));
}

#[test]
fn editing_an_applied_migration_fails_with_exit_1() {
    let dir = repo();
    std::fs::write(dir.path().join("db/m/1.sql"), "SELECT 1;\n").unwrap();
    let out = check(dir.path(), Some("HEAD"));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(stderr(&out).contains("migration.changed"));
}

#[test]
fn dropping_a_view_column_without_raising_min_reader_fails() {
    let dir = repo();
    std::fs::write(dir.path().join("db/m/2.sql"), "SELECT 1;\n").unwrap();
    let broken = CONTRACT
        .replace(
            "relations:",
            "  - {id: 2, file: m/2.sql, description: second, minWriter: 1, minReader: 1}\nrelations:",
        )
        .replace("[id bigint, name text]", "[id bigint]");
    std::fs::write(dir.path().join("db/schema-contract.yaml"), &broken).unwrap();
    let out = check(dir.path(), Some("HEAD"));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(stderr(&out).contains("demo_v1_rows.name is gone"));
    let raised = broken.replace(
        "second, minWriter: 1, minReader: 1",
        "second, minWriter: 1, minReader: 2",
    );
    std::fs::write(dir.path().join("db/schema-contract.yaml"), raised).unwrap();
    let out = check(dir.path(), Some("HEAD"));
    assert!(out.status.success(), "{}", stderr(&out));
}

#[test]
fn an_unknown_revision_fails_with_exit_2() {
    let dir = repo();
    let out = check(dir.path(), Some("no-such-rev"));
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
}

fn check_file(file: &Path, rev: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["contract", "check"])
        .arg(file)
        .args(["--against", rev])
        .output()
        .unwrap()
}

/// Move `db/` to `store/contract/`, as a crate that takes the contract over would.
fn moved(dir: &Path) -> std::path::PathBuf {
    std::fs::create_dir_all(dir.join("store")).unwrap();
    git(dir, &["mv", "db", "store/contract"]);
    dir.join("store/contract/schema-contract.yaml")
}

#[test]
fn a_moved_contract_is_checked_against_its_old_path() {
    let dir = repo();
    let file = moved(dir.path());
    let out = check_file(&file, "HEAD");
    assert!(out.status.success(), "{}", stderr(&out));
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        said.contains("moved from db/schema-contract.yaml"),
        "{said}"
    );
    // Moving does not hide an edited migration.
    std::fs::write(dir.path().join("store/contract/m/1.sql"), "SELECT 1;\n").unwrap();
    let out = check_file(&file, "HEAD");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("migration.changed"),
        "{}",
        stderr(&out)
    );
    assert!(stderr(&out).contains("moved from db/schema-contract.yaml"));
}

#[test]
fn a_contract_under_a_new_name_is_new() {
    let dir = repo();
    let file = moved(dir.path());
    std::fs::write(&file, CONTRACT.replace("contract: demo", "contract: other")).unwrap();
    let out = check_file(&file, "HEAD");
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(String::from_utf8_lossy(&out.stdout).contains("a new contract"));
}

#[test]
fn two_files_declaring_one_contract_at_the_base_fail_with_exit_2() {
    let dir = repo();
    std::fs::create_dir_all(dir.path().join("copy/m")).unwrap();
    std::fs::copy(
        dir.path().join("db/schema-contract.yaml"),
        dir.path().join("copy/schema-contract.yaml"),
    )
    .unwrap();
    std::fs::copy(
        dir.path().join("db/m/1.sql"),
        dir.path().join("copy/m/1.sql"),
    )
    .unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-qm", "copy"]);
    let file = moved(dir.path());
    let out = check_file(&file, "HEAD");
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("declare contract demo"),
        "{}",
        stderr(&out)
    );
}
