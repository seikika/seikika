use super::*;

#[test]
fn a_patch_that_names_nothing_is_an_error_not_a_panic() {
    let mut doc = json!({"kinds": [{"name": "Service"}], "scorecards": []});
    let ok = |v: Value| v.as_object().unwrap().clone();
    assert!(
        patch_doc(
            &mut doc,
            &ok(json!({"/kinds/0/name": "Svc", "+/scorecards": {"name": "x"}}))
        )
        .is_ok()
    );
    assert_eq!(doc["kinds"][0]["name"], "Svc");
    assert_eq!(doc["scorecards"][0]["name"], "x");
    for bad in [
        json!({"/kinds/7/name": "x"}),
        json!({"/nothing/here": 1}),
        json!({"+/kinds/0": 1}),
        json!({"/kinds/0/missing": null}),
    ] {
        assert!(patch_doc(&mut doc, &ok(bad.clone())).is_err(), "{bad}");
    }
}

#[test]
fn an_edit_that_names_nothing_is_an_error() {
    let mut s = Scenario::parse(
        "name: t\ntitle: t\npattern: p\nsummary: s\nteams: [{id: a, title: A, type: platform}]\n\
         packages: {p: {owner: a, version: 1.0.0, manifest: {}}}\n\
         portals: {root: {owner: a, include: [p]}, child: {owner: a, parent: root}}\n",
    )
    .unwrap();
    assert!(
        apply(
            &mut s,
            &Edit::Parent {
                portal: "child".into(),
                parent: "nowhere".into()
            }
        )
        .is_err()
    );
    assert!(
        apply(&mut s, &Edit::Retire { key: "p".into() })
            .unwrap_err()
            .contains("still included")
    );
    assert!(
        apply(
            &mut s,
            &Edit::Unmirror {
                portal: "child".into()
            }
        )
        .is_err()
    );
    apply(
        &mut s,
        &Edit::Mirror {
            portal: "child".into(),
            parent: "root".into(),
        },
    )
    .unwrap();
    assert!(s.portals.contains_key(&mirror_key("child")));
    assert!(
        apply(
            &mut s,
            &Edit::Mirror {
                portal: "child".into(),
                parent: "root".into()
            }
        )
        .is_err()
    );
    apply(
        &mut s,
        &Edit::Unmirror {
            portal: "child".into(),
        },
    )
    .unwrap();
    assert!(!s.portals.contains_key(&mirror_key("child")));
}

fn scenario(yaml: &str) -> Scenario {
    Scenario::parse(yaml).unwrap()
}

const SMALL: &str =
    "name: t\ntitle: t\npattern: p\nsummary: s\nteams: [{id: a, title: A, type: platform}]\n";

#[test]
fn a_parent_that_names_no_portal_is_refused_not_a_panic() {
    let s = scenario(&format!(
        "{SMALL}portals: {{root: {{owner: a}}, child: {{owner: a, parent: ghost}}, x: {{owner: a, parent: root}}}}\n"
    ));
    let change = Change::Reorg {
        portal: "x".into(),
        to: "root".into(),
    };
    for planned in [false, true] {
        let outcome = plan(&s, &change, planned).and_then(|p| simulate(&s, &p));
        assert!(outcome.is_err(), "{outcome:?}");
    }
}

#[test]
fn a_new_version_never_reuses_a_key_or_a_version() {
    let s = scenario(&format!(
        "{SMALL}packages: {{ci@1: {{name: ci, owner: a, version: 1.0.0, manifest: {{}}}}, ci@2: {{name: ci, owner: a, version: 2.0.0, manifest: {{}}}}}}\n\
         portals: {{root: {{owner: a, include: [ci@1]}}}}\n"
    ));
    let change = Change::Evolve {
        package: "ci@1".into(),
        versions: vec![Map::new()],
    };
    let p = plan(&s, &change, false).unwrap();
    let Edit::Replace { package, .. } = &p.steps[0].edits[0] else {
        panic!("{p:?}")
    };
    assert_eq!(
        package.version, "3.0.0",
        "the next major after every version of ci"
    );
    let mut taken = s.clone();
    let pkg = Box::new(s.packages["ci@1"].clone());
    assert!(
        apply(
            &mut taken,
            &Edit::Publish {
                key: "ci@2".into(),
                package: pkg
            }
        )
        .is_err()
    );
}

#[test]
fn a_portal_named_like_a_joint_copy_is_refused() {
    let s = scenario(&format!(
        "{SMALL}portals: {{root: {{owner: a}}, x-joint: {{owner: a, parent: root}}, y: {{owner: a, parent: root}}}}\n"
    ));
    assert!(
        plan(
            &s,
            &Change::Reorg {
                portal: "y".into(),
                to: "x-joint".into()
            },
            true
        )
        .is_err()
    );
}

#[test]
fn a_second_conflict_on_the_same_term_is_a_new_error() {
    let before = BTreeMap::from([(
        (
            "namespace.clash".to_owned(),
            "company".to_owned(),
            "Service".to_owned(),
            "a,b".to_owned(),
        ),
        String::new(),
    )]);
    let after = BTreeMap::from([(
        (
            "namespace.clash".to_owned(),
            "company".to_owned(),
            "Service".to_owned(),
            "a,b,c".to_owned(),
        ),
        String::new(),
    )]);
    assert_eq!(new_errors(&before, &after).len(), 1);
}

#[test]
fn a_conflict_that_loses_a_portal_is_not_a_new_error() {
    let key = |who: &str| {
        (
            "term.collision".to_owned(),
            "p1".to_owned(),
            "Plan".to_owned(),
            who.to_owned(),
        )
    };
    let before = BTreeMap::from([(key("a,b,c"), String::new())]);
    let after = BTreeMap::from([(key("a,b"), String::new())]);
    assert!(new_errors(&before, &after).is_empty());
}

#[test]
fn a_new_version_skips_a_key_another_package_holds() {
    let s = scenario(&format!(
        "{SMALL}packages: {{ci@1: {{name: ci, owner: a, version: 1.0.0, manifest: {{}}}}, ci@2.0.0: {{name: legacy-ci, owner: a, version: 1.0.0, manifest: {{}}}}}}\n\
         portals: {{root: {{owner: a, include: [ci@1]}}}}\n"
    ));
    let change = Change::Evolve {
        package: "ci@1".into(),
        versions: vec![Map::new()],
    };
    let p = plan(&s, &change, true).unwrap();
    let Edit::Publish { key, .. } = &p.steps[0].edits[0] else {
        panic!("{p:?}")
    };
    assert_eq!(key, "ci@3.0.0");
}
