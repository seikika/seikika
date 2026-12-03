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
    }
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
        publications.append(&mut children, &viewer);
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
