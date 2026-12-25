//! One preview, whoever asks (docs/design/federated-actions.md §6): `seikika run` in a checkout
//! and `seikika serve` behind the API and MCP both prepare a run here, so an action previews,
//! confirms and records the same way at every level. Authorization is the caller's: a repo portal
//! has none, a served portal checks the action's permission before it calls this.

use crate::check::{Checked, check, with_defaults};
use crate::executor::{Context, Executor, Preview};
use crate::federation::{self, Offered};
use crate::run::{self, Approval, Run, TokenError};
use seikika_derive::Derived;
use seikika_model::Manifest;
use seikika_model::manifest::Action;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Why a run could not be prepared.
#[derive(Debug)]
pub enum Refused {
    /// No such action, or not on that entity: the message lists what there is.
    Unknown(String),
    /// The inputs fail the action's schema or options.
    Invalid(Vec<String>),
    /// The executor could not preview.
    Executor(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Unknown(m) | Refused::Executor(m) => f.write_str(m),
            Refused::Invalid(e) => write!(f, "invalid inputs: {}", e.join("; ")),
        }
    }
}

/// A prepared run: everything a preview shows and a confirmation is checked against.
#[derive(Debug, Clone)]
pub struct Prepared {
    pub offered: Offered,
    pub entity: String,
    pub inputs: Map<String, Value>,
    pub checked: Checked,
    pub exec: Arc<dyn Executor>,
    pub ctx: Context,
    pub preview: Preview,
    pub warnings: Vec<String>,
    pub blockers: Vec<String>,
    pub approvers: Vec<Value>,
    pub version: String,
    pub basis: String,
    pub token: String,
    /// Review of the proposed change is the approval (the executor, or the child's, is `change`).
    pub reviewed: bool,
    /// The preview observation, if available (see [`Run::held_before`]).
    pub held_before: Option<bool>,
}

/// Who asks, and from where.
pub struct Request<'a> {
    pub action: &'a str,
    pub entity: Option<&'a str>,
    pub inputs: Map<String, Value>,
    pub actor: &'a str,
    /// The portal's repository root: where commands run.
    pub cwd: PathBuf,
    /// The `seikika` binary a local child portal is run with.
    pub program: &'a Path,
}

/// Combine the parent's checks and executor preview with a child's requirements.
fn preview_requirements(checked: &Checked, preview: &Preview) -> (Vec<String>, Vec<Value>) {
    let mut blockers = checked.blockers.clone();
    blockers.extend(preview.blockers.iter().cloned());
    let mut approvers = checked.approvers.clone();
    if let Some(child) = &preview.child {
        for approver in child["approval"]["approvers"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if !approvers.contains(approver) {
                approvers.push(approver.clone());
            }
        }
        blockers.extend(
            child["blockers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|b| format!("child portal: {b}")),
        );
    }
    (blockers, approvers)
}

/// A failed baseline evaluation leaves attribution open even if a later observation succeeds.
fn baseline(
    action: &Action,
    entity: &Value,
    inputs: &Map<String, Value>,
    m: &Manifest,
    warnings: &mut Vec<String>,
) -> Option<bool> {
    let e = action.expect.as_ref()?;
    let Ok(held) = run::postcondition_holds(e, entity, inputs, &m.policies, &json!({})) else {
        warnings.push(
            "Could not evaluate the postcondition before dispatch. A later match will leave this run unverified. Check the preview facts. Use has() only if absence means the condition is unmet.".into(),
        );
        return None;
    };
    if held {
        warnings.push(format!(
            "the postcondition already holds ({}): running it may change nothing, and the run ends unverified",
            e.postcondition
        ));
    }
    Some(held)
}

/// The facts the confirmation covers. The executor's plan travels with the run, so the
/// confirmation covers it as it covers the facts the preview read.
fn basis_with_plan(checked: &Checked, preview: &Preview) -> String {
    let basis = run::basis(&checked.entity, &checked.related);
    match &preview.plan {
        Some(plan) => format!("{basis}+plan:{}", run::digest(&plan.to_string())),
        None => basis,
    }
}

/// Resolve, check, and preview a run.
pub fn prepare(m: &Manifest, d: &Derived, req: Request<'_>) -> Result<Prepared, Refused> {
    let all = federation::offered(m, d);
    let (off, entity) = federation::resolve(&all, d, req.action, req.entity, &|_| true)
        .map_err(Refused::Unknown)?;
    let off = off.clone();
    let action = &off.action;
    let inputs = with_defaults(action, &req.inputs);
    let checked = check(action, d, &m.policies, &entity, &inputs).map_err(Refused::Unknown)?;
    if !checked.errors.is_empty() {
        return Err(Refused::Invalid(checked.errors.clone()));
    }
    let exec = off
        .executor(req.program)
        .map_err(|e| Refused::Executor(format!("{}: {e}", action.name)))?;
    let ctx = Context {
        run_id: None,
        portal: m.portal.name.clone(),
        action: action.name.clone(),
        action_version: run::action_version(action),
        entity: checked.entity.clone(),
        inputs: inputs.clone(),
        actor: req.actor.to_owned(),
        approved_by: vec![],
        related: checked.related.clone(),
        grant: None,
        cwd: req.cwd,
        plan: None,
        idempotent: action
            .annotations
            .as_ref()
            .is_some_and(|a| a["idempotent"] == true),
    };
    let preview = exec.preview(&ctx).unwrap_or_else(|e| Preview {
        blockers: vec![format!("the executor's preview failed: {e}")],
        ..Preview::default()
    });
    let mut warnings = preview.warnings.clone();
    let held_before = baseline(action, &checked.entity, &inputs, m, &mut warnings);
    let (blockers, approvers) = preview_requirements(&checked, &preview);
    let basis = basis_with_plan(&checked, &preview);
    let version = ctx.action_version.clone();
    let token = run::confirm_token(
        &run::Confirmed {
            version: &version,
            inputs: &inputs,
            effects: &preview.effects,
            basis: &basis,
            actor: req.actor,
            entity: &entity,
        },
        run::now_secs(),
    );
    let reviewed = exec.reviewed() || off.child.as_ref().is_some_and(|c| c.reviewed);
    Ok(Prepared {
        offered: off,
        entity,
        inputs,
        checked,
        exec,
        ctx,
        preview,
        warnings,
        blockers,
        approvers,
        version,
        basis,
        token,
        reviewed,
        held_before,
    })
}

impl Prepared {
    /// The preview as the API, MCP and `seikika run -o json` return it.
    pub fn doc(&self, portal: &str) -> Value {
        let a = &self.offered.action;
        json!({
            "action": a.name, "action_version": self.version, "description": a.description,
            "entity": self.entity, "portal": portal, "inputs": self.inputs,
            "effects": self.preview.effects, "warnings": self.warnings, "blockers": self.blockers,
            "approval": {"required": !self.approvers.is_empty(), "approvers": self.approvers,
                "by_review": self.reviewed && !self.approvers.is_empty()},
            "related": self.checked.related,
            "executor": self.exec.kind(), "executor_preview": self.preview.executed,
            "postcondition": a.expect.as_ref().map(|e| json!({"check": e.postcondition, "within": e.within})),
            "child": self.preview.child,
            "confirm_token": if self.blockers.is_empty() { Value::String(self.token.clone()) } else { Value::Null },
            "expires_in_secs": run::TOKEN_TTL_SECS,
        })
    }

    /// Whether `token` confirms this preview.
    pub fn confirm(&self, token: &str) -> Result<(), TokenError> {
        run::check_token(
            token,
            &run::Confirmed {
                version: &self.version,
                inputs: &self.inputs,
                effects: &self.preview.effects,
                basis: &self.basis,
                actor: &self.ctx.actor,
                entity: &self.entity,
            },
        )
    }

    /// A new run, previewed and confirmed by `by`.
    pub fn new_run(&self, id: String, by: &str, via: String, portal: &str, snapshot: &str) -> Run {
        let mut r = Run {
            id,
            action: self.offered.action.name.clone(),
            action_version: self.version.clone(),
            entity: self.entity.clone(),
            inputs: self.inputs.clone(),
            requested_by: by.to_owned(),
            via,
            portal: portal.to_owned(),
            executor: self.exec.kind().into(),
            snapshot: snapshot.to_owned(),
            effects: self.preview.effects.clone(),
            approval: Approval {
                required: !self.approvers.is_empty(),
                approvers: self.approvers.clone(),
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
            held_before: self.held_before,
        };
        r.confirm(&run::timestamp());
        r
    }

    /// The context an executor runs with, for `run`.
    pub fn context(&self, run: &Run) -> Context {
        let mut ctx = self.ctx.clone();
        ctx.run_id = Some(run.id.clone());
        ctx.plan.clone_from(&self.preview.plan);
        ctx.approved_by = run.approval.approved_by.clone();
        ctx
    }

    /// For a federated run with recorded approvals: the grant that carries them to the child,
    /// signed with `seed` (hex), naming the child portal, its action, version and effects as its
    /// preview reported them. `None` when there is nothing to carry.
    pub fn grant(&self, run: &Run, seed: &str) -> Result<Option<String>, String> {
        let (Some(c), Some(child)) = (&self.offered.child, &self.preview.child) else {
            return Ok(None);
        };
        if run.approval.approved_by.is_empty() {
            return Ok(None);
        }
        let g = crate::grant::Grant {
            parent: run.portal.clone(),
            parent_run: run.id.clone(),
            action: c.action.clone(),
            action_version: child["action_version"].as_str().unwrap_or("").to_owned(),
            entity: child["entity"].as_str().unwrap_or("").to_owned(),
            inputs: child["inputs"].as_object().cloned().unwrap_or_default(),
            effects: crate::grant::effects_hash(&self.preview.effects),
            requested_by: run.requested_by.clone(),
            approvals: run
                .approval
                .satisfied
                .iter()
                .map(|x| format!("{}={}", x.approver, x.by))
                .collect(),
            expires: run::now_secs() + crate::grant::GRANT_TTL_SECS,
            child: child["portal"].as_str().map(str::to_owned),
        };
        crate::grant::sign(&g, seed).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seikika_derive::Entity;
    use seikika_model::manifest::Expect;
    use std::time::Duration;

    fn preview(condition: &str, before: Value) -> Prepared {
        let manifest: Manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name":"test", "owner":"team:a", "seikika":"*"},
            "actions": [{
                "name":"release", "kind":"Repository", "description":"Release",
                "executor":{"type":"command","run":["release"]}, "inputs":{"type":"object"},
                "expect":{"postcondition":condition, "within":"1s"}
            }]
        }))
        .unwrap();
        let mut snapshot = Derived::default();
        snapshot.entities.insert(
            "repository:a".into(),
            Entity {
                kind: "Repository".into(),
                fields: before.as_object().unwrap().clone(),
                provenance: Default::default(),
                inbound: Default::default(),
                records: vec![],
            },
        );
        prepare(
            &manifest,
            &snapshot,
            Request {
                action: "release",
                entity: Some("repository:a"),
                inputs: Map::new(),
                actor: "user:bob",
                cwd: PathBuf::new(),
                program: Path::new("seikika"),
            },
        )
        .unwrap()
    }

    fn observe(prepared: &Prepared) -> Run {
        struct After;
        impl run::Observer for After {
            fn observe(&mut self, _: &Run, _: &Expect) -> Result<(Value, String), String> {
                Ok((json!({"ready": true, "revision": "new"}), "after".into()))
            }
        }
        let run = prepared.new_run("r".into(), "user:bob", "cli".into(), "test", "before");
        let mut restored: Run = serde_json::from_value(serde_json::to_value(run).unwrap()).unwrap();
        restored.outputs = json!({"revision":"new"});
        run::verify(
            &mut restored,
            prepared.offered.action.expect.as_ref().unwrap(),
            &Map::new(),
            &mut After,
            Duration::ZERO,
            false,
        );
        restored
    }

    #[test]
    fn missing_preview_fact_cannot_prove_a_transition_when_it_appears() {
        let prepared = preview("entity.ready", json!({}));
        let run = observe(&prepared);
        assert_eq!(run.state, "unverified", "{:?}", run.verification);
        let result = run.verification.unwrap();
        assert_eq!(result.get("held_before"), Some(&Value::Null));
        assert_eq!(result["held"], true);
        assert!(
            run.events
                .last()
                .unwrap()
                .note
                .as_ref()
                .unwrap()
                .contains("unknown")
        );
        assert!(prepared.warnings.iter().any(|w| w.contains("unverified")));
    }

    #[test]
    fn a_non_boolean_baseline_is_unknown_without_disclosing_the_value() {
        let prepared = preview("entity.ready", json!({"ready":"sensitive"}));
        assert!(prepared.held_before.is_none());
        assert!(!prepared.warnings.join(" ").contains("sensitive"));
        assert_eq!(observe(&prepared).state, "unverified");
    }

    #[test]
    fn only_a_known_negative_baseline_allows_credit_after_reload() {
        for (before, state) in [(true, "unverified"), (false, "succeeded")] {
            let prepared = preview("entity.ready", json!({"ready":before}));
            let run = observe(&prepared);
            assert_eq!(run.state, state);
            assert_eq!(run.verification.unwrap()["held_before"], before);
        }
    }

    #[test]
    fn an_output_guard_can_establish_an_explicit_baseline() {
        let check = "entity.revision == outputs.revision";
        let before = json!({"revision":"old"});
        let unguarded = preview(check, before.clone());
        assert_eq!(observe(&unguarded).state, "unverified");
        let guarded = preview(&format!("has(outputs.revision) && {check}"), before);
        assert_eq!(observe(&guarded).state, "succeeded");
        assert!(guarded.warnings.is_empty());
    }
}
