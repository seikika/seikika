//! `connector`: the action is carried out by one of the portal's connectors, the same process that
//! reads the system it changes (docs/design/action-runs.md §5). The connector lists the action in
//! its registration's `capabilities.actions`, and gets `preview` and `run` as commands on the
//! connector protocol, through the host's [`crate::line`]. Only the principal goes on the wire:
//! the connector acts with its own credentials.
//!
//! - **Preview**: the connector's own when it declares `preview: true`; otherwise the Seikika
//!   layer only, with a warning. Its `plan` comes back unchanged with the run.
//! - **Run**: the connector reports what it wrote as records and its values as `outputs`. An
//!   effect it reports that the requester did not confirm fails the run.
//! - **A run that carries on** after `complete` names the record that reports it (`tracks`): the
//!   run stays `dispatched`, and each recheck refreshes that record until its `data.state` ends.
//! - **Cancel** sends `cancel` for the run's command, when the connector declares `cancel: true`.

use super::{Context, Executor, Outcome, Preview, Rechecked, note};
use crate::line::{self, Call, Line, Reply};
use crate::run::Run;
use seikika_model::ci::Hosts;
use serde_json::{Map, Value, json};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// How long a preview may take.
pub const PREVIEW_TIMEOUT: Duration = Duration::from_secs(60);
/// How long a run may take before it must have completed; longer work names a tracked record.
pub const RUN_TIMEOUT: Duration = Duration::from_secs(600);
/// The largest `plan` a preview may return, as JSON.
pub const MAX_PLAN_BYTES: usize = 64 * 1024;
/// How long one look at a tracked record may take.
pub const REFRESH_TIMEOUT: Duration = Duration::from_secs(60);

/// A `connector` executor.
#[derive(Debug, Clone)]
pub struct Connector {
    /// The portal connector that carries out the action.
    pub connector: String,
    /// `user` (the requester) or `service` (the portal).
    pub identity: String,
}

pub(crate) fn parse(v: &Value, _: &Hosts) -> Result<Arc<dyn Executor>, String> {
    let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
    Ok(Arc::new(Connector {
        connector: s("connector").ok_or("executor.connector is required")?,
        identity: s("identity").unwrap_or_else(|| "user".into()),
    }))
}

impl Connector {
    fn line(&self, portal: &str) -> Result<Arc<dyn Line>, String> {
        line::get(portal).ok_or_else(|| {
            format!(
                "nothing here connects portal {portal} to connector {}",
                self.connector
            )
        })
    }

    /// What the connector declares for `action`.
    fn declared(&self, line: &dyn Line, action: &str) -> Result<Value, String> {
        let caps = line.capabilities(&self.connector)?;
        caps["actions"].get(action).cloned().ok_or_else(|| {
            format!(
                "connector {} does not list action {action} in its capabilities.actions",
                self.connector
            )
        })
    }

    fn identity(&self, actor: &str) -> Value {
        if self.identity == "service" || !actor.starts_with("user:") {
            json!({"mode": "service", "principal": actor})
        } else {
            json!({"mode": "user", "principal": actor})
        }
    }

    /// The fields `preview` and `run` share.
    fn body(&self, ctx: &Context) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("action".into(), ctx.action.clone().into());
        m.insert("action_version".into(), ctx.action_version.clone().into());
        m.insert("entity".into(), ctx.entity.clone());
        m.insert("inputs".into(), Value::Object(ctx.inputs.clone()));
        m.insert("identity".into(), self.identity(&ctx.actor));
        m.insert("related".into(), Value::Object(ctx.related.clone()));
        m.insert(
            "reason".into(),
            format!("{} {}", ctx.action, ctx.entity["id"].as_str().unwrap_or("")).into(),
        );
        m
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// The effects `reported` names that `confirmed` does not: same resource and operation.
fn unconfirmed(reported: &Value, confirmed: &[Value]) -> Vec<String> {
    reported
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| {
            !confirmed
                .iter()
                .any(|c| c["resource"] == e["resource"] && c["operation"] == e["operation"])
        })
        .map(|e| {
            format!(
                "{} {}",
                e["operation"].as_str().unwrap_or("?"),
                e["resource"].as_str().unwrap_or("?")
            )
        })
        .collect()
}

/// The run's bookkeeping in its outputs: the command it travelled under, where it carries on,
/// and the record that tracks it, under the connector's own outputs.
fn outputs(reply: &Reply) -> Value {
    let mut o = reply.result["outputs"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    o.insert("command_id".into(), reply.command_id.clone().into());
    if let Some(e) = &reply.external {
        o.insert("external".into(), e.clone());
    }
    if let Some(t) = reply.result.get("tracks") {
        o.insert("tracks".into(), t.clone());
    }
    Value::Object(o)
}

impl Executor for Connector {
    fn kind(&self) -> &'static str {
        "connector"
    }

    /// A connector that cannot be reached here (a checkout without its binary, a server where it
    /// has not registered) previews the Seikika layer only, with a warning that says so.
    fn preview(&self, ctx: &Context) -> Result<Preview, String> {
        let line = self.line(&ctx.portal)?;
        let declared = match self.declared(line.as_ref(), &ctx.action) {
            Err(e) if e.contains("does not list action") => return Err(e),
            Err(e) => {
                return Ok(Preview {
                    warnings: vec![format!(
                        "{e}: this preview checks inputs, preconditions and approvals only"
                    )],
                    ..Preview::default()
                });
            }
            Ok(d) => d,
        };
        if declared["preview"] != true {
            return Ok(Preview {
                warnings: vec![format!(
                    "connector {} has no preview of {}: this preview checks inputs, preconditions and approvals only",
                    self.connector, ctx.action
                )],
                ..Preview::default()
            });
        }
        let reply = line.call(
            &self.connector,
            Call::new("preview", Value::Object(self.body(ctx)), PREVIEW_TIMEOUT),
        )?;
        if reply.status != "succeeded" {
            return Err(reply.error());
        }
        let r = &reply.result;
        if r.get("plan")
            .is_some_and(|p| p.to_string().len() > MAX_PLAN_BYTES)
        {
            return Err(format!(
                "connector {}'s plan is larger than {} KiB",
                self.connector,
                MAX_PLAN_BYTES / 1024
            ));
        }
        Ok(Preview {
            effects: r["effects"].as_array().cloned().unwrap_or_default(),
            warnings: strings(&r["warnings"]),
            blockers: strings(&r["blockers"]),
            executed: true,
            child: None,
            plan: r.get("plan").cloned(),
        })
    }

    fn run(&self, ctx: &Context, confirmed: &[Value]) -> Outcome {
        let line = match self.line(&ctx.portal) {
            Ok(l) => l,
            Err(e) => return Outcome::failed(e),
        };
        if let Err(e) = self.declared(line.as_ref(), &ctx.action) {
            return Outcome::failed(e);
        }
        let mut body = self.body(ctx);
        body.insert(
            "run_id".into(),
            ctx.run_id.clone().unwrap_or_default().into(),
        );
        body.insert("confirmed_effects".into(), Value::Array(confirmed.to_vec()));
        if let Some(plan) = &ctx.plan {
            body.insert("plan".into(), plan.clone());
        }
        let mut call = Call::new("run", Value::Object(body), RUN_TIMEOUT);
        call.idempotent = ctx.idempotent;
        let reply = match line.call(&self.connector, call) {
            Ok(r) => r,
            Err(e) => return Outcome::failed(e),
        };
        let outputs = outputs(&reply);
        let progress = reply.progress.clone();
        if reply.status != "succeeded" {
            return Outcome {
                outputs,
                progress,
                ..Outcome::failed(reply.error())
            };
        }
        let extra = unconfirmed(&reply.result["effects"], confirmed);
        if !extra.is_empty() {
            return Outcome {
                outputs,
                progress,
                ..Outcome::failed(format!(
                    "connector {} reported effects the requester did not confirm: {}",
                    self.connector,
                    extra.join(", ")
                ))
            };
        }
        let status = if reply.result.get("tracks").is_some() {
            "dispatched"
        } else {
            "succeeded"
        };
        Outcome {
            status: status.into(),
            outputs,
            error: None,
            progress,
            child: None,
        }
    }

    /// A dispatched run: refresh the record that tracks it.
    fn recheck(&self, run: &mut Run, _: bool, _: &Path) -> Rechecked {
        if run.state != "dispatched" {
            return Rechecked::Verify;
        }
        let tracks = run.outputs["tracks"].clone();
        let (Some(kind), Some(ext)) = (tracks["kind"].as_str(), tracks["externalId"].as_str())
        else {
            run.fail("a dispatched connector run records no tracked record");
            return Rechecked::Done;
        };
        let looked = self.line(&run.portal).and_then(|line| {
            line.call(
                &self.connector,
                Call::new(
                    "refresh",
                    json!({"kind": kind, "external_ids": [ext],
                        "reason": format!("track run {}", run.id)}),
                    REFRESH_TIMEOUT,
                ),
            )
        });
        let record = match looked {
            Ok(r) => r.records.into_iter().find(|m| m["externalId"] == ext),
            Err(e) => {
                note(run, format!("refreshing {ext}: {e}"));
                return Rechecked::Done;
            }
        };
        let Some(data) = record.map(|r| r["data"].clone()) else {
            note(
                run,
                format!("connector {} did not report {ext}", self.connector),
            );
            return Rechecked::Done;
        };
        match data["state"].as_str() {
            Some("succeeded") => {
                if let (Some(o), Some(more)) =
                    (run.outputs.as_object_mut(), data["outputs"].as_object())
                {
                    o.extend(more.clone());
                }
                run.set("executor_succeeded", None, None);
                Rechecked::Verify
            }
            Some(s @ ("failed" | "cancelled")) => {
                let said = data["error"].as_str().unwrap_or("no reason given");
                run.fail(format!("{ext} ended {s}: {said}"));
                Rechecked::Done
            }
            _ => {
                super::timed_out(
                    run,
                    format!("{ext} was still running"),
                    format!("{ext} did not finish before the deadline"),
                );
                Rechecked::Done
            }
        }
    }

    fn cancel(&self, run: &Run, _: &Path) -> Option<Result<String, String>> {
        let target = run.outputs["command_id"].as_str()?;
        if run.state != "dispatched" {
            return None;
        }
        Some((|| {
            let line = self.line(&run.portal)?;
            if self.declared(line.as_ref(), &run.action)?["cancel"] != true {
                return Err(format!(
                    "connector {} does not stop {} runs (capabilities.actions.{}.cancel)",
                    self.connector, run.action, run.action
                ));
            }
            let reply = line.call(
                &self.connector,
                Call::new(
                    "cancel",
                    json!({"target": target, "reason": format!("cancel run {}", run.id)}),
                    PREVIEW_TIMEOUT,
                ),
            )?;
            if reply.status != "succeeded" {
                return Err(format!(
                    "connector {} did not take the cancel: {} {}",
                    self.connector,
                    reply.status,
                    serde_json::Value::from(reply.errors)
                ));
            }
            Ok(format!(
                "asked connector {} to stop the run",
                self.connector
            ))
        })())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::Approval;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    /// A line that answers from a script and remembers what it was asked.
    struct Fake {
        caps: Value,
        replies: Mutex<Vec<Reply>>,
        calls: Mutex<Vec<(String, Value)>>,
    }

    fn reply(status: &str, result: Value) -> Reply {
        Reply {
            command_id: "cmd_1".into(),
            status: status.into(),
            errors: vec![],
            result,
            external: None,
            progress: vec![],
            records: vec![],
        }
    }

    impl Line for Fake {
        fn capabilities(&self, _: &str) -> Result<Value, String> {
            Ok(self.caps.clone())
        }
        fn call(&self, _: &str, call: Call) -> Result<Reply, String> {
            let mut body = call.body.clone();
            body["idempotent"] = call.idempotent.into();
            self.calls.lock().unwrap().push((call.command.into(), body));
            Ok(self.replies.lock().unwrap().remove(0))
        }
    }

    fn fake(portal: &str, replies: Vec<Reply>) -> Arc<Fake> {
        let f = Arc::new(Fake {
            caps: json!({"actions": {"deploy": {"preview": true, "cancel": true}, "poke": {}}}),
            replies: Mutex::new(replies),
            calls: Mutex::default(),
        });
        line::install(portal, f.clone());
        f
    }

    fn ctx(portal: &str, action: &str) -> Context {
        Context {
            run_id: Some("run_5".into()),
            portal: portal.into(),
            action: action.into(),
            action_version: "sha256:1".into(),
            entity: json!({"id": "service:api"}),
            inputs: json!({"version": "1.4.0"}).as_object().unwrap().clone(),
            actor: "user:ana".into(),
            approved_by: vec![],
            related: Map::new(),
            grant: None,
            cwd: std::env::temp_dir(),
            plan: Some(json!({"to": "1.4.0"})),
            idempotent: false,
        }
    }

    fn exec() -> Connector {
        Connector {
            connector: "deployer".into(),
            identity: "user".into(),
        }
    }

    fn run(portal: &str, outputs: Value) -> Run {
        Run {
            id: "run_5".into(),
            action: "deploy".into(),
            action_version: "sha256:1".into(),
            entity: "service:api".into(),
            inputs: Map::new(),
            requested_by: "user:ana".into(),
            via: "cli".into(),
            portal: portal.into(),
            executor: "connector".into(),
            snapshot: "s".into(),
            effects: vec![],
            approval: Approval::default(),
            state: "dispatched".into(),
            events: vec![],
            outputs,
            error: None,
            verification: None,
            child: None,
            progress: vec![],
            deadline: None,
            held_before: false,
        }
    }

    const EFFECT: &str = r#"{"resource": "deployment:api", "operation": "update"}"#;

    #[test]
    fn a_preview_returns_the_connectors_effects_and_plan() {
        let f = fake(
            "conn-preview",
            vec![reply(
                "succeeded",
                json!({"effects": [serde_json::from_str::<Value>(EFFECT).unwrap()],
                    "warnings": ["slow"], "plan": {"to": "1.4.0"}}),
            )],
        );
        let p = exec().preview(&ctx("conn-preview", "deploy")).unwrap();
        assert!(p.executed);
        assert_eq!(
            (p.effects.len(), p.warnings.clone()),
            (1, vec!["slow".to_owned()])
        );
        assert_eq!(p.plan, Some(json!({"to": "1.4.0"})));
        let calls = f.calls.lock().unwrap();
        assert_eq!(calls[0].0, "preview");
        assert_eq!(
            calls[0].1["identity"],
            json!({"mode": "user", "principal": "user:ana"})
        );
        assert!(calls[0].1.get("run_id").is_none());
        drop(calls);

        // An action without its own preview checks the Seikika layer only; an unlisted one fails.
        let p = exec().preview(&ctx("conn-preview", "poke")).unwrap();
        assert!(!p.executed && p.warnings[0].contains("has no preview"));
        let e = exec().preview(&ctx("conn-preview", "rename")).unwrap_err();
        assert!(e.contains("does not list action rename"), "{e}");
        assert_eq!(f.calls.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_run_carries_the_plan_and_fails_on_effects_nobody_confirmed() {
        let confirmed = [serde_json::from_str::<Value>(EFFECT).unwrap()];
        let f = fake(
            "conn-run",
            vec![
                reply(
                    "succeeded",
                    json!({"outputs": {"url": "https://api"}, "effects": confirmed}),
                ),
                reply(
                    "succeeded",
                    json!({"effects": [{"resource": "dns:api", "operation": "update"}]}),
                ),
            ],
        );
        let mut c = ctx("conn-run", "deploy");
        c.idempotent = true;
        let out = exec().run(&c, &confirmed);
        assert_eq!(out.status, "succeeded", "{:?}", out.error);
        assert_eq!(out.outputs["url"], "https://api");
        assert_eq!(out.outputs["command_id"], "cmd_1");
        {
            let calls = f.calls.lock().unwrap();
            let body = &calls[0].1;
            assert_eq!(
                (body["run_id"].as_str(), body["plan"]["to"].as_str()),
                (Some("run_5"), Some("1.4.0"))
            );
            assert_eq!(body["idempotent"], true);
        }
        let out = exec().run(&c, &confirmed);
        assert_eq!(out.status, "failed");
        assert!(
            out.error
                .unwrap()
                .contains("did not confirm: update dns:api")
        );
    }

    #[test]
    fn a_tracked_run_stays_dispatched_until_its_record_ends() {
        let mut tracked = reply(
            "succeeded",
            json!({"tracks": {"kind": "deployment", "externalId": "deployment:88"}}),
        );
        tracked.external = Some(json!({"id": "dep_88"}));
        let state = |s: &str| {
            let mut r = reply("succeeded", json!({}));
            r.records = vec![json!({"kind": "deployment", "externalId": "deployment:88",
                "data": {"state": s, "outputs": {"url": "https://api"}, "error": "quota"}})];
            r
        };
        let f = fake(
            "conn-track",
            vec![
                tracked,
                state("running"),
                state("succeeded"),
                reply("succeeded", json!({})),
                state("failed"),
            ],
        );
        let out = exec().run(&ctx("conn-track", "deploy"), &[]);
        assert_eq!(out.status, "dispatched");
        assert_eq!(out.outputs["external"]["id"], "dep_88");
        let mut r = run("conn-track", out.outputs);
        let tmp = std::env::temp_dir();
        assert_eq!(exec().recheck(&mut r, false, &tmp), Rechecked::Done);
        assert_eq!(r.state, "dispatched");
        assert_eq!(exec().recheck(&mut r, false, &tmp), Rechecked::Verify);
        assert_eq!(r.outputs["url"], "https://api");
        {
            let calls = f.calls.lock().unwrap();
            assert_eq!(calls[1].0, "refresh");
            assert_eq!(calls[1].1["external_ids"], json!(["deployment:88"]));
        }

        // Cancel names the run's command; a record that ends `failed` fails the run.
        let mut r = run(
            "conn-track",
            json!({"command_id": "cmd_1",
            "tracks": {"kind": "deployment", "externalId": "deployment:88"}}),
        );
        let said = exec().cancel(&r, &tmp).unwrap().unwrap();
        assert_eq!(said, "asked connector deployer to stop the run");
        assert_eq!(f.calls.lock().unwrap()[3].1["target"], "cmd_1");
        assert_eq!(exec().recheck(&mut r, false, &tmp), Rechecked::Done);
        assert_eq!(r.state, "failed");
        assert!(r.error.unwrap().contains("ended failed: quota"));
    }

    /// `Once` with a connector written in shell: it registers, answers one preview and exits.
    #[test]
    #[cfg(unix)]
    fn once_starts_the_connector_for_each_command() {
        let dir = std::env::temp_dir().join(format!("seikika-once-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("connector.sh");
        write_executable(
            &script,
            r#"#!/bin/sh
echo '{"type":"register","connector":"deployer","version":"1","instance":"d-1","capabilities":{"actions":{"deploy":{"preview":true}}}}'
while read -r line; do
  case "$line" in
    *'"command":"preview"'*)
      id=$(printf '%s' "$line" | sed 's/.*"command_id":"\([^"]*\)".*/\1/')
      echo "{\"type\":\"ack\",\"command_id\":\"$id\"}"
      echo "{\"type\":\"complete\",\"command_id\":\"$id\",\"status\":\"succeeded\",\"effects\":[{\"resource\":\"deployment:api\",\"operation\":\"update\"}],\"plan\":{\"seen\":\"$SEIKIKA_CONNECTOR_CONFIG\"}}"
      ;;
    *'"command":"run"'*)
      id=$(printf '%s' "$line" | sed 's/.*"command_id":"\([^"]*\)".*/\1/')
      echo "{\"type\":\"ack\",\"command_id\":\"$id\"}"
      echo "{\"type\":\"complete\",\"command_id\":\"$id\",\"status\":\"succeeded\"}"
      ;;
  esac
done
"#,
        );
        let env = vec![
            ("PATH".to_owned(), std::env::var("PATH").unwrap_or_default()),
            ("SEIKIKA_CONNECTOR_CONFIG".to_owned(), "cfg".to_owned()),
        ];
        let spawn = line::Spawn {
            program: script.display().to_string(),
            env,
            kinds: vec![],
        };
        let connectors = BTreeMap::from([("deployer".to_owned(), spawn)]);
        line::install(
            "conn-once",
            Arc::new(line::Once::new(connectors, dir.clone())),
        );
        let p = exec().preview(&ctx("conn-once", "deploy")).unwrap();
        assert!(p.executed, "{:?}", p.warnings);
        assert_eq!(p.effects[0]["resource"], "deployment:api");
        assert_eq!(p.plan, Some(json!({"seen": "cfg"})));
        // Each process sees the run under its own run id, so a later cancel can name it.
        let out = exec().run(&ctx("conn-once", "deploy"), &[]);
        assert_eq!(out.status, "succeeded", "{:?}", out.error);
        assert_eq!(out.outputs["command_id"], "cmd_run5");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Writes an executable script through a child `sh`, so its write descriptor never opens
    /// in this process. Other tests here spawn processes from other threads: a fork that
    /// lands while this process holds the script open for writing keeps that descriptor
    /// until the child execs, and running the script then fails with `Text file busy`.
    #[cfg(unix)]
    fn write_executable(path: &std::path::Path, body: &str) {
        use std::io::Write;
        let mut child = std::process::Command::new("sh")
            .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "sh"])
            .arg(path)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(body.as_bytes())
            .unwrap();
        assert!(
            child.wait().unwrap().success(),
            "cannot write {}",
            path.display()
        );
    }
}
