//! A `ci:` host of `type: http` (docs/design/forges.md §4.7): a service that speaks the connector
//! protocol over [`crate::line::Push`] and bridges to a CI Seikika has no driver for (Buildkite,
//! Jenkins, Tekton, …). Each POST is `welcome` and one command; the service answers with its
//! `register` and its replies.
//!
//! - *Dispatch* is a `run` command carrying the same string inputs every CI gets, with the project
//!   and ref on its `entity`. A service that finishes at once completes with `outputs`; one that
//!   carries on completes with `tracks`, the record that reports the CI run.
//! - *Track* and *collect* refresh that record: its `data.state` (`running`, `succeeded`,
//!   `failed`, `cancelled`), and its `data.outputs.record`, the child's run record.
//! - *Cancel* is `cancel` for the run's command.
//!
//! The bearer token comes from the variable the host names, and is never written to a run record.

use super::{CiDriver, Tracked};
use crate::line::{Call, Push};
use serde_json::{Value, json};
use std::time::Duration;

/// How long the service may take to answer one POST.
const TIMEOUT: Duration = Duration::from_secs(60);

/// A project's runs on a protocol service.
#[derive(Debug, Clone)]
pub struct Service {
    /// The `ci:` host's name.
    pub host: String,
    pub url: String,
    pub token_env: Option<String>,
    pub project: String,
    pub git_ref: String,
}

/// The command id a run travels under: `cmd_` and the letters and digits of its id. Later
/// commands about it add a letter.
fn command_id(run_id: &str) -> String {
    let id: String = run_id.chars().filter(char::is_ascii_alphanumeric).collect();
    format!("cmd_{id}")
}

impl Service {
    fn line(&self) -> Push {
        Push {
            url: self.url.clone(),
            token_env: self.token_env.clone(),
            kinds: None,
        }
    }

    /// The run's result, `{status, outputs, error}`: the one dispatch returned, or what the
    /// tracked record says now. `None` while it runs.
    fn result(&self, outputs: &Value) -> Result<Option<Value>, String> {
        if outputs["result"].is_object() {
            return Ok(Some(outputs["result"].clone()));
        }
        let tracks = &outputs["tracks"];
        let (Some(kind), Some(ext)) = (tracks["kind"].as_str(), tracks["externalId"].as_str())
        else {
            return Err(format!("ci {}'s run names no tracked record", self.host));
        };
        let run_id = outputs["run_id"].as_str().unwrap_or_default();
        let reply = self.line().call(
            &format!("{}r", outputs["command_id"].as_str().unwrap_or("cmd_")),
            &Call::new(
                "refresh",
                json!({"kind": kind, "external_ids": [ext], "reason": format!("track run {run_id}")}),
                TIMEOUT,
            ),
        )?;
        let Some(data) = reply
            .records
            .iter()
            .find(|r| r["externalId"] == ext)
            .map(|r| &r["data"])
        else {
            return Err(format!("ci {} did not report {ext}", self.host));
        };
        Ok(match data["state"].as_str() {
            Some(s @ ("succeeded" | "failed" | "cancelled")) => Some(json!({"status": s,
                "outputs": data["outputs"], "error": data["error"]})),
            _ => None,
        })
    }
}

impl CiDriver for Service {
    fn kind(&self) -> &'static str {
        "http"
    }

    fn noun(&self) -> &'static str {
        "CI run"
    }

    fn url_key(&self) -> &'static str {
        "ci_run"
    }

    fn effect(&self) -> Value {
        json!({"resource": format!("ci:{}/{}", self.host, self.project),
            "operation": "dispatch", "ref": self.git_ref})
    }

    fn dispatch(&self, inputs: Value) -> Result<Value, String> {
        let s = |k: &str| inputs[k].as_str().unwrap_or_default().to_owned();
        let actor = s("requested_by");
        let identity = if actor.starts_with("user:") {
            json!({"mode": "user", "principal": actor})
        } else {
            json!({"mode": "service", "principal": "seikika"})
        };
        // A parent's retry of the same federated run is the same run.
        let run_id = match s("parent_run") {
            k if k.is_empty() => s("seikika_run"),
            k => k,
        };
        let cid = command_id(&s("seikika_run"));
        let body = json!({"run_id": run_id, "confirmed_effects": [], "action": s("action"),
            "action_version": "", "entity": {"id": format!("project:{}", self.project),
                "project": self.project, "ref": self.git_ref, "ci": self.host},
            "inputs": inputs, "identity": identity,
            "reason": format!("run {} in {}", s("action"), self.project)});
        let reply = self.line().call(&cid, &Call::new("run", body, TIMEOUT))?;
        let mut out = json!({"run_id": run_id, "command_id": cid, "project": self.project,
            "ref": self.git_ref,
            "dispatched_at": seikika_connect::hub::rfc3339(crate::run::now_secs())});
        if let Some(e) = &reply.external {
            out["external"] = e.clone();
        }
        match reply.result.get("tracks") {
            Some(t) if reply.status == "succeeded" => out["tracks"] = t.clone(),
            _ => {
                out["result"] = json!({"status": reply.status, "outputs": reply.result["outputs"],
                    "error": (reply.status != "succeeded").then(|| reply.error())});
            }
        }
        Ok(out)
    }

    fn track(&self, _: &str, outputs: &Value) -> Result<Option<Tracked>, String> {
        Ok(Some(match self.result(outputs)? {
            Some(r) => Tracked {
                status: "completed".into(),
                conclusion: Some(
                    if r["status"] == "succeeded" {
                        "success"
                    } else {
                        "failure"
                    }
                    .into(),
                ),
                url: r["outputs"]["url"]
                    .as_str()
                    .or(outputs["external"]["url"].as_str())
                    .map(str::to_owned),
            },
            None => Tracked {
                status: "in_progress".into(),
                conclusion: None,
                url: outputs["external"]["url"].as_str().map(str::to_owned),
            },
        }))
    }

    fn no_record(&self) -> Option<String> {
        Some(format!(
            "ci {}'s result carried no outputs.record",
            self.host
        ))
    }

    fn collect(&self, outputs: &Value) -> Result<Option<Value>, String> {
        Ok(self
            .result(outputs)?
            .map(|r| r["outputs"]["record"].clone())
            .filter(Value::is_object))
    }

    fn cancel(&self, outputs: &Value) -> Result<String, String> {
        let run_id = outputs["run_id"].as_str().unwrap_or_default();
        let target = outputs["command_id"].as_str().unwrap_or_default();
        self.line().call(
            &format!("{target}x"),
            &Call::new(
                "cancel",
                json!({"target": target, "reason": format!("cancel run {run_id}")}),
                TIMEOUT,
            ),
        )?;
        Ok(format!("asked ci {} to cancel the run", self.host))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ci::{Ci, fake};
    use crate::executor::{Context, Executor, Rechecked};
    use crate::run::Run;
    use serde_json::Map;

    fn service(url: String) -> Service {
        Service {
            host: "buildkite".into(),
            url,
            token_env: Some("PATH".into()),
            project: "acme/web".into(),
            git_ref: "main".into(),
        }
    }

    fn ctx() -> Context {
        Context {
            run_id: Some("run_7".into()),
            portal: "org".into(),
            action: "deploy".into(),
            action_version: "v1".into(),
            entity: json!({"id": "portal:web"}),
            inputs: serde_json::from_value(json!({"env": "staging"})).unwrap(),
            actor: "user:ann".into(),
            approved_by: vec![],
            related: Map::new(),
            grant: Some("g".into()),
            cwd: std::env::temp_dir(),
            plan: None,
            idempotent: false,
        }
    }

    fn register() -> Value {
        json!({"type": "register", "connector": "buildkite-bridge", "version": "1",
            "instance": "bk-1", "capabilities": {"refresh": {"build": ["external_ids"]}}})
    }

    /// A POST body: a `welcome`, then one valid command. Returns the command.
    fn command(body: &str) -> Value {
        let lines: Vec<Value> = body
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 2, "{body}");
        assert_eq!(lines[0]["type"], "welcome");
        assert!(
            lines[0]["features"]
                .as_array()
                .unwrap()
                .contains(&json!("actions"))
        );
        let problems = seikika_connect::core::check::problems(&lines[1], None);
        assert!(problems.is_empty(), "{}: {problems:?}", lines[1]);
        lines[1].clone()
    }

    #[test]
    fn a_federated_run_is_dispatched_tracked_and_read_back_from_its_record() {
        let record = json!({"id": "run_c1", "state": "succeeded", "verification": {"ok": true}});
        let (url, seen) = fake::serve(
            "/seikika",
            vec![(
                "POST /seikika",
                200,
                json!([register(),
                    {"type": "ack", "command_id": "cmd_run7", "external": {"id": "42", "url": "https://bk.acme.dev/builds/42"}},
                    {"type": "progress", "command_id": "cmd_run7", "message": "queued"},
                    {"type": "complete", "command_id": "cmd_run7", "status": "succeeded",
                     "tracks": {"kind": "build", "externalId": "build:42"}}]),
            )],
        );
        let ci = Ci {
            driver: Box::new(service(url.clone())),
            federated: Some("deploy".into()),
            clone: None,
            preview: None,
        };
        let out = ci.run(&ctx(), &[]);
        assert_eq!(out.status, "dispatched", "{:?}", out.error);
        assert_eq!(out.outputs["tracks"]["externalId"], "build:42");
        let mut run: Run = serde_json::from_value(json!({
            "id": "run_7", "action": "deploy", "action_version": "v1", "entity": "portal:web",
            "inputs": {}, "requested_by": "user:ann", "via": "cli", "portal": "org",
            "executor": "http", "snapshot": "s", "effects": [],
            "approval": {"required": false, "approvers": []}, "state": "dispatched",
            "events": [], "outputs": out.outputs}))
        .unwrap();

        let (url2, seen2) = fake::serve(
            "/seikika",
            vec![(
                "POST /seikika",
                200,
                json!([register(),
                    {"type": "record", "command_id": "cmd_run7r", "kind": "build", "externalId": "build:42",
                     "data": {"state": "succeeded", "outputs": {"url": "https://bk.acme.dev/builds/42", "record": record}}},
                    {"type": "complete", "command_id": "cmd_run7r", "status": "succeeded"}]),
            )],
        );
        let ci = Ci {
            driver: Box::new(service(url2)),
            ..ci
        };
        assert_eq!(
            ci.recheck(&mut run, false, &std::env::temp_dir()),
            Rechecked::Done
        );
        assert_eq!(run.state, "succeeded", "{:?}", run.error);
        assert_eq!(run.outputs["ci_run"], "https://bk.acme.dev/builds/42");
        assert_eq!(run.child.as_ref().unwrap()["id"], "run_c1");

        let sent = seen.lock().unwrap();
        let (_, token, body) = &sent[0];
        assert_eq!(token, &std::env::var("PATH").unwrap());
        let msg = command(body);
        let problems = seikika_connect::core::check::problems(&msg, None);
        assert!(problems.is_empty(), "{problems:?} in {msg}");
        assert_eq!(
            (
                &msg["command"],
                &msg["entity"]["project"],
                &msg["inputs"]["action"],
                &msg["identity"]["principal"]
            ),
            (
                &json!("run"),
                &json!("acme/web"),
                &json!("deploy"),
                &json!("user:ann")
            )
        );
        let asked = seen2.lock().unwrap();
        assert!(
            asked.len() >= 2,
            "track and collect each refresh the record"
        );
        for (_, _, body) in asked.iter() {
            let m = command(body);
            assert_eq!(
                (m["command"].as_str(), m["external_ids"][0].as_str()),
                (Some("refresh"), Some("build:42"))
            );
        }
    }

    #[test]
    fn a_result_at_once_a_missing_record_and_cancel() {
        let (url, seen) = fake::serve(
            "/seikika",
            vec![(
                "POST /seikika",
                200,
                json!([register(), {"type": "complete", "command_id": "cmd_run7", "status": "failed",
                    "errors": [{"code": "build_failed", "message": "red"}]},
                    {"type": "complete", "command_id": "cmd_run7x", "status": "succeeded"}]),
            )],
        );
        let s = service(url);
        let out = s
            .dispatch(json!({"seikika_run": "run_7", "action": "deploy"}))
            .unwrap();
        let t = s.track("run_7", &out).unwrap().unwrap();
        assert_eq!(
            (t.status.as_str(), t.conclusion.as_deref()),
            ("completed", Some("failure"))
        );
        assert_eq!(s.collect(&out).unwrap(), None);
        assert!(s.cancel(&out).unwrap().contains("buildkite"));
        let sent = seen.lock().unwrap();
        assert_eq!(sent.len(), 2, "the kept result is not asked for again");
        assert_eq!(command(&sent[0].2)["command"], "run");
        let cancel = command(&sent[1].2);
        assert_eq!(
            (cancel["command"].as_str(), cancel["target"].as_str()),
            (Some("cancel"), Some("cmd_run7"))
        );
    }

    #[test]
    fn a_service_that_does_not_register_or_complete_fails_the_dispatch() {
        let (url, _) = fake::serve("/seikika", vec![("POST /seikika", 200, json!([]))]);
        let e = service(url.clone())
            .dispatch(json!({"seikika_run": "run_7"}))
            .unwrap_err();
        assert!(e.contains("no messages"), "{e}");
        let (url, _) = fake::serve(
            "/seikika",
            vec![("POST /seikika", 200, json!([register()]))],
        );
        let e = service(url)
            .dispatch(json!({"seikika_run": "run_7"}))
            .unwrap_err();
        assert!(e.contains("without completing"), "{e}");
    }
}
