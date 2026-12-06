//! Versioned standard dissent. An assignment's charter grants authority at the portal
//! that owns the gate. Cases record the intent and evidence independently of evaluation.
mod meta;
pub use meta::{MetaStandard, StewardRole};
mod storage;

use crate::manifest::{Rule, Scorecard};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
pub use storage::{POLICY_FILE, apply, apply_bound, get, history_for, list, policy};

/// A request, authorization, lineage, lookup, or local storage failure.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid rebellion data: {0}")]
    Invalid(String),
    #[error("rebellion permission denied: {0}")]
    Forbidden(String),
    #[error("rebellion conflict: {0}")]
    Conflict(String),
    #[error("rebellion record not found: {0}")]
    NotFound(String),
    #[error("rebellion storage: {0}")]
    Io(#[from] std::io::Error),
}

fn digest_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Content pin of the resolved scorecard (including applicability) and selected rule.
/// The conservative pin invalidates a hold on any change to its scorecard.
pub fn rule_digest(scorecard: &Scorecard, rule: &Rule) -> String {
    let serialized = serde_json::to_vec(&(scorecard, rule)).expect("serializable scorecard");
    format!("sha256:{}", digest_hex(&serialized))
}

/// Source-qualified assignment at an immutable revision and exact entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Binding {
    pub id: String,
    pub issuer: String,
    pub standard: String,
    pub revision: String,
    pub scope: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scorecard: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rule: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta_standard: Option<MetaStandard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_digest: Option<String>,
}

impl Binding {
    /// Compare the stable assignment identity across revisions and rule digests.
    pub fn same_assignment(&self, other: &Self) -> bool {
        self.id == other.id
            && self.issuer == other.issuer
            && self.standard == other.standard
            && self.scope == other.scope
            && self.meta_standard.as_ref().map(|m| m.steward_role)
                == other.meta_standard.as_ref().map(|m| m.steward_role)
            && self.scorecard == other.scorecard
            && self.rule == other.rule
    }
}

/// Portal-owned delegation. Empty role lists reserve the corresponding operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    #[serde(flatten)]
    pub binding: Binding,
    #[serde(default)]
    pub filers: Vec<String>,
    #[serde(default)]
    pub delegates: Vec<String>,
    #[serde(default)]
    pub gate_owners: Vec<String>,
    #[serde(default)]
    pub stewards: Vec<String>,
    #[serde(default)]
    pub appeal_owners: Vec<String>,
    /// Routing details may identify private repositories. Only the binding is publishable.
    #[serde(default)]
    pub provenance: Vec<String>,
    /// Private issuer-selected contact point used only for a local handoff draft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hearing_route: Option<String>,
    #[serde(default)]
    pub publish: bool,
    #[serde(default)]
    pub acknowledge_within_seconds: Option<u64>,
    #[serde(default)]
    pub decide_within_seconds: Option<u64>,
}

impl Assignment {
    /// Check the charter delegation for a principal before validating the case transition.
    pub fn permits(&self, actor: &str, action: Action) -> bool {
        let contains = |principals: &[String]| principals.iter().any(|p| p == actor);
        match action {
            Action::Challenge => contains(&self.filers) || contains(&self.delegates),
            Action::Reject | Action::Withdraw | Action::Verify => contains(&self.delegates),
            Action::Hold | Action::Restore => {
                self.binding.meta_standard.is_none() && contains(&self.gate_owners)
            }
            Action::Acknowledge
            | Action::Uphold
            | Action::Correct
            | Action::Narrow
            | Action::Replace
            | Action::Retire => contains(&self.stewards),
            Action::Appeal => {
                contains(&self.filers) || contains(&self.delegates) || contains(&self.stewards)
            }
            Action::Affirm | Action::Remand => contains(&self.appeal_owners),
        }
    }
}

/// Trusted charter defining the adopter and its source-qualified assignments.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Policy {
    pub adopter: String,
    pub assignments: Vec<Assignment>,
}

impl Policy {
    /// Resolve the portal-local assignment identifier used in a decision request.
    pub fn assignment(&self, id: &str) -> Option<&Assignment> {
        self.assignments.iter().find(|a| a.binding.id == id)
    }

    fn validate(&self) -> Result<(), Error> {
        required("adopter", &self.adopter)?;
        let mut ids = std::collections::HashSet::new();
        for assignment in &self.assignments {
            let b = &assignment.binding;
            for (label, field) in [
                ("assignment", &b.id),
                ("issuer", &b.issuer),
                ("standard", &b.standard),
                ("revision", &b.revision),
                ("scope", &b.scope),
            ] {
                required(label, field)?;
            }
            b.validate_target()?;
            if b.meta_standard.is_some() {
                required(
                    "hearingRoute",
                    assignment.hearing_route.as_deref().unwrap_or_default(),
                )?;
            }
            if !ids.insert(&b.id) {
                return Err(Error::Invalid(format!("duplicate assignment {}", b.id)));
            }
            if let Some(pin) = &b.rule_digest
                && !pin.strip_prefix("sha256:").is_some_and(|hex| {
                    hex.len() == 64
                        && hex
                            .bytes()
                            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                })
            {
                return Err(Error::Invalid(format!("invalid ruleDigest for {}", b.id)));
            }
        }
        Ok(())
    }
}

/// Operation recorded by the originating portal on one attributed case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Challenge,
    Reject,
    Hold,
    Restore,
    Acknowledge,
    Uphold,
    Correct,
    Narrow,
    Replace,
    Retire,
    Appeal,
    Affirm,
    Remand,
    Withdraw,
    Verify,
}

impl Action {
    /// Operations in the order presented by capability discovery.
    pub const ALL: &'static [Action] = &[
        Self::Challenge,
        Self::Reject,
        Self::Hold,
        Self::Restore,
        Self::Acknowledge,
        Self::Uphold,
        Self::Correct,
        Self::Narrow,
        Self::Replace,
        Self::Retire,
        Self::Appeal,
        Self::Affirm,
        Self::Remand,
        Self::Withdraw,
        Self::Verify,
    ];
}

/// A client's write request. The receiving portal supplies the actor and time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Command {
    pub assignment: String,
    pub revision: String,
    pub case_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_revision: Option<String>,
    pub event_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<String>,
    pub action: Action,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<u64>,
}

fn required(label: &str, value: &str) -> Result<(), Error> {
    if value.trim().is_empty() || value.len() > 16_384 || value.contains('\0') {
        return Err(Error::Invalid(format!(
            "{label} must contain 1–16384 bytes of text"
        )));
    }
    Ok(())
}

impl Command {
    fn validate(&self) -> Result<(), Error> {
        for (label, value) in [
            ("caseId", &self.case_id),
            ("eventId", &self.event_id),
            ("assignment", &self.assignment),
            ("revision", &self.revision),
            ("reason", &self.reason),
        ] {
            required(label, value)?;
        }
        for (label, value) in [
            ("evidence", self.evidence.as_ref()),
            ("category", self.category.as_ref()),
        ] {
            if let Some(s) = value {
                required(label, s)?;
            }
        }
        if self.until.is_some() != (self.action == Action::Hold) {
            return Err(Error::Invalid(
                "only a hold requires until (Unix seconds)".into(),
            ));
        }
        Ok(())
    }
}

/// Full private event. Its reason, evidence and actor are disclosed only by scoped history.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Event {
    pub actor: String,
    pub recorded_at: u64,
    pub command: Command,
    /// Pins the authority snapshot, including roles and routing, used for this decision.
    pub policy_digest: String,
}

/// The affected adopter’s explicit position on the requirement revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stance {
    Challenged,
    Rejected,
    Withdrawn,
    Verified,
}

/// The local enforcement decision as of the evaluation time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Gate {
    NotApplicable,
    Enforcing,
    Held,
}

/// Progress and disposition of the source hearing and any appeal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Review {
    Open,
    Acknowledged,
    Upheld,
    Corrected,
    Narrowed,
    Replaced,
    Retired,
    Appealed,
    Affirmed,
    Remanded,
}

impl Review {
    fn decided(self) -> bool {
        matches!(
            self,
            Self::Upheld
                | Self::Corrected
                | Self::Narrowed
                | Self::Replaced
                | Self::Retired
                | Self::Affirmed
        )
    }
}

/// Redacted summary. The publication boundary also checks the assignment's publish flag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Case {
    pub case_id: String,
    pub adopter: String,
    pub assignment: Binding,
    pub head: String,
    pub stance: Stance,
    pub gate: Gate,
    pub review: Review,
    pub ever_rejected: bool,
    pub created_at: u64,
    pub updated_at: u64,
    pub hold_until: Option<u64>,
    pub acknowledged_at: Option<u64>,
    /// Latest operative source disposition. Remanding a case reopens this hearing.
    pub decided_at: Option<u64>,
    /// Timestamp of the first substantive source disposition across all hearings.
    pub first_decided_at: Option<u64>,
    /// Start of the current hearing or appeal queue. Later evidence and holds preserve it.
    pub pending_since: Option<u64>,
    pub acknowledge_by: Option<u64>,
    pub decide_by: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    adopter: String,
    assignment: Binding,
    acknowledge_by: Option<u64>,
    decide_by: Option<u64>,
    events: Vec<Event>,
}

/// Private facts needed to replay a hearing and enforce separation of decision rights.
#[derive(Default)]
struct Hearing<'a> {
    filer: &'a str,
    gate_owner: Option<&'a str>,
    decision_owner: Option<&'a str>,
    appellant: Option<&'a str>,
    has_remedy: bool,
}

impl Case {
    fn accepts(&self, action: Action, condition: bool) -> Result<(), Error> {
        if condition {
            Ok(())
        } else {
            Err(Error::Conflict(format!(
                "cannot {action:?} case from {:?}/{:?}",
                self.stance, self.review
            )))
        }
    }

    fn reviewable(&self) -> bool {
        matches!(
            self.review,
            Review::Open | Review::Acknowledged | Review::Remanded
        )
    }

    fn overdue(&self, now: u64) -> bool {
        let missed_ack =
            self.acknowledged_at.is_none() && self.acknowledge_by.is_some_and(|due| now >= due);
        self.reviewable() && (missed_ack || self.decide_by.is_some_and(|due| now >= due))
    }

    fn validate_lineage(
        &self,
        event: &Event,
        seen: &mut std::collections::HashSet<String>,
    ) -> Result<(), Error> {
        let cmd = &event.command;
        let previous = if self.head.is_empty() {
            None
        } else {
            Some(&self.head)
        };
        cmd.validate()?;
        if event.recorded_at < self.updated_at
            || cmd.previous.as_ref() != previous
            || !seen.insert(cmd.event_id.clone())
            || cmd.case_id != self.case_id
            || cmd.assignment != self.assignment.id
            || cmd.revision != self.assignment.revision
            || cmd.subject_revision.as_deref() != self.assignment.subject_revision()
        {
            return Err(Error::Conflict("broken rebellion event lineage".into()));
        }
        if previous.is_none() && !matches!(cmd.action, Action::Challenge | Action::Reject) {
            return Err(Error::Conflict(
                "first event must be challenge or reject".into(),
            ));
        }
        Ok(())
    }

    fn adopt(&mut self, action: Action, has_remedy: bool) -> Result<(), Error> {
        match action {
            Action::Challenge => self.accepts(action, self.head.is_empty())?,
            Action::Reject => {
                self.accepts(action, self.stance == Stance::Challenged)?;
                self.stance = Stance::Rejected;
                self.ever_rejected = true;
            }
            Action::Withdraw => {
                self.stance = Stance::Withdrawn;
                self.pending_since = None;
                self.hold_until = None;
            }
            Action::Verify => {
                self.accepts(action, self.review.decided() && has_remedy)?;
                self.stance = Stance::Verified;
                self.hold_until = None;
            }
            _ => unreachable!("not an adoption action"),
        }
        Ok(())
    }
}

impl<'a> Hearing<'a> {
    fn review(&mut self, case: &mut Case, event: &'a Event) -> Result<(), Error> {
        let action = event.command.action;
        case.accepts(action, case.reviewable())?;
        if action == Action::Acknowledge {
            case.accepts(action, case.review != Review::Acknowledged)?;
            case.review = Review::Acknowledged;
        } else {
            case.review = match action {
                Action::Uphold => Review::Upheld,
                Action::Correct => Review::Corrected,
                Action::Narrow => Review::Narrowed,
                Action::Replace => Review::Replaced,
                Action::Retire => Review::Retired,
                _ => unreachable!("not a source disposition"),
            };
            case.decided_at = Some(event.recorded_at);
            case.first_decided_at.get_or_insert(event.recorded_at);
            case.pending_since = None;
            self.decision_owner = Some(&event.actor);
            self.has_remedy = action != Action::Uphold;
        }
        case.acknowledged_at.get_or_insert(event.recorded_at);
        Ok(())
    }

    fn appeal(&mut self, case: &mut Case, event: &'a Event) -> Result<(), Error> {
        let action = event.command.action;
        if action == Action::Appeal {
            case.accepts(
                action,
                case.overdue(event.recorded_at)
                    || (case.review.decided() && case.review != Review::Affirmed),
            )?;
            case.review = Review::Appealed;
            case.pending_since = Some(event.recorded_at);
            self.appellant = Some(&event.actor);
            return Ok(());
        }
        case.accepts(
            action,
            case.review == Review::Appealed
                && (action == Action::Remand || case.decided_at.is_some()),
        )?;
        if [Some(self.filer), self.decision_owner, self.appellant]
            .contains(&Some(event.actor.as_str()))
        {
            return Err(Error::Forbidden(
                "appeals require an independent reviewer".into(),
            ));
        }
        if action == Action::Affirm {
            case.review = Review::Affirmed;
            case.pending_since = None;
        } else {
            case.review = Review::Remanded;
            case.pending_since = Some(event.recorded_at);
            case.decided_at = None;
        }
        Ok(())
    }

    fn gate(&mut self, case: &mut Case, event: &'a Event) -> Result<(), Error> {
        let cmd = &event.command;
        if cmd.action == Action::Hold {
            case.accepts(
                cmd.action,
                case.stance == Stance::Rejected
                    && case.assignment.rule_digest.is_some()
                    && cmd.until.is_some_and(|expiry| expiry > event.recorded_at),
            )?;
            case.hold_until = cmd.until;
            self.gate_owner = Some(&event.actor);
        } else {
            case.accepts(cmd.action, case.hold_until.is_some())?;
            case.hold_until = None;
        }
        Ok(())
    }

    fn transition(&mut self, case: &mut Case, event: &'a Event) -> Result<(), Error> {
        use Action::*;
        let action = event.command.action;
        case.accepts(
            action,
            !matches!(case.stance, Stance::Withdrawn | Stance::Verified),
        )?;
        match action {
            Challenge | Reject | Withdraw | Verify => case.adopt(action, self.has_remedy)?,
            Hold | Restore => self.gate(case, event)?,
            Acknowledge | Uphold | Correct | Narrow | Replace | Retire => {
                self.review(case, event)?
            }
            Appeal | Affirm | Remand => self.appeal(case, event)?,
        }
        case.head.clone_from(&event.command.event_id);
        case.updated_at = event.recorded_at;
        Ok(())
    }
}

impl Record {
    fn start(&self, first: &Event) -> Case {
        Case {
            case_id: first.command.case_id.clone(),
            adopter: self.adopter.clone(),
            assignment: self.assignment.clone(),
            head: String::new(),
            stance: Stance::Challenged,
            gate: if self.assignment.meta_standard.is_some() {
                Gate::NotApplicable
            } else {
                Gate::Enforcing
            },
            review: Review::Open,
            ever_rejected: false,
            created_at: first.recorded_at,
            updated_at: first.recorded_at,
            hold_until: None,
            acknowledged_at: None,
            decided_at: None,
            first_decided_at: None,
            pending_since: Some(first.recorded_at),
            acknowledge_by: self.acknowledge_by,
            decide_by: self.decide_by,
        }
    }

    fn project(&self, policy: &Policy, now: u64) -> Result<Case, Error> {
        let first = self
            .events
            .first()
            .ok_or_else(|| Error::Invalid("empty event history".into()))?;
        let mut case = self.start(first);
        let mut hearing = Hearing {
            filer: &first.actor,
            ..Default::default()
        };
        let mut seen = std::collections::HashSet::new();
        for event in &self.events {
            case.validate_lineage(event, &mut seen)?;
            hearing.transition(&mut case, event)?;
        }
        let current = policy.assignment(&self.assignment.id);
        if self.adopter == policy.adopter
            && case.hold_until.is_some_and(|u| u > now)
            && current.is_some_and(|a| {
                a.binding == self.assignment
                    && hearing
                        .gate_owner
                        .is_some_and(|p| a.permits(p, Action::Hold))
            })
        {
            case.gate = Gate::Held;
        }
        Ok(case)
    }
}

#[cfg(test)]
mod tests;
