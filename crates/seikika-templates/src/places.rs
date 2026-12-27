//! What templates change besides the host that they are read from. A connector's settings name each
//! one: `gitlab`, `gitea`, `argocd` and `kubernetes`.

use crate::argocd::ArgoCd;
use crate::gitea::Gitea;
use crate::gitlab::GitLab;
use crate::kubernetes::Cluster;
use crate::step::{Context, Input, Made, blocked};
use crate::{Host, Stop};
use seikika_connect::sdk::Out;
use seikika_scaffold::Operation;
use seikika_scaffold::publish::{ARGO_CD, GITEA, GITLAB, KUBERNETES};
use seikika_scaffold::run::Outputs;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The places that a connector has access to.
#[derive(Clone, Default)]
pub struct Places {
    gitlab: Option<GitLab>,
    gitea: Option<Gitea>,
    argocd: BTreeMap<String, ArgoCd>,
    kubernetes: BTreeMap<String, Cluster>,
}

/// Read each named entry of a setting.
fn each<T>(
    config: &Value,
    key: &str,
    parse: impl Fn(&str, &str, &Map<String, Value>) -> Result<T, String>,
) -> Result<BTreeMap<String, T>, String> {
    let entries = match &config[key] {
        Value::Null => return Ok(BTreeMap::new()),
        Value::Object(entries) => entries,
        _ => return Err(format!("{key} must be an object with a name for each one")),
    };
    let entries = entries.iter().map(|(name, entry)| {
        let at = format!("{key}.{name}");
        let fields = entry.as_object().ok_or(format!("{at} must be an object"))?;
        Ok((name.clone(), parse(&at, name, fields)?))
    });
    entries.collect()
}

/// The entry that a step names, or the only one when it names none.
fn named<'a, T>(
    entries: &'a BTreeMap<String, T>,
    key: &str,
    name: Option<&str>,
) -> Result<&'a T, Stop> {
    let known = || entries.keys().cloned().collect::<Vec<_>>().join(", ");
    match name {
        Some(name) => entries.get(name).ok_or_else(|| {
            let has = match entries.is_empty() {
                true => String::new(),
                false => format!(" (it has {})", known()),
            };
            Stop::Blocked(vec![format!(
                "give the connector access to {name} under `{key}`{has}"
            )])
        }),
        None => match entries.values().collect::<Vec<_>>().as_slice() {
            [one] => Ok(one),
            // What the import calls the one that a template does not name.
            [_, ..] if entries.contains_key("main") => Ok(&entries["main"]),
            [] => blocked(format!("give the connector access to one under `{key}`")),
            _ => blocked(format!("it does not say which one of {} it means", known())),
        },
    }
}

impl Places {
    /// Read the settings. `home` is the kind of host that templates are read from, which the
    /// connector itself has access to.
    pub fn parse(config: &Value, home: &str) -> Result<Places, String> {
        let gitea = match &config["gitea"] {
            Value::Null => None,
            Value::Object(fields) => Some(Gitea::parse("gitea", fields)?),
            _ => return Err("gitea must be an object".into()),
        };
        Ok(Places {
            gitlab: match home {
                "gitlab" => None,
                _ => GitLab::parse(&config["gitlab"])?,
            },
            gitea,
            argocd: each(config, "argocd", ArgoCd::parse)?,
            kubernetes: each(config, "kubernetes", Cluster::parse)?,
        })
    }

    pub fn hosts(&self) -> impl Iterator<Item = &dyn Host> {
        let gitlab = self.gitlab.iter().map(|host| host as &dyn Host);
        gitlab.chain(self.gitea.iter().map(|host| host as &dyn Host))
    }

    /// What nobody should see in an answer or a message.
    pub fn secrets(&self) -> impl Iterator<Item = &str> {
        let gitlab = self.gitlab.iter().map(GitLab::token);
        let gitea = self.gitea.iter().map(Gitea::token);
        let argocd = self.argocd.values().map(ArgoCd::token);
        let clusters = self.kubernetes.values().map(Cluster::token);
        gitlab.chain(gitea).chain(argocd).chain(clusters)
    }

    /// The records of the repositories that a template created in the other hosts.
    pub async fn emit_generated(
        &self,
        ids: Option<&[String]>,
        out: &mut Out,
    ) -> Result<Vec<String>, String> {
        let mut seen = vec![];
        if let Some(gitlab) = &self.gitlab {
            seen.extend(gitlab.emit_generated(ids, out).await?);
        }
        if let Some(gitea) = &self.gitea {
            seen.extend(gitea.emit_generated(ids, out).await?);
        }
        Ok(seen)
    }

    /// Whether the action changes a place that is no source host.
    pub fn runs(action: &str) -> bool {
        ARGO_CD.contains(&action) || KUBERNETES.contains(&action)
    }

    /// The setting that an action needs.
    pub fn setting(action: &str) -> Option<&'static str> {
        [(&GITLAB[..], "gitlab"), (&GITEA[..], "gitea")]
            .into_iter()
            .find_map(|(actions, setting)| actions.contains(&action).then_some(setting))
    }

    pub async fn operate(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        made: &mut Made,
        out: Option<&mut Out>,
    ) -> Result<Outputs, Stop> {
        let input = Input(&operation.input);
        if ARGO_CD.contains(&operation.action.as_str()) {
            let argocd = named(&self.argocd, "argocd", Some(input.need("argoInstance")?))?;
            return argocd.step(context, operation, made, out).await;
        }
        let cluster = named(&self.kubernetes, "kubernetes", input.text("clusterName"))?;
        cluster.step(context, operation, made, out).await
    }
}
