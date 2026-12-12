//! Exercise our adopted clauses without a sibling checkout or an external runner.
use seikika_core::{Clause, Digest, Measurement, Status, Subject, Trust, sha256, verify};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

const POLICY: &[u8] = include_bytes!("../standards/behavior.yaml");
const APPROVED: &str = include_str!("../standards/behavior.sha256");
const VECTORS: &[u8] = include_bytes!("../standards/vectors.json");
const EXAMPLES: &str = "https://example.org/evidence/clause-examples/v1";

fn decide(clause: &Clause, subject: &Subject, contract: &str, facts: &Value) -> Status {
    let observation = Measurement {
        predicate_type: contract.into(),
        predicate: serde_json::from_value(facts.clone()).unwrap(),
    }
    .bind(subject.clone())
    .unwrap();
    let bytes = serde_json::to_vec(&observation).unwrap();
    verify(clause, subject, Trust::Local, &bytes).status
}

// Exercise each comparison through the public verifier. A missing value elsewhere
// disqualifies a failure from demonstrating one requirement in isolation.
fn measure(bytes: &[u8], subject: &Subject, cases: &[(String, Value, String)]) -> Value {
    let clause = Clause::parse(bytes).unwrap();
    let source: Value = serde_norway::from_slice(bytes).unwrap();
    let mut isolated = Vec::new();
    for (name, rule) in source["require"].as_object().unwrap() {
        let mut single = source.clone();
        single["require"] = json!({(name): rule});
        isolated.push((
            name,
            Clause::parse(&serde_json::to_vec(&single).unwrap()).unwrap(),
        ));
    }
    let mut untested: BTreeSet<_> = isolated.iter().map(|(name, _)| *name).collect();
    let (mut passes, mut unknowns, mut disagreements) = (0, 0, 0);
    for (_, facts, expected) in cases.iter().filter(|(name, _, _)| name == &subject.name) {
        let outcome = decide(&clause, subject, clause.evidence(), facts);
        if json!(outcome) != expected.as_str() {
            disagreements += 1;
            continue;
        }
        match outcome {
            Status::Pass => passes += 1,
            Status::Unknown => unknowns += 1,
            Status::Fail => {
                let mut failures = vec![];
                for (name, single) in &isolated {
                    match decide(single, subject, clause.evidence(), facts) {
                        Status::Pass => (),
                        Status::Fail => failures.push(*name),
                        _ => {
                            failures.clear();
                            break;
                        }
                    }
                }
                if let [name] = failures.as_slice() {
                    untested.remove(name);
                }
            }
            Status::NotApplicable => panic!("a clause cannot exempt itself"),
        }
    }
    json!({"passes":passes,"unknowns":unknowns,"untested":untested.len(),"disagreements":disagreements})
}

#[test]
fn adopted_clauses_including_the_governing_clause_meet_the_reviewed_standard() {
    assert_eq!(
        sha256(POLICY),
        APPROVED.trim(),
        "review the policy edition before changing the pin"
    );
    let policy = Clause::parse(POLICY).unwrap();
    let cases: Vec<(String, Value, String)> = serde_json::from_slice(VECTORS).unwrap();
    let mut roster = BTreeMap::new();
    for line in include_str!("../standards/inventory.tsv").lines().skip(1) {
        let fields: Vec<_> = line.split('\t').collect();
        assert_eq!(fields.len(), 3);
        assert!(matches!(fields[1], "gate" | "report" | "review"));
        assert!(
            roster.insert(fields[0].to_string(), fields[2]).is_none(),
            "duplicate clause"
        );
    }
    assert!(roster.contains_key("behavior") && roster.contains_key("tests"));
    let expected: BTreeSet<_> = roster.keys().cloned().collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("standards");
    let actual: BTreeSet<_> = walkdir::WalkDir::new(&root)
        .into_iter()
        .map(Result::unwrap)
        .filter(|e| {
            matches!(
                e.path().extension().and_then(|s| s.to_str()),
                Some("yaml" | "yml")
            )
        })
        .map(|e| e.path().strip_prefix(&root).unwrap().to_path_buf())
        .collect();
    assert_eq!(
        actual,
        expected
            .iter()
            .map(|n| format!("{n}.yaml").into())
            .collect()
    );
    assert_eq!(expected, cases.iter().map(|c| c.0.clone()).collect());
    let mut ids = BTreeSet::new();
    let mut results = BTreeMap::new();
    for name in expected {
        let bytes = fs::read(root.join(format!("{name}.yaml"))).unwrap();
        let parsed = Clause::parse(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(ids.insert(parsed.id().to_owned()), "duplicate id {name}");
        assert_eq!(
            parsed.evidence(),
            roster[&name],
            "contract mismatch: {name}"
        );
        let subject = Subject {
            name,
            digest: Digest {
                sha256: sha256(&bytes),
            },
            annotations: Default::default(),
        };
        let facts = measure(&bytes, &subject, &cases);
        let source: Value = serde_norway::from_slice(&bytes).unwrap();
        let status = decide(&policy, &subject, EXAMPLES, &facts);
        results.insert(
            subject.name.clone(),
            json!({
                "facts": facts, "status":status, "subject": subject, "why":source["why"], "fix":source["fix"]
            }),
        );
        assert_eq!(status, Status::Pass, "{}: {facts}", subject.name);
    }
    println!("governance={}", json!(results));
}

#[test]
fn dropping_or_combining_counterexamples_leaves_a_requirement_untested() {
    let policy = Clause::parse(POLICY).unwrap();
    let subject = Subject {
        name: "behavior".into(),
        digest: Digest {
            sha256: sha256(POLICY),
        },
        annotations: Default::default(),
    };
    let mut cases: Vec<(String, Value, String)> = serde_json::from_slice(VECTORS).unwrap();
    cases.retain(|(name, facts, status)| {
        !(name == "behavior" && status == "fail" && facts["unknowns"] == 0)
    });
    // A failure on two fields cannot replace the omitted isolated case.
    cases.push((
        subject.name.clone(),
        json!({"passes":0,"unknowns":0,"untested":0,"disagreements":0}),
        "fail".into(),
    ));
    let facts = measure(POLICY, &subject, &cases);
    assert_eq!(facts["untested"], 1);
    assert_eq!(facts["disagreements"], 0);
    assert_eq!(decide(&policy, &subject, EXAMPLES, &facts), Status::Fail);
}
