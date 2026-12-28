//! In-memory host for the production Run. World changes and executor calls use disposable fixtures.
mod git;

use seikika_exec::decision::{self, TokenError};
use seikika_exec::machine::{Approval, Outcome, Run, Work};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cell::RefCell;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Example {
    Fix,
    Database,
    Rollback,
}

impl Example {
    fn git(self) -> bool {
        matches!(self, Self::Fix)
    }
    fn name(self) -> &'static str {
        match self {
            Self::Fix => "fix",
            Self::Database => "database",
            Self::Rollback => "rollback",
        }
    }
    fn reviewers(self, two_reviewers: bool) -> Vec<Value> {
        if matches!(self, Self::Database) {
            vec![]
        } else if two_reviewers {
            vec![json!("user:bob"), json!("user:carol")]
        } else {
            vec![json!("user:bob")]
        }
    }
    fn entity(self) -> &'static str {
        if self.git() {
            return "repo:checkout";
        }
        if matches!(self, Self::Rollback) {
            "service:payments"
        } else {
            "service:checkout"
        }
    }
    fn condition(self) -> &'static str {
        match self {
            Self::Fix => "entity.hasPolicy",
            Self::Database => "entity.bound",
            Self::Rollback => {
                "entity.release == inputs.release && entity.healthy == inputs.release"
            }
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Lab {
    run: Option<Run>,
    attempts: u32,
    // Last durable run while a review, an execution or the check of its result holds the lease.
    worker_checkpoint: Option<Run>,
    two_reviewers: bool,
    base_revision: Option<u32>,
    base_commit: Option<String>,
    base: Option<String>,
    git_patch: Option<String>,
    now: u64,
    issued: Option<u64>,
    spent: bool,
    expired: bool,
    revision: u32,
    reviewed: u32,
    preview_facts: Value,
    catalog: Value,
    last_verifier_read: Option<Value>,
    first: u32,
    second: u32,
    live: bool,
    merged: bool,
    independent: bool,
    seen: bool,
    seen_revision: u32,
    dispatches: u32,
    rejection: Option<String>,
    snapshot: u32,
    publication: Option<String>,
}

impl Lab {
    fn phase(&self) -> &str {
        if let Some(run) = &self.run {
            &run.state
        } else if self.expired {
            "expired"
        } else if self.issued.is_some() {
            "previewed"
        } else {
            "ready"
        }
    }
    fn release(revision: u32) -> &'static str {
        match revision {
            0 => "v42",
            1 => "v41",
            _ => "v40",
        }
    }

    fn inputs(&self, ex: Example) -> serde_json::Map<String, Value> {
        if matches!(ex, Example::Rollback) {
            serde_json::Map::from_iter([("release".into(), json!(Self::release(self.revision)))])
        } else {
            Default::default()
        }
    }

    fn target_facts(&self, ex: Example) -> Value {
        match ex {
            Example::Fix => json!({"hasPolicy":self.live}),
            Example::Database => json!({"bound": self.first != 0 && self.second == self.first}),
            Example::Rollback => {
                json!({"release":Self::release(self.first),"healthy":Self::release(self.second)})
            }
        }
    }

    fn publish(&mut self, ex: Example) {
        self.catalog = self.target_facts(ex);
        self.snapshot += 1;
    }

    fn holds(&self, ex: Example) -> Result<bool, String> {
        let inputs = self
            .run
            .as_ref()
            .map(|run| run.inputs.clone())
            .unwrap_or_else(|| self.inputs(ex));
        seikika_exec::condition::holds(
            ex.condition(),
            &self.catalog,
            &inputs,
            &Default::default(),
            &Value::Null,
        )
    }

    fn commands(&self, ex: Example) -> Vec<&'static str> {
        let mut choices = Vec::new();
        match self.phase() {
            "ready" | "expired" | "failed" | "rejected" | "cancelled" => choices.push("preview"),
            "previewed" => choices.extend(["submit", "wait"]),
            "awaiting_approval" => {
                choices.extend(["approve", "self", "reject", "cancel"]);
                if self.revision == 1 {
                    choices.push("edit");
                }
            }
            "running" => choices.push("finish"),
            "proposed" => {
                if !self.merged {
                    choices.push("merge");
                    if !self.independent {
                        choices.push("manual");
                    }
                }
                choices.extend(["refresh", "cancel", "timeout"]);
            }
            "verifying" => choices.extend(["refresh", "timeout"]),
            _ => {}
        }
        if !ex.git() && matches!(self.phase(), "ready" | "running" | "verifying") {
            if self.first != self.revision {
                choices.push("first");
            }
            if self.second != self.revision
                && (!matches!(ex, Example::Database) || self.first == self.revision)
            {
                choices.push("second");
            }
        }
        choices
    }
    fn effects(&self, ex: Example) -> Vec<Value> {
        vec![match ex {
            Example::Rollback => {
                json!({"resource":"payments","target":Self::release(self.revision)})
            }
            Example::Database => json!({"class":"small","operation":"bind","resource":"checkout"}),
            Example::Fix => return git::effects(self),
        }]
    }

    fn submit(&mut self, ex: Example, at: &str) -> Result<(), &'static str> {
        let issued = self.issued.ok_or("confirm-token-required")?;
        // Real hosts authenticate the digest. This host keeps its bound values in memory.
        decision::confirm(issued, self.now, || {
            self.reviewed == self.revision && self.preview_facts == self.catalog
        })
        .map_err(|e| match e {
            TokenError::Expired => {
                self.expired = true;
                "token-expired"
            }
            TokenError::Stale => "preview-stale",
            TokenError::Malformed => "token-malformed",
        })?;
        if self.spent {
            return Err("token-used");
        }
        self.spent = true;
        self.attempts += 1;
        let reviewers = ex.reviewers(self.two_reviewers);
        let mut run = Run {
            id: format!("run_lab_{}", self.attempts),
            action: ex.name().into(),
            action_version: "v1".into(),
            entity: ex.entity().into(),
            inputs: self.inputs(ex),
            requested_by: "user:ann".into(),
            via: "api".into(),
            portal: "lab".into(),
            executor: if ex.git() { "change" } else { "command" }.into(),
            snapshot: self
                .publication
                .clone()
                .unwrap_or_else(|| self.snapshot.to_string()),
            effects: self.effects(ex),
            approval: Approval {
                required: !reviewers.is_empty(),
                approvers: reviewers,
                ..Approval::default()
            },
            state: "previewed".into(),
            events: vec![],
            outputs: json!({}),
            error: None,
            verification: None,
            child: None,
            progress: vec![],
            deadline: None,
            held_before: self.holds(ex).ok(),
        };
        run.confirm(at);
        let work = run.admit(at, ex.git());
        self.run = Some(run);
        self.perform(work, at);
        Ok(())
    }

    fn perform(&mut self, work: Work, at: &str) {
        if work == Work::Dispatch {
            let run = self.run.as_mut().expect("admitted run");
            let checkpoint = run.clone();
            if run.dispatch(at) == Work::Execute {
                self.worker_checkpoint = Some(checkpoint);
                self.dispatches += 1;
            }
        }
    }

    fn review(&mut self, ex: Example, at: &str, op: &str) -> Result<(), &'static str> {
        let effects = self.effects(ex);
        let run = self.run.as_mut().ok_or("not-found")?;
        // The final grant is still volatile while the server re-prepares the approved action.
        let last_save = matches!(op, "prepare-bob" | "prepare-carol").then(|| run.clone());
        let (who, member) = if op == "self" {
            ("user:ann", vec![])
        } else if matches!(op, "carol" | "prepare-carol") {
            ("user:carol", vec!["user:carol".into()])
        } else {
            ("user:bob", vec!["user:bob".into()])
        };
        if run
            .decide(at, op == "reject", who, &member, None)
            .map_err(|_| "not-an-approver")?
        {
            if let Some(saved) = last_save {
                self.worker_checkpoint = Some(saved);
                return Ok(());
            }
            let work = run.release_approved(at, "v1", &effects, &ex.reviewers(self.two_reviewers));
            self.perform(work, at);
        }
        Ok(())
    }

    fn finish(
        &mut self,
        ex: Example,
        at: &str,
        failed: bool,
        commit: Option<&str>,
    ) -> Result<(), &'static str> {
        let run = self.run.as_mut().ok_or("not-found")?;
        if run.state != "running" {
            return Err("unavailable");
        }
        let unchanged = ex.git() && self.base_revision == Some(self.reviewed);
        let status = if failed {
            "failed"
        } else if ex.git() && !unchanged {
            "proposed"
        } else {
            "succeeded"
        };
        let outcome = Outcome {
            status: status.into(),
            outputs: if !failed && status == "proposed" {
                let commit = commit
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("lab-commit-{}", self.attempts));
                git::proposal(&run.id, self.live, self.base.as_deref(), &commit)
            } else if !failed && unchanged {
                json!({"changed":false,"base":self.base.as_deref().unwrap_or("origin/main"),"at":self.base_commit})
            } else {
                json!({})
            },
            error: failed.then(|| {
                if ex.git() {
                    "change command failed: command exited with status 7"
                } else {
                    "command exited with status 7"
                }
                .into()
            }),
            progress: vec![],
            child: None,
        };
        if run.executor_finished(at, outcome, self.now + 30) == Work::CheckTarget {
            if unchanged {
                run.unchanged_base();
            }
            let base = run.verification.take();
            if run.after_execution(at, true, base.is_some()) == Work::Observe {
                run.begin_verification(at);
                run.deadline = Some(self.now + 30);
                // The server saves here, so a restart continues the check. It does not lose the run.
                self.worker_checkpoint = Some(run.clone());
                self.refresh(ex, at)?;
                self.run.as_mut().expect("active run").retain_base(base);
            }
        }
        Ok(())
    }

    fn refresh(&mut self, ex: Example, at: &str) -> Result<(), &'static str> {
        let holds = self.holds(ex);
        let run = self.run.as_mut().ok_or("not-found")?;
        let before = run.state.clone();
        let checkpoint = run.checkpoint();
        self.seen = holds.as_ref().copied().unwrap_or(false);
        self.seen_revision = self.revision;
        if before == "proposed" {
            if run.merge_observed(at, self.now, self.merged, true) != Work::Observe {
                return Ok(());
            }
            run.begin_verification(at);
        } else if before != "verifying" {
            return Ok(());
        }
        let snapshot = self
            .publication
            .clone()
            .unwrap_or_else(|| self.snapshot.to_string());
        self.last_verifier_read =
            Some(json!({"snapshot":snapshot,"at":self.now,"facts":self.catalog}));
        run.sample(
            at,
            self.now,
            seikika_exec::machine::Sample {
                condition: ex.condition(),
                within: "30s",
                snapshot: &snapshot,
                holds,
                elapsed: 0,
            },
            (before == "proposed").then_some(&checkpoint),
        );
        Ok(())
    }

    fn preview(&mut self, ex: Example) {
        self.issued = Some(self.now);
        self.spent = false;
        self.expired = false;
        self.reviewed = self.revision;
        self.run = None;
        self.last_verifier_read = None;
        self.publish(ex);
        self.preview_facts = self.catalog.clone();
        self.seen = self.holds(ex).unwrap_or(false);
        self.seen_revision = self.revision;
        self.merged = false;
        self.independent = false;
    }

    fn recover(&mut self, at: &str) {
        if let Some(saved) = &self.worker_checkpoint {
            self.run = Some(saved.clone());
        }
        if let Some(run) = &mut self.run {
            run.interrupted(at, false);
        }
    }

    fn apply(
        &mut self,
        ex: Example,
        op: &str,
        commit: Option<&str>,
        review_lease_held: bool,
    ) -> Result<(), &'static str> {
        // The synthetic clock supplies event labels; eligibility and resulting events come from Run.
        let at = timestamp(self.now);
        if matches!(op, "approve" | "carol" | "self" | "reject" | "cancel")
            && (review_lease_held || matches!(self.phase(), "running" | "verifying"))
        {
            return Err("run-busy");
        }
        match op {
            "crash" => self.recover(&at),
            "reset" => {
                *self = Self::default();
                self.revision = 1;
                self.seen_revision = 1;
            }
            "preview" => self.preview(ex),
            "wait" => self.now += 601,
            "submit" | "duplicate" => return self.submit(ex, &at),
            "approve" | "carol" | "prepare-bob" | "prepare-carol" | "self" | "reject" => {
                return self.review(ex, &at, op);
            }
            "cancel" => {
                if !self
                    .run
                    .as_mut()
                    .ok_or("not-found")?
                    .cancel(&at, "user:ann")
                {
                    return Err("not-cancellable");
                }
            }
            "finish" | "fail" => return self.finish(ex, &at, op == "fail", commit),
            "edit" => self.revision += 1,
            "first" | "second" | "merge" | "manual" => {
                if !self.commands(ex).contains(&op) {
                    return Err("unavailable");
                }
                match op {
                    "first" => self.first = self.revision,
                    "second" => self.second = self.revision,
                    "merge" => {
                        self.merged = true;
                        self.base_revision = Some(self.reviewed);
                        self.base_commit = self
                            .run
                            .as_ref()
                            .and_then(|run| run.outputs["commit"].as_str())
                            .map(str::to_owned);
                        self.live = true;
                    }
                    _ => {
                        self.independent = true;
                        self.live = true;
                    }
                }
            }
            "timeout" => {
                self.now += 31;
                return self.refresh(ex, &timestamp(self.now));
            }
            "refresh" => {
                self.publish(ex);
                return self.refresh(ex, &at);
            }
            _ => return Err("unavailable"),
        }
        Ok(())
    }
}

fn timestamp(now: u64) -> String {
    chrono::DateTime::from_timestamp(now as i64, 0)
        .expect("lab clock range")
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Input {
    example: Example,
    state: Lab,
    event: String,
    snapshot: Option<String>,
    base: Option<String>,
    base_commit: Option<String>,
    base_matches: Option<bool>,
    git_patch: Option<String>,
    proposal_commit: Option<String>,
    two_reviewers: Option<bool>,
    #[serde(default)]
    review_lease_held: bool,
}

fn respond(bytes: &[u8]) -> Vec<u8> {
    let Input {
        example,
        mut state,
        event,
        snapshot,
        base,
        base_commit,
        base_matches,
        git_patch,
        proposal_commit,
        two_reviewers,
        review_lease_held,
    } = serde_json::from_slice(bytes).expect("playground input");
    if state.revision == 0 {
        state.revision = 1;
        state.seen_revision = 1;
    }
    if let Some(base) = base {
        state.base = Some(base);
    }
    if let Some(commit) = base_commit {
        state.base_commit = Some(commit);
    }
    if let Some(matches) = base_matches {
        state.base_revision = matches.then_some(state.revision);
    }
    if event == "preview" {
        state.git_patch = git_patch;
        state.two_reviewers = two_reviewers.unwrap_or(false);
    }
    // A restarted records connector can publish changes made while the worker was lost.
    if event == "crash" && snapshot.is_some() {
        state.publish(example);
    }
    state.publication = snapshot.or(state.publication.take());
    state.rejection = state
        .apply(
            example,
            &event,
            proposal_commit.as_deref(),
            review_lease_held,
        )
        .err()
        .map(str::to_owned);
    if !matches!(state.phase(), "approved" | "running" | "verifying") {
        state.worker_checkpoint = None;
    }
    let mut view = serde_json::to_value(&state).expect("serializable run");
    view["targetFacts"] = state.target_facts(example);
    if matches!(example, Example::Rollback) {
        view["requestedRelease"] = json!(Lab::release(state.revision));
    }
    view["phase"] = json!(state.phase());
    view["commands"] = json!(state.commands(example));
    serde_json::to_vec(&view).expect("serializable view")
}

// Separate instance-owned buffers keep the previous result alive until the next synchronous call.
thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Reserve the instance-owned UTF-8 request buffer for the next synchronous call.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn input(len: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|buf| {
        buf.resize(len, 0);
        buf.as_mut_ptr()
    })
}
/// Consume the request and return the address and length of the instance-owned JSON result.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn step() -> u64 {
    OUTPUT.with_borrow_mut(|out| {
        *out = INPUT.with_borrow(|data| respond(data));
        ((out.as_ptr() as usize as u64) << 32) | out.len() as u64
    })
}
/// Exercise the native confirmation clock across the generated boundary cases.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn token_valid(issued: u32, now: u32) -> bool {
    decision::confirm(issued.into(), now.into(), || true).is_ok()
}
