//! Run the public command, including authorization, replay and failure paths.
use serde_json::{Value, json};
use std::process::Command;

fn run(args: &[&str], code: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg("sql")
        .args(args)
        .env_remove("SEIKIKA_URL")
        .env_remove("SEIKIKA_TOKEN")
        .env_remove("SEIKIKA_AS")
        .env_remove("SEIKIKA_SQL_FIXTURE_TOKEN")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(code),
        "{args:?}: {} {}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    if code == 2 {
        assert!(!output.stderr.is_empty());
        return Value::Null;
    }
    serde_json::from_slice(&output.stdout).unwrap()
}

const PORTAL: &str = "examples/reference-portal";

#[test]
fn catalog_and_assessment_match_reference() {
    let result = run(
        &[
            "--portal",
            PORTAL,
            "SELECT s.id, s.owner, a.outcome FROM catalog.services s JOIN standards.assessments a ON a.subject=s.id WHERE a.standard='github-app-hygiene' AND s.id='repository:payments-api'",
        ],
        0,
    );
    assert_eq!(
        result["rows"],
        json!([{"id":"repository:payments-api","owner":"group:payments","outcome":"pass"}])
    );
    let counts = run(
        &[
            "--portal",
            PORTAL,
            "SELECT (SELECT count(*) FROM catalog.records) AS records, (SELECT count(*) FROM catalog.relations) AS edges",
        ],
        0,
    );
    for key in ["records", "edges"] {
        assert!(counts["rows"][0][key].as_u64().unwrap() > 0);
    }
}

#[test]
fn only_read_queries_and_deterministic_functions() {
    for sql in [
        "ATTACH 'foo' AS bad",
        "SELECT 1;SELECT 2",
        "SELECT random()",
        "PRAGMA database_list",
        "DROP TABLE catalog.entities",
        "SELECT load_extension('x')",
        "SELECT ?",
        "SELECT 1 AS x, 2 AS x",
        "SELECT observe('repository','foo/bar')",
    ] {
        run(&[sql], 2);
    }
    let plan = run(&["--explain", "SELECT count(*) FROM workspace.files"], 0);
    assert_eq!(plan["tables"], json!(["workspace.files"]));
    let info = run(&["--tables"], 0);
    assert!(info["argocd.applications"].is_array());
    assert!(info["github.branch_protection"].is_array());
}

#[test]
fn workspace_standard_replays_offline_and_rejects_changes() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("capture.json");
    let path = file.to_str().unwrap();
    let sql = "SELECT path AS subject, path='Cargo.toml' AS passed FROM workspace.files WHERE path='Cargo.toml'";
    let result = run(
        &[
            "--workspace",
            ".",
            "--standard",
            "tracked",
            "--capture",
            path,
            sql,
        ],
        0,
    );
    assert_eq!(result["rows"][0]["outcome"], "pass");
    let replay = run(&["--replay", path], 0);
    assert_eq!(result["rows"], replay["rows"]);
    assert_eq!(replay["offline"], true);
    let materialized = run(
        &[
            "--from",
            path,
            "SELECT standard,result->>'outcome' AS outcome FROM evidence.results",
        ],
        0,
    );
    assert_eq!(
        materialized["rows"][0],
        json!({"standard":"tracked","outcome":"pass"})
    );
    run(&["SELECT * FROM evidence.observations"], 2);
    let other = run(
        &["--from", path, "SELECT COUNT(*) AS n FROM workspace.files"],
        0,
    );
    assert!(other["rows"][0]["n"].as_u64().unwrap() > 1);
    run(&["--from", path, "SELECT * FROM catalog.entities"], 2);
    run(&["--capture", path, "SELECT 1"], 2);
    let mut data: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    data["capture"]["query"] = json!("SELECT 2");
    std::fs::write(&file, data.to_string()).unwrap();
    run(&["--replay", path], 2);
}

#[test]
fn missing_evidence_cannot_pass() {
    for (value, outcome) in [("0", "fail"), ("NULL", "unknown")] {
        let result = run(
            &[
                "--standard",
                "review",
                &format!("SELECT 'foo' AS subject, {value} AS passed"),
            ],
            1,
        );
        assert_eq!(result["rows"][0]["outcome"], outcome);
    }
    run(&["--standard", "empty", "SELECT 1 WHERE 0"], 1);
    run(
        &[
            "--standard",
            "duplicate",
            "SELECT 'a' AS subject,1 AS passed UNION ALL SELECT 'a',0",
        ],
        2,
    );
    let result = run(
        &[
            "--github",
            "acme/test",
            "--budget",
            "0",
            "--standard",
            "reviews",
            "SELECT full_name AS subject, coalesce(required_approvals,1)>0 AS passed FROM github.branch_protection",
        ],
        1,
    );
    assert_eq!(result["rows"][0]["outcome"], "unknown");
    assert_eq!(result["http_reads"], 0);
    assert_eq!(result["incomplete"], true);
    let projected = run(
        &[
            "--github",
            "acme/test",
            "SELECT full_name FROM github.repositories",
        ],
        0,
    );
    assert_eq!(projected["http_reads"], 0);
    assert_eq!(projected["rows"][0]["full_name"], "acme/test");
}

#[test]
fn query_based_standard_matches_existing_rule() {
    let result=run(&["--portal",PORTAL,"--standard","branch-protected",
    "SELECT s.id AS subject, s.fields->>'defaultBranchProtected' AS passed, a.outcome AS existing
     FROM catalog.services s JOIN standards.assessments a ON s.id=a.subject
     WHERE a.standard='ownership' AND a.rule='branch-protected' AND s.fields->>'archived'=0 ORDER BY subject"],1);
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    for row in rows {
        assert_eq!(row["outcome"], row["existing"]);
    }
}

#[test]
fn preview_requires_one_subject() {
    run(
        &[
            "--portal",
            PORTAL,
            "--preview-action",
            "remove-app",
            "SELECT id AS subject FROM catalog.entities",
        ],
        2,
    );
}

#[test]
fn argo_and_child_action_use_only_selected_endpoints() {
    use std::io::{Read, Write};
    let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for (path, data) in [
            (
                "GET /api/v1/applications/pay ",
                json!({"metadata":{"name":"pay"},"status":{"health":{"status":"Healthy"},"sync":{"status":"Synced"}}}),
            ),
            (
                "GET /v1/entities?limit=200 ",
                json!({"snapshot":"one","items":[{"id":"service:pay","kind":"Service","fields":{}}],"next_cursor":null}),
            ),
            (
                "POST /v1/actions/sync/previews ",
                json!({"entity":"service:pay","effects":["sync"],"confirm_token":"sample"}),
            ),
        ] {
            let start = std::time::Instant::now();
            let mut stream = loop {
                if let Ok((stream, _)) = socket.accept() {
                    break stream;
                }
                assert!(start.elapsed().as_secs() < 15);
                std::thread::sleep(std::time::Duration::from_millis(10));
            };
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(3)))
                .unwrap();
            let mut buf = [0; 4096];
            let size = stream.read(&mut buf).unwrap();
            let request = String::from_utf8_lossy(&buf[..size]);
            assert!(request.starts_with(path));
            assert!(!request.to_ascii_lowercase().contains("authorization:"));
            let body = data.to_string();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args([
            "sql",
            "--argocd",
            "pay",
            "--argocd",
            "unused",
            "SELECT health_status,sync_status FROM argocd.applications WHERE name='pay'",
        ])
        .env("ARGOCD_URL", &url)
        .env_remove("ARGOCD_TOKEN")
        .output()
        .unwrap();
    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["http_reads"], 1);
    assert_eq!(
        json["rows"][0],
        json!({"health_status":"Healthy","sync_status":"Synced"})
    );
    let preview = run(
        &[
            "--child",
            &format!("fixture={url}"),
            "--preview-action",
            "sync",
            "SELECT portal,id AS subject FROM federation.entities",
        ],
        0,
    );
    assert_eq!(preview["entity"], "service:pay");
    server.join().unwrap();
}

#[test]
fn datafusion_plans_before_loading_any_source() {
    let plan = run(
        &[
            "--explain",
            "SELECT s.id, b.required_approvals FROM catalog.services s LEFT JOIN github.branch_protection b ON s.repository=b.full_name WHERE s.owner='group:payments'",
        ],
        0,
    );
    assert_eq!(
        plan["tables"],
        json!(["catalog.entities", "github.repo_keys"])
    );
    let text = plan["plan"].as_str().unwrap();
    assert!(
        text.contains("TableScan: github.branch_protection projection=[full_name]"),
        "{text}"
    );
    assert!(text.contains("protection_required_approvals"), "{text}");
    let empty = run(&["SELECT id FROM federation.entities WHERE false"], 0);
    assert_eq!(empty["rows"], json!([]));
}

#[test]
fn datafusion_rejects_external_scans_and_writes_before_execution() {
    for sql in [
        "COPY (SELECT 1) TO 'ignored' STORED AS CSV",
        "SELECT * FROM read_csv('Cargo.toml')",
        "CREATE EXTERNAL TABLE raw STORED AS CSV LOCATION 'file:///'",
        "SELECT 1 INTO another_table",
        "WITH x AS (SELECT random()) SELECT * FROM x",
        "SELECT current_timestamp",
        "SELECT * FROM generate_series(1,10)",
        "SELECT * FROM information_schema.tables",
    ] {
        run(&[sql], 2);
    }
}

#[test]
fn a_left_join_with_no_matching_live_key_spends_nothing() {
    let out = run(
        &[
            "--github",
            "acme/one",
            "--budget",
            "0",
            "WITH wanted AS (SELECT 'acme/missing' AS repo)
         SELECT wanted.repo, b.requires_reviews FROM wanted
         LEFT JOIN github.branch_protection b ON wanted.repo=b.full_name",
        ],
        0,
    );
    assert_eq!(out["observations"], json!({}));
    assert_eq!(
        out["rows"],
        json!([{"repo":"acme/missing","requires_reviews":null}])
    );
}

#[test]
fn trusted_external_query_joins_and_replays_without_the_tool() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = dir.path().join("external.json");
    let flag = format!("checks={}", manifest.display());
    let evidence = dir.path().join("result.json");
    let path = evidence.to_str().unwrap();
    let query = "SELECT s.id AS subject, c.score >= 2 AS passed FROM catalog.services s JOIN byo.checks c ON c.id=s.id";
    let write = |command: Value| {
        let definition = json!({"command":command,"columns":{"id":"text","score":"integer"}});
        std::fs::write(&manifest, definition.to_string()).unwrap();
    };
    write(json!(["missing-zero-etl-tool"]));
    let schema = run(&["--source", &flag, "--tables"], 0);
    assert_eq!(schema["byo.checks"], json!(["id", "score"]));
    let plan = run(&["--source", &flag, "--explain", query], 0);
    assert_eq!(plan["tables"], json!(["byo.checks", "catalog.entities"]));
    run(&["--source", &flag, "SELECT 1 AS n"], 0);
    run(&["--source", &flag, "SELECT * FROM byo.checks"], 2);
    run(&["--source", &flag, "--source", &flag, "SELECT 1"], 2);
    // Exercise a real separate query process with a JSON rows envelope.
    write(json!([
        env!("CARGO_BIN_EXE_seikika"),
        "sql",
        "SELECT 'repository:payments-api' AS id, 2 AS score, 'private_extra' AS ignored"
    ]));
    let result = run(
        &[
            "--source",
            &flag,
            "--portal",
            PORTAL,
            "--standard",
            "external",
            "--capture",
            path,
            query,
        ],
        0,
    );
    assert_eq!(
        result["rows"],
        json!([{"subject":"repository:payments-api","passed":1,"standard":"external","outcome":"pass"}])
    );
    let capture = std::fs::read_to_string(path).unwrap();
    assert!(!capture.contains("private_extra") && !capture.contains(env!("CARGO_BIN_EXE_seikika")));
    std::fs::remove_file(manifest).unwrap();
    let replay = run(&["--replay", path], 0);
    assert_eq!(replay["rows"], result["rows"]);
    let offline = run(&["--from", path, "SELECT score FROM byo.checks"], 0);
    assert_eq!(offline["rows"], json!([{"score":2}]));
    run(&["--replay", path, "--source", &flag], 2);
}

#[cfg(unix)]
#[test]
fn external_scans_reject_partial_and_mistyped_results() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("lookup.json");
    let flag = format!("lookup={}", file.display());
    let check = |doc: Value, code| {
        let definition =
            json!({"command":["printf","%s",doc.to_string()],"columns":{"ready":"boolean"}});
        std::fs::write(&file, definition.to_string()).unwrap();
        run(
            &[
                "--source",
                &flag,
                "SELECT count(*) AS n FROM byo.lookup WHERE ready",
            ],
            code,
        )
    };
    assert_eq!(
        check(json!([{"ready":true},{"ready":false},{"ready":null}]), 0)["rows"],
        json!([{"n":1}])
    );
    check(json!([{}]), 2);
    check(json!([{"ready":"yes"}]), 2);
    check(json!({"rows":[],"incomplete":true}), 2);
    check(json!({"rows":[],"error":"failed"}), 2);
}
