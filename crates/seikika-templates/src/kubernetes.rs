//! The template actions that apply a manifest to a Kubernetes cluster, as `kubectl apply` does:
//! `cnoe:kubernetes:apply` and `kube:apply` of CNOE's portal, `kube:apply` of
//! `@devangelista/backstage-scaffolder-kubernetes`, and `kubernetes:apply`.
//!
//! Each object is sent with server-side apply, so the cluster itself says what the manifest breaks. A
//! preview asks it with a dry run.

use crate::service::{Answer, Service};
use crate::step::{self, Context, Doer, Does, Input, Made, blocked, carry_out, effect_on, segment};
use crate::{Stop, only};
use reqwest::Method;
use seikika_connect::sdk::Out;
use seikika_scaffold::publish::Files;
use seikika_scaffold::run::{Outputs, documents};
use seikika_scaffold::{Change, File, Operation};
use serde_json::{Map, Value, json};

/// The name that the cluster keeps for who set a field.
const MANAGER: &str = "fieldManager=seikika&force=true";
/// Who `kubectl apply` says that it is. A field of its that a manifest no longer has is removed.
const KUBECTL: &str = "kubectl-client-side-apply";
/// More objects than a template that one person approves should have.
const MOST: usize = 100;
const INPUTS: [&str; 6] = [
    "manifest",
    "manifestString",
    "manifestObject",
    "manifestPath",
    "namespaced",
    "clusterName",
];

/// One cluster that templates can change.
#[derive(Clone)]
pub struct Cluster {
    /// What a template calls it in `clusterName`.
    name: String,
    service: Service,
    /// The namespaces that templates can change. `None` leaves that to the token.
    namespaces: Option<Vec<String>>,
}

/// One object, and where it goes.
struct Apply {
    /// The address of its kind, or of the object itself when it has a name.
    path: String,
    named: bool,
    object: Value,
    /// Who owned the fields so far, with this module in the place of `kubectl`.
    managed: Option<Value>,
}

impl Apply {
    async fn send(&self, service: &Service, dry: bool) -> Result<Answer, String> {
        let dry = if dry { "&dryRun=All" } else { "" };
        let path = format!("{}?{MANAGER}{dry}", self.path);
        let body = self.object.to_string().into_bytes();
        match self.named {
            // JSON is YAML too.
            true => {
                let body = Some(("application/apply-patch+yaml", body));
                service.send(Method::PATCH, &path, body).await
            }
            false => {
                let path = path.replace("&force=true", "");
                let body = Some(("application/json", body));
                service.send(Method::POST, &path, body).await
            }
        }
    }
}

impl Cluster {
    /// Read `{"url", "token", "ca"?, "namespaces"?}`.
    pub fn parse(at: &str, name: &str, fields: &Map<String, Value>) -> Result<Cluster, String> {
        only(at, fields, &["url", "token", "ca", "namespaces"])?;
        let namespaces = match fields.get("namespaces") {
            None | Some(Value::Null) => None,
            Some(listed) => Some(
                serde_json::from_value(listed.clone())
                    .map_err(|_| format!("{at}.namespaces must list names"))?,
            ),
        };
        Ok(Cluster {
            name: name.to_owned(),
            service: Service::parse(at, fields, "Bearer")?,
            namespaces,
        })
    }

    pub fn token(&self) -> &str {
        self.service.token()
    }

    /// The objects of a step's manifest.
    fn objects(operation: &Operation) -> Result<Vec<Value>, Stop> {
        let input = Input(&operation.input);
        // `kube:apply` takes a person's own token in Backstage, and `kubernetes:apply` a kubeconfig.
        let mut given = operation.input.as_object().into_iter().flatten();
        if let Some((key, _)) =
            given.find(|(key, value)| !INPUTS.contains(&key.as_str()) && !value.is_null())
        {
            return blocked(format!("its input {key} is not supported"));
        }
        let text = input.text("manifestString").or(input.text("manifest"));
        let file = operation.files.iter().flatten().next();
        let documents = match (text, &input.0["manifestObject"], file) {
            (Some(text), ..) => documents(text),
            (None, object @ Value::Object(_), _) => Ok(vec![object.clone()]),
            (.., Some((_, Change::Write(File::Regular { content, .. })))) => {
                documents(&String::from_utf8_lossy(content))
            }
            _ => return blocked("the step needs a manifest".into()),
        };
        let documents = documents
            .map_err(|e| Stop::Blocked(vec![format!("its manifest is not valid YAML: {e}")]))?;
        let mut objects = vec![];
        for document in documents {
            match document["items"].as_array() {
                Some(items) if document["kind"] == "List" => objects.extend(items.iter().cloned()),
                _ => objects.push(document),
            }
        }
        match objects.len() {
            0 => blocked("its manifest holds no object".into()),
            1..=MOST => Ok(objects),
            _ => blocked(format!("its manifest holds more than {MOST} objects")),
        }
    }

    /// What the cluster answered. It repeats values, which nobody should see of a Secret.
    fn said(&self, answer: &Answer, kind: &str) -> String {
        let reason = answer.body["reason"].as_str().unwrap_or_default();
        let said = match kind {
            "Secret" => format!("HTTP {} {reason} for a Secret", answer.status),
            _ => answer.problem(),
        };
        format!("the cluster {}: {said}", self.name)
    }

    /// Where an object goes, and what a requester confirms for it.
    async fn change(
        &self,
        mut object: Value,
        made: &mut Made,
        preview: bool,
    ) -> Result<step::Act<Apply>, Stop> {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let (version, kind) = (text(&object["apiVersion"]), text(&object["kind"]));
        let metadata = object["metadata"].as_object();
        let metadata = metadata.filter(|_| !version.is_empty() && !kind.is_empty());
        let Some(metadata) = metadata else {
            return blocked("each object needs apiVersion, kind and metadata".into());
        };
        let in_metadata = |key: &str| metadata.get(key).map(text).unwrap_or_default();
        let (name, start) = (in_metadata("name"), in_metadata("generateName"));
        let named = start.is_empty();
        if named && name.is_empty() {
            return blocked(format!("the {kind} has no name"));
        }
        let asked = in_metadata("namespace");
        let parts: Vec<String> = version.split('/').map(segment).collect();
        let api = match parts.as_slice() {
            [version] => format!("/api/{version}"),
            _ => format!("/apis/{}", parts.join("/")),
        };
        let known = self.service.get(&api).await?;
        let resources = known.body["resources"].as_array().into_iter().flatten();
        let resource = resources
            .filter(|r| r["kind"] == kind.as_str())
            .find(|r| r["name"].as_str().is_some_and(|name| !name.contains('/')));
        let resource = match resource {
            Some(resource) => resource,
            None if known.succeeded() || known.status == 404 => {
                return blocked(format!(
                    "the cluster {} has no kind {kind} in {version}",
                    self.name
                ));
            }
            None => return Err(Stop::Failed(self.said(&known, ""))),
        };
        let namespace = match (resource["namespaced"] == true, asked.as_str()) {
            (false, _) => None,
            (true, "") => Some("default".to_owned()),
            (true, asked) => Some(asked.to_owned()),
        };
        if let Some(allowed) = &self.namespaces {
            let named = namespace.as_deref();
            // A namespace is one of the few things outside of any, and its name says which it is.
            let named = named.or((kind == "Namespace" && version == "v1").then_some(name.as_str()));
            if !named.is_some_and(|n| allowed.iter().any(|a| a == n)) {
                return blocked(format!(
                    "it changes {kind} {name}{start} in {}, and only the namespaces {} are allowed",
                    named.unwrap_or("the whole cluster"),
                    allowed.join(", ")
                ));
            }
        }
        if let Some(namespace) = &namespace {
            object["metadata"]["namespace"] = json!(namespace);
        }
        let place = namespace.as_deref().unwrap_or("-");
        let within = namespace
            .as_deref()
            .map_or(String::new(), |n| format!("/namespaces/{}", segment(n)));
        let plural = segment(resource["name"].as_str().unwrap_or_default());
        let collection = format!("{api}{within}/{plural}");
        let id = format!(
            "kubernetes:{}/{version}/{kind}/{place}/{name}{start}",
            self.name
        );
        let path = match named {
            true => format!("{collection}/{}", segment(&name)),
            false => collection,
        };
        // A cluster fills a new namespace by itself, such as with the ServiceAccount `default`.
        let fresh = namespace
            .as_ref()
            .is_some_and(|n| made.namespaces.contains(&format!("{}/{n}", self.name)));
        let (mut there, mut managed) = (made.applied.contains(&id), None);
        if named && !there && !fresh {
            let found = self.object(&path, &kind).await?;
            managed = found.as_ref().and_then(taken_over);
            there = found.is_some();
        }
        if kind == "Namespace" && version == "v1" && !there {
            made.namespaces.insert(format!("{}/{name}", self.name));
        }
        let todo = Apply {
            path,
            named,
            object,
            managed,
        };
        if preview {
            self.try_out(&todo, &kind, &format!("{name}{start}"), made)
                .await?;
        }
        made.applied.insert(id.clone());
        let (does, verb) = match there {
            true => (Does::Update, "Update"),
            false => (Does::Create, "Create"),
        };
        let place = namespace.map_or(String::new(), |n| format!(" in the namespace {n}"));
        let detail = format!(
            "{verb} the {kind} {name}{start}{place} of the cluster {}",
            self.name
        );
        Ok(step::Act {
            effect: effect_on(id, does, shown(&todo.object), detail),
            must: true,
            todo,
        })
    }

    async fn object(&self, path: &str, kind: &str) -> Result<Option<Value>, Stop> {
        let found = self.service.get(path).await?;
        match found.status {
            200 => Ok(Some(found.body)),
            404 => Ok(None),
            _ => Err(Stop::Failed(self.said(&found, kind))),
        }
    }

    /// Ask the cluster what it says to a change, before an earlier step has changed anything.
    async fn try_out(
        &self,
        change: &Apply,
        kind: &str,
        name: &str,
        made: &mut Made,
    ) -> Result<(), Stop> {
        let answer = change.send(&self.service, true).await?;
        match answer.status {
            200..=299 => Ok(()),
            // An earlier step, another object or another tool may bring it.
            404 if answer.body["details"]["kind"] == "namespaces" => {
                made.warnings.push(format!(
                    "the cluster {} cannot check {kind} {name} yet: {}",
                    self.name,
                    self.said(&answer, kind)
                ));
                Ok(())
            }
            _ => blocked(self.said(&answer, kind)),
        }
    }

    pub async fn step(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        made: &mut Made,
        out: Option<&mut Out>,
    ) -> Result<Outputs, Stop> {
        let mut acts = vec![];
        for object in Self::objects(operation)? {
            let preview = context.confirmed.is_none();
            acts.push(self.change(object, made, preview).await?);
        }
        carry_out(self, context, acts, vec![], made, out).await
    }
}

/// The change that gives the fields of `kubectl apply` to this module, as `kubectl apply
/// --server-side` takes them over. Nothing once this module has fields of its own.
fn taken_over(object: &Value) -> Option<Value> {
    let entries = object["metadata"]["managedFields"].as_array()?;
    let own = |entry: &Value| entry["manager"] == "seikika" && entry["operation"] == "Apply";
    let old = entries
        .iter()
        .position(|entry| entry["manager"] == KUBECTL)?;
    if entries.iter().any(own) {
        return None;
    }
    let mut entries = entries.clone();
    entries[old]["manager"] = json!("seikika");
    entries[old]["operation"] = json!("Apply");
    Some(json!([
        {"op": "replace", "path": "/metadata/managedFields", "value": entries},
        {"op": "replace", "path": "/metadata/resourceVersion",
         "value": object["metadata"]["resourceVersion"]},
    ]))
}

/// An object as people see it: without what a Secret holds.
fn shown(object: &Value) -> Value {
    let mut shown = object.clone();
    if object["kind"] == "Secret" {
        for key in ["data", "stringData"] {
            for value in shown[key].as_object_mut().into_iter().flatten() {
                *value.1 = json!("***");
            }
        }
        for key in ["data", "stringData"] {
            if !shown[key].is_object() && !shown[key].is_null() {
                shown[key] = json!("***");
            }
        }
        // `kubectl` keeps the whole object in one.
        if let Some(notes) = shown["metadata"]["annotations"].as_object_mut() {
            notes.remove("kubectl.kubernetes.io/last-applied-configuration");
        }
    }
    shown
}

impl Doer<Apply> for Cluster {
    fn files<'a>(&self, _: &'a Apply) -> Option<&'a Files> {
        None
    }

    async fn act(
        &self,
        todo: Apply,
        made: &mut Made,
        _: &mut Outputs,
        _: &mut Out,
    ) -> Result<bool, String> {
        let kind = todo.object["kind"].as_str().unwrap_or_default();
        if let Some(managed) = &todo.managed {
            let body = Some((
                "application/json-patch+json",
                managed.to_string().into_bytes(),
            ));
            let taken = self.service.send(Method::PATCH, &todo.path, body).await?;
            if !taken.succeeded() {
                return Err(self.said(&taken, kind));
            }
            made.begun = true;
        }
        let answer = todo.send(&self.service, false).await?;
        match answer.succeeded() {
            true => Ok(true),
            false => Err(self.said(&answer, kind)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_not_shown() {
        let secret = json!({"kind": "Secret", "stringData": {"password": "hunter2"},
            "metadata": {"name": "a", "annotations": {
                "kubectl.kubernetes.io/last-applied-configuration": "hunter2",
                "kubernetes.io/service-account.name": "admin"}}});
        let text = shown(&secret).to_string();
        assert!(!text.contains("hunter2") && text.contains("password") && text.contains("admin"));
        assert_eq!(
            shown(&json!({"kind": "Secret", "data": "hunter2"}))["data"],
            "***"
        );
        let map = json!({"kind": "ConfigMap", "data": {"a": "b"}});
        assert_eq!(shown(&map), map);
    }

    #[test]
    fn a_manifest_holds_every_document_and_list() {
        let text = "a: &x {k: 1}\nb: {<<: *x}\n---\n---\nkind: List\nitems: [{n: 1}, {n: 2}]\n";
        let operation = Operation {
            step: "s".into(),
            action: "kube:apply".into(),
            input: json!({"manifest": text, "namespaced": true}),
            files: None,
        };
        let found = Cluster::objects(&operation).map_err(|_| ()).unwrap();
        assert_eq!(
            found,
            [
                json!({"a": {"k": 1}, "b": {"k": 1}}),
                json!({"n": 1}),
                json!({"n": 2})
            ]
        );
        let token = json!({"manifest": "a: 1", "token": "t"});
        let operation = Operation {
            input: token,
            ..operation
        };
        assert!(Cluster::objects(&operation).is_err());
    }
}
