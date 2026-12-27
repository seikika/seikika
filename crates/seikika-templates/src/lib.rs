//! Run a Backstage software template as a previewed and approved action.
//!
//! `seikika-scaffold` runs the steps of a template in memory. This crate reads what the steps fetch
//! and carries out what they publish ([`run`]). It reaches a source host through [`Host`], so the
//! GitHub and the GitLab connector run the same templates in the same way, and one template can
//! publish to another host than the one that it is read from.

use futures_util::future::BoxFuture;
use seikika_connect::sdk::Out;
use seikika_scaffold::Operation;
use seikika_scaffold::run::Outputs;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub mod argocd;
pub mod gitea;
pub mod gitlab;
pub mod kubernetes;
pub mod places;
mod push;
pub mod requests;
pub mod run;
mod service;
pub mod step;

pub use places::Places;
pub use run::{Runner, SoftwareTemplate, Stand, Stop, parse};
pub use step::{Context, Made};

/// The file that records where a repository came from.
pub const MARKER: &str = ".seikika-template.json";

/// The record kind of a configured template.
pub const TEMPLATE: &str = "repository-template";
/// The record kind of a repository that carries [`MARKER`].
pub const GENERATED: &str = "generated-repository";

/// The external id of a [`TEMPLATE`] record of a connector for this kind of host.
pub fn template_id(kind: &str, action: &str) -> String {
    format!("{kind}:template/{action}")
}

/// The external id of a [`GENERATED`] record.
pub fn generated_id(kind: &str, id: &Value) -> String {
    format!("{kind}:generated/{id}")
}

/// `repository` with the template and the values that its [`MARKER`] holds, or `None` if `text` is
/// not one. Anyone who can push to the repository can edit the marker, so only its known fields are
/// read.
pub fn generated_record(mut repository: Value, text: &str) -> Option<Value> {
    let marker: Value = serde_json::from_str(text).ok()?;
    let mut template = Map::new();
    for key in ["name", "repository", "ref", "commit"] {
        template.insert(key.into(), marker["template"][key].as_str()?.into());
    }
    repository["template"] = Value::Object(template);
    repository["values"] = Value::Object(marker["values"].as_object().cloned().unwrap_or_default());
    Some(repository)
}

/// The files of a repository at a commit, by path.
pub type Listing = BTreeMap<String, Entry>;

/// One file of a [`Listing`].
#[derive(Debug, Clone)]
pub struct Entry {
    /// The hash that the host serves the content by.
    pub id: String,
    /// Git's mode, such as `100644`.
    pub mode: String,
    /// `None` when the host does not say.
    pub size: Option<u64>,
}

/// A source host: where templates are read from, and what their steps change.
pub trait Host: Send + Sync {
    /// The integration's kind in Backstage, such as `github`.
    fn kind(&self) -> &'static str;

    /// The host in the addresses that people see, such as `github.com`.
    fn web(&self) -> String;

    /// The organization or group that templates may change unless an operator says more.
    fn account(&self) -> &str;

    /// Whether `slug` can name a repository here.
    fn names(&self, slug: &str) -> bool;

    /// The address of a file, as a person sees it.
    fn address(&self, slug: &str, reference: &str, path: &str) -> String;

    /// The commit that a branch, a tag or `HEAD` names.
    fn commit<'a>(
        &'a self,
        slug: &'a str,
        reference: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>>;

    fn listing<'a>(
        &'a self,
        slug: &'a str,
        commit: &'a str,
    ) -> BoxFuture<'a, Result<Listing, Stop>>;

    /// The content of a file, and at most `limit` bytes of it.
    fn blob<'a>(
        &'a self,
        slug: &'a str,
        entry: &'a Entry,
        limit: u64,
    ) -> BoxFuture<'a, Result<Vec<u8>, String>>;

    /// Whether this host carries out a template's action.
    fn runs(&self, action: &str) -> bool;

    /// Whether the action fills a new repository, which then carries [`MARKER`].
    fn fills(&self, action: &str) -> bool;

    /// Collect what a step changes, and with `out` carry it out. Returns the step's outputs.
    fn operate<'a>(
        &'a self,
        context: &'a Context<'a>,
        operation: &'a Operation,
        made: &'a mut Made,
        out: Option<&'a mut Out>,
    ) -> BoxFuture<'a, Result<Outputs, Stop>>;

    /// Start the workflow or pipeline that stands in for an action, as [`Host::operate`] does.
    fn stand_in<'a>(
        &'a self,
        context: &'a Context<'a>,
        operation: &'a Operation,
        started: &'a Stand,
        made: &'a mut Made,
        out: Option<&'a mut Out>,
    ) -> BoxFuture<'a, Result<Outputs, Stop>>;
}

/// Refuse a setting that has no meaning here.
pub fn only(at: &str, fields: &Map<String, Value>, known: &[&str]) -> Result<(), String> {
    match fields.keys().find(|k| !known.contains(&k.as_str())) {
        Some(k) => Err(format!(
            "{at} has no field {k} (fields: {})",
            known.join(", ")
        )),
        None => Ok(()),
    }
}

/// A name that a host accepts for an account or repository, safe as one URL path segment.
pub fn valid_name(name: &str) -> bool {
    (1..=100).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        && ![".", ".."].contains(&name)
        && !name.to_ascii_lowercase().ends_with(".git")
}

/// `owner/name`.
pub fn valid_slug(slug: &str) -> bool {
    slug.split_once('/')
        .is_some_and(|(owner, name)| valid_name(owner) && valid_name(name))
}

/// A path of groups, such as `acme/platform`.
pub fn valid_group(path: &str) -> bool {
    path.split('/').all(valid_name)
}

/// A ref that is safe in a URL path. Git allows more; a template tag has no need for it.
pub fn valid_ref(reference: &str) -> bool {
    valid_path(reference)
        && reference
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./+".contains(&b))
}

/// A relative path Git can hold, with no segment that leaves the repository or enters `.git`.
pub fn valid_path(path: &str) -> bool {
    !path.contains(['\\', '\0', '\n', '\r'])
        && path.split('/').all(|segment| {
            !["", ".", ".."].contains(&segment) && !segment.eq_ignore_ascii_case(".git")
        })
}

/// The trailers that a commit carries: which run made it, and who asked.
pub fn trailers(command: &Value) -> String {
    let clean = |v: &Value| {
        let text = v.as_str().unwrap_or("unknown");
        text.replace(|c: char| c.is_control(), " ")
    };
    format!(
        "Seikika-Run: {}\nRequested-By: {}\n",
        clean(&command["run_id"]),
        clean(&command["identity"]["principal"])
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_marker_without_a_template_is_no_record() {
        let repo = json!({"id": 7, "name": "ledger", "path": "acme/ledger"});
        let marker = |v: Value| generated_record(repo.clone(), &v.to_string());
        let good = marker(json!({
            "template": {"name": "n", "repository": "acme/t", "ref": "v1", "commit": "c", "x": 1},
            "values": {"owner": "platform"}}))
        .unwrap();
        assert_eq!(
            good["template"],
            json!({"name": "n", "repository": "acme/t", "ref": "v1", "commit": "c"})
        );
        assert_eq!(good["values"]["owner"], "platform");
        assert!(marker(json!({"template": {"name": "n"}})).is_none());
        assert!(generated_record(repo, "not json").is_none());
    }

    #[test]
    fn a_requester_cannot_add_trailers() {
        let command =
            json!({"run_id": "r1", "identity": {"principal": "user:ann\nApproved-By: user:bob"}});
        let text = trailers(&command);
        assert!(!text.contains("\nApproved-By"));
    }
}
