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
        writing: Default::default(),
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
        writing: Default::default(),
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
    // Dead, or a zombie waiting for an init that may not reap orphans (as in a container).
    // SIGKILL to the group is delivered asynchronously, so a loaded machine can still show the
    // sleep running for a moment; a survivor would run for its full 30 seconds.
    let read_state = || {
        std::fs::read_to_string(format!("/proc/{pid}/stat"))
            .map(|s| {
                s.rsplit_once(") ")
                    .map(|(_, rest)| rest.chars().next())
                    .unwrap_or_default()
            })
            .unwrap_or_default()
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    let mut state = read_state();
    while !matches!(state, None | Some('Z' | 'X')) && std::time::Instant::now() < deadline {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        state = read_state();
    }
    assert!(
        matches!(state, None | Some('Z' | 'X')),
        "the background sleep {pid} outlived the read: {state:?}"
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
