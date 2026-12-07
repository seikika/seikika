use super::*;
use serde_json::json;

fn claim(id: &str, attrs: &[(&str, &str)]) -> Claim {
    Claim {
        id: id.parse().unwrap(),
        via: "github-oidc".into(),
        attributes: attrs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
    }
}

fn report() -> Value {
    json!({
        "publication": {"portal": "payments", "publisher": {
            "id": "github:github.com/812345601", "via": "github-oidc",
            "attributes": {"ref": "refs/heads/main", "run": "7000010", "attempt": "2",
                           "runNumber": "10", "workflow": ".github/workflows/seikika.yml"}}},
        "scorecards": {"repo-hygiene": {"title": "Hygiene", "levels": ["bronze", "silver"]}},
        "scores": {"repo-hygiene": {
            "repo:acme/ledger": {"level": "bronze",
                "rules": {"has-readme": "pass", "has-license": "fail"},
                "evidence": {"has-license": ["no readable LICENSE at the root"], "has-readme": []}},
            "repo:acme/api": {"level": "silver", "rules": {}},
            "odd": {}
        }}
    })
}

#[test]
fn rows_rank_levels_in_the_scorecards_order_and_keep_evidence() {
    let rows = rows(&report());
    assert_eq!(rows.scorecards[0].levels, r#"["bronze","silver"]"#);
    assert_eq!(rows.scorecards[0].level_count, 2);
    let by: BTreeMap<_, _> = rows
        .levels
        .iter()
        .map(|l| {
            (
                l.entity.as_str(),
                (
                    l.entity_kind.as_str(),
                    l.entity_key.as_str(),
                    l.level.as_str(),
                    l.level_rank,
                ),
            )
        })
        .collect();
    assert_eq!(by["repo:acme/api"], ("repo", "acme/api", "silver", 2));
    assert_eq!(by["repo:acme/ledger"], ("repo", "acme/ledger", "bronze", 1));
    // No kind: the entity is both; no level: none, rank 0.
    assert_eq!(by["odd"], ("odd", "odd", "none", 0));
    let evidence: Vec<_> = rows
        .outcomes
        .iter()
        .map(|o| (o.rule.as_str(), o.evidence.as_deref()))
        .collect();
    assert_eq!(
        evidence,
        [
            (
                "has-license",
                Some(r#"["no readable LICENSE at the root"]"#)
            ),
            ("has-readme", None)
        ]
    );
}

#[test]
fn a_publication_takes_its_key_from_the_claim() {
    let r = report();
    let bytes = serde_json::to_vec(&r).unwrap();
    let c = publisher(&r).unwrap().unwrap();
    let p = Publication::new(bytes.clone(), &r, &c).unwrap();
    assert_eq!(
        (p.generation, p.attempt, p.run_number),
        (7000010, 2, Some(10))
    );
    assert_eq!(p.reference.as_deref(), Some("refs/heads/main"));
    assert_eq!(p.sha256, sha256(&bytes));
    // Without a numeric run, the generation comes from the bytes, so the same bytes are one
    // generation and different bytes another.
    let bare = claim("declared:acme.example/payments", &[("run", "01")]);
    let a = Publication::new(bytes.clone(), &r, &bare).unwrap();
    let b = Publication::new(b"{} ".to_vec(), &r, &bare).unwrap();
    assert!(a.generation > 0 && a.generation != b.generation);
    assert_eq!(
        a.generation,
        Publication::new(bytes, &r, &bare).unwrap().generation
    );
}

#[test]
fn numbers_must_be_positive_and_fit_a_bigint() {
    let n = |v: &str| number(&BTreeMap::from([("run".to_owned(), v.to_owned())]), "run");
    assert_eq!(n("7"), Some(7));
    for bad in ["", "0", "07", "-1", "1e3", "1234567890123456789", "x"] {
        assert_eq!(n(bad), None, "{bad}");
    }
}

#[test]
fn malformed_reports_and_portals_are_refused() {
    assert!(matches!(parse(b"[]"), Err(Invalid::Malformed(_))));
    assert!(matches!(
        parse(b"{\"scores\": 1}"),
        Err(Invalid::Malformed(_))
    ));
    let mut r = report();
    r["publication"]["portal"] = json!("Payments!");
    let c = claim("github:github.com/1", &[]);
    assert!(Publication::new(b"{}".to_vec(), &r, &c).is_err());
    r["publication"]["publisher"]["via"] = json!("Bad Via");
    assert!(matches!(publisher(&r), Err(Invalid::Malformed(_))));
    assert!(!portal_name("") && portal_name("org.payments_v2-x"));
}

#[test]
fn a_report_must_agree_with_the_token_it_is_sent_with() {
    let token = claim(
        "github:github.com/812345601",
        &[
            ("ref", "refs/heads/main"),
            ("run", "7000010"),
            ("sha", "abc"),
        ],
    );
    let r = report();
    let said = publisher(&r).unwrap();
    assert_eq!(agrees(said.as_ref(), &token), Ok(()));
    let other = claim("github:github.com/912345601", &[]);
    assert!(
        matches!(agrees(said.as_ref(), &other), Err(Invalid::Refused(m)) if m.contains("912345601"))
    );
    let branch = claim(
        "github:github.com/812345601",
        &[("ref", "refs/heads/feature")],
    );
    assert!(
        matches!(agrees(said.as_ref(), &branch), Err(Invalid::Refused(m)) if m.contains("feature"))
    );
    assert!(matches!(agrees(None, &token), Err(Invalid::Refused(_))));
}
