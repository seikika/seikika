use super::*;

fn net(links: &[(&str, &[&str])]) -> Network {
    Network::new(
        links
            .iter()
            .map(|(k, l)| ((*k).to_owned(), l.iter().map(|s| (*s).to_owned()).collect()))
            .collect(),
    )
}

#[test]
fn federating_takes_links_from_both_sides() {
    // a ↔ b, b → c: a learns of c through b, but c never linked back.
    let mut n = net(&[("a", &["b"]), ("b", &["a", "c"]), ("c", &[])]);
    for _ in 0..4 {
        n.step();
    }
    assert!(n.known["a"].contains_key("c"));
    assert_eq!(
        n.federated("a"),
        BTreeSet::from(["a".to_owned(), "b".to_owned()])
    );
}

#[test]
fn a_dropped_member_stays_dropped() {
    let mut n = net(&[("a", &["b"]), ("b", &["a", "c"]), ("c", &["b"])]);
    for _ in 0..3 {
        n.step();
    }
    n.apply(&Event::Leave { node: "c".into() }).unwrap();
    for _ in 0..(DEAD_AFTER + 6) {
        n.step();
    }
    assert!(!n.known["a"].contains_key("c") && !n.known["b"].contains_key("c"));
    assert!(
        n.dropped["a"].contains_key("c"),
        "a remembers what it dropped"
    );
}

#[test]
fn a_portal_in_no_group_is_alone_during_a_partition() {
    let mut n = net(&[("a", &["b", "c"]), ("b", &["a", "c"]), ("c", &["a", "b"])]);
    n.apply(&Event::Partition {
        groups: vec![vec!["a".into()]],
    })
    .unwrap();
    assert!(
        !n.reachable("b", "c"),
        "b and c are in no group, so each is alone"
    );
    assert!(
        n.apply(&Event::Partition {
            groups: vec![vec!["a".into()], vec!["a".into()]]
        })
        .is_err()
    );
}

#[test]
fn lean_heartbeat_replay_controls_federation() {
    type Case = ([u64; 2], (u64, bool));
    let cases: Vec<Case> = serde_json::from_str(include_str!("heartbeat.json")).unwrap();
    assert_eq!(cases.len(), 9);
    for (beats, (expected, visible)) in cases {
        // Reader a dropped c at 2. Relay b publishes two observations about c.
        let mut n = net(&[("a", &["b", "c"]), ("b", &[]), ("c", &["a"])]);
        n.up.remove("c");
        n.dropped.get_mut("a").unwrap().insert("c".into(), 2);
        for heartbeat in beats {
            let mut entry = n.known["c"]["c"].clone();
            entry.heartbeat = heartbeat;
            n.known.get_mut("b").unwrap().insert("c".into(), entry);
            n.step();
        }
        let latest = n.known["a"]
            .get("c")
            .map_or_else(|| n.dropped["a"]["c"], |e| e.heartbeat);
        assert_eq!(
            (latest, n.federated("a").contains("c")),
            (expected, visible),
            "{beats:?}"
        );
    }
}

#[test]
fn lean_paths_match_every_three_peer_graph() {
    type Case = (BTreeSet<(String, String)>, BTreeSet<String>);
    let cases: Vec<Case> = serde_json::from_str(include_str!("federation.json")).unwrap();
    let mut seen = BTreeSet::new();
    for (edges, expected) in cases {
        let mut links = BTreeMap::from(["a", "b", "c"].map(|k| (k.to_owned(), BTreeSet::new())));
        for (a, b) in &edges {
            assert!(a != b && links.contains_key(b));
            links.get_mut(a).unwrap().insert(b.clone());
        }
        let mut n = Network::new(links);
        // A publication can travel one edge per round, including through a relay.
        n.step();
        n.step();
        assert_eq!(n.federated("a"), expected, "{edges:?}");
        assert!(seen.insert(edges));
    }
    assert_eq!(seen.len(), 1 << 6);
}
