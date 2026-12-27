//! Preview and delegate explicitly configured Port actions with an at-most-once submission journal.

use crate::catalog::{RUN, identifier, key, segment};
use crate::client::{Failure, PortApi, path};
use reqwest::{Method, Url};
use seikika_connect::sdk::Out;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Binding {
    pub identifier: String,
    #[serde(default)]
    remote: Remote,
    trigger_node: Option<String>,
    unversioned_trigger: Option<UnversionedTrigger>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UnversionedTrigger {
    expected_version: String,
}

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Remote {
    #[default]
    Action,
    Workflow,
}

impl Remote {
    fn collection(self) -> &'static str {
        match self {
            Self::Action => "actions",
            Self::Workflow => "workflows",
        }
    }

    fn envelope(self) -> &'static str {
        match self {
            Self::Action => "run",
            Self::Workflow => "workflowRun",
        }
    }
}

pub struct Delegation {
    installation: String,
    bindings: BTreeMap<String, Binding>,
    journal: Option<PathBuf>,
    ui: Option<Url>,
}

impl Delegation {
    pub fn new(
        installation: String,
        bindings: BTreeMap<String, Binding>,
        journal: Option<PathBuf>,
        ui: Option<Url>,
    ) -> Result<Self, String> {
        if bindings.iter().any(|(name, b)| {
            !segment(name)
                || !segment(&b.identifier)
                || b.trigger_node
                    .as_deref()
                    .is_some_and(|n| !segment(n) || b.remote == Remote::Action)
                || b.unversioned_trigger.as_ref().is_some_and(|trigger| {
                    b.remote != Remote::Workflow || !segment(&trigger.expected_version)
                })
        }) {
            return Err("invalid Port action binding".into());
        }
        if !bindings.is_empty() {
            let dir = journal
                .as_ref()
                .filter(|p| p.is_absolute())
                .ok_or("Port actions require an absolute journalDir on persistent storage")?;
            if !dir.is_dir() {
                return Err("Port journalDir must be an existing directory".into());
            }
        }
        Ok(Self {
            installation,
            bindings,
            journal,
            ui,
        })
    }

    pub fn capabilities(&self) -> Value {
        // The executor checks capabilities before delivering a run. Keep blocked workflows
        // registered so old receipts can still reconcile after an operator disables submission.
        Value::Object(
            self.bindings
                .keys()
                .map(|name| (name.clone(), json!({"preview": true, "cancel": false})))
                .collect(),
        )
    }

    async fn plan(&self, api: &mut PortApi, command: &Value) -> Result<Value, String> {
        if command["identity"]["mode"] != "service" {
            return Err("Port delegation requires executor identity: service".into());
        }
        let name = command["action"].as_str().ok_or("no action name")?;
        let binding = self
            .bindings
            .get(name)
            .ok_or("Port action is not configured")?;
        if command["entity"]["portInstallation"]
            .as_str()
            .is_some_and(|i| i != self.installation)
        {
            return Err("this entity belongs to a different Port installation".into());
        }
        if !command["inputs"].is_object() {
            return Err("Port action inputs must be an object".into());
        }
        let id = &binding.identifier;
        if binding.remote == Remote::Workflow {
            return self.workflow_plan(api, binding, command).await;
        }
        let body = api
            .request(Method::GET, &["actions", id], &[], None, "get action", true)
            .await
            .map_err(|e| e.message)?;
        let action = &body["action"];
        if identifier(action).ok() != Some(id) || action["trigger"]["type"] != "self-service" {
            return Err("Port did not return the configured self-service action".into());
        }
        let trigger = &action["trigger"];
        let operation = trigger["operation"]
            .as_str()
            .filter(|op| matches!(*op, "CREATE" | "DAY-2" | "DELETE"))
            .ok_or("Port action has an unsupported operation")?;
        let blueprint = trigger["blueprintIdentifier"].as_str();
        let entity = if let Some(blueprint) = blueprint.filter(|_| operation != "CREATE") {
            let target = &command["entity"];
            if target["portInstallation"] != self.installation
                || target["portBlueprint"] != blueprint
            {
                return Err(
                    "this entity belongs to a different Port installation or blueprint".into(),
                );
            }
            let id = target["portIdentifier"]
                .as_str()
                .filter(|s| segment(s))
                .ok_or("entity has no valid Port identifier")?;
            crate::catalog::entity(api, blueprint, id)
                .await
                .map_err(|e| e.message)?;
            Some(id)
        } else {
            None
        };
        // Operators declare the Seikika input schema. Port enforces its dynamic JQ inputs,
        // defaults, and approval rules when it accepts the run.
        let properties = command["inputs"]
            .as_object()
            .ok_or("Port action inputs must be an object")?;
        if let Some(fields) = trigger["userInputs"]["properties"].as_object()
            && properties.keys().any(|k| !fields.contains_key(k))
        {
            return Err("an input is absent from the Port action definition".into());
        }
        Ok(
            json!({"installation": self.installation, "action": id, "entity": entity, "blueprint": blueprint,
            "operation": operation, "remote": "actions", "definition": digest(action), "inputs": digest(&command["inputs"])}),
        )
    }

    async fn workflow_plan(
        &self,
        api: &mut PortApi,
        binding: &Binding,
        command: &Value,
    ) -> Result<Value, String> {
        let trigger = binding.unversioned_trigger.as_ref().ok_or(
            "Port workflow submission is disabled because Port cannot start a specific version",
        )?;
        let id = &binding.identifier;
        let body = api
            .request(
                Method::GET,
                &["workflows", id],
                &[],
                None,
                "get workflow",
                true,
            )
            .await
            .map_err(|e| e.message)?;
        let workflow = &body["workflow"];
        if identifier(workflow).ok() != Some(id) {
            return Err("Port returned a different workflow".into());
        }
        let version = workflow["workflowVersionIdentifier"]
            .as_str()
            .filter(|s| segment(s))
            .ok_or("Port workflow has no version")?;
        if version != trigger.expected_version {
            return Err(
                "Port workflow version differs from unversionedTrigger.expectedVersion".into(),
            );
        }
        if let Some(node) = &binding.trigger_node
            && !workflow["nodes"]
                .as_array()
                .is_some_and(|nodes| nodes.iter().any(|n| n["identifier"] == *node))
        {
            return Err("Port workflow does not contain the configured trigger node".into());
        }
        Ok(
            json!({"installation": self.installation, "action": id, "remote":"workflows",
            "operation":"WORKFLOW", "version":version, "trigger":binding.trigger_node,
            "inputs":digest(&command["inputs"])}),
        )
    }

    fn effect(&self, plan: &Value) -> Value {
        let action = plan["action"].as_str().unwrap_or_default();
        let target = match (plan["blueprint"].as_str(), plan["entity"].as_str()) {
            (Some(blueprint), Some(entity)) => format!("/{}/{}", key(blueprint), key(entity)),
            (Some(blueprint), _) => format!("/{}", key(blueprint)),
            _ => String::new(),
        };
        let category = if plan["remote"] == "workflows" {
            "workflow"
        } else {
            "action"
        };
        let operation = match plan["operation"].as_str() {
            Some("CREATE") => "create",
            Some("DELETE") => "delete",
            _ => "update",
        };
        json!({"resource": format!("port:{}/{category}/{}{target}", self.installation, key(action)),
            "operation": operation, "detail": format!("Run the Port {category} {action}")})
    }

    pub async fn preview(&self, api: &mut PortApi, command: &Value, out: &mut Out) {
        match self.plan(api, command).await {
            Ok(plan) => {
                out.effect(self.effect(&plan));
                out.warning("Port runs the action with the configured Port machine credentials. Port controls approval and execution.");
                if plan["remote"] == "workflows" {
                    out.warning("Port can start a different workflow version if the workflow is edited during submission. Use this binding only for low-risk workflows.");
                }
                out.plan(plan);
            }
            Err(reason) => out.blocker(&reason),
        }
    }

    pub async fn run(
        &self,
        api: &mut PortApi,
        command: &Value,
        out: &mut Out,
    ) -> Result<(), String> {
        let plan = &command["plan"];
        let name = command["action"].as_str().ok_or("no action name")?;
        let action = self
            .bindings
            .get(name)
            .ok_or("Port action is not configured")?;
        let run = command["run_id"]
            .as_str()
            .filter(|s| segment(s))
            .ok_or("no valid Seikika run ID")?;
        let effect = self.effect(plan);
        if plan["installation"] != self.installation
            || plan["action"] != action.identifier
            || plan["remote"] != action.remote.collection()
            || plan["inputs"] != digest(&command["inputs"])
            || command["identity"]["mode"] != "service"
            || !command["confirmed_effects"]
                .as_array()
                .is_some_and(|confirmed| {
                    confirmed.iter().any(|e| {
                        e["operation"] == effect["operation"] && e["resource"] == effect["resource"]
                    })
                })
        {
            return Err("Port run does not match the confirmed preview".into());
        }

        let dir = self
            .journal
            .as_deref()
            .ok_or("Port run journal is unavailable")?;
        let journal = Journal::new(dir, &self.installation, run, plan);
        let item = if let Some(id) = journal.accepted()? {
            self.fetch_run(api, action.remote, &id)
                .await
                .map_err(|e| e.message)?
        } else {
            if self.plan(api, command).await? != *plan {
                return Err("Port action or target changed since preview; preview again".into());
            }
            let (body, query) = submission(action, plan, &command["inputs"]);
            journal.reserve()?;
            let answer = api.request(Method::POST, &[action.remote.collection(), &action.identifier, "runs"],
                &query.iter().map(|(k,v)| (*k,v.as_str())).collect::<Vec<_>>(), Some(&body), "start action", false).await.map_err(|e| format!(
                    "{}. Submission is reserved; reconcile it in Port before starting a new Seikika run.", e.message
                ))?;
            let item = answer[action.remote.envelope()].clone();
            let id = run_id(action.remote, &item).map_err(|e| e.message)?;
            if action.remote == Remote::Action && item["action"]["identifier"] != action.identifier
            {
                return Err(
                    "Port returned a run for a different action; submission is reserved".into(),
                );
            }
            journal.commit(id)?;
            item
        };
        let id = run_id(action.remote, &item).map_err(|e| e.message)?;
        if action.remote == Remote::Workflow && item["workflowVersionIdentifier"] != plan["version"]
        {
            out.external(id, None);
            return Err(format!(
                "Port started a different workflow version. Inspect Port workflow run {id}."
            ));
        }
        let record = run_record(action.remote, &item).map_err(|e| e.message)?;
        let state = record["state"].as_str().unwrap_or("unknown");
        let suffix = match action.remote {
            Remote::Action => key(id),
            Remote::Workflow => format!("workflow/{}", key(id)),
        };
        let tracked = format!("port:{}/{suffix}", self.installation);
        let url = self
            .ui
            .as_ref()
            .filter(|_| action.remote == Remote::Action)
            .map(|ui| path(ui, &["self-serve"]));
        out.effect(effect);
        out.external(id, url.as_ref().map(Url::as_str));
        out.output("portRunId", json!(id));
        out.log(
            "info",
            &format!("Port {} delegated action state: {state}", self.installation),
        );
        out.record(RUN, &tracked, record);
        out.tracks(RUN, &tracked);
        Ok(())
    }

    pub async fn fetch_run(
        &self,
        api: &mut PortApi,
        remote: Remote,
        id: &str,
    ) -> Result<Value, Failure> {
        let answer = api
            .request(
                Method::GET,
                &[remote.collection(), "runs", id],
                &[],
                None,
                "get action run",
                true,
            )
            .await?;
        let run = answer[remote.envelope()].clone();
        if run_id(remote, &run)? != id {
            return Err("Port returned a different run".into());
        }
        Ok(run)
    }
}

fn submission(
    binding: &Binding,
    plan: &Value,
    inputs: &Value,
) -> (Value, Vec<(&'static str, String)>) {
    if binding.remote == Remote::Workflow {
        let query = binding
            .trigger_node
            .iter()
            .map(|node| ("trigger_node", node.clone()))
            .collect();
        return (json!({"inputs": inputs}), query);
    }
    let mut body = json!({"properties": inputs});
    if let Some(id) = plan["entity"].as_str() {
        body["entity"] = json!(id);
    }
    (body, Vec::new())
}

fn digest(value: &Value) -> String {
    Sha256::digest(value.to_string())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn run_id(remote: Remote, item: &Value) -> Result<&str, Failure> {
    let field = if remote == Remote::Workflow {
        "identifier"
    } else {
        "id"
    };
    item[field]
        .as_str()
        .filter(|s| segment(s))
        .ok_or("Port run response has no ID; submission may have occurred".into())
}

pub fn run_record(remote: Remote, run: &Value) -> Result<Value, Failure> {
    let state = match (remote, run["status"].as_str(), run["result"].as_str()) {
        (Remote::Action, Some("SUCCESS"), _)
        | (Remote::Workflow, Some("COMPLETED"), Some("SUCCESS")) => "succeeded",
        (Remote::Action, Some("FAILURE"), _)
        | (Remote::Workflow, Some("COMPLETED"), Some("FAILED")) => "failed",
        (Remote::Action, Some("CANCELED" | "CANCELLED"), _)
        | (Remote::Workflow, Some("COMPLETED"), Some("CANCELLED")) => "cancelled",
        (_, Some("WAITING_FOR_APPROVAL" | "PENDING" | "WAITING_FOR_INPUT"), _) => "pending",
        (Remote::Action, Some("IN_PROGRESS"), _) if run["pendingExecution"] == true => "pending",
        (_, Some("IN_PROGRESS" | "CANCELLING"), _) => "running",
        _ => return Err("Port returned an unsupported action run status".into()),
    };
    Ok(json!({"portRunId": run_id(remote, run)?, "portStatus": run["status"], "state": state}))
}

struct Journal {
    marker: PathBuf,
    receipt: PathBuf,
    proof: String,
}

impl Journal {
    fn new(dir: &Path, installation: &str, run: &str, plan: &Value) -> Self {
        let key = digest(&json!([installation, run]));
        Self {
            marker: dir.join(format!("{key}.reserved")),
            receipt: dir.join(format!("{key}.json")),
            proof: digest(plan),
        }
    }

    fn accepted(&self) -> Result<Option<String>, String> {
        match fs::read(&self.receipt) {
            Ok(bytes) => {
                let data: Value = serde_json::from_slice(&bytes)
                    .map_err(|_| "invalid Port run journal receipt")?;
                if data["proof"] != self.proof {
                    return Err("Port run ID was already used for a different plan".into());
                }
                let id = data["id"]
                    .as_str()
                    .filter(|s| segment(s))
                    .ok_or("invalid Port run journal ID")?;
                Ok(Some(id.into()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err("could not read Port run journal".into()),
        }
    }

    fn reserve(&self) -> Result<(), String> {
        let file = OpenOptions::new().write(true).create_new(true).open(&self.marker).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "Port submission already reserved; check the existing run in Port before starting a new run".to_owned()
            } else {
                format!("could not write to journalDir, so nothing was sent to Port: {e}")
            }
        })?;
        file.sync_all()
            .map_err(|_| "could not sync Port run reservation")?;
        self.sync_directory()
    }

    fn commit(&self, id: &str) -> Result<(), String> {
        let tmp = self.receipt.with_extension("tmp");
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|_| "could not open Port run receipt; submission is reserved")?;
        writeln!(file, "{}", json!({"id": id, "proof": self.proof}))
            .and_then(|_| file.sync_all())
            .and_then(|_| fs::rename(tmp, &self.receipt))
            .map_err(|_| "could not commit Port run receipt; submission is reserved")?;
        self.sync_directory()
    }

    fn sync_directory(&self) -> Result<(), String> {
        #[cfg(unix)]
        File::open(self.marker.parent().expect("journal parent"))
            .and_then(|dir| dir.sync_all())
            .map_err(|_| "could not sync Port journal directory")?;
        Ok(())
    }
}
