use super::*;
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static ID: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "seikika-rebellion-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let fixture = Self(dir);
        fixture.charter("a1", true);
        fixture
    }
    fn charter(&self, rev: &str, gate: bool) {
        let auth = if gate { vec!["gate"] } else { vec![] };
        let charter = json!({"adopter":"team","assignments":[{"id":"policy","issuer":"org","standard":"checks",
            "revision":rev,"scope":"repo:one","scorecard":"quality","rule":"style","ruleDigest":format!("sha256:{}","a".repeat(64)),
            "filers":["filer"],"delegates":["delegate"],"gateOwners":auth,"stewards":["steward","second-steward"],
            "appealOwners":["steward","arbiter","delegate"],"acknowledgeWithinSeconds":30,"decideWithinSeconds":60}]});
        fs::write(
            self.0.join(POLICY_FILE),
            serde_json::to_vec(&charter).unwrap(),
        )
        .unwrap();
    }

    fn write(
        &self,
        who: &str,
        action: Action,
        id: &str,
        previous: Option<&str>,
        ts: u64,
    ) -> Result<Case, Error> {
        apply(&self.0, who, &cmd(action, id, previous), ts)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cmd(action: Action, id: &str, previous: Option<&str>) -> Command {
    Command {
        assignment: "policy".into(),
        revision: "a1".into(),
        case_id: "C1".into(),
        subject_revision: None,
        event_id: id.into(),
        previous: previous.map(str::to_string),
        action,
        reason: "our observation contains confidential customer X".into(),
        category: None,
        evidence: Some("private-link".into()),
        until: if action == Action::Hold {
            Some(100)
        } else {
            None
        },
    }
}

#[test]
fn dissent_right_and_gate_right_are_independent_and_evidence_is_private() {
    let f = Fixture::new();
    assert_eq!(list(&f.0, 0).unwrap(), vec![]);
    fs::write(f.0.join("seikika.yaml"), "%%%invalid").unwrap();
    assert!(matches!(
        f.write("filer", Action::Reject, "one", None, 1),
        Err(Error::Forbidden(_))
    ));
    let opened = f.write("filer", Action::Challenge, "one", None, 1).unwrap();
    assert_eq!(opened.stance, Stance::Challenged);
    assert!(!opened.ever_rejected);
    assert_eq!(opened.acknowledge_by, Some(31));
    let rejected = f
        .write("delegate", Action::Reject, "two", Some("one"), 2)
        .unwrap();
    assert_eq!(rejected.gate, Gate::Enforcing);
    assert!(rejected.ever_rejected);
    assert!(matches!(
        f.write("delegate", Action::Hold, "three", Some("two"), 3),
        Err(Error::Forbidden(_))
    ));
    let held = f
        .write("gate", Action::Hold, "three", Some("two"), 3)
        .unwrap();
    assert_eq!(held.gate, Gate::Held);
    assert_eq!(list(&f.0, 100).unwrap()[0].gate, Gate::Enforcing);
    assert_eq!(list(&f.0, 100).unwrap()[0].stance, Stance::Rejected);
    let projection = serde_json::to_string(&held).unwrap();
    for private in ["customer X", "private-link", "delegate"] {
        assert!(!projection.contains(private));
    }
    assert_eq!(history_for(&f.0, "filer", "C1").unwrap().len(), 1);
    assert_eq!(history_for(&f.0, "steward", "C1").unwrap().len(), 3);
    assert!(matches!(
        history_for(&f.0, "outsider", "C1"),
        Err(Error::Forbidden(_))
    ));
    f.charter("a1", false);
    assert_eq!(list(&f.0, 4).unwrap()[0].gate, Gate::Enforcing);
}

#[test]
fn independent_appeal_retain_history_and_verify_fixed_revision() {
    let f = Fixture::new();
    f.write("delegate", Action::Reject, "1", None, 1).unwrap();
    f.write("steward", Action::Acknowledge, "2", Some("1"), 2)
        .unwrap();
    f.write("steward", Action::Uphold, "3", Some("2"), 3)
        .unwrap();
    let appealed = f
        .write("delegate", Action::Appeal, "4", Some("3"), 4)
        .unwrap();
    assert_eq!(appealed.first_decided_at, Some(3));
    assert_eq!(appealed.pending_since, Some(4));
    for actor in ["steward", "delegate"] {
        assert!(matches!(
            f.write(actor, Action::Affirm, "5", Some("4"), 5),
            Err(Error::Forbidden(_))
        ));
    }
    let remanded = f
        .write("arbiter", Action::Remand, "5", Some("4"), 5)
        .unwrap();
    assert_eq!(remanded.first_decided_at, Some(3));
    assert_eq!(remanded.decided_at, None);
    assert_eq!(remanded.pending_since, Some(5));
    f.write("steward", Action::Correct, "6", Some("5"), 6)
        .unwrap();
    f.write("gate", Action::Hold, "7", Some("6"), 7).unwrap();
    f.charter("a2", true);
    assert_eq!(list(&f.0, 8).unwrap()[0].gate, Gate::Enforcing);
    assert!(matches!(
        f.write("gate", Action::Hold, "8", Some("7"), 8),
        Err(Error::Conflict(_))
    ));
    let verified = f
        .write("delegate", Action::Verify, "8", Some("7"), 8)
        .unwrap();
    assert!(verified.ever_rejected);
    assert_eq!(verified.stance, Stance::Verified);
    assert_eq!(verified.acknowledged_at, Some(2));
    assert_eq!(verified.decided_at, Some(6));
    assert_eq!(verified.first_decided_at, Some(3));
    assert_eq!(verified.pending_since, None);
    assert_eq!(verified.assignment.revision, "a1");
}

#[test]
fn appeal_excludes_declarants_and_previous_source_decision_makers() {
    use Action::*;
    let f = Fixture::new();
    f.write("filer", Challenge, "1", None, 1).unwrap();
    f.write("delegate", Reject, "2", Some("1"), 2).unwrap();
    f.write("steward", Uphold, "3", Some("2"), 3).unwrap();
    f.write("filer", Appeal, "4", Some("3"), 4).unwrap();
    assert!(matches!(
        f.write("delegate", Affirm, "5", Some("4"), 5),
        Err(Error::Forbidden(_))
    ));
    f.write("arbiter", Remand, "5", Some("4"), 5).unwrap();
    f.write("second-steward", Narrow, "6", Some("5"), 6)
        .unwrap();
    f.write("delegate", Appeal, "7", Some("6"), 7).unwrap();
    assert!(matches!(
        f.write("steward", Remand, "8", Some("7"), 8),
        Err(Error::Forbidden(_))
    ));
    f.write("arbiter", Affirm, "8", Some("7"), 8).unwrap();
}

#[test]
fn retries_are_idempotent_and_racing_appends_preserve_one_winner() {
    let f = Fixture::new();
    f.write("delegate", Action::Reject, "one", None, 1).unwrap();
    let outcomes = std::thread::scope(|scope| {
        let a = scope.spawn(|| f.write("steward", Action::Acknowledge, "two-a", Some("one"), 2));
        let b = scope.spawn(|| f.write("steward", Action::Acknowledge, "two-b", Some("one"), 2));
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes
            .iter()
            .filter(|r| matches!(r, Err(Error::Conflict(_))))
            .count(),
        1
    );
    let replay = f.write("delegate", Action::Reject, "one", None, 3).unwrap();
    assert_ne!(replay.head, "one");
    let mut different = cmd(Action::Reject, "one", None);
    different.reason = "a different position".into();
    assert!(matches!(
        apply(&f.0, "delegate", &different, 3),
        Err(Error::Conflict(_))
    ));
    assert_eq!(history_for(&f.0, "steward", "C1").unwrap().len(), 2);
}

#[test]
fn storage_fails_closed_on_corrupted_lineage_and_duplicate_bindings() {
    let f = Fixture::new();
    f.write("delegate", Action::Reject, "one", None, 1).unwrap();
    let journal = fs::read_dir(f.0.join("rebellion-cases"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "json"))
        .unwrap();
    let mut data: serde_json::Value = serde_json::from_slice(&fs::read(&journal).unwrap()).unwrap();
    data["events"][0]["command"]["previous"] = json!("invented");
    fs::write(journal, serde_json::to_vec(&data).unwrap()).unwrap();
    assert!(matches!(list(&f.0, 1), Err(Error::Conflict(_))));
    let mut p = policy(&f.0).unwrap();
    p.assignments.push(p.assignments[0].clone());
    fs::write(f.0.join(POLICY_FILE), serde_json::to_vec(&p).unwrap()).unwrap();
    assert!(matches!(policy(&f.0), Err(Error::Invalid(_))));
}

#[test]
fn missed_acknowledgment_can_be_escalated_without_a_fictional_decision() {
    let f = Fixture::new();
    f.write("delegate", Action::Reject, "1", None, 1).unwrap();
    assert!(matches!(
        f.write("delegate", Action::Appeal, "2", Some("1"), 30),
        Err(Error::Conflict(_))
    ));
    let appealed = f
        .write("delegate", Action::Appeal, "2", Some("1"), 31)
        .unwrap();
    assert_eq!(appealed.review, Review::Appealed);
    assert_eq!(appealed.decided_at, None);
    assert!(matches!(
        f.write("arbiter", Action::Affirm, "3", Some("2"), 32),
        Err(Error::Conflict(_))
    ));
    f.write("arbiter", Action::Remand, "3", Some("2"), 33)
        .unwrap();
    f.write("steward", Action::Uphold, "4", Some("3"), 34)
        .unwrap();
    assert!(matches!(
        f.write("delegate", Action::Verify, "5", Some("4"), 35),
        Err(Error::Conflict(_))
    ));
}

#[test]
fn a_served_access_check_cannot_be_reused_after_rebinding() {
    let f = Fixture::new();
    let original = policy(&f.0).unwrap();
    let binding = &original.assignments[0].binding;
    let mut changed = original.clone();
    changed.assignments[0].binding.scope = "repo:different".into();
    fs::write(f.0.join(POLICY_FILE), serde_json::to_vec(&changed).unwrap()).unwrap();
    assert!(matches!(
        apply_bound(
            &f.0,
            "delegate",
            &cmd(Action::Reject, "one", None),
            1,
            &original.adopter,
            binding
        ),
        Err(Error::Conflict(_))
    ));
    assert!(list(&f.0, 1).unwrap().is_empty());
}
