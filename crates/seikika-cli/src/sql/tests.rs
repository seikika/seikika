use super::*;
use clap::Parser;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant};

fn options(args: &[&str]) -> Options {
    let cli = crate::Cli::parse_from(["seikika", "sql"].into_iter().chain(args.iter().copied()));
    let crate::Command::Sql(o) = cli.command else {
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
    let mut db = engine::Database::new()?;
    let plan = db.plan(sql)?;
    if !offline {
        sources::collect(o, &plan, reads, &mut snapshot.tables)?;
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
