use seikika_core::{
    Clause, Digest, Facts, Measurement, Status, Subject, Trust, rollup, sha256, verify,
};

const YAML: &str = include_str!("../../standards/tests.yaml");
fn subject() -> Subject {
    Subject {
        name: "billing".into(),
        annotations: Default::default(),
        digest: Digest {
            sha256: sha256(b"source"),
        },
    }
}

#[test]
fn refuses_ambiguous_or_empty_rules() {
    for yaml in [
        format!("{YAML}\nphase: ci\n"),
        YAML.replace("min: 1", "min: 1, max: 2"),
        YAML.replace("min: 1", "min: 1, min: 0"),
        YAML.replace("min: 1", "min: -1"),
        YAML.replace("failed: 0", "failed: 0\n  failed: 1"),
        YAML.replace("failed: 0", "failed: '0'"),
        YAML.replace("failed: 0", "failed: 1.5"),
        YAML.replace("https://example.org", "relative"),
        YAML.replace(
            "why: A green exit can hide an empty or disabled suite.",
            "why: ''",
        ),
        format!("{}require: {{}}", YAML.split_once("require:").unwrap().0),
    ] {
        assert!(Clause::parse(yaml.as_bytes()).is_err(), "accepted {yaml}")
    }
}

#[test]
fn typed_facts_and_complete_success() {
    let c = Clause::parse(YAML.as_bytes()).unwrap();
    for (facts, status) in [
        (r#"{"passed":1,"failed":0,"skipped":0}"#, Status::Pass),
        (r#"{"passed":true,"failed":0,"skipped":0}"#, Status::Unknown),
        (r#"{"failed":1}"#, Status::Fail),
        (r#"{"passed":0,"failed":0,"skipped":0}"#, Status::Fail),
        ("{}", Status::Unknown),
    ] {
        let st = statement(facts);
        assert_eq!(verify(&c, &subject(), Trust::Local, &st).status, status);
    }
    for facts in [r#"{"passed":0,"passed":1}"#, r#"{"n":-1}"#, r#"{"n":"1"}"#] {
        assert!(serde_json::from_str::<Facts>(facts).is_err())
    }
}

#[test]
fn subject_contract_and_statement_are_independent_inputs() {
    let c = Clause::parse(YAML.as_bytes()).unwrap();
    let st = statement(r#"{"passed":1,"failed":0,"skipped":0}"#);
    for field in [
        "/_type",
        "/predicateType",
        "/subject/0/name",
        "/subject/0/digest/sha256",
    ] {
        let mut json = serde_json::from_slice::<serde_json::Value>(&st).unwrap();
        *json.pointer_mut(field).unwrap() = "wrong".into();
        assert_eq!(
            verify(
                &c,
                &subject(),
                Trust::Local,
                &serde_json::to_vec(&json).unwrap()
            )
            .status,
            Status::Unknown
        );
    }
}

#[test]
fn same_facts_can_be_rejudged_under_new_edition() {
    let old = Clause::parse(YAML.as_bytes()).unwrap();
    let new = Clause::parse(YAML.replace("min: 1", "min: 2").as_bytes()).unwrap();
    let st = statement(r#"{"passed":1,"failed":0,"skipped":0}"#);
    assert_eq!(old.id(), new.id());
    assert_ne!(old.metadata().sha256, new.metadata().sha256);
    assert_eq!(
        verify(&old, &subject(), Trust::Local, &st).status,
        Status::Pass
    );
    assert_eq!(
        verify(&new, &subject(), Trust::Local, &st).status,
        Status::Fail
    );
}

#[test]
fn absence_never_improves_result() {
    use Status::*;
    assert_eq!(rollup([]), Unknown);
    assert_eq!(rollup([NotApplicable]), Unknown);
    assert_eq!(rollup([Pass, NotApplicable]), Pass);
    assert_eq!(rollup([Pass, Unknown, NotApplicable]), Unknown);
    assert_eq!(rollup([Pass, Unknown, Fail]), Fail);
}

fn statement(facts: &str) -> Vec<u8> {
    let measurement = Measurement {
        predicate_type: "https://example.org/evidence/test-counts/v1".into(),
        predicate: serde_json::from_str(facts).unwrap(),
    };
    serde_json::to_vec(&measurement.bind(subject()).unwrap()).unwrap()
}

#[test]
fn a_producer_never_needs_an_obligation_to_attest() {
    use seikika_core::{Context, signatures, verification::Basis};
    let mut target = subject();
    target.annotations = Context {
        scope: Some("default".into()),
        challenge: Some("run-one".into()),
    };
    let measure:Measurement=serde_json::from_str(r#"{"predicateType":"https://example.org/evidence/test-counts/v1","predicate":{"passed":2,"failed":0,"skipped":0}}"#).unwrap();
    let raw = serde_json::to_vec(&measure.bind(target.clone()).unwrap()).unwrap();
    let (key, pubkey) = signatures::keygen().unwrap();
    let (receipt, _) = signatures::sign(&key, &raw).unwrap();
    let clause = Clause::parse(YAML.as_bytes()).unwrap();
    let trust = Trust::Ed25519(&pubkey);
    assert_eq!(
        verify(&clause, &target, trust, &receipt).status,
        Status::Pass
    );
    for (scope, challenge, reason) in [
        (None, Some("run-one"), Basis::ScopeMismatch),
        (Some("default"), None, Basis::ChallengeMismatch),
        (Some("other"), Some("run-one"), Basis::ScopeMismatch),
        (Some("default"), Some("run-two"), Basis::ChallengeMismatch),
    ] {
        let mut changed = target.clone();
        changed.annotations = Context {
            scope: scope.map(String::from),
            challenge: challenge.map(String::from),
        };
        let report = verify(&clause, &changed, trust, &receipt);
        assert_eq!(report.status, Status::Unknown);
        assert_eq!(report.rows[0].basis, reason);
        assert!(report.rows[0].facts.is_none());
    }
    let v2 = Clause::parse(YAML.replace("/v1", "/v2").as_bytes()).unwrap();
    assert_eq!(
        verify(&v2, &target, trust, &receipt).rows[0].basis,
        Basis::ContractMismatch
    );
}

#[test]
fn exemptions_require_review_for_a_different_edition_of_the_same_rule() {
    use seikika_core::{Report, Target, verification::Basis};
    let before = Clause::parse(YAML.as_bytes()).unwrap();
    let after = Clause::parse(YAML.replace("min: 1", "min: 40").as_bytes()).unwrap();
    let roster = || {
        [(
            "a".into(),
            Target::Exempt {
                edition: before.metadata().sha256.into(),
                reason: "documentation only".into(),
            },
        )]
        .into()
    };
    let approved = Report::assess(&before, roster()).unwrap();
    assert_eq!(approved.rows[0].basis, Basis::Exemption);
    assert_eq!(approved.status, Status::Unknown);
    let stale = Report::assess(&after, roster()).unwrap();
    assert_eq!(stale.rows[0].basis, Basis::OutdatedExemption);
    assert_eq!(stale.rows[0].decision.status, Status::Unknown);
}

#[test]
fn independent_reports_preserve_missing_subjects_and_known_failures() {
    use seikika_core::{Report, Target, signatures, verification::Basis};
    let clause = Clause::parse(YAML.as_bytes()).unwrap();
    let (private, key) = signatures::keygen().unwrap();
    let (receipt, _) = signatures::sign(&private, &statement(r#"{"failed":2}"#)).unwrap();
    let expected = |sha256, receipt| Target::Signed {
        sha256,
        context: Default::default(),
        key: key.clone(),
        receipt,
    };
    let targets = [
        (
            "billing".into(),
            expected(Ok(subject().digest.sha256), Ok(receipt)),
        ),
        (
            "absent".into(),
            expected(
                Err("no inventory digest".into()),
                Err("no observations".into()),
            ),
        ),
        (
            "missing".into(),
            expected(Ok(subject().digest.sha256), Err("no receipt".into())),
        ),
    ]
    .into();
    let report = Report::assess(&clause, targets).unwrap();
    assert_eq!(report.rows.len(), 3);
    assert_eq!(report.status, Status::Fail);
    assert_eq!(report.rows[0].basis, Basis::Unavailable);
    assert_eq!(report.rows[1].decision.status, Status::Fail);
    assert_eq!(report.rows[2].basis, Basis::Unavailable);
}
