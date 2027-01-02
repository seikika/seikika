#![cfg(any(feature = "client", not(any(feature = "server", feature = "packages"))))]
//! Every distribution executes locally. Captures cannot name an executable.
use serde_json::{Value, json};
use std::process::Command;

fn cli() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_seikika"));
    cmd.arg("sql").env_remove("SEIKIKA_SQL_ENGINE");
    cmd
}

fn run(args: &[&str]) -> Value {
    let out = cli().args(args).output().unwrap();
    assert!(
        out.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn no_implicit_delegation_or_silent_fallback() {
    for invalid in ["/bin/true", "unknown", ""] {
        let out = cli()
            .env("SEIKIKA_SQL_ENGINE", invalid)
            .arg("SELECT 1")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
    let out = cli()
        .env("SEIKIKA_SQL_ENGINE", "datafusion")
        .args(["--engine", "sqlite", "SELECT 7 AS n"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["engine"], "sqlite");
    assert_eq!(doc["rows"], json!([{"n":7}]));
}

#[test]
fn sqlite_rejects_metadata_parameters_and_hidden_functions() {
    for query in [
        "SELECT * FROM sqlite_master",
        "SELECT * FROM catalog.sqlite_schema",
        "SELECT current_time",
        "SELECT sqlite_version()",
        "SELECT ?1",
        "SELECT readfile('local')",
        "SELECT \"missing\" FROM catalog.entities",
        "SELECT * FROM pragma_database_list()",
        "SELECT 'a' AS x, 1 AS x",
        "PRAGMA writable_schema=ON",
        "SELECT 1; DROP TABLE workspace.files",
    ] {
        let out = cli()
            .args(["--engine", "sqlite", "--explain", query])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{query}");
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn standalone_execution_and_replay() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("capture.json");
    let path = file.to_str().unwrap();
    let query = "SELECT 'checkout' AS subject, 1 AS passed";
    let rows = run(&[
        "--engine",
        "sqlite",
        "--capture",
        path,
        "--standard",
        "ready",
        query,
    ]);
    assert_eq!(rows["rows"][0]["outcome"], "pass");
    let replay = run(&["--engine", "sqlite", "--replay", path]);
    assert_eq!(replay["rows"], rows["rows"]);
    assert_eq!(replay["http_reads"], 0);
    assert_eq!(replay["offline"], true);
}

#[cfg(not(feature = "datafusion-engine"))]
#[test]
fn missing_engine_explains_how_to_install_it() {
    let out = cli()
        .args([
            "--engine",
            "datafusion",
            "--source",
            "not-a-source",
            "SELECT 1",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--features datafusion-engine"));
}

#[cfg(not(feature = "local"))]
#[test]
fn lightweight_reports_portal_requirement() {
    let out = cli()
        .args(["--portal", ".", "SELECT id FROM catalog.entities"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("standard CLI"));
}

#[cfg(feature = "datafusion-engine")]
#[test]
fn interchangeable_execution_and_cross_replay() {
    let query = "WITH x AS (SELECT 'a' AS id UNION ALL SELECT 'b') SELECT id AS subject, length(id)=1 AS passed FROM x ORDER BY id";
    for (a, b) in [("sqlite", "datafusion"), ("datafusion", "sqlite")] {
        assert_eq!(
            run(&["--engine", a, "--tables"]),
            run(&["--engine", b, "--tables"])
        );
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("capture.json");
        let path = file.to_str().unwrap();
        let capture = run(&[
            "--engine",
            a,
            "--capture",
            path,
            "--standard",
            "ready",
            query,
        ]);
        let replay = run(&["--engine", b, "--replay", path]);
        assert_eq!(replay["engine"], b);
        assert_eq!(replay["rows"], capture["rows"]);
        assert_eq!(replay["offline"], true);
    }
}

#[cfg(unix)]
#[test]
fn operator_adapter_cannot_request_sources_or_change_the_projection() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let adapter = dir.path().join("adapter");
    let seen = dir.path().join("input");
    let source = dir.path().join("lookup.json");
    let flag = format!("lookup={}", source.display());
    std::fs::write(
        &source,
        r#"{"command":["printf","[{\"n\":7}]"],"columns":{"n":"integer"}}"#,
    )
    .unwrap();
    let install = |response: Value| {
        let script = format!(
            "#!/bin/sh\nset -e\ntest -z \"$PRIVATE_TOKEN\"\ncat > '{}'\nprintf '%s' '{}'\n",
            seen.display(),
            response
        );
        std::fs::write(&adapter, script).unwrap();
        std::fs::set_permissions(&adapter, std::fs::Permissions::from_mode(0o700)).unwrap();
    };
    let call = |args: &[&str], status| {
        let out = cli()
            .env("PRIVATE_TOKEN", "private")
            .args([
                "--engine",
                "process",
                "--engine-command",
                adapter.to_str().unwrap(),
                "--source",
                &flag,
            ])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(status),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        if status == 0 {
            serde_json::from_slice::<Value>(&out.stdout).unwrap()
        } else {
            assert!(out.stdout.is_empty());
            Value::Null
        }
    };
    let query = "SELECT n FROM byo.lookup";
    let good = json!({"version":1,"columns":["n"],"count":1,"complete":true,"rows":[[7]]});
    install(good.clone());
    assert_eq!(call(&["--explain", query], 0)["engine_invocations"], 1);
    call(&["SELECT * FROM github.repositories"], 2);
    call(&["DELETE FROM byo.lookup"], 2);
    assert!(!seen.exists());
    assert_eq!(call(&[query], 0)["rows"], json!([{"n":7}]));
    let request: Value = serde_json::from_slice(&std::fs::read(&seen).unwrap()).unwrap();
    assert_eq!(
        request,
        json!({"version":1,"query":query,"projection":["n"],"tables":{"byo.lookup":{"columns":["n"],"rows":[[7]]}}})
    );
    for (key, value) in [
        ("version", json!(2)),
        ("count", json!(2)),
        ("complete", json!(false)),
        ("columns", json!(["other"])),
        ("rows", json!([[7, 8]])),
        ("rows", json!([[{}]])),
        ("request", json!("github.repositories")),
    ] {
        let mut bad = good.clone();
        bad[key] = value;
        install(bad);
        call(&[query], 2);
    }
}

#[test]
fn capabilities_match_the_build_and_need_no_source() {
    assert_eq!(
        run(&["--engines"]),
        json!({
            "sqlite":true,"datafusion":cfg!(feature="datafusion-engine"),
            "portal":cfg!(feature="local"),"process_protocol":1
        })
    );
}

#[cfg(feature = "datafusion-engine")]
#[test]
fn replay_never_masks_dialect_differences() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("capture.json");
    let path = file.to_str().unwrap();
    let query = "SELECT lower('Ü') AS value";
    let sqlite = run(&["--engine", "sqlite", "--capture", path, query]);
    let df = run(&["--engine", "datafusion", query]);
    assert_ne!(sqlite["rows"], df["rows"]);
    let out = cli()
        .args(["--engine", "datafusion", "--replay", path])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("replay differed"));
}

#[test]
fn sqlite_comparisons_preserve_precision_and_unknown_values() {
    let doc = run(&[
        "--engine",
        "sqlite",
        "SELECT 9007199254740993 > 9007199254740992.0 AS exact,
                -1.5 < -1 AS negative, '10' < '5' AS lexical,
                NULL < 'x' AS unknown, NULL BETWEEN 1 AND 2 AS absent,
                3 BETWEEN NULL AND 2 AS outside, 3 NOT BETWEEN 2 AND NULL AS uncertain,
                '10' NOT BETWEEN 0 AND 5 AS above",
    ]);
    assert_eq!(
        doc["rows"],
        json!([{"exact":1,"negative":1,"lexical":1,"unknown":null,
                "absent":null,"outside":0,"uncertain":null,"above":1}])
    );
}
