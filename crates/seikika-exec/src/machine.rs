//! Portable action lifecycle. Hosts supply timestamped facts and perform the work returned by the run.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// One timestamped lifecycle event, optionally attributed to a person and accompanied by a note.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub at: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Approval requirements and decisions recorded for a run.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Approval {
    pub required: bool,
    pub approvers: Vec<Value>,
    /// The people who approved, in order.
    #[serde(default)]
    pub approved_by: Vec<String>,
    /// Which approver entry each approval met.
    #[serde(default)]
    pub satisfied: Vec<Satisfied>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejected_by: Option<String>,
}

/// One approval: the approver entry it met (`user:ann|user:bob`, `group:sre`) and who gave it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Satisfied {
    pub approver: String,
    pub by: String,
}

/// One run: its request, every state it passed through, and what was observed at the end.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Run {
    pub id: String,
    pub action: String,
    pub action_version: String,
    pub entity: String,
    pub inputs: Map<String, Value>,
    pub requested_by: String,
    /// `cli`, `api`, `mcp`, or `parent:<run id>` for a federated dispatch.
    pub via: String,
    pub portal: String,
    pub executor: String,
    pub snapshot: String,
    pub effects: Vec<Value>,
    pub approval: Approval,
    pub state: String,
    pub events: Vec<Event>,
    pub outputs: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child: Option<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub progress: Vec<Value>,
    /// Epoch seconds by which verification must succeed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline: Option<u64>,
    /// The preview postcondition. Only an observed false can establish a later transition.
    /// A missing value (including on older stored runs) supplies no baseline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_before: Option<bool>,
}

/// States in which a run has finished and cannot accept another approval.
pub const TERMINAL: &[&str] = &[
    "succeeded",
    "failed",
    "timed_out",
    "unverified",
    "cancelled",
    "rejected",
];

impl Run {
    /// Return whether the run is in a terminal state.
    pub fn is_terminal(&self) -> bool {
        TERMINAL.contains(&self.state.as_str())
    }

    /// Append a native extension's lifecycle event with the system timestamp.
    #[cfg(not(target_arch = "wasm32"))]
    #[deprecated(note = "use the lifecycle operation that describes the event")]
    pub fn set(&mut self, state: &str, by: Option<&str>, note: Option<String>) {
        self.record(&crate::run::timestamp(), state, by, note);
    }

    /// Change the run state and append the corresponding event.
    fn record(&mut self, at: &str, state: &str, by: Option<&str>, note: Option<String>) {
        self.state = state.into();
        self.events.push(Event {
            at: at.to_owned(),
            state: state.into(),
            by: by.map(str::to_owned),
            note,
        });
    }

    /// Record an error and transition the run to `failed`.
    pub fn fail_at(&mut self, at: &str, error: impl Into<String>) {
        let e = error.into();
        self.error = Some(e.clone());
        self.record(at, "failed", None, Some(e));
    }

    /// Records a refused approval or rejection in the run's events without changing its state,
    /// and returns the reason. A run that has ended records nothing more.
    pub fn refuse_at(&mut self, at: &str, who: &str, why: String) -> String {
        if !self.is_terminal() {
            self.events.push(Event {
                at: at.to_owned(),
                state: "approval_refused".into(),
                by: Some(who.into()),
                note: Some(why.clone()),
            });
        }
        why
    }

    /// Record an approval; `true` once every approver has approved. Approvers are groups, users,
    /// or `a|b|…`, satisfied by any one of them; `member_of` says whether `who` is in a group.
    /// Each person approves once, so two approver entries take two people; principals compare
    /// without regard to case. A refusal is recorded in the events. The final approval moves
    /// the run to `approved` using the same event that records the approver.
    pub fn approve_at(
        &mut self,
        at: &str,
        who: &str,
        member_of: impl Fn(&str) -> bool,
    ) -> Result<bool, String> {
        self.approve_with_policy(at, who, member_of, false)
    }

    /// Accept an optional review witnessed by a trusted parent or an action fixture. A proposed
    /// change can still go to branch review when this approval satisfies only part of the rule.
    pub fn approve_with_policy(
        &mut self,
        at: &str,
        who: &str,
        member_of: impl Fn(&str) -> bool,
        by_branch_review: bool,
    ) -> Result<bool, String> {
        if self.state != "awaiting_approval" && !(by_branch_review && self.state == "confirmed") {
            return Err(format!(
                "run {} is {}, not awaiting_approval",
                self.id, self.state
            ));
        }
        if !who.starts_with("user:") || who.len() == "user:".len() {
            return Err(self.refuse_at(
                at,
                who,
                format!("{who} is not a person; only a user:<id> approves"),
            ));
        }
        let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
        if same(who, &self.requested_by) {
            return Err(self.refuse_at(at, who, "a requester cannot approve their own run".into()));
        }
        if self.approval.approved_by.iter().any(|w| same(w, who)) {
            let why = format!(
                "{who} has already approved run {}; another approver must approve the rest",
                self.id
            );
            return Err(self.refuse_at(at, who, why));
        }
        let pending: Vec<String> = self.pending_approvers();
        let Some(which) = pending.iter().find(|a| {
            same(a, who) || member_of(a) || a.split('|').any(|p| same(p, who) || member_of(p))
        }) else {
            let why = format!("{who} is not one of the pending approvers {pending:?}");
            return Err(self.refuse_at(at, who, why));
        };
        let which = which.clone();
        self.approval.approved_by.push(who.into());
        self.approval.satisfied.push(Satisfied {
            approver: which.clone(),
            by: who.into(),
        });
        let done = self.pending_approvers().is_empty();
        if done {
            self.record(at, "approved", Some(who), Some(which));
        } else {
            self.events.push(Event {
                at: at.to_owned(),
                state: "approved".into(),
                by: Some(who.into()),
                note: Some(which),
            });
        }
        Ok(done)
    }

    /// Return the approver entries not yet satisfied, in their configured order.
    pub fn pending_approvers(&self) -> Vec<String> {
        self.approval
            .approvers
            .iter()
            .filter_map(Value::as_str)
            .filter(|a| !self.approval.satisfied.iter().any(|x| x.approver == *a))
            .map(str::to_owned)
            .collect()
    }
}

/// How an executor finished.
#[derive(Debug, Clone)]
pub struct Outcome {
    /// `succeeded`, `failed`, `proposed` (a change awaiting review) or `dispatched` (handed to a
    /// remote runner that reports later).
    pub status: String,
    pub outputs: Value,
    pub error: Option<String>,
    pub progress: Vec<Value>,
    /// For a federated action: the child portal's run record.
    pub child: Option<Value>,
}

/// The work the host may perform after a lifecycle transition.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Work {
    Wait,
    Dispatch,
    Execute,
    CheckTarget,
    Observe,
}

impl Run {
    /// Record the previously issued preview and its accepted confirmation on a new run.
    pub fn confirm(&mut self, at: &str) {
        let requester = self.requested_by.clone();
        self.record(at, "previewed", Some(&requester), None);
        self.record(at, "confirmed", Some(&requester), None);
    }

    /// Admit a confirmed request according to the review policy resolved by the host.
    pub fn admit(&mut self, at: &str, reviewed: bool) -> Work {
        if self.state != "confirmed" {
            return Work::Wait;
        }
        if self.approval.approvers.is_empty() || reviewed {
            return Work::Dispatch;
        }
        self.record(
            at,
            "awaiting_approval",
            None,
            Some(format!(
                "needs approval by {}",
                self.pending_approvers().join(", ")
            )),
        );
        Work::Wait
    }

    /// Apply a review using the caller and memberships established by the host.
    pub fn decide(
        &mut self,
        at: &str,
        reject: bool,
        user: &str,
        member: &[String],
        note: Option<&String>,
    ) -> Result<bool, String> {
        if reject {
            if self.state != "awaiting_approval" || member.is_empty() {
                let why = format!("{user} cannot reject run {}", self.id);
                return Err(self.refuse_at(at, user, why));
            }
            self.approval.rejected_by = Some(user.to_owned());
            self.record(at, "rejected", Some(user), note.cloned());
            return Ok(false);
        }
        let done = self.approve_at(at, user, |g| member.iter().any(|m| m == g))?;
        if let (Some(n), Some(e)) = (note, self.events.last_mut()) {
            e.note = Some(match e.note.take() {
                Some(slot) => format!("as {slot}: {n}"),
                None => n.clone(),
            });
        }
        Ok(done)
    }

    /// Release the final approval only for the definition, effects and reviewers it covered.
    pub fn release_approved(
        &mut self,
        at: &str,
        version: &str,
        effects: &[Value],
        reviewers: &[Value],
    ) -> Work {
        if self.state != "approved" {
            return Work::Wait;
        }
        if crate::decision::approval_matches(
            (
                &self.action_version,
                &self.effects,
                &self.approval.approvers,
            ),
            (version, effects, reviewers),
        ) {
            Work::Dispatch
        } else {
            self.fail_at(at, "preview_stale: the action, its effects, or its approvers changed after it was approved; preview and request it again");
            Work::Wait
        }
    }

    /// Issue the executor call once for an admitted request. Retrying an active run emits no work.
    pub fn dispatch(&mut self, at: &str) -> Work {
        if !matches!(self.state.as_str(), "approved" | "confirmed") {
            return Work::Wait;
        }
        self.record(at, "dispatched", None, None);
        self.record(at, "running", None, None);
        Work::Execute
    }

    /// Consume the executor response and return the next operation for the host.
    pub fn executor_finished(&mut self, at: &str, outcome: Outcome, deadline: u64) -> Work {
        if self.state != "running" {
            return Work::Wait;
        }
        let Outcome {
            status,
            outputs,
            error,
            progress,
            child,
        } = outcome;
        self.outputs = outputs;
        self.progress = progress;
        // A child portal verified its own run: the parent records what the child observed.
        if let Some(c) = &child
            && status == "succeeded"
        {
            let state = c.get("state").and_then(Value::as_str).unwrap_or("");
            self.verification = Some(json!({"by": "child portal", "child_run": c.get("id"),
            "child": c.get("verification")}));
            self.child = child.clone();
            self.record(at, "executor_succeeded", None, None);
            self.record(
                at,
                if state == "succeeded" {
                    "succeeded"
                } else {
                    "unverified"
                },
                None,
                None,
            );
            return Work::Wait;
        }
        self.child = child;
        match status.as_str() {
            "failed" => {
                self.fail_at(at, error.unwrap_or_else(|| "the executor failed".into()));
                return Work::Wait;
            }
            "proposed" | "dispatched" | "awaiting_approval" => {
                self.record(at, &status, None, error);
                self.deadline = Some(deadline);
                return Work::Wait;
            }
            _ => self.record(at, "executor_succeeded", None, None),
        }

        Work::CheckTarget
    }

    /// Select verification after successful execution, including a change already observed on its base.
    pub fn after_execution(&mut self, at: &str, expects: bool, on_base: bool) -> Work {
        if self.state != "executor_succeeded" {
            return Work::Wait;
        }
        if expects {
            return Work::Observe;
        }
        if on_base {
            self.record(at, "succeeded", None, None);
        } else {
            self.record(
                at,
                "unverified",
                None,
                Some("the action declares no postcondition (expect)".into()),
            );
        }
        Work::Wait
    }

    /// Read a proposal's merge evidence before accepting a postcondition about its target.
    pub fn merge_observed(&mut self, at: &str, now: u64, merged: bool, expects: bool) -> Work {
        use crate::decision::{ChangeEvidence, change_evidence};
        if self.state != "proposed" {
            return Work::Wait;
        }
        match change_evidence(merged, expects) {
            ChangeEvidence::CheckPostcondition => return Work::Observe,
            ChangeEvidence::Merged => {
                self.verification = Some(
                    json!({"by":"base", "merged":true, "base":self.outputs["base"], "commit":self.outputs["commit"]}),
                );
                self.record(at, "succeeded", None, None);
            }
            ChangeEvidence::AwaitMerge if self.deadline.is_some_and(|dl| now >= dl) => {
                self.fail_at(at, "the proposed change was not merged before the deadline")
            }
            ChangeEvidence::AwaitMerge => {}
        }
        Work::Wait
    }

    /// Begin a verification attempt, preserving the single entry event across repeated observations.
    pub fn begin_verification(&mut self, at: &str) {
        if !self.is_terminal() && self.state != "verifying" {
            self.record(at, "verifying", None, None);
        }
    }

    /// Record one observation from the named snapshot and decide whether another read is needed.
    fn observe(
        &mut self,
        at: &str,
        condition: &str,
        snapshot: &str,
        holds: Result<bool, String>,
        elapsed: u64,
    ) -> Work {
        use crate::decision::{Observation, observation};
        if self.state != "verifying" {
            return Work::Wait;
        }
        let holds = match holds {
            Ok(holds) => holds,
            Err(e) => {
                self.fail_at(at, format!("postcondition failed to evaluate: {e}"));
                return Work::Wait;
            }
        };
        let (state, note) = match observation(self.held_before, holds) {
            Observation::Waiting => {
                self.verification =
                    Some(json!({"postcondition": condition, "held": false, "snapshot": snapshot}));
                return Work::Observe;
            }
            Observation::Verified => ("succeeded", None),
            Observation::HeldBefore => (
                "unverified",
                Some(
                    "the postcondition already held before the run, so observing it does not show the run's effect",
                ),
            ),
            Observation::UnknownBaseline => (
                "unverified",
                Some(
                    "the postcondition holds now but its value before the run was unknown, so the run's effect is unverified",
                ),
            ),
        };
        self.verification = Some(
            json!({"postcondition": condition, "held": true, "snapshot": snapshot,
            "after_secs": elapsed, "held_before": self.held_before}),
        );
        self.record(at, state, None, note.map(str::to_owned));
        Work::Wait
    }

    /// Fail an outstanding observation at its absolute deadline.
    fn verification_expired(
        &mut self,
        at: &str,
        now: u64,
        within: &str,
        condition: &str,
        merged: bool,
    ) -> bool {
        if self.state != "verifying" || !self.deadline.is_some_and(|dl| now >= dl) {
            return false;
        }
        let detail = if merged {
            " (the change is merged, but the facts this portal reads never showed its effect)"
        } else {
            ""
        };
        self.fail_at(
            at,
            format!("postcondition not met within {within}{detail}: {condition}"),
        );
        true
    }

    /// Whether the requester can still cancel after the host has checked their identity.
    pub fn cancellable(&self) -> bool {
        matches!(
            self.state.as_str(),
            "awaiting_approval" | "proposed" | "dispatched"
        )
    }

    /// Cancel a pending run and retain whether the external outcome is unknown.
    pub fn cancel(&mut self, at: &str, actor: &str) -> bool {
        if !self.cancellable() {
            return false;
        }
        let note = (self.state == "dispatched")
            .then(|| "external cancellation requested; outcome unknown".into());
        self.record(at, "cancelled", Some(actor), note);
        true
    }
}

impl Run {
    /// Keep a pending asynchronous proposal open while its postcondition remains false.
    /// Repeated polls retain the latest observation without adding a new verifying event.
    fn end_recheck(&mut self, previous: &str, checkpoint: usize) {
        if self.state == "verifying" && previous != "executor_succeeded" {
            self.state = previous.to_owned();
            self.events.truncate(checkpoint);
        }
    }
}

impl Run {
    /// Record a review gate, including a partially satisfied parent grant.
    pub fn await_approval(&mut self, at: &str, note: Option<String>) {
        if matches!(self.state.as_str(), "confirmed" | "awaiting_approval") {
            self.record(at, "awaiting_approval", None, note);
        }
    }

    /// Continue a detached executor once its provider reports successful completion.
    pub fn external_finished(&mut self, at: &str, note: Option<String>) -> Work {
        if self.state != "dispatched" {
            return Work::Wait;
        }
        self.record(at, "executor_succeeded", None, note);
        Work::CheckTarget
    }

    /// Consume a delegated verifier's result together with the evidence returned by the host.
    pub fn delegated_result(
        &mut self,
        at: &str,
        verified: bool,
        evidence: Option<Value>,
        note: Option<String>,
    ) {
        if self.is_terminal() {
            return;
        }
        self.verification = evidence;
        self.record(
            at,
            if verified { "succeeded" } else { "unverified" },
            None,
            note,
        );
    }

    /// Decide whether a detached executor has exhausted its deadline.
    pub fn external_expired(&mut self, at: &str, now: u64, seen: String, error: String) -> bool {
        if self.is_terminal() || !self.deadline.is_some_and(|dl| now >= dl) {
            return false;
        }
        self.record(at, "timed_out", None, Some(seen));
        self.error = Some(error);
        true
    }

    /// Whether the run counts as failed only because its host seemed to be gone.
    pub fn was_interrupted(&self) -> bool {
        let error = self.error.as_deref().unwrap_or_default();
        self.state == "failed" && error.starts_with(INTERRUPTED)
    }

    /// Resolve an abandoned synchronous dispatch after the host acquires the recovery lease.
    pub fn interrupted(&mut self, at: &str, detached: bool) -> bool {
        if !matches!(
            self.state.as_str(),
            "previewed" | "confirmed" | "approved" | "dispatched" | "running"
        ) || (self.state == "dispatched" && detached)
        {
            return false;
        }
        self.fail_at(
            at,
            format!(
                "{INTERRUPTED} {} and its effect is unknown. Before requesting a new run, look up run ID {} in the receiver's records. Compare any receipt and the current state of {} with the effects listed on this run. If the evidence is inconclusive, ask the target owner to reconcile it.",
                self.state, self.id, self.entity
            ),
        );
        true
    }
}

/// How the error of an abandoned run begins.
const INTERRUPTED: &str = "the server stopped while the run was";

/// One postcondition result and its independently identified publication.
pub struct Sample<'a> {
    pub condition: &'a str,
    pub within: &'a str,
    pub snapshot: &'a str,
    pub holds: Result<bool, String>,
    pub elapsed: u64,
}

/// An asynchronous read may temporarily enter verification while its durable run stays proposed.
pub struct Checkpoint {
    state: String,
    events: usize,
}

impl Run {
    /// Keep the durable state before asking an external executor about a pending run.
    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            state: self.state.clone(),
            events: self.events.len(),
        }
    }

    /// Apply one sample, including success, expiry and rollback of a still-pending asynchronous poll.
    pub fn sample(
        &mut self,
        at: &str,
        now: u64,
        sample: Sample<'_>,
        previous: Option<&Checkpoint>,
    ) -> Work {
        let work = self.observe(
            at,
            sample.condition,
            sample.snapshot,
            sample.holds,
            sample.elapsed,
        );
        if work != Work::Observe {
            return work;
        }
        if self.verification_expired(
            at,
            now,
            sample.within,
            sample.condition,
            previous.is_some() && self.executor == "change",
        ) {
            return Work::Wait;
        }
        if let Some(previous) = previous {
            self.end_recheck(&previous.state, previous.events);
        }
        Work::Observe
    }
}

impl Run {
    /// Record a fresh read confirming that a no-op change ran on the current base commit.
    pub fn unchanged_base(&mut self) {
        let base = self.outputs["base"].as_str().unwrap_or("the base");
        self.verification = Some(
            json!({"by": "base", "base": base, "commit": self.outputs["at"],
        "files": [], "checked": format!("fetched {base}: it already has what the change writes, \
            so nothing was committed")}),
        );
    }

    /// Attach the independently read base to the condition's own verification record.
    pub fn retain_base(&mut self, base: Option<Value>) {
        if let (Some(base), Some(Value::Object(verification))) = (base, self.verification.as_mut())
        {
            verification.insert("on_base".into(), base);
        }
    }
}
