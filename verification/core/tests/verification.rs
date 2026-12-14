use seikika_core::{
    Clause, Context, Digest, Facts, Measurement, Report, Status, Subject, Target, Trust, rollup,
    sha256, signatures, verification::Basis, verify,
};
use serde_json::{Value, json};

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
fn the_complete_fact_object_must_be_valid_even_for_a_known_failure() {
    let clause = Clause::parse(YAML.as_bytes()).unwrap();
    let base = String::from_utf8(statement(r#"{"failed":1}"#)).unwrap();
    let evaluate = |extra: &str| {
        let raw = base.replace(r#""failed":1"#, &format!(r#""failed":1,{extra}"#));
        verify(&clause, &subject(), Trust::Local, raw.as_bytes())
    };
    for invalid in [
        r#""\u0066ailed":0"#,
        r#"" \t\r\n":true"#,
        r#""extra":-0"#,
        r#""extra":1e0"#,
        r#""extra":18446744073709551616"#,
        r#""extra":null"#,
    ] {
        let report = evaluate(invalid);
        assert_eq!(report.status, Status::Unknown, "{invalid}");
        assert_eq!(report.rows[0].basis, Basis::InvalidStatement);
        assert!(report.rows[0].facts.is_none());
    }
    // Nonbreaking space is a literal name under the draft's four-character whitespace rule.
    let valid = evaluate(r#""\u00a0":18446744073709551615"#);
    assert_eq!(valid.status, Status::Fail);
    assert_eq!(valid.rows[0].basis, Basis::Evaluated);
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
    let mut target = subject();
    target.annotations = Context {
        profile_sha256: None,
        scope: Some("default".into()),
        challenge: Some("run-one".into()),
    };
    let measure = Measurement::parse(
        br#"{
        "predicateType":"https://example.org/evidence/test-counts/v1",
        "predicate":{"passed":2,"failed":0,"skipped":0}
    }"#,
    )
    .unwrap();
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
            profile_sha256: None,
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
    let before = Clause::parse(YAML.as_bytes()).unwrap();
    let after = Clause::parse(YAML.replace("min: 1", "min: 40").as_bytes()).unwrap();
    let roster = || {
        [(
            "a".into(),
            Target::Exempt {
                edition: before.metadata().sha256.into(),
                owner: "docs maintainers".into(),
                scope: "unit tests".into(),
                reason: "documentation only".into(),
            },
        )]
        .into()
    };
    let approved = Report::assess(&before, roster()).unwrap();
    assert_eq!(approved.rows[0].basis, Basis::Exemption);
    assert_eq!(approved.rows[0].decision.status, Status::NotApplicable);
    assert_eq!(approved.status, Status::Unknown);
    let stale = Report::assess(&after, roster()).unwrap();
    assert_eq!(stale.rows[0].basis, Basis::OutdatedExemption);
    assert_eq!(stale.rows[0].decision.status, Status::Unknown);
    for report in [approved, stale] {
        let row = &report.rows[0];
        assert_eq!(row.owner.as_deref(), Some("docs maintainers"));
        assert_eq!(row.context.scope.as_deref(), Some("unit tests"));
        assert_eq!(
            row.exemption_edition.as_deref(),
            Some(before.metadata().sha256)
        );
        assert!(
            row.decision
                .reasons
                .iter()
                .any(|s| s.contains("documentation only"))
        );
    }
}

#[test]
fn exemptions_require_a_subject_owner_scope_reason_and_edition() {
    let clause = Clause::parse(YAML.as_bytes()).unwrap();
    let pin = clause.metadata().sha256;
    assert!(Report::assess(&clause, Default::default()).is_err());
    for (name, owner, scope, reason, edition) in [
        (" ", "team", "tests", "docs", pin),
        ("a", "\n", "tests", "docs", pin),
        ("a", "team", "", "docs", pin),
        ("a", "team", "tests", " ", pin),
        ("a", "team", "tests", "docs", "latest"),
    ] {
        let exemption = Target::Exempt {
            edition: edition.into(),
            owner: owner.into(),
            scope: scope.into(),
            reason: reason.into(),
        };
        assert!(Report::assess(&clause, [(name.into(), exemption)].into()).is_err());
    }
}

#[test]
fn independent_reports_preserve_missing_subjects_and_known_failures() {
    let clause = Clause::parse(YAML.as_bytes()).unwrap();
    let (private, key) = signatures::keygen().unwrap();
    let (receipt, _) = signatures::sign(&private, &statement(r#"{"failed":2}"#)).unwrap();
    let digest = sha256(&receipt);
    let expected = |sha256, receipt| Target::Signed {
        sha256,
        context: Default::default(),
        key: key.clone(),
        receipt,
    };
    let targets = [
        (
            "billing".into(),
            expected(Ok(subject().digest.sha256), Ok(receipt.clone())),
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
        (
            "unresolved".into(),
            expected(Err("no snapshot".into()), Ok(receipt)),
        ),
    ]
    .into();
    let report = Report::assess(&clause, targets).unwrap();
    assert_eq!(report.rows.len(), 4);
    assert_eq!(report.status, Status::Fail);
    assert_eq!(report.rows[0].basis, Basis::Unavailable);
    assert_eq!(
        report.rows[0].decision.reasons,
        ["no inventory digest", "no observations"]
    );
    assert_eq!(report.rows[1].decision.status, Status::Fail);
    assert_eq!(report.rows[2].basis, Basis::Unavailable);
    assert_eq!(
        report.rows[2].expected_sha256,
        Some(subject().digest.sha256)
    );
    assert_eq!(report.rows[3].name, "unresolved");
    assert_eq!(report.rows[3].basis, Basis::Unavailable);
    assert_eq!(report.rows[3].receipt_sha256, Some(digest));
    assert_eq!(report.rows[3].required_key, Some(key));
    assert!(report.rows[3].facts.is_none());
}

#[test]
fn named_fields_are_required_at_every_level() {
    let clause = Clause::parse(YAML.as_bytes()).unwrap();
    let payload = statement(r#"{"passed":1,"failed":0,"skipped":0}"#);
    let mut st: Value = serde_json::from_slice(&payload).unwrap();
    st["subject"][0]["annotations"] = json!({});
    let subject_json = &st["subject"][0];
    let (private, key) = signatures::keygen().unwrap();
    for (path, invalid) in [
        (
            "",
            json!([
                st["_type"],
                st["subject"],
                st["predicateType"],
                st["predicate"]
            ]),
        ),
        (
            "/subject/0",
            json!([subject_json["name"], subject_json["digest"]]),
        ),
        ("/subject/0/digest", json!([subject().digest.sha256])),
        ("/subject", json!([])),
        ("/subject", json!([subject_json, subject_json])),
        ("/subject/0/annotations", json!({"scope":null})),
        ("/subject/0/annotations", json!({"challenge":null})),
        ("/subject/0/annotations", json!({"challenge":" "})),
        ("/subject/0/annotations", json!([])),
        ("/predicateType", json!("relative")),
        ("/predicate", json!({"failed":1, " ":true})),
    ] {
        let mut changed = st.clone();
        *changed.pointer_mut(path).unwrap() = invalid;
        let (bytes, _) =
            signatures::sign(&private, &serde_json::to_vec(&changed).unwrap()).unwrap();
        let report = verify(&clause, &subject(), Trust::Ed25519(&key), &bytes);
        assert_eq!(report.status, Status::Unknown, "{changed}");
        assert_eq!(report.rows[0].basis, Basis::InvalidStatement);
        assert!(report.rows[0].facts.is_none());
    }
}

#[test]
fn only_one_signature_from_the_selected_producer_is_accepted() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let clause = Clause::parse(YAML.as_bytes()).unwrap();
    let payload = statement(r#"{"passed":1,"failed":0,"skipped":0}"#);
    let (private, key) = signatures::keygen().unwrap();
    let (_, other) = signatures::keygen().unwrap();
    let (receipt, _) = signatures::sign(&private, &payload).unwrap();
    let envelope: Value = serde_json::from_slice(&receipt).unwrap();
    let sig = &envelope["signatures"][0];
    assert_eq!(signatures::open(&key, &receipt).unwrap(), payload);
    let rejected = |pinned: &str, bytes: &[u8]| {
        let report = verify(&clause, &subject(), Trust::Ed25519(pinned), bytes);
        let row = &report.rows[0];
        assert_eq!(report.status, Status::Unknown);
        assert_eq!(row.basis, Basis::InvalidSignature);
        assert_eq!(row.required_key.as_deref(), Some(pinned));
        assert_eq!(row.receipt_sha256, Some(sha256(bytes)));
        assert!(row.facts.is_none());
    };
    rejected(&other, &receipt);
    rejected(&key, &payload);
    if key != key.to_ascii_uppercase() {
        rejected(&key.to_ascii_uppercase(), &receipt);
    }
    for (path, invalid) in [
        (
            "",
            json!([
                envelope["payloadType"],
                envelope["payload"],
                envelope["signatures"]
            ]),
        ),
        ("/signatures", json!([])),
        ("/signatures", json!([sig, sig])),
        ("/signatures/0", json!([sig["sig"]])),
        ("/signatures/0", json!({"sig":sig["sig"],"key":other})),
        ("/payloadType", json!("application/json")),
        ("/payload", json!("invalid base64")),
        (
            "/payload",
            json!(STANDARD.encode([payload.as_slice(), b" "].concat())),
        ),
        ("/signatures/0/sig", json!("AA==")),
    ] {
        let mut changed = envelope.clone();
        *changed.pointer_mut(path).unwrap() = invalid;
        rejected(&key, &serde_json::to_vec(&changed).unwrap());
    }
}

#[test]
fn invalid_adapter_output_cannot_be_bound_to_a_subject() {
    let contract = "https://example.org/evidence/test-counts/v1";
    for invalid in [
        format!(r#"["{contract}", {{"passed":1}}]"#),
        format!(r#"{{"predicateType":"{contract}","predicate":{{"failed":1,"failed":0}}}}"#),
        format!(r#"{{"predicateType":"{contract}","predicate":{{}},"status":"pass"}}"#),
        format!(
            r#"{{"predicateType":"{contract}","predicate":{{"failed":18446744073709551616}}}}"#
        ),
    ] {
        assert!(Measurement::parse(invalid.as_bytes()).is_err(), "{invalid}");
    }
    let measurement = |id: &str, facts: &str| Measurement {
        predicate_type: id.into(),
        predicate: serde_json::from_str(facts).unwrap(),
    };
    assert!(measurement("relative", "{}").bind(subject()).is_err());
    assert!(measurement(contract, r#"{" ":1}"#).bind(subject()).is_err());
    let mut invalid = subject();
    invalid.annotations.scope = Some(" ".into());
    assert!(measurement(contract, "{}").bind(invalid).is_err());
}

#[test]
fn signed_failures_count_only_for_matching_requests() {
    let clause = Clause::parse(YAML.as_bytes()).unwrap();
    let (private, key) = signatures::keygen().unwrap();
    let (receipt, _) = signatures::sign(&private, &statement(r#"{"failed":1}"#)).unwrap();
    let target = |digest: String, scope: Option<&str>, challenge: Option<&str>| Target::Signed {
        sha256: Ok(digest),
        context: Context {
            profile_sha256: None,
            scope: scope.map(String::from),
            challenge: challenge.map(String::from),
        },
        key: key.clone(),
        receipt: Ok(receipt.clone()),
    };
    let digest = subject().digest.sha256;
    for (name, request, basis) in [
        (
            "other",
            target(digest.clone(), None, None),
            Basis::SubjectMismatch,
        ),
        (
            "billing",
            target(sha256(b"revision"), None, None),
            Basis::SubjectMismatch,
        ),
        (
            "billing",
            target(digest.clone(), Some("suite"), None),
            Basis::ScopeMismatch,
        ),
        (
            "billing",
            target(digest, None, Some("fresh")),
            Basis::ChallengeMismatch,
        ),
    ] {
        let report = Report::assess(&clause, [(name.into(), request)].into()).unwrap();
        assert_eq!(report.status, Status::Unknown);
        assert_eq!(report.rows[0].basis, basis);
        assert!(report.rows[0].facts.is_none());
    }
}

#[test]
fn a_request_can_have_distinct_authenticated_observations() {
    let clause = Clause::parse(YAML.as_bytes()).unwrap();
    let (private, key) = signatures::keygen().unwrap();
    let mut request = subject();
    request.annotations.challenge = Some("same-request".into());

    let observe = |failed: u64, expected| {
        let measurement = Measurement {
            predicate_type: "https://example.org/evidence/test-counts/v1".into(),
            predicate: serde_json::from_value(json!({"passed": 1, "failed": failed, "skipped": 0}))
                .unwrap(),
        };
        let payload = serde_json::to_vec(&measurement.bind(request.clone()).unwrap()).unwrap();
        let (receipt, _) = signatures::sign(&private, &payload).unwrap();
        let report = verify(&clause, &request, Trust::Ed25519(&key), &receipt);
        assert_eq!(report.status, expected);
        let recorded = serde_json::to_value(report).unwrap();
        assert_eq!(recorded["clause"]["sha256"], sha256(YAML.as_bytes()));
        assert_eq!(recorded["rows"][0]["receipt_sha256"], sha256(&receipt));
        recorded["rows"][0]["receipt_sha256"].clone()
    };
    let first = observe(0, Status::Pass);
    let second = observe(1, Status::Fail);
    assert_ne!(first, second);
}

#[test]
fn consumer_policy_is_outside_the_portable_clause() {
    Clause::parse(YAML.as_bytes()).unwrap();
    for key in [
        "phase",
        "kind",
        "scorecard",
        "connector",
        "schedule",
        "runner",
        "rubric",
        "budget",
    ] {
        let input = format!("{YAML}\n{key}: local\n");
        assert!(
            Clause::parse(input.as_bytes()).is_err(),
            "{key} leaked into the format"
        );
    }
}
