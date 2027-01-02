//! Run the public command, including authorization, replay and failure paths.
#![cfg(feature = "portal")]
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
fn workspace_uses_the_selected_index_even_from_a_git_hook() {
    let parent = tempfile::tempdir().unwrap();
    let checkout = |file: &str| {
        let dir = parent.path().join(file);
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join(file), "").unwrap();
        for args in [vec!["init", "-q"], vec!["add", "-f", "--", file]] {
            assert!(
                Command::new("git")
                    .current_dir(&dir)
                    .env_remove("GIT_DIR")
                    .env_remove("GIT_WORK_TREE")
                    .env_remove("GIT_COMMON_DIR")
                    .env_remove("GIT_INDEX_FILE")
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        }
        dir
    };
    let hook = checkout("approved");
    let selected = checkout("pending");
    for (workspace, code) in [(&hook, 0), (&selected, 1)] {
        let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .env("GIT_DIR", hook.join(".git"))
            .env("GIT_WORK_TREE", &hook)
            .env("GIT_INDEX_FILE", hook.join(".git/index"))
            .args(["sql", "--workspace"])
            .arg(workspace)
            .args([
                "--standard",
                "approved",
                "SELECT path AS subject, path='approved' AS passed FROM workspace.files",
            ])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code));
        let doc: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            doc["rows"][0]["subject"],
            workspace.file_name().unwrap().to_str().unwrap()
        );
    }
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

fn serve<const N: usize>(
    replies: [(&'static str, Value); N],
) -> (String, std::thread::JoinHandle<()>) {
    use std::io::{Read, Write};
    let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for (path, data) in replies {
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
    (url, server)
}

#[test]
fn argo_and_child_action_use_only_selected_endpoints() {
    let (url, server) = serve([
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
    ]);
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
fn restricted_child_fields_can_be_listed_but_cannot_decide_a_standard_or_preview() {
    let page = |access: Value| {
        (
            "GET /v1/entities?limit=200 ",
            json!({"snapshot":"one","next_cursor":null,"items":[
                {"id":"service:pay","kind":"Service","fields":{"access":access}}
            ]}),
        )
    };
    let hidden = json!({"redacted":true,"requires":"can_view_details","visible_to":"owners"});
    let (url, server) = serve([
        page(json!({"public":false})),
        page(json!({"public":true})),
        page(hidden.clone()),
        page(hidden.clone()),
        page(json!({"public":hidden})),
    ]);
    let child = format!("fixture={url}");
    let query = "SELECT id AS subject, coalesce(json_extract(fields,'$.access.public'),'0')='0' AS passed FROM federation.entities";
    for (code, outcome) in [(0, "pass"), (1, "fail"), (1, "unknown")] {
        let result = run(&["--child", &child, "--standard", "private", query], code);
        assert_eq!(result["rows"][0]["outcome"], outcome);
        assert_eq!(result["incomplete"], outcome == "unknown");
    }
    let list = "SELECT portal, id AS subject FROM federation.entities";
    run(&["--child", &child, "--preview-action", "sync", list], 2);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("entities.json");
    let path = path.to_str().unwrap();
    let result = run(&["--child", &child, "--capture", path, list], 0);
    assert_eq!(result["rows"][0]["subject"], "service:pay");
    server.join().unwrap();
    let evidence = dir.path().join("decision.json");
    let evidence = evidence.to_str().unwrap();
    let result = run(
        &[
            "--from",
            path,
            "--standard",
            "private",
            "--capture",
            evidence,
            query,
        ],
        1,
    );
    assert_eq!(result["rows"][0]["outcome"], "unknown");
    assert_eq!(result["incomplete"], true);
    assert_eq!(result["http_reads"], 0);
    let replay = run(&["--replay", evidence], 1);
    assert_eq!(replay["rows"], result["rows"]);
}

#[test]
fn engine_plans_before_loading_any_source() {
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
    if plan["engine"] == "datafusion" {
        assert!(
            text.contains("TableScan: github.branch_protection projection=[full_name]"),
            "{text}"
        );
        assert!(text.contains("protection_required_approvals"), "{text}");
    } else {
        assert!(text.contains("SCAN"), "{text}");
    }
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
    for field in ["has_more", "hasMore", "truncated"] {
        check(json!({"rows":[], (field):true}), 2);
    }
    for field in ["success", "complete"] {
        check(json!({"rows":[], (field):false}), 2);
    }
    check(json!({"rows":[],"next_page_token":"another"}), 2);
    check(
        json!({"rows":[],"success":true,"complete":true,"has_more":false}),
        0,
    );
    check(json!({"rows":[],"error":"failed"}), 2);
    check(json!({"rows":[],"count":1}), 2);
    check(json!({"rows":[],"next_cursor":"more"}), 2);
}

#[test]
fn sqlite_migration_preserves_verdict_and_never_overwrites() {
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/sqlite-v1.json");
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("upgraded.json");
    let path = dest.to_str().unwrap();
    let sql = "SELECT 'repository:payments-api' AS subject, coalesce(NULL,1) AS passed";
    run(
        &[
            "--migrate",
            source,
            "--capture",
            path,
            "SELECT 'repository:payments-api' AS subject, 0 AS passed",
        ],
        2,
    );
    assert!(!dest.exists());
    let out = run(&["--migrate", source, "--capture", path, sql], 0);
    assert_eq!(out["offline"], true);
    assert_eq!(out["rows"][0]["standard"], "legacy");
    let saved: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let old: Value = serde_json::from_slice(&std::fs::read(source).unwrap()).unwrap();
    assert_eq!(saved["capture"]["migrated_from"], old["sha256"]);
    assert_eq!(saved["capture"]["snapshot"], old["capture"]["snapshot"]);
    run(&["--migrate", source, "--capture", path, sql], 2);
    run(
        &[
            "--migrate",
            source,
            "--capture",
            path,
            "--workspace",
            ".",
            sql,
        ],
        2,
    );
    let replay = run(&["--replay", path], 0);
    assert_eq!(replay["rows"], old["capture"]["results"]);
    assert_eq!(replay["http_reads"], 0);
}

#[test]
fn all_child_grants_are_validated_before_sending_requests() {
    let local = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    local.set_nonblocking(true).unwrap();
    let alias = format!("east=http://{}", local.local_addr().unwrap());
    let sql = "SELECT count(*) FROM federation.entities";
    for invalid in [
        "EAST=https://example.invalid",
        "west=http://example.invalid",
        "west=https://bad:credentials@example.invalid",
        "west=https://example.invalid/?x=1",
    ] {
        run(&["--child", &alias, "--child", invalid, sql], 2);
    }
    assert_eq!(
        local.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn metrics_are_opt_in_and_do_not_include_values_or_query_text() {
    for (query, code, status) in [
        ("SELECT 'sensitive_marker' AS x", 0, "ok"),
        ("SELECT * FROM sensitive_marker", 2, "error"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .args(["sql", "--metrics", query])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code));
        let logs = String::from_utf8(output.stderr).unwrap();
        let events = logs
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .collect::<Vec<_>>();
        assert_eq!(events.len(), 1, "{logs}");
        assert_eq!(events[0]["event"], "seikika.sql.v1");
        assert_eq!(events[0]["status"], status);
        assert!(!events[0].to_string().contains("sensitive_marker"));
        assert!(events[0]["elapsed_us"].is_number());
    }
}

#[cfg(unix)]
#[test]
fn all_statements_must_plan_before_a_batch_can_read() {
    let dir = tempfile::tempdir().unwrap();
    let calls = dir.path().join("calls");
    let manifest = dir.path().join("read.json");
    let script = r#"echo read >> "$1"
printf '[{"n":7}]'"#;
    let data = json!({"command":["sh","-c",script,"probe",calls],"columns":{"n":"integer"}});
    std::fs::write(&manifest, data.to_string()).unwrap();
    let alias = format!("numbers={}", manifest.display());
    let batch = dir.path().join("batch.json");
    let path = batch.to_str().unwrap();
    let run_list = |list: Value, code| {
        std::fs::write(path, list.to_string()).unwrap();
        run(&["--batch", path, "--source", &alias], code)
    };
    let sql = "SELECT n FROM byo.numbers";
    run_list(json!([sql, "DROP TABLE byo.numbers"]), 2);
    run_list(json!([]), 2);
    run_list(json!(vec![sql; 33]), 2);
    let spec = pack(
        "SELECT 'x' AS subject FROM byo.numbers",
        "DELETE FROM byo.numbers",
    );
    std::fs::write(path, spec.to_string()).unwrap();
    run(&["--checks", path, "--source", &alias], 2);
    assert!(!calls.exists());
    let doc = run_list(json!([sql, "SELECT n+1 AS x FROM byo.numbers", sql]), 0);
    assert_eq!(doc["results"], json!([[{"n":7}],[{"x":8}],[{"n":7}]]));
    assert_eq!(std::fs::read_to_string(&calls).unwrap(), "read\n");
    run(&["--batch", path, "--source", &alias, "--explain"], 0);
    assert_eq!(std::fs::read_to_string(&calls).unwrap(), "read\n");
}

#[cfg(unix)]
#[test]
fn ungranted_environment_and_partial_provider_results_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = dir.path().join("read.json");
    let alias = format!("checks={}", manifest.display());
    let invoke = |cmd: Value| {
        let source = json!({"command":cmd,"columns":{"n":"integer"}});
        std::fs::write(&manifest, source.to_string()).unwrap();
        Command::new(env!("CARGO_BIN_EXE_seikika"))
            .env("SEIKIKA_SQL_TEST_SECRET", "sensitive_marker")
            .args([
                "sql",
                "--source",
                &alias,
                "--timeout",
                "2",
                "SELECT n FROM byo.checks",
            ])
            .output()
            .unwrap()
    };
    let out = invoke(json!([
        "sh",
        "-c",
        r#"test -z "$SEIKIKA_SQL_TEST_SECRET" && printf '[{"n":1}]'"#
    ]));
    assert!(out.status.success());
    for cmd in [
        json!(["printf", "%s", r#"{"rows":[{"n":1}],"ok":false}"#]),
        json!([
            "printf",
            "%s",
            r#"{"rows":[{"n":1}],"errors":["sensitive_marker"]}"#
        ]),
        json!(["sh", "-c", "echo sensitive_marker >&2 && exit 1"]),
        json!(["sleep", "10"]),
    ] {
        let output = invoke(cmd);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&output.stderr).contains("sensitive_marker"));
    }
}

#[test]
fn scorecard_fixtures_cover_matching_and_broken_candidates() {
    let query = "SELECT subject, standard, outcome, count(*) AS n FROM standards.assessments GROUP BY subject, standard, outcome ORDER BY subject, standard, outcome";
    let doc = run(&["--portal", ".seikika/sql", query], 0);
    let mut expected = Vec::new();
    for (subject, outcome) in [("sql:broken", "fail"), ("sql:healthy", "pass")] {
        for card in ["sql-correctness", "sql-safety"] {
            expected.push(json!({"subject":subject,"standard":card,"outcome":outcome,"n":3}));
        }
    }
    for card in ["sql-correctness", "sql-safety"] {
        for (outcome, n) in [("fail", 1), ("pass", 2)] {
            expected.push(json!({"subject":"sql:partial","standard":card,"outcome":outcome,"n":n}));
        }
    }
    assert_eq!(doc["rows"], json!(expected));
}

#[test]
fn bounded_reads_reject_oversize_files_and_queries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("input.json");
    let file = std::fs::File::create(&path).unwrap();
    file.set_len(64 * 1024 * 1024 + 1).unwrap();
    for flag in ["--batch", "--replay"] {
        run(&[flag, path.to_str().unwrap()], 2);
    }
    run(&["--timeout", "0", "SELECT 1"], 2);
    run(&["--budget", "10001", "SELECT 1"], 2);
    #[cfg(unix)]
    run(&[&format!("SELECT '{}' AS n", "x".repeat(65536))], 2);
}

#[test]
fn workspace_self_join_and_limits_share_a_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("batch.json");
    let count = "SELECT count(*) AS n FROM workspace.files";
    let batch = json!([
        count,
        "SELECT path FROM workspace.files ORDER BY path LIMIT 1",
        "SELECT count(*) AS n FROM workspace.files a JOIN workspace.files b ON a.path=b.path",
        count
    ]);
    std::fs::write(&path, batch.to_string()).unwrap();
    let out = run(&["--workspace", ".", "--batch", path.to_str().unwrap()], 0);
    let results = &out["results"];
    assert!(results[0][0]["n"].as_u64().unwrap() > 100);
    assert_eq!(results[1].as_array().unwrap().len(), 1);
    assert_eq!(results[0], results[2]);
    assert_eq!(results[0], results[3]);
}

#[test]
fn selective_registration_keeps_the_read_grammar_and_view_dependencies() {
    let expr = "SELECT trim(' abc ') AS t, substring('hello',1,3) AS sub,
        instr('hello','e') AS pos, length('hi') AS l, 'x'||'y' AS c,
        coalesce(nullif(1,1),2) AS x, abs(-2) AS a, round(2.1) AS r,
        replace(upper(lower('Ab')),'A','C') AS s, concat('f',substr('fox',2)) AS f";
    let row = &run(&[expr], 0)["rows"][0];
    assert_eq!(
        row,
        &json!({"t":"abc","sub":"hel","pos":2,"l":2,"c":"xy","x":2,"a":2,"r":2,"s":"CB","f":"fox"})
    );
    let aggs = "SELECT sum(a) s, count(*) n, min(a) lo, max(a) hi, avg(a) mean,
        string_agg(b, ',' ORDER BY a) joined FROM (VALUES(1,'a'),(3,'b')) AS t(a,b)";
    let row = &run(&[aggs], 0)["rows"][0];
    assert_eq!(row["joined"], "a,b");
    assert_eq!(row["mean"].as_f64(), Some(2.0));
    let nested = r#"WITH services AS (
        SELECT id FROM "catalog"."services" WHERE id='repository:payments-api')
        SELECT id, row_number() OVER (ORDER BY id) AS rn, rank() OVER (ORDER BY id) AS r
        FROM services"#;
    assert_eq!(
        run(&["--portal", PORTAL, nested], 0)["rows"],
        json!([{"id":"repository:payments-api","rn":1,"r":1}])
    );
}

#[test]
fn invalid_json_paths_are_not_missing_evidence() {
    for (path, status) in [
        ("$.access.active", 1),
        ("$.absent", 0),
        ("$.items[0]", 2),
        ("$[0]", 2),
        ("$.absent..field", 2),
        ("$.\"access\".active", 2),
    ] {
        let sql = format!(
            r#"SELECT 'api' AS subject, coalesce(json_extract('{{"access":{{"active":false}},"items":[false]}}','{path}'),'1') AS passed"#
        );
        run(&["--standard", "active", &sql], status);
    }
}

fn pack(scope: &str, query: &str) -> Value {
    json!({"name":"rollout","scope":scope,"rules":[
        {"name":"reviewed","sql":query,"rationale":"Never omit an asset.","fix":"Restore the grant."}
    ]})
}

#[test]
fn checks_cover_the_declared_scope_and_replay_the_exact_decision() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("checks.yaml");
    let capture = dir.path().join("capture.json");
    let args = ["--checks", path.to_str().unwrap(), "--budget", "0"];
    let all = "SELECT 'a' AS subject UNION ALL SELECT 'b' ORDER BY subject";
    let mut spec = pack(all, "SELECT 'a' AS subject, 1 AS passed");
    std::fs::write(&path, spec.to_string()).unwrap();
    let cap = capture.to_str().unwrap();
    let result = run(&[args.as_slice(), &["--capture", cap]].concat(), 1);
    assert_eq!(result["incomplete"], true);
    assert_eq!(result["rows"][0]["outcome"], "pass");
    assert_eq!(
        result["rows"][1],
        json!({"subject":"b","rule":"reviewed","standard":"rollout","outcome":"unknown","missing":true})
    );
    spec["rules"][0]["sql"] =
        json!("SELECT 'a' AS subject, 1 AS passed UNION ALL SELECT 'b', 1 ORDER BY subject");
    std::fs::write(&path, spec.to_string()).unwrap();
    let fixed = run(&[args.as_slice(), &["--from", cap]].concat(), 0);
    assert_eq!(fixed["http_reads"], 0);
    assert_eq!(fixed["ok"], true);
    let replay = run(&["--replay", cap], 1);
    assert_eq!(replay["rows"], result["rows"]);
    assert_eq!(replay["offline"], true);
    run(
        &[
            "--migrate",
            cap,
            "--capture",
            path.to_str().unwrap(),
            "SELECT 1",
        ],
        2,
    );
    let mut envelope: Value = serde_json::from_slice(&std::fs::read(&capture).unwrap()).unwrap();
    envelope["capture"]["checks"]["rules"][0]["sql"] = json!("SELECT 1");
    std::fs::write(&capture, envelope.to_string()).unwrap();
    run(&["--replay", cap], 2);
}

#[test]
fn checks_reject_ambiguous_decisions_and_never_grant_access() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("checks.yaml");
    let evaluate = |spec: Value, code| {
        std::fs::write(&path, spec.to_string()).unwrap();
        run(&["--checks", path.to_str().unwrap()], code)
    };
    let scope = "SELECT 'a' AS subject";
    let ok = "SELECT 'a' AS subject, 1 AS passed";
    let dup = "SELECT 'a' AS subject,1 AS passed UNION ALL SELECT 'a',1";
    evaluate(pack(dup, ok), 2);
    evaluate(pack(scope, dup), 2);
    evaluate(pack(scope, "SELECT 'b' AS subject, 1 AS passed"), 2);
    evaluate(pack(scope, "SELECT 'a' AS subject, 2 AS passed"), 2);
    evaluate(pack(scope, "SELECT 'a' AS subject"), 2);
    let unknown = evaluate(pack(scope, "SELECT 'a' AS subject, NULL AS passed"), 1);
    assert_eq!(unknown["rows"][0]["outcome"], "unknown");
    let empty = evaluate(
        pack(
            "SELECT 'a' AS subject WHERE false",
            "SELECT 'a' AS subject,1 AS passed WHERE false",
        ),
        1,
    );
    assert_eq!(empty["incomplete"], true);
    let mut spec = pack(scope, ok);
    spec["source"] = json!("arbitrary command");
    evaluate(spec, 2);
    let mut spec = pack(scope, ok);
    let rule = spec["rules"][0].clone();
    spec["rules"] = json!([rule, rule]);
    evaluate(spec, 2);
    evaluate(pack(scope, "DELETE FROM catalog.entities"), 2);
    evaluate(
        pack(
            scope,
            "SELECT path AS subject,1 AS passed FROM workspace.files",
        ),
        2,
    );
}

#[test]
fn sql_shadow_matches_six_native_rules_on_all_three_query_engines() {
    let args = ["--portal", ".seikika/sql", "--budget", "0"];
    let native = run(
        &[
            args.as_slice(),
            &["SELECT subject,rule,outcome FROM standards.assessments"],
        ]
        .concat(),
        0,
    );
    let shadow = run(
        &[args.as_slice(), &["--checks", ".seikika/sql/shadow.yaml"]].concat(),
        1,
    );
    assert_eq!(shadow["incomplete"], false);
    assert_eq!(shadow["http_reads"], 0);
    let rows = shadow["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 18);
    let expected = native["rows"].as_array().unwrap();
    assert_eq!(expected.len(), rows.len());
    for e in expected {
        assert!(
            rows.iter()
                .any(|r| ["subject", "rule", "outcome"].iter().all(|&k| r[k] == e[k])),
            "missing {e}"
        );
    }
}

#[test]
fn explained_checks_disclose_the_required_grants_without_running_them() {
    let path = "examples/sql-standards/production.yaml";
    let dir = tempfile::tempdir().unwrap();
    let manifest = dir.path().join("source.json");
    std::fs::write(
        &manifest,
        json!({"command":["does-not-exist"],"columns":{
        "id":"text","synced":"integer","ready":"integer","desired":"integer"}})
        .to_string(),
    )
    .unwrap();
    let doc = run(
        &[
            "--checks",
            path,
            "--source",
            &format!("deployments={}", manifest.display()),
            "--explain",
            "--budget",
            "0",
        ],
        0,
    );
    assert_eq!(doc["grants"], json!(["--portal", "--source"]));
    assert_eq!(doc["missing_grants"], json!(["--portal"]));
    assert_eq!(doc["external_commands"], 1);
    assert_eq!(doc["checks"]["rules"][1]["name"], "deployed");
    assert_eq!(
        doc["checks"]["rules"][1]["tables"],
        json!(["byo.deployments", "catalog.entities"])
    );
    assert_eq!(doc["plan"].as_array().unwrap().len(), 3);
}

#[test]
fn checks_disclose_only_aggregate_decisions_in_metrics() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sensitive_marker.yaml");
    let spec = pack(
        "SELECT 'sensitive_marker' AS subject UNION ALL SELECT 'b' ORDER BY subject",
        "SELECT 'b' AS subject, 0 AS passed",
    );
    std::fs::write(&path, spec.to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["sql", "--metrics", "--checks"])
        .arg(path)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let metric: Value = serde_json::from_slice(&out.stderr).unwrap();
    assert!(!metric.to_string().contains("sensitive_marker"));
    assert_eq!(metric["mode"], "checks");
    assert_eq!(metric["status"], "failed");
    assert_eq!(metric["output_rows"], 2);
    assert_eq!(
        metric["decisions"],
        json!({
            "pass":0, "fail":1, "unknown":1, "missing":1, "incomplete":true, "offline":false
        })
    );
}

#[test]
fn explain_shows_federation_dependencies_without_network_access() {
    let plan = run(
        &[
            "--explain",
            "--checks",
            "examples/sql-standards/governance.yaml",
        ],
        0,
    );
    assert_eq!(plan["missing_grants"], json!(["--child", "--scorecard"]));
    let panel = run(&["--explain", "SELECT * FROM federation.panels"], 0);
    assert_eq!(panel["grants"], json!(["--child", "--panel"]));
}

#[test]
fn empty_aggregate_still_requires_subquery_evidence() {
    for predicate in ["FALSE", "1=0"] {
        let sql = format!(
            "SELECT 'all' AS subject, count(*)=0 AND NOT EXISTS (SELECT 1 FROM federation.assessments WHERE level='none') AS passed WHERE {predicate}"
        );
        run(&["--budget", "0", "--standard", "probe", &sql], 2);
        let plan = run(&["--explain", &sql], 0);
        assert_eq!(plan["missing_grants"], json!(["--child", "--scorecard"]));
        assert_eq!(plan["tables"], json!(["federation.assessments"]));
    }
    let rows = run(
        &[
            "--portal",
            PORTAL,
            "--standard",
            "probe",
            "SELECT 'gate' AS subject, (SELECT count(*) FROM catalog.entities)=0 AS passed, count(*) AS n WHERE FALSE",
        ],
        1,
    );
    assert_eq!(rows["rows"][0]["outcome"], "fail");
}

#[test]
fn comparisons_respect_view_and_registered_column_types() {
    for zero in ["0", "'0'"] {
        let sql = format!(
            "SELECT id AS subject, tier > {zero} OR owner IS NOT NULL AS passed FROM catalog.services WHERE lifecycle='production' ORDER BY id"
        );
        let result = run(&["--portal", PORTAL, "--standard", "probe", &sql], 1);
        assert_eq!(result["rows"][1]["subject"], "repository:ledger");
        assert_eq!(result["rows"][1]["outcome"], "fail");
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.json");
    for (n, status) in [(15, 1), (1, 0)] {
        std::fs::write(&path,json!({"command":["printf","%s",json!([{"id":"a","n":n}]).to_string()],"columns":{"id":"text","n":"integer"}}).to_string()).unwrap();
        let result = run(
            &[
                "--source",
                &format!("t={}", path.display()),
                "--standard",
                "probe",
                "SELECT id AS subject, n < '5' AS passed FROM byo.t",
            ],
            status,
        );
        assert_eq!(result["ok"], status == 0);
    }
}

#[test]
fn expression_comparisons_cannot_clear_a_failing_gate_by_storage_class() {
    let gate = |expr: &str, status| {
        let sql = format!("SELECT 'probe' AS subject, {expr} AS passed");
        run(&["--standard", "types", &sql], status)
    };
    for expr in [
        "json_extract('{\"n\":10}', 'n') < 5",
        "5 > json_extract('{\"n\":10}', 'n')",
        "json_extract('{\"n\":10}', 'n') BETWEEN 0 AND 5",
        "json_extract('{\"n\":10}', 'n') < (2 + 3)",
        "count(*) < '1'",
        "coalesce(NULL, '0') > 0",
    ] {
        assert_eq!(gate(expr, 1)["rows"][0]["outcome"], "fail", "{expr}");
    }
    gate("json_extract('{\"n\":\"invalid\"}', 'n') > 0", 2);
    gate("coalesce(NULL,'10') >= 5", 0);
    gate("coalesce(NULL,'10') < '5'", 0);
    let cte = "WITH failures AS (SELECT count(*) AS n FROM catalog.services
        WHERE owner IS NULL AND lifecycle='production')
        SELECT 'prod' AS subject, n AS failures, n < '1' AS passed FROM failures";
    let doc = run(&["--portal", PORTAL, "--standard", "ownership", cte], 1);
    assert_eq!(doc["rows"][0]["failures"], 1);
    let sql = "SELECT id AS subject, coalesce(tier,'0') > 0 OR owner IS NOT NULL AS passed
        FROM catalog.services WHERE lifecycle='production' ORDER BY id";
    let doc = run(&["--portal", PORTAL, "--standard", "ownership", sql], 1);
    assert_eq!(doc["rows"][1]["subject"], "repository:ledger");
    assert_eq!(doc["rows"][1]["outcome"], "fail");
}

#[test]
fn count_and_exists_on_ctes_preserve_physical_read_grants() {
    let sql = "WITH t AS (SELECT DISTINCT id FROM catalog.entities) SELECT count(*) AS n FROM t";
    let plan = run(&["--explain", sql], 0);
    assert_eq!(plan["tables"], json!(["catalog.entities"]));
    run(&[sql], 2);
    assert_eq!(run(&["--portal", PORTAL, sql], 0)["rows"][0]["n"], 21);
    let exists = "WITH tmp AS (SELECT 1 AS n) SELECT 1 AS ok WHERE EXISTS(SELECT 1 FROM tmp)";
    assert_eq!(run(&[exists], 0)["rows"][0]["ok"], 1);
    run(
        &["WITH t AS (SELECT 1 AS n) SELECT count(*) FROM sqlite_schema"],
        2,
    );
}

#[test]
fn github_org_explain_discloses_live_connectors() {
    let plan = run(
        &[
            "--explain",
            "--portal",
            PORTAL,
            "--live",
            "--github-org",
            "fixture",
            "SELECT full_name FROM github.repositories",
        ],
        0,
    );
    let grants = plan["grants"].as_array().unwrap();
    assert!(grants.contains(&json!("--portal --live")));
    assert!(grants.contains(&json!("--github-org")));
}

#[test]
fn corrupted_counts_cannot_become_a_clean_check() {
    for (value, status) in [
        ("unknown", 2),
        ("0oops", 2),
        ("99999999999999999999999", 2),
        ("0", 0),
        ("2", 1),
    ] {
        let sql = format!(
            "WITH counts AS (SELECT 'repo' AS id, '{value}' AS critical) SELECT id AS subject, CASE WHEN CAST(critical AS INTEGER)=0 THEN 1 ELSE 0 END AS passed FROM counts"
        );
        let result = run(&["--standard", "probe", &sql], status);
        if status != 2 {
            assert_eq!(result["ok"], status == 0);
        }
    }
}

#[test]
fn checks_capture_exposes_every_standard_to_downstream_queries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("capture.json");
    let file = path.to_str().unwrap();
    let decisions = run(
        &[
            "--portal",
            PORTAL,
            "--budget",
            "0",
            "--source",
            "deployments=examples/sql-standards/deployments.json",
            "--checks",
            "examples/sql-standards/production.yaml",
            "--capture",
            file,
        ],
        1,
    );
    assert_eq!(decisions["rows"].as_array().unwrap().len(), 6);
    let result = run(
        &[
            "--from",
            file,
            "--standard",
            "audit",
            "SELECT 'all' AS subject, count(*)=0 AS passed, count(*) AS failures FROM evidence.results WHERE standard='production-readiness' AND result->>'outcome'<>'pass'",
        ],
        1,
    );
    assert_eq!(result["rows"][0]["failures"], 2);
    let rows = run(
        &[
            "--from",
            file,
            "SELECT count(*) AS n FROM evidence.results WHERE standard=result->>'standard'",
        ],
        0,
    );
    assert_eq!(rows["rows"][0]["n"], 6);
}
