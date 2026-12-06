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
