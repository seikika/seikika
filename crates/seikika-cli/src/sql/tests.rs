use super::*;
use clap::Parser;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant};

fn options(args: &[&str]) -> Options {
    let cli = crate::Cli::parse_from(["seikika", "sql"].into_iter().chain(args.iter().copied()));
    let crate::Command::Sql(crate::SqlCommand::Sql(o)) = cli.command else {
        panic!("expected SQL")
    };
    *o
}

fn server(replies: Vec<(&'static str, Value)>) -> (String, thread::JoinHandle<()>) {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let handle = thread::spawn(move || {
        for (path, reply) in replies {
            let start = Instant::now();
            let mut stream = loop {
                if let Ok((stream, _)) = socket.accept() {
                    break stream;
                }
                assert!(start.elapsed() < Duration::from_secs(15), "missing {path}");
                thread::sleep(Duration::from_millis(10));
            };
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut buf = [0; 4096];
            let size = stream.read(&mut buf).unwrap();
            let request = String::from_utf8_lossy(&buf[..size]);
            assert!(
                request.starts_with(&format!("GET {path} ")),
                "expected {path}"
            );
            let body = reply.to_string();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    (url, handle)
}

fn evaluate(
    o: &Options,
    reads: &mut live::Reads,
    snapshot: &mut Snapshot,
    offline: bool,
) -> Result<Vec<Value>> {
    let sql = o.query.as_ref().unwrap();
    let mut db = backend::open(snapshot, o)?;
    let plan = db.plan(sql)?;
    if !offline {
        sources::collect(o, &plan, reads, snapshot)?;
    }
    db.evaluate(sql, &plan, snapshot, reads)
}

#[test]
fn only_the_selected_repository_is_hydrated_and_evidence_replays() {
    let (url, handle) = server(vec![
        (
            "/repos/acme/payments-api",
            json!({"full_name":"acme/payments-api","archived":false,"default_branch":"feature/main"}),
        ),
        (
            "/repos/acme/payments-api/branches/feature%2Fmain/protection",
            json!({"required_pull_request_reviews":{"required_approving_review_count":2}}),
        ),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let o = options(&[
        "--portal",
        "../../examples/reference-portal",
        "--github-org",
        "acme",
        "--cache",
        dir.path().to_str().unwrap(),
        "--ttl",
        "300",
        "SELECT s.id, b.requires_reviews, b.required_approvals FROM catalog.services s JOIN github.branch_protection b ON s.repository=b.full_name WHERE s.owner='group:payments'",
    ]);
    let mut reads = live::Reads::new(&o, false).unwrap();
    reads.github_mock = Some(url.clone());
    let mut snapshot = Snapshot::default();
    let rows = evaluate(&o, &mut reads, &mut snapshot, false).unwrap();
    assert_eq!(
        rows,
        json!([{"id":"repository:payments-api","required_approvals":2,"requires_reviews":1}])
            .as_array()
            .unwrap()
            .clone()
    );
    assert_eq!(reads.count(), 2);
    handle.join().unwrap();
    let mut offline = live::Reads::new(&o, true).unwrap();
    assert_eq!(
        evaluate(&o, &mut offline, &mut snapshot, true).unwrap(),
        rows
    );
    assert_eq!(offline.count(), 0);
    snapshot.observations.clear();
    assert!(evaluate(&o, &mut offline, &mut snapshot, true).is_err());
    let mut cached = live::Reads::new(&o, false).unwrap();
    cached.github_mock = Some(url);
    assert_eq!(
        evaluate(&o, &mut cached, &mut Snapshot::default(), false).unwrap(),
        rows
    );
    assert_eq!(cached.count(), 0);
}

#[test]
fn live_values_keep_their_meaning_after_aliases_and_aggregation() {
    let mut snapshot = Snapshot::default();
    for (name, health) in [("api", "Degraded"), ("web", "Healthy")] {
        snapshot
            .tables
            .entry("argocd.app_keys".into())
            .or_default()
            .push(vec![json!(name)]);
        snapshot.observations.insert(
            format!("application:{name}"),
            json!({"data":{"health_status":health,"sync_status":"Synced"}}),
        );
    }
    let mut query = |sql: &str| {
        let o = options(&[sql]);
        let mut reads = live::Reads::new(&o, true).unwrap();
        evaluate(&o, &mut reads, &mut snapshot, true).unwrap()
    };
    let mut rows = query(
        "WITH q AS (SELECT name, health_status AS state FROM argocd.applications)
         SELECT name AS subject, coalesce(state, 'Healthy')='Healthy' AS passed
         FROM q ORDER BY name",
    );
    assert!(!assess(&mut rows, "healthy", false).unwrap());
    assert_eq!(rows[0]["outcome"], "fail");
    assert_eq!(rows[1]["outcome"], "pass");
    assert_eq!(
        query(
            "WITH q AS (SELECT name, health_status AS state FROM argocd.applications
                        UNION ALL SELECT 'worker', 'Paused')
             SELECT state FROM q ORDER BY name"
        ),
        vec![
            json!({"state":"Degraded"}),
            json!({"state":"Healthy"}),
            json!({"state":"Paused"})
        ]
    );
    assert_eq!(
        query(
            "WITH q AS (SELECT health_status AS sync_status FROM argocd.applications)
             SELECT sync_status FROM q ORDER BY sync_status"
        ),
        vec![
            json!({"sync_status":"Degraded"}),
            json!({"sync_status":"Healthy"})
        ]
    );
    assert_eq!(
        query(
            "SELECT health_status, count(*) AS n FROM argocd.applications
             GROUP BY health_status ORDER BY health_status"
        ),
        vec![
            json!({"health_status":"Degraded","n":1}),
            json!({"health_status":"Healthy","n":1})
        ]
    );
    assert_eq!(
        query(
            "SELECT name, rank() OVER (ORDER BY health_status) AS position
             FROM argocd.applications ORDER BY name"
        ),
        vec![
            json!({"name":"api","position":1}),
            json!({"name":"web","position":2})
        ]
    );
}

#[test]
fn child_filter_pagination_and_scorecard_aggregation() {
    let (url, handle) = server(vec![
        (
            "/v1/entities?limit=200&kind=Service&filter=true",
            json!({"snapshot":"one","items":[{"id":"a","kind":"Service","fields":{}}],"next_cursor":"a"}),
        ),
        (
            "/v1/entities?limit=200&kind=Service&filter=true&cursor=a",
            json!({"snapshot":"one","items":[{"id":"b","kind":"Service","fields":{}}],"next_cursor":null}),
        ),
        (
            "/v1/scorecards/health",
            json!({"snapshot":"one","scorecard":"health","count":2,"by_level":{"gold":2}}),
        ),
    ]);
    let o = options(&[
        "--child",
        &format!("east={url}"),
        "--kind",
        "Service",
        "--filter",
        "true",
        "--scorecard",
        "health",
        "SELECT e.portal,count(*) AS services,l.total FROM federation.entities e JOIN federation.levels l USING(portal,snapshot) GROUP BY e.portal,l.total",
    ]);
    let mut reads = live::Reads::new(&o, false).unwrap();
    let rows = evaluate(&o, &mut reads, &mut Snapshot::default(), false).unwrap();
    handle.join().unwrap();
    assert_eq!(rows[0], json!({"portal":"east","services":2,"total":2}));
}

#[test]
fn reject_mixed_snapshots_and_partial_pages() {
    for page in [
        json!({"snapshot":"changed","items":[],"next_cursor":null}),
        json!({"snapshot":"one","items":[],"next_cursor":"a"}),
        json!({"snapshot":"one","items":[]}),
    ] {
        let (url, handle) = server(vec![
            (
                "/v1/entities?limit=200",
                json!({"snapshot":"one","items":[],"next_cursor":"a"}),
            ),
            ("/v1/entities?limit=200&cursor=a", page),
        ]);
        let o = options(&[
            "--child",
            &format!("east={url}"),
            "SELECT count(*) FROM federation.entities",
        ]);
        let mut reads = live::Reads::new(&o, false).unwrap();
        assert!(evaluate(&o, &mut reads, &mut Snapshot::default(), false).is_err());
        handle.join().unwrap();
    }
}

#[test]
fn panel_rows_preserve_the_served_status() {
    let (url, handle) = server(vec![(
        "/v1/entities/service:pay/panels/jenkins",
        json!({
            "entity":"service:pay","name":"jenkins","total":1,"live":true,"sources":[{"state":"read"}],
            "items":[{"title":"build","status":"SUCCESS"}]
        }),
    )]);
    let o = options(&[
        "--child",
        &format!("east={url}"),
        "--panel",
        "service:pay=jenkins",
        "SELECT status FROM federation.panels",
    ]);
    let mut reads = live::Reads::new(&o, false).unwrap();
    let rows = evaluate(&o, &mut reads, &mut Snapshot::default(), false).unwrap();
    handle.join().unwrap();
    assert_eq!(rows[0]["status"], "SUCCESS");
}

fn federated_score(version: &str, owner: &str) -> Value {
    json!({"snapshot":version,"scorecard":"health","by_level":{"gold":1},
           "count":1,"entities":[{"id":owner,"level":"gold","failing":{}}]})
}

#[test]
fn scorecard_rows_must_agree_with_the_child_counts() {
    for data in [
        json!({"count":1,"by_level":{"gold":2},"entities":[]}),
        json!({"count":1,"by_level":{"gold":1},"entities":[]}),
        json!({"count":1,"by_level":{"silver":1},"entities":[{"id":"a","level":"gold","failing":{}}]}),
        json!({"count":2,"by_level":{"gold":2},"entities":[{"id":"a","level":"gold","failing":{}},{"id":"a","level":"gold","failing":{}}]}),
        json!({"count":1,"by_level":{"gold":1},"entities":[{"id":"a","level":"gold"}]}),
        json!({"count":1,"by_level":{"gold":u64::MAX,"hidden":2}}),
    ] {
        let mut data = data;
        data["snapshot"] = json!("one");
        data["scorecard"] = json!("health");
        let (url, handle) = server(vec![("/v1/scorecards/health", data)]);
        let o = options(&[
            "--child",
            &format!("east={url}"),
            "--scorecard",
            "health",
            "SELECT count(*) FROM federation.assessments",
        ]);
        let mut reads = live::Reads::new(&o, false).unwrap();
        assert!(evaluate(&o, &mut reads, &mut Snapshot::default(), false).is_err());
        handle.join().unwrap();
    }
}

#[test]
fn two_children_can_share_ids_but_have_different_snapshots() {
    let mut routes = vec![];
    let mut workers = vec![];
    for alias in ["east", "west"] {
        let (url, handle) = server(vec![
            (
                "/v1/entities?limit=200",
                json!({"snapshot":alias,"items":[{"id":"shared","kind":"Service","fields":{}}],"next_cursor":null}),
            ),
            ("/v1/scorecards/health", federated_score(alias, "shared")),
        ]);
        routes.push(format!("{alias}={url}"));
        workers.push(handle);
    }
    let o = options(&[
        "--child",
        &routes[0],
        "--child",
        &routes[1],
        "--scorecard",
        "health",
        "SELECT e.portal, e.snapshot, a.subject, l.total FROM federation.entities e JOIN federation.assessments a ON e.portal=a.portal AND e.snapshot=a.snapshot AND e.id=a.subject JOIN federation.levels l ON l.portal=a.portal AND l.snapshot=a.snapshot AND l.level=a.level ORDER BY e.portal",
    ]);
    let mut reads = live::Reads::new(&o, false).unwrap();
    let mut snapshot = Snapshot::default();
    let actual = evaluate(&o, &mut reads, &mut snapshot, false).unwrap();
    for handle in workers {
        handle.join().unwrap();
    }
    assert_eq!(reads.count(), 4);
    assert_eq!(
        json!(actual),
        json!([
            {"portal":"east","snapshot":"east","subject":"shared","total":1},
            {"portal":"west","snapshot":"west","subject":"shared","total":1}
        ])
    );
    let mut replay = live::Reads::new(&o, true).unwrap();
    assert_eq!(
        evaluate(&o, &mut replay, &mut snapshot, true).unwrap(),
        actual
    );
    assert_eq!(replay.count(), 0);
}

#[test]
fn duplicate_ids_across_pages_are_not_two_subjects() {
    let item = json!({"id":"same","kind":"Service","fields":{}});
    let (url, handle) = server(vec![
        (
            "/v1/entities?limit=200",
            json!({"snapshot":"one","items":[item],"next_cursor":"a"}),
        ),
        (
            "/v1/entities?limit=200&cursor=a",
            json!({"snapshot":"one","items":[item],"next_cursor":null}),
        ),
    ]);
    let o = options(&[
        "--child",
        &format!("west={url}"),
        "SELECT count(*) FROM federation.entities",
    ]);
    let mut reads = live::Reads::new(&o, false).unwrap();
    assert!(evaluate(&o, &mut reads, &mut Snapshot::default(), false).is_err());
    handle.join().unwrap();
}

#[test]
fn a_redacted_child_cannot_make_a_standard_pass() {
    for (level, details, label) in [
        (json!("gold"), json!({"redacted":true}), "gold"),
        (json!({"redacted":true}), json!({}), "hidden"),
    ] {
        let data = json!({"snapshot":"one","scorecard":"health","count":1,
            "by_level":{(label):1},"entities":[{"id":"service:a","level":level,"failing":details}]});
        let (url, handle) = server(vec![("/v1/scorecards/health", data)]);
        let o = options(&[
            "--child",
            &format!("east={url}"),
            "--scorecard",
            "health",
            "SELECT subject, 1 AS passed FROM federation.assessments",
        ]);
        let mut reads = live::Reads::new(&o, false).unwrap();
        let mut snapshot = Snapshot::default();
        let mut rows = evaluate(&o, &mut reads, &mut snapshot, false).unwrap();
        handle.join().unwrap();
        assert!(!assess(&mut rows, "redaction", snapshot.incomplete()).unwrap());
        assert_eq!(rows[0]["outcome"], "unknown");
    }
}

#[test]
#[cfg(feature = "datafusion-engine")]
fn checkout_column_spans_batches_and_binds_only_once() {
    use super::backend::Backend;
    let mut snapshot = Snapshot::default();
    let mut db = engine::Database::new(&snapshot).unwrap();
    let query = "SELECT count(*) AS n, max(path) AS last FROM workspace.files";
    let plan = db.plan(query).unwrap();
    let files = "a\0".repeat(8192) + "z\nfile\0";
    engine::bind_paths(&snapshot.paths, &files).unwrap();
    assert!(engine::bind_paths(&snapshot.paths, "changed\0").is_err());
    snapshot.tables.insert("workspace.files".into(), vec![]);
    let reads = live::Reads::new(&options(&[query]), true).unwrap();
    assert_eq!(
        db.evaluate(query, &plan, &mut snapshot, &reads).unwrap(),
        vec![json!({"n":8193, "last":"z\nfile"})]
    );
}

#[test]
fn sqlite_checkout_binds_full_groups_and_tail_once() {
    use super::backend::Backend;
    let query = "SELECT count(*) AS n, max(path) AS last FROM workspace.files";
    let reads = live::Reads::new(&options(&[query]), true).unwrap();
    for n in [0, 1, 127, 128, 129, 256, 257] {
        let mut db = sqlite::Database::new().unwrap();
        let mut snapshot = Snapshot::default();
        let files = (0..n).map(|i| format!("path-{i:03}'\n?\0")).collect();
        snapshot.checkout = Some(files);
        snapshot.tables.insert("workspace.files".into(), vec![]);
        let last = (n > 0).then(|| format!("path-{:03}'\n?", n - 1));
        for _ in 0..2 {
            let plan = db.plan(query).unwrap();
            assert_eq!(
                db.evaluate(query, &plan, &mut snapshot, &reads).unwrap(),
                vec![json!({"n":n, "last":last})]
            );
        }
    }
}

#[test]
fn direct_and_nested_sql_help_match() {
    use clap::{Parser, error::ErrorKind};
    for flag in ["--help", "-h", "--invalid", "--batch"] {
        let args = ["seikika", "sql", flag];
        let full = crate::Cli::try_parse_from(args).err().unwrap();
        let direct = crate::SqlCli::try_parse_from(args).err().unwrap();
        if matches!(flag, "--help" | "-h") {
            assert_eq!(full.kind(), ErrorKind::DisplayHelp);
        }
        assert_eq!(direct.kind(), full.kind());
        assert_eq!(direct.to_string(), full.to_string());
    }
}
