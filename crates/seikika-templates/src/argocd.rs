//! The template actions that create an Argo CD application: `argocd:create-resources` of
//! `@roadiehq/scaffolder-backend-argocd` 1.9, and `cnoe:create-argocd-app` of CNOE's portal.
//!
//! What they send follows `@roadiehq/backstage-plugin-argo-cd-backend` 4.9.

use crate::service::{Answer, Service};
use crate::step::{self, Context, Doer, Does, Input, Made, blocked, carry_out, effect_on, segment};
use crate::{Stop, only};
use reqwest::Method;
use seikika_connect::sdk::Out;
use seikika_scaffold::Operation;
use seikika_scaffold::publish::{ARGO_CD, Files};
use seikika_scaffold::run::Outputs;
use serde_json::{Map, Value, json};

const FINALIZER: &str = "resources-finalizer.argocd.argoproj.io";
/// The cluster that Argo CD itself runs in.
const OWN_CLUSTER: &str = "https://kubernetes.default.svc";
/// What Backstage's `argocd.projectSettings` can add to a new project.
const PROJECT: [&str; 4] = [
    "clusterResourceBlacklist",
    "clusterResourceWhitelist",
    "namespaceResourceBlacklist",
    "namespaceResourceWhitelist",
];

/// One Argo CD that templates can create applications in.
#[derive(Clone)]
pub struct ArgoCd {
    /// What a template calls it in `argoInstance`.
    name: String,
    service: Service,
    project: Map<String, Value>,
}

/// An application or project to create.
struct Create {
    path: &'static str,
    body: Value,
}

impl ArgoCd {
    /// Read `{"url", "token", "ca"?, "projectSettings"?}`.
    pub fn parse(at: &str, name: &str, fields: &Map<String, Value>) -> Result<ArgoCd, String> {
        only(at, fields, &["url", "token", "ca", "projectSettings"])?;
        let project = match fields.get("projectSettings") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(settings)) => settings.clone(),
            _ => return Err(format!("{at}.projectSettings must be an object")),
        };
        only(&format!("{at}.projectSettings"), &project, &PROJECT)?;
        Ok(ArgoCd {
            name: name.to_owned(),
            service: Service::parse(at, fields, "Bearer")?,
            project,
        })
    }

    pub fn token(&self) -> &str {
        self.service.token()
    }

    /// Create it unless it is there already with the same settings.
    async fn wanted(
        &self,
        (kind, name): (&'static str, &str),
        body: Value,
        made: &mut Made,
    ) -> Result<Option<step::Act<Create>>, Stop> {
        let path = match kind {
            "project" => "/api/v1/projects",
            _ => "/api/v1/applications",
        };
        let id = format!("argocd:{}/{kind}/{name}", self.name);
        // What an earlier step of this template brings.
        let mut there = made.argocd.get(&id).cloned();
        if there.is_none() {
            let found = self
                .service
                .get(&format!("{path}/{}", segment(name)))
                .await?;
            match found.status {
                200 => {
                    made.warnings.push(format!(
                        "the Argo CD {kind} {name} exists already, and stays as it is"
                    ));
                    there = Some(found.body["spec"].clone());
                }
                // Argo CD answers 403 for what is not there, so that nobody learns what is.
                403 | 404 => {}
                _ => return Err(self.failed(&found)),
            }
        }
        match there {
            Some(there) if covers(&there, &body["spec"]) => return Ok(None),
            Some(_) => {
                return blocked(format!(
                    "there is an Argo CD {kind} {name} already, with other settings"
                ));
            }
            None => {}
        }
        let within = match kind {
            "project" => segment(name),
            _ => format!(
                "{}/{}",
                segment(body["spec"]["project"].as_str().unwrap_or_default()),
                segment(name)
            ),
        };
        let may = format!("/api/v1/account/can-i/{kind}s/create/{within}");
        if self.service.get(&may).await?.body["value"] == "no" {
            return blocked(format!(
                "the token for the Argo CD {} may not create the {kind} {name}",
                self.name
            ));
        }
        made.argocd.insert(id.clone(), body["spec"].clone());
        let effect = effect_on(
            id,
            Does::Create,
            body.clone(),
            format!("Create the {kind} {name} in the Argo CD {}", self.name),
        );
        let todo = Create { path, body };
        Ok(Some(step::Act {
            effect,
            must: true,
            todo,
        }))
    }

    fn failed(&self, answer: &Answer) -> Stop {
        Stop::Failed(format!("Argo CD {}: {}", self.name, answer.problem()))
    }

    pub async fn step(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        made: &mut Made,
        out: Option<&mut Out>,
    ) -> Result<Outputs, Stop> {
        let input = Input(&operation.input);
        let with_project = operation.action == ARGO_CD[0];
        let namespace = input.need(match with_project {
            true => "namespace",
            false => "appNamespace",
        })?;
        let (app, repository) = (input.need("appName")?, input.need("repoUrl")?);
        let project = input.text("projectName").unwrap_or(app);
        let destination = json!({"namespace": namespace, "server": OWN_CLUSTER});
        let mut acts = vec![];
        if with_project {
            let mut spec = json!({
                "destinations": [{"name": "local", "namespace": namespace, "server": OWN_CLUSTER}],
                "sourceRepos": [repository],
            });
            for (key, value) in &self.project {
                spec[key] = value.clone();
            }
            let body =
                json!({"metadata": {"name": project, "finalizers": [FINALIZER]}, "spec": spec});
            acts.extend(self.wanted(("project", project), body, made).await?);
        }
        let label = input.text("labelValue").unwrap_or(app);
        let body = json!({
            "metadata": {
                "name": app, "labels": {"backstage-name": label}, "finalizers": [FINALIZER],
            },
            "spec": {
                "destination": destination,
                "project": project,
                "revisionHistoryLimit": 10,
                "source": {"path": input.need("path")?, "repoURL": repository},
                "syncPolicy": {
                    "automated": {"allowEmpty": true, "prune": true, "selfHeal": true},
                    "retry": {
                        "backoff": {"duration": "5s", "factor": 2, "maxDuration": "5m"}, "limit": 10,
                    },
                    "syncOptions": [
                        "CreateNamespace=false", "FailOnSharedResource=true", "ServerSideApply=true",
                    ],
                },
            },
        });
        acts.extend(self.wanted(("application", app), body, made).await?);
        carry_out(self, context, acts, vec![], made, out).await
    }
}

impl Doer<Create> for ArgoCd {
    fn files<'a>(&self, _: &'a Create) -> Option<&'a Files> {
        None
    }

    async fn act(
        &self,
        Create { path, body }: Create,
        _: &mut Made,
        _: &mut Outputs,
        _: &mut Out,
    ) -> Result<bool, String> {
        let body = match path {
            "/api/v1/projects" => json!({"project": body}),
            _ => body,
        };
        // Argo CD refuses one with other settings, because the request does not ask to replace it.
        let answer = self.service.json(Method::POST, path, &body).await?;
        match answer.succeeded() {
            true => Ok(true),
            false => Err(format!("Argo CD {}: {}", self.name, answer.problem())),
        }
    }
}

fn is_empty(value: &Value) -> bool {
    [json!(null), json!([]), json!({}), json!(""), json!(false)].contains(value)
}

/// Whether `found` has everything that `wanted` says. A service adds fields of its own.
pub fn covers(found: &Value, wanted: &Value) -> bool {
    match (found, wanted) {
        (Value::Object(found), Value::Object(wanted)) => wanted.iter().all(|(key, value)| {
            found
                .get(key)
                .map_or(is_empty(value), |there| covers(there, value))
        }),
        (Value::Array(found), Value::Array(wanted)) => {
            let mut pairs = found.iter().zip(wanted);
            found.len() == wanted.len() && pairs.all(|(there, value)| covers(there, value))
        }
        // A service leaves out what is empty.
        (Value::Null, _) => is_empty(wanted),
        _ => found == wanted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_that_differs_is_not_the_same_application() {
        let wanted = json!({"source": {"path": "k8s"}, "list": [1]});
        let more = json!({"source": {"path": "k8s", "x": 1}, "list": [1], "y": 2});
        assert!(covers(&more, &wanted));
        assert!(!covers(&wanted, &more));
        let empty = json!({"source": {"path": "k8s"}, "list": [1], "none": []});
        assert!(covers(&wanted, &empty));
        assert!(covers(
            &json!([{"kind": "A", "group": ""}]),
            &json!([{"kind": "A"}])
        ));
        assert!(!covers(
            &json!({"source": {"path": "k8s"}, "list": [1, 2]}),
            &wanted
        ));
    }

    #[test]
    fn only_known_project_settings_are_taken() {
        let mut fields = json!({"url": "https://argo.example/", "token": "t",
            "projectSettings": {"clusterResourceWhitelist": []}});
        let parse =
            |fields: &Value| ArgoCd::parse("argocd.main", "main", fields.as_object().unwrap());
        assert!(parse(&fields).is_ok());
        fields["projectSettings"]["destinations"] = json!([]);
        assert!(parse(&fields).is_err());
    }
}
