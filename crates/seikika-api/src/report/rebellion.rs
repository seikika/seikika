//! Local decisions for the current evaluation. Imported declarations never enter the gate.
use seikika_derive::Derived;
use seikika_model::{
    Manifest,
    rebellion::{self, Binding, Case, Gate, Policy, Review, Stance},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

/// UTC seconds used for publication freshness and hold expiry.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Decisions read from the local portal's trusted charter and decision ledger.
#[derive(Default)]
pub struct LocalDecisions {
    policy: Option<Policy>,
    cases: Vec<Case>,
    as_of: u64,
}

impl LocalDecisions {
    /// Load the local source of authority. A malformed charter or ledger fails the gate closed.
    pub fn load(root: &Path, as_of: u64) -> Result<Self, String> {
        if !root
            .join(rebellion::POLICY_FILE)
            .try_exists()
            .map_err(|e| e.to_string())?
        {
            return Ok(Self::default());
        }
        let policy = rebellion::policy(root).map_err(|e| e.to_string())?;
        let cases = rebellion::list(root, as_of).map_err(|e| e.to_string())?;
        Ok(Self {
            policy: Some(policy),
            cases,
            as_of,
        })
    }

    /// Exact locally authorized gate decisions, keyed by scorecard, entity, and rule.
    /// Every local binding on that target must agree before a hold can take effect.
    pub fn holds(&self, m: &Manifest) -> BTreeMap<(String, String, String), Vec<String>> {
        self.policy
            .as_ref()
            .map(|policy| effective_holds(m, policy, &self.cases))
            .unwrap_or_default()
    }

    /// Opt-in public observations. Narrative, evidence, principal identities, and delegations
    /// stay in the local record. Live report visibility further restricts published scopes.
    pub fn publication(
        &self,
        d: &Derived,
        m: &Manifest,
        visible: impl Fn(&str, &str) -> bool,
    ) -> Option<Value> {
        self.publication_for(d, m, |assignment, _| {
            visible(&assignment.binding.scope, &assignment.binding.scorecard)
        })
    }

    /// Project each current and historical binding through the current viewer's decision access.
    pub(super) fn publication_for(
        &self,
        d: &Derived,
        m: &Manifest,
        visible: impl Fn(&rebellion::Assignment, &Binding) -> bool,
    ) -> Option<Value> {
        let p = self.policy.as_ref()?;
        let holds = self.holds(m);
        let mut assignments = Vec::new();
        let mut history: BTreeMap<_, Vec<&Case>> = BTreeMap::new();
        for assignment in &p.assignments {
            let b = &assignment.binding;
            if !assignment.publish || !visible(assignment, b) {
                continue;
            }
            let held = holds.get(&(b.scorecard.clone(), b.scope.clone(), b.rule.clone()));
            let mut current = Vec::new();
            for case in self
                .cases
                .iter()
                .filter(|c| c.adopter == p.adopter && c.assignment.id == b.id)
            {
                if case.assignment == *b {
                    current.push(public_case(
                        case,
                        held.is_some_and(|ids| ids.contains(&case.case_id)),
                    ));
                } else if b.same_assignment(&case.assignment)
                    && visible(assignment, &case.assignment)
                {
                    history
                        .entry((
                            &b.id,
                            &case.assignment.revision,
                            &case.assignment.rule_digest,
                            case.assignment.subject_revision(),
                        ))
                        .or_default()
                        .push(case);
                }
            }
            let observed = observed_rule(d, m, b);
            assignments.push(public_binding(b, current, observed));
        }
        if assignments.is_empty() {
            return None;
        }
        let historical: Vec<_> = history
            .into_values()
            .map(|cases| {
                public_binding(
                    &cases[0].assignment,
                    cases.iter().map(|c| public_case(c, false)).collect(),
                    None,
                )
            })
            .collect();
        Some(json!({
            "format":"seikika-rebellion/v1",
            "adopter":p.adopter,
            "asOf":self.as_of,
            "assignments":assignments,
            "historicalAssignments":historical
        }))
    }
}

/// Resolve gate holds against the installed manifest and every assignment on the same target.
pub(crate) fn effective_holds(
    m: &Manifest,
    policy: &Policy,
    cases: &[Case],
) -> BTreeMap<(String, String, String), Vec<String>> {
    let mut target_cases: BTreeMap<_, Vec<Option<&Case>>> = BTreeMap::new();
    for assignment in &policy.assignments {
        let b = &assignment.binding;
        let case = if pin_matches(m, b) {
            cases
                .iter()
                .find(|c| c.assignment == *b && c.gate == Gate::Held)
        } else {
            None
        };
        target_cases
            .entry((b.scorecard.clone(), b.scope.clone(), b.rule.clone()))
            .or_default()
            .push(case);
    }
    target_cases
        .into_iter()
        .filter_map(|(key, cases)| {
            let ids: Option<Vec<_>> = cases.iter().map(|c| c.map(|c| c.case_id.clone())).collect();
            ids.map(|ids| (key, ids))
        })
        .collect()
}

fn pin_matches(manifest: &Manifest, binding: &Binding) -> bool {
    let Some(pin) = &binding.rule_digest else {
        return false;
    };
    let Some(card) = manifest
        .scorecards
        .iter()
        .find(|sc| sc.name == binding.scorecard)
    else {
        return false;
    };
    card.rules
        .iter()
        .find(|r| r.name == binding.rule)
        .is_some_and(|rule| *pin == rebellion::rule_digest(card, rule))
}

fn observed_rule<'a>(d: &'a Derived, m: &Manifest, b: &Binding) -> Option<&'a String> {
    // A successor evaluated under the same rule name provides no evidence about the pinned revision.
    if b.rule_digest.is_some() && !pin_matches(m, b) {
        return None;
    }
    d.scores
        .get(&b.scorecard)?
        .get(&b.scope)?
        .rules
        .as_ref()?
        .get(&b.rule)
}

/// Every public field in the case projection participates in reconciling two copies
/// of the same head. The private rationale, actor, and evidence never enter this type.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PublicCase {
    pub case_id: String,
    pub head: String,
    pub stance: Stance,
    pub gate: Gate,
    pub review: Review,
    pub updated_at: u64,
    pub hold_until: Option<u64>,
    pub opened_at: Option<u64>,
    pub acknowledged_at: Option<u64>,
    pub decided_at: Option<u64>,
    pub first_decided_at: Option<u64>,
    pub pending_since: Option<u64>,
    pub ever_rejected: Option<bool>,
}

fn public_case(case: &Case, held: bool) -> PublicCase {
    PublicCase {
        case_id: case.case_id.clone(),
        head: case.head.clone(),
        stance: case.stance,
        gate: if case.assignment.meta_standard.is_some() {
            Gate::NotApplicable
        } else if held {
            Gate::Held
        } else {
            Gate::Enforcing
        },
        review: case.review,
        updated_at: case.updated_at,
        hold_until: case.hold_until,
        opened_at: Some(case.created_at),
        acknowledged_at: case.acknowledged_at,
        decided_at: case.decided_at,
        first_decided_at: case.first_decided_at,
        pending_since: case.pending_since,
        ever_rejected: Some(case.ever_rejected),
    }
}

/// The exact source binding is shared by evaluation, publication and reconciliation.
/// Observed outcomes remain independent of the adopter's declaration.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PublicAssignment {
    #[serde(flatten)]
    pub binding: Binding,
    pub cases: Vec<PublicCase>,
    pub observed: Option<String>,
}

fn public_binding(
    binding: &Binding,
    cases: Vec<PublicCase>,
    observed: Option<&String>,
) -> PublicAssignment {
    PublicAssignment {
        binding: binding.clone(),
        cases,
        observed: observed.cloned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn successors_do_not_supply_observations_for_a_pinned_predecessor() {
        let mut manifest: Manifest = serde_json::from_value(json!({
            "apiVersion":"seikika.com/v1alpha1",
            "portal":{"name":"team","owner":"group:team","seikika":"0.2"},
            "kinds":[],
            "scorecards":[{"name":"quality","kind":"Thing","owner":"group:team","levels":["bronze"],
                "rules":[{"name":"tested","level":"bronze","check":"true"}]}]
        }))
        .unwrap();
        let card = &manifest.scorecards[0];
        let binding:Binding = serde_json::from_value(json!({
            "id":"assignment","issuer":"team","standard":"tests","revision":"v1","scope":"thing:a",
            "scorecard":"quality","rule":"tested","ruleDigest":rebellion::rule_digest(card,&card.rules[0])
        })).unwrap();
        let score = seikika_derive::Score {
            scope_unknown: false,
            failed: Default::default(),
            level: "bronze".into(),
            rules: Some(BTreeMap::from([("tested".into(), "pass".into())])),
            evidence: Default::default(),
            measures: Default::default(),
            values: Default::default(),
        };
        let mut derived = Derived::default();
        derived.scores.insert(
            "quality".into(),
            BTreeMap::from([("thing:a".into(), score)]),
        );
        assert_eq!(
            observed_rule(&derived, &manifest, &binding).map(String::as_str),
            Some("pass")
        );
        manifest.scorecards[0].rules[0].check = "false".into();
        assert!(observed_rule(&derived, &manifest, &binding).is_none());
    }
}
