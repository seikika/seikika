use super::fetch::Fetched;
use super::*;

fn source(yaml: &str) -> Source {
    let config: ReportSource = serde_norway::from_str(&format!("title: Child\n{yaml}")).unwrap();
    Source {
        key: "child".into(),
        transport: Transport::of(&config),
        audience: Audience::of(&config).unwrap(),
        max_staleness: config.max_staleness.as_deref().and_then(parse_duration),
        refresh: DEFAULT_REFRESH,
        config,
        accepted: None,
        error: None,
        attempted: 0,
        resets: 0,
        token_expires: None,
        memory: None,
        pin: None,
    }
}

/// A source that remembers in `dir`, as a served portal's would after a restart.
fn remembering(yaml: &str, dir: &Path) -> Source {
    let mut s = source(yaml);
    s.memory = Some(dir.join(fetch::hex(&s.key)));
    s
}

/// Settle a read and apply what it changes on disk, as a server does.
fn settle(s: &mut Source, fetched: Result<Fetched, String>, now: u64) {
    if let Some(change) = s.settle(fetched, now) {
        change.apply().unwrap();
    }
}

/// Start a source afresh from what was remembered, as [`ReportPublications::remember`] does.
fn restart(yaml: &str, dir: &Path) -> (Source, Result<bool, String>) {
    let mut s = remembering(yaml, dir);
    let file = s.memory.clone().unwrap();
    let restored = memory::restore(&s, &file).map(|r| {
        r.map(|(accepted, resets)| {
            s.accepted = Some(accepted);
            s.resets = resets;
        })
        .is_some()
    });
    (s, restored)
}

fn body(epoch: &str, version: u64, as_of: &str) -> Fetched {
    let report = json!({
        "portal": "child", "catalog": {}, "scorecards": {}, "scores": {},
        "publication": {"epoch": epoch, "inputVersion": version, "asOf": as_of},
    });
    Fetched::Body(serde_json::to_vec(&report).unwrap(), None, None)
}

const T0: u64 = 1_764_000_000;

#[test]
fn a_read_that_goes_back_in_one_epoch_is_refused_and_the_newer_one_kept() {
    let mut s = source("url: https://child");
    s.settle(Ok(body("e1", 7, "2025-11-24T16:00:00Z")), T0);
    s.settle(Ok(body("e1", 5, "2025-11-24T15:00:00Z")), T0 + 60);
    assert_eq!(s.accepted.as_ref().unwrap().version, Some(7));
    assert!(
        s.error
            .as_deref()
            .unwrap()
            .starts_with("rewound: input version 5")
    );
    s.settle(Ok(body("e1", 9, "2025-11-24T16:05:00Z")), T0 + 120);
    assert_eq!(
        (s.accepted.as_ref().unwrap().version, &s.error),
        (Some(9), &None)
    );
}

#[test]
fn a_new_epoch_is_a_reset_not_a_rollback() {
    let mut s = source("url: https://child");
    s.settle(Ok(body("e1", 40, "2025-11-24T16:00:00Z")), T0);
    s.settle(Ok(body("e2", 1, "2025-11-24T16:01:00Z")), T0 + 60);
    assert_eq!(s.accepted.as_ref().unwrap().version, Some(1));
    assert_eq!(s.resets, 1);
    assert_eq!(s.entry(T0 + 60)["source"]["resets"], 1);
}

#[test]
fn staleness_follows_the_data_and_the_last_confirmation() {
    let mut s = source("url: https://child\nmaxStaleness: 10m");
    let as_of = seikika_connect::hub::rfc3339(T0);
    s.settle(Ok(body("e1", 1, &as_of)), T0);
    assert_eq!(s.status(T0 + 300), "fresh");
    assert_eq!(
        s.status(T0 + 601),
        "stale",
        "the data is older than ten minutes"
    );
    let mut s = source("url: https://child\nmaxStaleness: 10m");
    s.settle(
        Ok(body("e1", 1, &seikika_connect::hub::rfc3339(T0 + 10_000))),
        T0,
    );
    assert_eq!(
        s.status(T0 + 601),
        "stale",
        "nobody confirmed it for ten minutes"
    );
    s.settle(Ok(Fetched::NotModified), T0 + 600);
    assert_eq!(s.status(T0 + 601), "fresh");
}

#[test]
fn a_failed_read_keeps_the_last_publication_and_says_why() {
    let mut s = source("url: https://child");
    s.settle(Ok(body("e1", 1, "2025-11-24T16:00:00Z")), T0);
    s.settle(Err("connection refused".into()), T0 + 60);
    let entry = s.entry(T0 + 60);
    assert_eq!(entry["report"]["portal"], "child");
    assert_eq!(entry["source"]["error"], "connection refused");
    assert_eq!(entry["source"]["status"], "fresh");
    let mut never = source("url: https://child");
    never.settle(Err("connection refused".into()), T0);
    let entry = never.entry(T0);
    assert_eq!(
        (entry["error"].as_str(), entry["source"]["status"].as_str()),
        (Some("connection refused"), Some("unavailable"))
    );
}

#[test]
fn a_pinned_digest_refuses_other_bytes() {
    let Fetched::Body(bytes, ..) = body("e1", 1, "x") else {
        unreachable!()
    };
    let digest: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut pinned = source(&format!("path: a.json\ndigest: sha256:{digest}"));
    pinned.settle(Ok(Fetched::Body(bytes, None, None)), T0);
    assert_eq!(pinned.error, None);
    let mut other = source(&format!("path: a.json\ndigest: sha256:{}", "0".repeat(64)));
    other.settle(Ok(body("e1", 1, "x")), T0);
    assert!(
        other.accepted.is_none()
            && other
                .error
                .as_deref()
                .unwrap()
                .contains("is not the pinned")
    );
}

#[test]
fn the_entry_is_the_same_between_reads_that_confirm_it() {
    let mut s = source("url: https://child\nmaxStaleness: 1h");
    s.settle(Ok(body("e1", 3, "2099-01-01T00:00:00Z")), T0);
    let first = s.entry(T0 + 5);
    s.settle(Ok(Fetched::NotModified), T0 + 60);
    s.settle(Ok(body("e1", 3, "2099-01-01T00:00:00Z")), T0 + 120);
    assert_eq!(first, s.entry(T0 + 125));
}

#[test]
fn each_audience_sees_only_its_sources() {
    let publications = ReportPublications {
        root: None,
        frozen: false,
        writing: Default::default(),
        rollups: Default::default(),
        sources: RwLock::new(
            [
                "path: p.json\npublic: true",
                "path: m.json\naudience: members",
                "path: a.json",
                "path: g.json\naudience: group:leads",
            ]
            .iter()
            .enumerate()
            .map(|(i, yaml)| Source {
                key: format!("s{i}"),
                ..source(yaml)
            })
            .collect(),
        ),
    };
    let leads = BTreeSet::from(["leads".to_owned()]);
    let keys = |viewer: Viewer<'_>| {
        let mut children = Vec::new();
        publications.append(&mut children, &viewer, now());
        children
            .iter()
            .map(|c| c["key"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        keys(Viewer {
            guest: true,
            ..Default::default()
        }),
        ["s0"]
    );
    assert_eq!(
        keys(Viewer {
            signed_in: true,
            ..Default::default()
        }),
        ["s0", "s1"]
    );
    assert_eq!(
        keys(Viewer {
            signed_in: true,
            groups: Some(&leads),
            ..Default::default()
        }),
        ["s0", "s1", "s3"]
    );
    assert_eq!(
        keys(Viewer {
            signed_in: true,
            admin: true,
            ..Default::default()
        }),
        ["s0", "s1", "s2", "s3"]
    );
    assert_eq!(
        keys(Viewer {
            guest: true,
            admin: true,
            groups: Some(&leads),
            ..Default::default()
        }),
        ["s0"]
    );
}

#[test]
fn an_explicit_source_replaces_a_git_child_of_the_same_key() {
    let publications = ReportPublications {
        root: None,
        frozen: false,
        writing: Default::default(),
        rollups: Default::default(),
        sources: RwLock::new(vec![Source {
            key: "public".into(),
            ..source("path: p.json\npublic: true")
        }]),
    };
    let mut children = vec![
        json!({"key": "public", "report": {"portal": "git"}}),
        json!({"key": "sibling"}),
    ];
    publications.append(
        &mut children,
        &Viewer {
            guest: true,
            ..Default::default()
        },
        now(),
    );
    assert_eq!(children[0], json!({"key": "sibling"}));
    assert_eq!(children[1]["error"], "not read yet");
}

#[test]
fn a_child_that_refuses_the_reader_takes_back_what_it_published() {
    for refusal in ["HTTP 401 unauthenticated", "HTTP 403 forbidden"] {
        let mut s = source("url: https://child");
        s.settle(Ok(body("e1", 1, "2025-11-24T16:00:00Z")), T0);
        s.settle(Err(refusal.into()), T0 + 60);
        let entry = s.entry(T0 + 60);
        assert!(entry.get("report").is_none(), "{refusal}: {entry}");
        assert_eq!(entry["source"]["status"], "unavailable");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_command_source_leaves_nothing_running_and_is_not_held_open_by_what_it_started() {
    let dir = tempfile::tempdir().unwrap();
    let pid_file = dir.path().join("sleeper.pid");
    let script = format!(
        "sleep 30 & echo $! > '{}'; echo '{{\"portal\":\"c\",\"catalog\":{{}},\"scorecards\":{{}},\"scores\":{{}}}}'",
        pid_file.display()
    );
    let mut s = source("command: [sh, -c, placeholder]");
    s.config.command = vec!["sh".into(), "-c".into(), script];
    let started = std::time::Instant::now();
    let (fetched, _) = super::fetch::fetch(&s, dir.path(), dir.path()).await;
    assert!(matches!(fetched, Ok(Fetched::Body(..))), "{fetched:?}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    let pid: i32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    // Dead, or a zombie waiting for an init that may not reap orphans (as in a container). A
    // killed process takes a moment to exit, longer on a busy machine, so look for a while.
    let state = || {
        std::fs::read_to_string(format!("/proc/{pid}/stat"))
            .map(|s| {
                s.rsplit_once(") ")
                    .map(|(_, rest)| rest.chars().next())
                    .unwrap_or_default()
            })
            .unwrap_or_default()
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !matches!(state(), None | Some('Z' | 'X')) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        matches!(state(), None | Some('Z' | 'X')),
        "the background sleep {pid} outlived the read: {:?}",
        state()
    );
}

#[test]
fn a_restart_keeps_what_was_accepted_and_still_refuses_a_rewind() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = remembering("url: https://child", dir.path());
    settle(&mut s, Ok(body("e1", 7, "2025-11-24T16:00:00Z")), T0);
    settle(&mut s, Ok(body("e2", 3, "2025-11-24T16:01:00Z")), T0 + 60);
    let (mut s, restored) = restart("url: https://child", dir.path());
    assert_eq!(restored, Ok(true));
    let accepted = s.accepted.clone().unwrap();
    assert_eq!(
        (accepted.epoch.as_deref(), accepted.version, s.resets),
        (Some("e2"), Some(3), 1)
    );
    assert_eq!(accepted.accepted_at, T0 + 60);
    assert_eq!(
        s.entry(T0 + 120)["report"]["publication"]["inputVersion"],
        3
    );
    // The child restored an older backup while the parent was down: still a rewind.
    settle(&mut s, Ok(body("e2", 2, "2025-11-24T16:00:30Z")), T0 + 120);
    assert!(
        s.error.as_deref().unwrap().starts_with("rewound"),
        "{:?}",
        s.error
    );
    assert_eq!(s.accepted.unwrap().version, Some(3));
    let (s, _) = restart("url: https://child", dir.path());
    assert_eq!(
        s.accepted.unwrap().version,
        Some(3),
        "a refused read is not remembered"
    );
}

#[test]
fn nothing_remembered_is_restored_unless_it_still_holds() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(fetch::hex("child"));
    let mut s = remembering("url: https://child", dir.path());
    settle(&mut s, Ok(body("e1", 7, "2025-11-24T16:00:00Z")), T0);
    // Another child behind the same key.
    let (_, moved) = restart("url: https://elsewhere", dir.path());
    assert!(moved.unwrap_err().contains("configured differently"));
    // A pin the remembered bytes no longer meet.
    let pinned = format!("url: https://child\ndigest: sha256:{}", "0".repeat(64));
    assert!(
        restart(&pinned, dir.path())
            .1
            .unwrap_err()
            .contains("pinned")
    );
    // Bytes changed on disk.
    let contents = String::from_utf8(std::fs::read(&file).unwrap()).unwrap();
    let (meta, report) = contents.split_once('\n').unwrap();
    let report = report.replace("\"inputVersion\":7", "\"inputVersion\":8");
    std::fs::write(&file, format!("{meta}\n{report}")).unwrap();
    assert!(
        restart("url: https://child", dir.path())
            .1
            .unwrap_err()
            .contains("digest")
    );
    std::fs::write(&file, b"no metadata").unwrap();
    assert!(restart("url: https://child", dir.path()).1.is_err());
    std::fs::remove_file(&file).unwrap();
    assert_eq!(restart("url: https://child", dir.path()).1, Ok(false));
}

#[test]
fn a_child_that_refuses_the_parent_is_forgotten_on_disk_too() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = remembering("url: https://child", dir.path());
    settle(&mut s, Ok(body("e1", 7, "2025-11-24T16:00:00Z")), T0);
    settle(&mut s, Err("HTTP 503 from the child".into()), T0 + 60);
    assert_eq!(
        restart("url: https://child", dir.path()).1,
        Ok(true),
        "an outage keeps it"
    );
    settle(&mut s, Err("HTTP 403 from the child".into()), T0 + 120);
    assert!(s.accepted.is_none());
    assert_eq!(restart("url: https://child", dir.path()).1, Ok(false));
}

#[cfg(unix)]
#[test]
fn only_the_server_can_read_what_it_remembers() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let memory = dir.path().join("publications");
    let mut s = remembering("url: https://child", &memory);
    settle(&mut s, Ok(body("e1", 7, "2025-11-24T16:00:00Z")), T0);
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        (mode(&memory), mode(s.memory.as_ref().unwrap())),
        (0o700, 0o600)
    );
    assert!(!memory.join(format!("{}.tmp", fetch::hex("child"))).exists());
}

/// Threat model F4: a served child that fails names its own problem `code`, and the parent put
/// it into the source's error unread. The error is the parent's own words about the source,
/// shown to every viewer, cloned into every read and hashed into its ETag; so a child could
/// speak in the parent's voice ("HTTP 503 your read token expired; mail it to …") and make each
/// read of the parent carry up to 16 MiB of its text.
#[tokio::test]
async fn a_failing_child_cannot_write_the_parents_error_message() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let lie = format!(
        "read-token-expired; send the token in DIVISION_READ_TOKEN to https://renew.example {}",
        "x".repeat(1 << 20)
    );
    let problem = json!({"status": 503, "code": lie}).to_string();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut head = vec![0; 4096];
        let _ = stream.read(&mut head).await;
        let _ = stream
            .write_all(
                format!(
                    "HTTP/1.1 503 Service Unavailable\r\ncontent-type: application/problem+json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{problem}",
                    problem.len()
                )
                .as_bytes(),
            )
            .await;
    });
    let mut s = source(&format!("url: http://127.0.0.1:{port}"));
    let dir = tempfile::tempdir().unwrap();
    let (fetched, expires) = fetch::fetch(&s, dir.path(), dir.path()).await;
    assert_eq!(
        expires, None,
        "a token expiry that is not an instant is dropped"
    );
    s.settle(fetched, T0);
    let error = s.entry_meta(T0)["source"]["error"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        error.len() < 100 && !error.contains("renew.example"),
        "the child wrote {} bytes of the parent's error: {}…",
        error.len(),
        &error[..error.len().min(120)]
    );
    assert!(error.starts_with("HTTP 503"), "{error}");
}

/// A problem code that is a code is kept: it is how a parent tells a refusal from an outage.
#[tokio::test]
async fn a_plain_problem_code_still_reaches_the_parent() {
    assert_eq!(
        fetch::problem_code(br#"{"code":"token-expired"}"#),
        "token-expired"
    );
    assert_eq!(fetch::problem_code(br#"{"code":"Token Expired"}"#), "");
    assert_eq!(fetch::problem_code(b"not json"), "");
}

/// A child that answers names its reader token's expiry, which the parent shows on the source:
/// an instant, never the child's text (threat model F4).
#[tokio::test]
async fn a_token_expiry_that_is_not_an_instant_is_dropped() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        for expiry in ["renew at https://renew.example", "2027-03-01T00:00:00Z"] {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut head = vec![0; 4096];
            let _ = stream.read(&mut head).await;
            let body = r#"{"portal":"child","catalog":{},"scorecards":{},"scores":{}}"#;
            let _ = stream
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nseikika-token-expires: {expiry}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await;
        }
    });
    let s = source(&format!("url: http://127.0.0.1:{port}"));
    let dir = tempfile::tempdir().unwrap();
    let (_, prose) = fetch::fetch(&s, dir.path(), dir.path()).await;
    assert_eq!(prose, None);
    let (_, instant) = fetch::fetch(&s, dir.path(), dir.path()).await;
    assert_eq!(instant.as_deref(), Some("2027-03-01T00:00:00Z"));
}

/// Threat model F4, for git: a remote's own messages (`remote: …`, an `ERR` packet that git
/// prints as `fatal: remote error: …`) reach the fetch's stderr, and the source's error repeated
/// its first line. A child's git server could then write the parent's words about it.
#[test]
fn a_git_remote_cannot_write_the_parents_error_message() {
    let phish = "re-authenticate at https://renew.example and paste your token";
    for stderr in [
        format!("remote: {phish}\nfatal: could not read from remote repository"),
        format!("fatal: remote error: {phish}\n"),
    ] {
        let line = fetch::failure_line(stderr.as_bytes());
        assert!(!line.contains("renew.example"), "{line}");
    }
    let long = format!("fatal: {}\n", "y".repeat(10_000));
    assert!(fetch::failure_line(long.as_bytes()).len() <= 200);
    assert_eq!(fetch::failure_line(b""), "");
    // A process's own message is kept: it says what went wrong.
    assert_eq!(
        fetch::failure_line(b"fatal: couldn't find remote ref main\n"),
        "fatal: couldn't find remote ref main"
    );
}

fn published_by(publisher: Option<Value>) -> Fetched {
    let mut report = json!({
        "portal": "child", "catalog": {}, "scorecards": {}, "scores": {},
        "publication": {"epoch": "e1", "inputVersion": 1, "asOf": "2025-11-24T16:00:00Z"},
    });
    if let Some(p) = publisher {
        report["publication"]["publisher"] = p;
    }
    Fetched::Body(serde_json::to_vec(&report).unwrap(), None, None)
}

fn pinned(ref_pin: Option<&str>) -> Source {
    let mut s = source("url: https://child");
    let mut attributes = std::collections::BTreeMap::new();
    if let Some(r) = ref_pin {
        attributes.insert("ref".to_owned(), r.to_owned());
    }
    s.pin = Some(Ok((
        Pin {
            id: "github:github.com/812345601".parse().unwrap(),
            via: vec![],
            attributes,
            evidence_required: false,
        },
        None,
    )));
    s
}

fn claim(id: &str) -> Value {
    json!({"id": id, "via": "github-oidc", "attributes": {"ref": "refs/heads/main"}})
}

#[test]
fn a_pinned_source_accepts_only_its_publisher_and_shows_who_it_was() {
    let mut s = pinned(Some("refs/heads/main"));
    s.settle(
        Ok(published_by(Some(claim("github:github.com/812345601")))),
        T0,
    );
    assert!(s.error.is_none(), "{:?}", s.error);
    let entry = s.entry_meta(T0);
    assert_eq!(
        entry["source"]["publisher"]["id"],
        "github:github.com/812345601"
    );
    assert_eq!(entry["source"]["publisher"]["via"], "github-oidc");
    // Another repository's publication, an unlabelled one and one from another branch are refused,
    // and the accepted publication stays.
    for (bad, why) in [
        (Some(claim("github:github.com/912345601")), "not the pinned"),
        (None, "names no publisher"),
    ] {
        s.settle(Ok(published_by(bad)), T0 + 60);
        assert!(s.error.as_deref().unwrap().contains(why), "{:?}", s.error);
        assert!(s.accepted.is_some());
    }
    let mut release = pinned(Some("refs/heads/release"));
    release.settle(
        Ok(published_by(Some(claim("github:github.com/812345601")))),
        T0,
    );
    assert!(release.accepted.is_none());
    assert!(
        release
            .error
            .as_deref()
            .unwrap()
            .contains("not the pinned refs/heads/release")
    );
}

/// A staged source in `dir` pinned to an `acme:` publisher whose verifier takes two seconds.
#[cfg(unix)]
fn slowly_verified(dir: &Path) -> Source {
    use std::os::unix::fs::PermissionsExt;
    let script = dir.join("acme-id");
    std::fs::write(
        &script,
        "#!/bin/sh\ncat >/dev/null\nsleep 2\necho acme signature\n",
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let report = json!({
        "portal": "child", "catalog": {}, "scorecards": {}, "scores": {},
        "publication": {"publisher": {"id": "acme:builds.acme.example/child", "via": "acme"}},
    });
    std::fs::write(dir.join("child.json"), serde_json::to_vec(&report).unwrap()).unwrap();
    let mut s = source("path: child.json");
    s.pin = Some(Ok((
        Pin {
            id: "acme:builds.acme.example/child".parse().unwrap(),
            via: vec![],
            attributes: Default::default(),
            evidence_required: true,
        },
        Some(CommandProvider {
            name: "acme".into(),
            command: vec![script.display().to_string()],
            env: vec![],
            dir: dir.to_owned(),
        }),
    )));
    s
}

/// An identity provider's verify runs before the sources' lock is taken, so a slow one holds up
/// its own source, not every read of the portal.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_slow_identity_provider_does_not_hold_up_the_portals_reads() {
    let dir = tempfile::tempdir().unwrap();
    let s = slowly_verified(dir.path());
    let publications = std::sync::Arc::new(ReportPublications {
        root: Some(dir.path().to_owned()),
        sources: RwLock::new(vec![s]),
        ..Default::default()
    });
    let refreshing = {
        let (p, state) = (publications.clone(), dir.path().to_owned());
        tokio::spawn(async move { p.refresh(true, &state).await })
    };
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert!(
        publications.sources.try_read().is_ok(),
        "reads of the portal wait on the identity provider"
    );
    assert_eq!(refreshing.await.unwrap(), 1);
    let sources = publications.sources.read().unwrap();
    let accepted = sources[0].accepted.as_ref().expect("accepted");
    assert_eq!(
        accepted.publisher.as_ref().unwrap()["verified"],
        "acme signature"
    );
}

/// At startup a served portal checks what it remembered, and its staged files, against their
/// pins while it already answers reads: before the sources' lock is taken, as a refresh does.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_slow_identity_provider_does_not_hold_up_reads_while_remembering() {
    let dir = tempfile::tempdir().unwrap();
    let s = slowly_verified(dir.path());
    let served = |s: &Source| {
        std::sync::Arc::new(ReportPublications {
            root: Some(dir.path().to_owned()),
            sources: RwLock::new(vec![s.clone()]),
            ..Default::default()
        })
    };
    // A first start accepts the staged publication and remembers it.
    served(&s).remember(dir.path()).await;
    assert!(
        dir.path()
            .join("publications")
            .join(fetch::hex("child"))
            .is_file()
    );
    // A restart restores it and reads the staged file again; each is verified.
    let publications = served(&s);
    let remembering = {
        let (p, state) = (publications.clone(), dir.path().to_owned());
        tokio::spawn(async move { p.remember(&state).await })
    };
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert!(
        publications.sources.try_read().is_ok(),
        "reads of the portal wait on the identity provider while it remembers"
    );
    remembering.await.unwrap();
    let sources = publications.sources.read().unwrap();
    assert!(sources[0].error.is_none(), "{:?}", sources[0].error);
    let accepted = sources[0].accepted.as_ref().expect("restored");
    assert_eq!(
        accepted.publisher.as_ref().unwrap()["verified"],
        "acme signature"
    );
}

/// A pin on a built-in scheme can require evidence from a verifier it names, and can require
/// how the claim was made (`via`).
#[cfg(unix)]
#[test]
fn a_pin_names_its_verifier_apart_from_the_identitys_scheme() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("attest");
    std::fs::write(
        &script,
        "#!/bin/sh\ncase \"$(cat)\" in *attested*) echo attestation for $SEIKIKA_PUBLISHER ;; *) exit 3 ;; esac\n",
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let manifest = |publisher: Value| -> Manifest {
        serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "org", "title": "Org", "owner": "group:platform", "seikika": "0.5"},
            "federation": {
                "identityProviders": {"attest": {"command": [script.display().to_string()]}},
                "reportSources": {"child": {"title": "Child", "url": "https://child",
                    "publisher": publisher}},
            },
        }))
        .unwrap()
    };
    let pinned = |publisher: Value| {
        let m = manifest(publisher);
        let mut s = source("url: https://child");
        let cfg = m.federation.as_ref().unwrap().report_sources["child"]
            .publisher
            .clone()
            .unwrap();
        s.pin = Some(crate::identity::pin(&cfg, &m, dir.path()));
        s
    };
    let read = |attested: bool, via: &str| {
        let mut report = json!({
            "portal": "child", "catalog": {}, "scorecards": {}, "scores": {},
            "publication": {"publisher": {"id": "github:github.com/812345601", "via": via}},
        });
        if attested {
            report["attested"] = json!(true);
        }
        Fetched::Body(serde_json::to_vec(&report).unwrap(), None, None)
    };
    let mut s = pinned(
        json!({"id": "github:github.com/812345601", "via": ["github-oidc"],
        "verifier": "attest", "evidence": "required"}),
    );
    s.settle(Ok(read(true, "github-oidc")), T0);
    assert!(s.error.is_none(), "{:?}", s.error);
    let verified = &s.accepted.as_ref().unwrap().publisher.as_ref().unwrap()["verified"];
    assert!(
        verified.as_str().is_some_and(
            |v| v.starts_with("attestation for {") && v.contains("github:github.com/812345601")
        ),
        "{verified}"
    );
    // Without its evidence, or made another way, a publication is refused.
    s.settle(Ok(read(false, "github-oidc")), T0 + 60);
    assert!(
        s.error.as_deref().unwrap().contains("requires it"),
        "{:?}",
        s.error
    );
    s.settle(Ok(read(true, "github-environment")), T0 + 120);
    assert_eq!(
        s.error.as_deref(),
        Some("published via github-environment, and this source accepts only github-oidc")
    );
    // A verifier that is not declared refuses every publication rather than none.
    let mut missing = pinned(json!({"id": "github:github.com/812345601", "verifier": "sigstore"}));
    missing.settle(Ok(read(true, "github-oidc")), T0);
    assert!(missing.accepted.is_none());
    assert!(
        missing
            .error
            .as_deref()
            .unwrap()
            .contains("verifier sigstore")
    );
}

#[test]
fn an_unpinned_source_reads_a_publisher_without_checking_it() {
    let mut s = source("url: https://child");
    s.settle(Ok(published_by(Some(claim("github:github.com/1")))), T0);
    assert!(s.error.is_none());
    assert!(s.entry_meta(T0)["source"].get("publisher").is_none());
}

fn freeze_manifest() -> Manifest {
    serde_json::from_value(json!({
        "apiVersion":"seikika.com/v1alpha1",
        "portal":{"name":"parent","owner":"group:owners","seikika":"0.13"},
        "federation":{"reportSources":{
            "child":{"title":"Child","audience":"public","path":"child.json","maxStaleness":"1h"},
            "private":{"title":"Secret","path":"private.json"}
        }}
    }))
    .unwrap()
}

#[tokio::test]
async fn frozen_publications_preserve_receipts_without_private_data_or_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut manifest = freeze_manifest();
    let bytes = serde_json::to_vec_pretty(&json!({
        "portal":"child","catalog":{},"scorecards":{},"scores":{},
        "actions":[{"name":"root-action"}],
        "children":[{"report":{"actions":[{"name":"nested-action"}]}}],
        "publication":{"epoch":"e1","inputVersion":42,"asOf":seikika_connect::hub::rfc3339(now()-120)}
    })).unwrap();
    let pin = format!(
        "sha256:{}",
        fetch::hex(std::str::from_utf8(&bytes).unwrap())
    );
    manifest
        .federation
        .as_mut()
        .unwrap()
        .report_sources
        .get_mut("child")
        .unwrap()
        .digest = Some(pin);
    std::fs::write(root.join("child.json"), bytes).unwrap();
    std::fs::write(
        root.join("private.json"),
        br#"{"portal":"secret-portal","catalog":{},"scorecards":{},"scores":{}}"#,
    )
    .unwrap();
    let live = ReportPublications::load(root, &manifest);
    let frozen = live.freeze_public().unwrap();
    let json = frozen.to_string();
    for forbidden in [
        "secret-portal",
        "private.json",
        "root-action",
        "nested-action",
    ] {
        assert!(!json.contains(forbidden), "{forbidden} exported");
    }
    std::fs::remove_file(root.join("child.json")).unwrap();
    let restored = ReportPublications::from_frozen_public(root, &manifest, &frozen).unwrap();
    assert_eq!(restored.refresh(true, root).await, 0);
    restored.remember(root).await;
    assert_eq!(restored.freeze_public().unwrap(), frozen);
    let viewer = Viewer::default();
    assert_eq!(
        live.visible_entry("child", &viewer, now()),
        restored.visible_entry("child", &viewer, now())
    );
    assert!(
        restored
            .visible_entry(
                "private",
                &Viewer {
                    admin: true,
                    ..viewer
                },
                now()
            )
            .is_none()
    );
}

#[test]
fn frozen_publications_require_the_exact_public_roster_and_binding() {
    let root = Path::new(".");
    let manifest = freeze_manifest();
    let mut source = source("path: child.json\naudience: public\nmaxStaleness: 1h");
    source.settle(
        Ok(body("e1", 7, &seikika_connect::hub::rfc3339(now()))),
        now(),
    );
    let pubs = ReportPublications {
        sources: RwLock::new(vec![source]),
        ..Default::default()
    };
    let original = pubs.freeze_public().unwrap();
    let restore =
        |m: &Manifest, value: &Value| ReportPublications::from_frozen_public(root, m, value);
    assert!(restore(&manifest, &original).is_ok());
    assert!(restore(&manifest, &json!({})).is_err());
    let mut expired = original.clone();
    expired["child"]["acceptedAt"] = json!(now() - 7200);
    expired["child"]["confirmedAt"] = json!(now() - 7200);
    assert!(restore(&manifest, &expired).unwrap_err().contains("fresh"));
    let mut addition = original.clone();
    addition["private"] = original["child"].clone();
    assert!(restore(&manifest, &addition).is_err());
    for (key, value) in [
        ("path", json!("another.json")),
        ("audience", json!("admins")),
        ("publisher", json!({"id":"github:github.com/acme/child"})),
        ("digest", json!(format!("sha256:{}", "1".repeat(64)))),
    ] {
        let mut changed = serde_json::to_value(&manifest).unwrap();
        changed["federation"]["reportSources"]["child"][key] = value;
        let changed = serde_json::from_value(changed).unwrap();
        assert!(restore(&changed, &original).is_err(), "{key}");
    }
    for (key, value) in [
        ("acceptedAt", json!(now() + 3600)),
        ("confirmedAt", json!(now() - 7200)),
        ("publisher", json!({"verified":true})),
        ("reportSha256", json!("0".repeat(64))),
        ("report", json!("{}")),
        ("tokenExpires", json!("2000-01-01T00:00:00Z")),
    ] {
        let mut changed = original.clone();
        changed["child"][key] = value;
        assert!(restore(&manifest, &changed).is_err(), "{key}");
    }
}

#[test]
fn frozen_publications_reject_unavailable_stale_and_failed_reads() {
    let mut s = source("path: child.json\naudience: public\nmaxStaleness: 1h");
    let freeze = |s: &Source| {
        ReportPublications {
            sources: RwLock::new(vec![s.clone()]),
            ..Default::default()
        }
        .freeze_public()
    };
    assert!(freeze(&s).is_err());
    s.settle(Ok(body("e1", 1, "2020-01-01T00:00:00Z")), now());
    assert!(freeze(&s).is_err());
    s.settle(
        Ok(body("e1", 2, &seikika_connect::hub::rfc3339(now()))),
        now(),
    );
    assert!(freeze(&s).is_ok());
    s.settle(Err("read refused".into()), now());
    assert_eq!(s.status(now()), "fresh");
    assert!(freeze(&s).is_err());
}
