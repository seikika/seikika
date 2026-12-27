//! Gitea, and what is built from it such as Forgejo, as a host that templates publish to.
//!
//! `publish:gitea` follows `@backstage/plugin-scaffolder-backend-module-gitea` 0.2: it creates a
//! repository of an organization, and pushes the files. Templates are not read from Gitea.

use crate::push::{self, Said};
use crate::service::{Service, TOO_LARGE};
use crate::step::{
    self, Context, Doer, Does, Input, Made, Repository, blocked, carry_out, described, effect_on,
    place, segment, sendable, set,
};
use crate::{
    Entry, GENERATED, Host, Listing, MARKER, Stand, Stop, generated_id, generated_record, only,
    trailers, valid_name, valid_ref, valid_slug,
};
use futures_util::future::BoxFuture;
use reqwest::Method;
use seikika_connect::sdk::Out;
use seikika_scaffold::publish::{Files, GITEA, Target, UNKNOWN_COMMIT};
use seikika_scaffold::run::Outputs;
use seikika_scaffold::{Change, Operation};
use serde_json::{Map, Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How many repositories Gitea lists in a page.
const PAGE: usize = 50;
const INPUTS: [&str; 8] = [
    "repoUrl",
    "description",
    "defaultBranch",
    "repoVisibility",
    "gitCommitMessage",
    "gitAuthorName",
    "gitAuthorEmail",
    "sourcePath",
];

/// Access to one Gitea.
#[derive(Clone)]
pub struct Gitea {
    service: Service,
    /// The organization that templates may change.
    org: String,
}

enum Todo {
    Create(Value),
    Commit {
        branch: String,
        message: String,
        author: Value,
        files: Files,
    },
}

/// Whether Gitea shows this repository of an organization as its profile, to all or to members.
fn is_profile(name: &str) -> bool {
    [".profile", ".profile-private"].contains(&name.to_ascii_lowercase().as_str())
}

impl Gitea {
    /// Read `{"url", "token", "org", "ca"?}`.
    pub fn parse(at: &str, fields: &Map<String, Value>) -> Result<Gitea, String> {
        only(at, fields, &["url", "token", "org", "ca"])?;
        let org = fields.get("org").and_then(Value::as_str);
        let org = org.filter(|org| valid_name(org));
        Ok(Gitea {
            service: Service::parse(at, fields, "token")?,
            org: org.ok_or(format!("{at} needs org"))?.to_owned(),
        })
    }

    pub fn token(&self) -> &str {
        self.service.token()
    }

    async fn there(&self, path: &str) -> Result<Option<Value>, String> {
        let found = self.service.get(path).await?;
        match found.status {
            200 => Ok(Some(found.body)),
            404 => Ok(None),
            _ => Err(format!("GET {path}: {}", found.problem())),
        }
    }

    /// The records of the repositories that a template created: of these `ids`, or of the whole
    /// organization. Returns their external ids.
    pub async fn emit_generated(
        &self,
        ids: Option<&[String]>,
        out: &mut Out,
    ) -> Result<Vec<String>, String> {
        let mut repositories = vec![];
        match ids {
            None => {
                for page in 1.. {
                    let org = segment(&self.org);
                    let path = format!("/api/v1/orgs/{org}/repos?limit={PAGE}&page={page}");
                    let Some(Value::Array(found)) = self.there(&path).await? else {
                        return Err(format!("there is no Gitea organization {}", self.org));
                    };
                    // An operator can set a smaller page.
                    if found.is_empty() {
                        break;
                    }
                    repositories.extend(found);
                }
            }
            Some(ids) => {
                let own = ids
                    .iter()
                    .filter_map(|id| id.strip_prefix("gitea:generated/"));
                for id in own {
                    let path = format!("/api/v1/repositories/{}", segment(id));
                    repositories.extend(self.there(&path).await?);
                }
            }
        }
        let mut seen = vec![];
        for repository in repositories {
            let slug = repository["full_name"].as_str().unwrap_or_default();
            // An empty repository has no files to ask for.
            if !valid_slug(slug) || repository["empty"] == true {
                continue;
            }
            let path = format!("/api/v1/repos/{slug}/raw/{}", segment(MARKER));
            let marker = match self.service.get(&path).await {
                Ok(found) if found.succeeded() => found.body,
                Ok(_) => continue,
                // Anyone who can push can make the file too large. The service itself answers.
                Err(e) if e.contains(TOO_LARGE) => continue,
                Err(e) => return Err(e),
            };
            let found = json!({
                "id": repository["id"], "name": repository["name"], "path": slug,
                "web_url": repository["html_url"], "description": repository["description"],
                "archived": repository["archived"].as_bool().unwrap_or(false),
            });
            if let Some(data) = generated_record(found, &marker.to_string()) {
                let id = generated_id("gitea", &repository["id"]);
                out.record(GENERATED, &id, data);
                seen.push(id);
            }
        }
        Ok(seen)
    }

    async fn publish(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        made: &mut Made,
        out: Option<&mut Out>,
    ) -> Result<Outputs, Stop> {
        let input = Input(&operation.input);
        let target = Target::parse(&operation.input).or_else(blocked)?;
        if target.host != self.web() {
            return blocked(format!(
                "it changes a repository on {}, and the connector has access to {}",
                target.host,
                self.web()
            ));
        }
        if input.flag("signCommit", false) {
            return blocked("it signs its commit (`signCommit`), which is not supported".into());
        }
        for (key, _) in operation.input.as_object().into_iter().flatten() {
            if !INPUTS.contains(&key.as_str()) && key != "signCommit" {
                made.warnings.push(format!(
                    "step {}: its input {key} is ignored, as in Backstage",
                    operation.step
                ));
            }
        }
        let slug = target.slug();
        if !valid_slug(&slug) {
            return blocked(format!("{slug:?} is not the name of a repository"));
        }
        let branch = input.branch();
        if !valid_ref(branch) {
            return blocked(format!("{branch:?} is not a branch"));
        }
        context.may_change(self, &target.owner, &slug)?;
        if is_profile(&target.repository) {
            return blocked(format!(
                "Gitea uses the repository {slug} for the profile of all of {}; create it by hand",
                target.owner
            ));
        }
        if self
            .there(&format!("/api/v1/orgs/{}", target.owner))
            .await?
            .is_none()
        {
            return blocked(format!(
                "there is no organization {} in Gitea, or the connector cannot see it",
                target.owner
            ));
        }
        let there = self.there(&format!("/api/v1/repos/{slug}")).await?;
        // The run looks before it creates anything, so what it finds then is not its own.
        if there.is_some() || made.branches.contains_key(&place("gitea", &slug)) {
            return blocked(format!("the repository {slug} exists already"));
        }
        let web = format!("{}/{slug}", self.service.url());
        let private = input.text("repoVisibility") == Some("private");
        let visibility = if private { "private" } else { "public" };
        let create = json!({
            "name": target.repository, "private": private, "default_branch": branch,
            "description": input.text("description").unwrap_or_default(),
        });
        let mut files = sendable(operation)?;
        if let Some(marker) = &context.marker {
            files.insert(MARKER.into(), Change::Write(marker.clone()));
        }
        let said = input.text("gitCommitMessage").unwrap_or("initial commit");
        let author = input.author();
        let author =
            author.unwrap_or(json!({"name": "Scaffolder", "email": "scaffolder@backstage.io"}));
        let mut after = described(&files);
        after["branch"] = json!(branch);
        after["message"] = json!(said);
        after["author"] = author.clone();
        let effect = |what: &str, after, detail| {
            effect_on(format!("gitea:{what}/{slug}"), Does::Create, after, detail)
        };
        let count = files.len();
        let acts = vec![
            step::Act {
                effect: effect(
                    "repository",
                    create.clone(),
                    format!(
                        "Create the {visibility} repository {slug} in {}",
                        self.web()
                    ),
                ),
                must: true,
                todo: Todo::Create(create),
            },
            step::Act {
                effect: effect("contents", after, format!("Commit {count} files to {slug}")),
                must: true,
                todo: Todo::Commit {
                    branch: branch.to_owned(),
                    message: format!("{said}\n\n{}", trailers(context.command)),
                    author,
                    files,
                },
            },
        ];
        made.branches
            .insert(place("gitea", &slug), branch.to_owned());
        let text = |name: &str, value: String| (name.to_owned(), json!(value));
        let outputs = vec![
            text("remoteUrl", format!("{web}.git")),
            text("commitHash", UNKNOWN_COMMIT.into()),
            text("repoContentsUrl", format!("{web}/src/branch/{branch}/")),
        ];
        let step = Step { gitea: self, slug };
        carry_out(&step, context, acts, outputs, made, out).await
    }
}

/// A step that fills one new repository.
struct Step<'a> {
    gitea: &'a Gitea,
    slug: String,
}

impl Step<'_> {
    /// Gitea notices a push a moment later. Until then its pages and its API say that the
    /// repository is empty. Backstage waits as long.
    async fn settled(&self) {
        let path = format!("/api/v1/repos/{}", self.slug);
        for _ in 0..40 {
            let found = self.gitea.there(&path).await;
            if found.is_ok_and(|found| found.is_none_or(|repository| repository["empty"] != true)) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }
}

impl Doer<Todo> for Step<'_> {
    fn files<'a>(&self, todo: &'a Todo) -> Option<&'a Files> {
        match todo {
            Todo::Create(_) => None,
            Todo::Commit { files, .. } => Some(files),
        }
    }

    async fn act(
        &self,
        todo: Todo,
        made: &mut Made,
        outputs: &mut Outputs,
        _: &mut Out,
    ) -> Result<bool, String> {
        let service = &self.gitea.service;
        match todo {
            Todo::Create(body) => {
                let owner = self.slug.split('/').next().unwrap_or_default();
                let path = format!("/api/v1/orgs/{owner}/repos");
                let created = service.json(Method::POST, &path, &body).await?;
                if !created.succeeded() {
                    return Err(format!("POST {path}: {}", created.problem()));
                }
                made.repositories.push(Repository {
                    kind: "gitea",
                    id: created.body["id"].clone(),
                    slug: self.slug.clone(),
                    url: format!("{}/{}", service.url(), self.slug),
                    default_branch: None,
                });
            }
            Todo::Commit {
                branch,
                message,
                author,
                files,
            } => {
                let text = |key: &str| author[key].as_str().unwrap_or_default();
                let now = SystemTime::now().duration_since(UNIX_EPOCH);
                let said = Said {
                    message: &message,
                    name: text("name"),
                    email: text("email"),
                    at: now.map_or(0, |now| now.as_secs()),
                };
                let path = format!("/{}.git", self.slug);
                let commit = push::first(service, &path, &branch, &files, &said).await?;
                self.settled().await;
                set(outputs, "commitHash", json!(commit));
            }
        }
        Ok(true)
    }
}

const UNREAD: &str = "templates and their files cannot be read from Gitea";

impl Host for Gitea {
    fn kind(&self) -> &'static str {
        "gitea"
    }

    fn web(&self) -> String {
        self.service.host().to_owned()
    }

    fn account(&self) -> &str {
        &self.org
    }

    fn names(&self, slug: &str) -> bool {
        valid_slug(slug)
    }

    fn address(&self, slug: &str, reference: &str, path: &str) -> String {
        format!(
            "{}/{slug}/src/branch/{reference}/{path}",
            self.service.url()
        )
    }

    fn commit<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        Box::pin(async { Err(UNREAD.into()) })
    }

    fn listing<'a>(&'a self, _: &'a str, _: &'a str) -> BoxFuture<'a, Result<Listing, Stop>> {
        Box::pin(async { blocked(UNREAD.into()) })
    }

    fn blob<'a>(
        &'a self,
        _: &'a str,
        _: &'a Entry,
        _: u64,
    ) -> BoxFuture<'a, Result<Vec<u8>, String>> {
        Box::pin(async { Err(UNREAD.into()) })
    }

    fn runs(&self, action: &str) -> bool {
        GITEA.contains(&action)
    }

    fn fills(&self, action: &str) -> bool {
        self.runs(action)
    }

    fn operate<'a>(
        &'a self,
        context: &'a Context<'a>,
        operation: &'a Operation,
        made: &'a mut Made,
        out: Option<&'a mut Out>,
    ) -> BoxFuture<'a, Result<Outputs, Stop>> {
        Box::pin(self.publish(context, operation, made, out))
    }

    fn stand_in<'a>(
        &'a self,
        _: &'a Context<'a>,
        _: &'a Operation,
        _: &'a Stand,
        _: &'a mut Made,
        _: Option<&'a mut Out>,
    ) -> BoxFuture<'a, Result<Outputs, Stop>> {
        Box::pin(async { blocked("Gitea starts nothing in place of an action".into()) })
    }
}

#[cfg(test)]
mod tests {
    use super::is_profile;

    #[test]
    fn a_profile_repository_is_known() {
        assert!(is_profile(".profile") && is_profile(".Profile-Private"));
        assert!(!is_profile("profile") && !is_profile(".profiles"));
    }
}
