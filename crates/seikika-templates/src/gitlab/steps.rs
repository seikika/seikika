//! What the steps of a template change in GitLab. Defaults and requests follow
//! `@backstage/plugin-scaffolder-backend-module-gitlab` 0.12.

use super::{GitLab, output};
use crate::step::{
    self, Context, Doer, Does, Input, Made, Repository, blocked, body, carry_out, described,
    effect_on, place, segment, sendable, set,
};
use crate::{Host as _, Listing, MARKER, Stop, trailers, valid_group, valid_name, valid_ref};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use reqwest::Method;
use seikika_connect::sdk::Out;
use seikika_scaffold::publish::{Files, UNKNOWN_COMMIT, UNKNOWN_NUMBER};
use seikika_scaffold::run::Outputs;
use seikika_scaffold::{Change, File, Operation};
use serde_json::{Map, Value, json};
use sha1::{Digest, Sha1};
use std::collections::BTreeMap;
use std::time::Duration;

/// The id that a preview shows for the first project that a template creates. No real project has it,
/// so a later step that names it means the new one.
const UNKNOWN_PROJECT: usize = 1_000_000_001;
/// GitLab's access level for an owner.
const OWNER: u64 = 50;

type Act = step::Act<Todo>;

enum Todo {
    /// Create a project in the namespace, with these settings.
    Project {
        namespace: String,
        body: Value,
    },
    Group {
        /// The path of the group that it goes into, or nothing.
        parent: String,
        body: Value,
    },
    Commit(Commit),
    MergeRequest(Box<MergeRequest>),
    /// Start a pipeline as Backstage does, with a trigger token that is deleted afterwards.
    Pipeline {
        body: Value,
    },
    Calls(Vec<Call>),
}

struct Call {
    path: String,
    body: Value,
    /// Which field of the answer each output takes.
    returns: &'static [(&'static str, &'static str)],
    /// Whether what it asks for may be there already.
    there: bool,
}

struct Commit {
    branch: String,
    /// The branch that a new branch starts from.
    from: Option<String>,
    message: String,
    author: Option<Value>,
    files: Files,
    how: How,
    empty: bool,
}

/// What a step does with a file that the repository has or has not.
#[derive(Clone, Copy, PartialEq)]
enum How {
    /// Create what is missing, and update what differs.
    Auto,
    Create,
    Update,
}

struct MergeRequest {
    commit: Commit,
    body: Value,
    auto_merge: bool,
    /// The commit that a branch held before, which nobody may add to before the merge.
    head: Value,
}

/// The inputs that each action has. `token` is not used, which a warning says.
fn inputs(action: &str) -> &'static [&'static str] {
    match action {
        "publish:gitlab" => &[
            "repoVisibility",
            "defaultBranch",
            "gitCommitMessage",
            "gitAuthorName",
            "gitAuthorEmail",
            "signCommit",
            "sourcePath",
            "skipExisting",
            "setUserAsOwner",
            "ownerUsername",
            "topics",
            "settings",
            "branches",
            "projectVariables",
        ],
        "publish:gitlab:merge-request" => &[
            "title",
            "description",
            "branchName",
            "targetBranchName",
            "sourcePath",
            "targetPath",
            "commitAction",
            "projectid",
            "removeSourceBranch",
            "assignee",
            "reviewers",
            "assignReviewersFromApprovalRules",
            "labels",
            "autoMerge",
        ],
        "gitlab:repo:push" => &[
            "branchName",
            "commitMessage",
            "sourcePath",
            "targetPath",
            "commitAction",
            "allowEmpty",
        ],
        "gitlab:group:ensureExists" => &["path", "description"],
        "gitlab:projectVariable:create" => &[
            "projectId",
            "key",
            "value",
            "variableType",
            "variableProtected",
            "masked",
            "maskedAndHidden",
            "raw",
            "environmentScope",
        ],
        "gitlab:issues:create" => &[
            "projectId",
            "title",
            "description",
            "assignees",
            "confidential",
            "createdAt",
            "dueDate",
            "discussionToResolve",
            "epicId",
            "labels",
            "issueType",
            "mergeRequestToResolveDiscussionsOf",
            "milestoneId",
            "weight",
        ],
        _ => &["projectId", "tokenDescription", "branch", "variables"],
    }
}

/// The settings of a new project that Backstage's action takes.
const SETTINGS: [&str; 12] = [
    "name",
    "path",
    "description",
    "auto_devops_enabled",
    "ci_config_path",
    "merge_method",
    "squash_option",
    "topics",
    "visibility",
    "only_allow_merge_if_all_discussions_are_resolved",
    "only_allow_merge_if_pipeline_succeeds",
    "allow_merge_on_skipped_pipeline",
];

fn effect(resource: String, operation: Does, after: Value, detail: String) -> Value {
    effect_on(format!("gitlab:{resource}"), operation, after, detail)
}

fn call(path: String, body: Value) -> Call {
    Call {
        path,
        body,
        returns: &[],
        there: false,
    }
}

fn calls(must: bool, effect: Value, calls: Vec<Call>) -> Act {
    let todo = Todo::Calls(calls);
    Act { effect, must, todo }
}

/// `/projects/<path of the project, as one segment>`.
fn at(slug: &str) -> String {
    format!("/projects/{}", segment(slug))
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(b) => !b,
        Value::String(s) => s.is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(fields) => fields.is_empty(),
        Value::Number(_) => false,
    }
}

/// A variable of a project. What a masked one holds is not shown.
fn variable(slug: &str, wanted: &Value) -> Act {
    let text = |key: &str| wanted[key].as_str().unwrap_or_default();
    let (key, scope) = (text("key"), text("environment_scope"));
    let mut after = wanted.clone();
    let masks = |key: &str| ![Value::Null, json!(false)].contains(&wanted[key]);
    if masks("masked") || masks("masked_and_hidden") {
        after["value"] = json!("***");
    }
    let effect = effect(
        format!("project-variable/{slug}/{key}/{scope}"),
        Does::Create,
        after,
        format!("Create the CI/CD variable {key} of {slug}"),
    );
    let path = format!("{}/variables", at(slug));
    calls(true, effect, vec![call(path, wanted.clone())])
}

/// The variables that `publish:gitlab` sets on a new project.
fn variables(input: &Input<'_>, slug: &str) -> Vec<Act> {
    let wanted = input.0["projectVariables"].as_array().into_iter().flatten();
    let or = |v: &Value, otherwise: Value| if v.is_null() { otherwise } else { v.clone() };
    wanted
        .map(|v| {
            let body = body(json!({
                "key": v["key"], "value": v["value"], "description": v["description"],
                "variable_type": or(&v["variable_type"], json!("env_var")),
                "protected": or(&v["protected"], json!(false)),
                "masked": or(&v["masked"], json!(false)),
                "masked_and_hidden": or(&v["masked_and_hidden"], json!(false)),
                "raw": or(&v["raw"], json!(false)),
                "environment_scope": or(&v["environment_scope"], json!("*")),
            }));
            variable(slug, &body)
        })
        .collect()
}

/// The branches that `publish:gitlab` creates and protects beside the default one.
fn branches(input: &Input<'_>, slug: &str) -> Result<Vec<Act>, Stop> {
    let mut acts = vec![];
    for branch in input.0["branches"].as_array().into_iter().flatten() {
        let name = branch["name"].as_str().unwrap_or_default();
        let from = branch["ref"].as_str().unwrap_or("master");
        if ![name, from].into_iter().all(valid_ref) {
            return blocked(format!("{name:?} from {from:?} is not a branch"));
        }
        if branch["create"] == true {
            let effect = effect(
                format!("branch/{slug}/{name}"),
                Does::Create,
                json!({"from": from}),
                format!("Create the branch {name} of {slug} from {from}"),
            );
            let sent = json!({"branch": name, "ref": from});
            let sent = call(format!("{}/repository/branches", at(slug)), sent);
            acts.push(calls(true, effect, vec![sent]));
        }
        if branch["protect"] == true {
            let effect = effect(
                format!("branch-protection/{slug}/{name}"),
                Does::Update,
                json!({"protected": true}),
                format!("Protect the branch {name} of {slug}"),
            );
            let path = format!("{}/protected_branches", at(slug));
            let mut sent = call(path, json!({"name": name}));
            // GitLab protects the default branch by itself.
            sent.there = true;
            acts.push(calls(true, effect, vec![sent]));
        }
    }
    Ok(acts)
}

/// What GitLab makes of a project's name for its whole group.
#[derive(Debug, PartialEq)]
enum Meaning {
    Certain(&'static str),
    /// It depends on the domain of GitLab Pages, which only administrators can read.
    Possible,
}

/// Whether GitLab on `host` uses the project `slug` for its whole group: the group's profile, or
/// the website of a top-level group, whose project is called `<group>.<Pages domain>`.
fn meaning(host: &str, slug: &str) -> Option<Meaning> {
    let slug = slug.to_ascii_lowercase();
    let (group, name) = slug.rsplit_once('/')?;
    if name == "gitlab-profile" {
        return Some(Meaning::Certain("profile"));
    }
    // A subgroup's path has a `/`, which no name starts with.
    let domain = name.strip_prefix(group)?.strip_prefix('.')?;
    match (host, domain) {
        ("gitlab.com", "gitlab.io") => Some(Meaning::Certain("website")),
        ("gitlab.com", _) => None,
        _ => domain.contains('.').then_some(Meaning::Possible),
    }
}

/// The path of a new project, and what it is created with.
fn creation(input: &Input<'_>, namespace: &str, name: &str) -> Result<(String, Act), Stop> {
    let mut sent = json!({
        "name": name, "path": name,
        "visibility": input.text("repoVisibility").unwrap_or("private"),
    });
    // GitLab chooses among the branches some time after the first commit. By then the template's
    // other branches can be there, unless the project knows its default branch from the start.
    let branch = input.text("defaultBranch");
    if let Some(branch) = branch.or_else(|| input.flag("sourcePath", true).then_some("master")) {
        sent["default_branch"] = json!(branch);
    }
    let topics = input.texts("topics");
    if !topics.is_empty() {
        sent["topics"] = json!(topics);
    }
    for (key, value) in input.pairs("settings") {
        // Another namespace, or an address to import from, would go around what is allowed here.
        if !SETTINGS.contains(&key.as_str()) {
            return blocked(format!("its setting {key} is not supported"));
        }
        if !value.is_null() {
            sent[key] = value.clone();
        }
    }
    let path = sent["path"].as_str().unwrap_or_default().to_owned();
    if !valid_name(&path) {
        return blocked(format!(
            "{path:?} is not a project name: use up to 100 letters, digits, `-`, `_` or `.`"
        ));
    }
    let slug = format!("{namespace}/{path}");
    let visibility = sent["visibility"].as_str().unwrap_or("private");
    let detail = format!("Create the {visibility} project {slug}");
    let namespace = namespace.to_owned();
    let act = Act {
        effect: effect(
            format!("project/{slug}"),
            Does::Create,
            sent.clone(),
            detail,
        ),
        must: true,
        todo: Todo::Project {
            namespace,
            body: sent,
        },
    };
    Ok((slug, act))
}

/// Refuse links, which GitLab's API cannot commit.
fn without_links(files: Files) -> Result<Files, Stop> {
    let link = files.iter();
    let mut link = link.filter(|(_, c)| matches!(c, Change::Write(File::Link(_))));
    match link.next() {
        Some((path, _)) => blocked(format!(
            "{path} is a symbolic link, which GitLab's API cannot commit"
        )),
        None => Ok(files),
    }
}

/// Git's hash of a file's content.
fn blob_id(content: &[u8]) -> String {
    let mut hash = Sha1::new();
    hash.update(format!("blob {}\0", content.len()));
    hash.update(content);
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The files that differ from what is there. A step that only creates or updates sends them all.
fn differing(files: Files, there: &Listing, how: How) -> Files {
    let same = |path: &str, change: &Change| match (change, there.get(path)) {
        (Change::Write(File::Regular { content, .. }), Some(entry)) => entry.id == blob_id(content),
        (Change::Delete, None) => true,
        _ => false,
    };
    files
        .into_iter()
        .filter(|(path, change)| how != How::Auto || !same(path, change))
        .collect()
}

/// The files of a merge request or push, and what to do with those that are there.
fn changes(operation: &Operation) -> Result<(Files, How), Stop> {
    let files = without_links(sendable(operation)?)?;
    let how = match Input(&operation.input).text("commitAction") {
        Some("create") => How::Create,
        Some("update") => How::Update,
        Some("delete") => {
            let gone = files.into_keys().map(|path| (path, Change::Delete));
            return Ok((gone.collect(), How::Update));
        }
        _ => How::Auto,
    };
    Ok((files, how))
}

/// What a requester sees of a change of files, and how many are new.
fn shown(files: &Files, there: Option<&Listing>, how: How) -> (Value, String) {
    let mut after = described(files);
    let Some(there) = there.filter(|_| how == How::Auto) else {
        return (after, format!("{} files", files.len()));
    };
    let updated: Vec<&String> = files.keys().filter(|p| there.contains_key(*p)).collect();
    let counted = format!(
        "{} new and {} changed files",
        files.len() - updated.len(),
        updated.len()
    );
    after["updated"] = json!(updated);
    (after, counted)
}

impl GitLab {
    /// Collect what a step changes, and with `out` carry it out.
    pub(super) async fn step(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        made: &mut Made,
        out: Option<&mut Out>,
    ) -> Result<Outputs, Stop> {
        let input = Input(&operation.input);
        self.noted(&operation.action, &input, made)?;
        let (slug, acts, outputs) = match operation.action.as_str() {
            "publish:gitlab" => self.publish(context, operation, made).await?,
            "gitlab:group:ensureExists" => self.groups(context, &input, made).await?,
            "publish:gitlab:merge-request" => {
                let slug = self.existing(context, &input, made).await?;
                self.merge_request(context, operation, slug, made).await?
            }
            "gitlab:repo:push" => {
                let slug = self.existing(context, &input, made).await?;
                self.push(context, operation, slug, made).await?
            }
            "gitlab:issues:create" => {
                let slug = self.existing(context, &input, made).await?;
                self.issue(operation, slug)?
            }
            "gitlab:projectVariable:create" => {
                let slug = self.existing(context, &input, made).await?;
                self.project_variable(&input, slug)?
            }
            _ => {
                let slug = self.existing(context, &input, made).await?;
                self.pipeline(operation, slug)?
            }
        };
        let doer = Step { gitlab: self, slug };
        carry_out(&doer, context, acts, outputs, made, out).await
    }

    /// Say which inputs do nothing here, and refuse those whose absence would matter.
    fn noted(&self, action: &str, input: &Input<'_>, made: &mut Made) -> Result<(), Stop> {
        let given = input.0.as_object().into_iter().flatten();
        for (name, _) in given.filter(|(_, value)| !is_empty(value)) {
            let why = match name.as_str() {
                "repoUrl" => continue,
                "token" => {
                    "uses the connector's own access, not the token of the person who asks".into()
                }
                "signCommit" | "epicId" | "discussionToResolve"
                | "mergeRequestToResolveDiscussionsOf" => {
                    return blocked(format!("its input {name} is not supported"));
                }
                "setUserAsOwner" => {
                    "cannot tell who the person is in GitLab, so setUserAsOwner does nothing. Name them in ownerUsername".into()
                }
                "assignReviewersFromApprovalRules" => {
                    "does not assign reviewers from approval rules".into()
                }
                name if !inputs(action).contains(&name) => {
                    format!("has no input {name}, so it is ignored")
                }
                _ => continue,
            };
            made.warnings.push(format!("{action} {why}"));
        }
        Ok(())
    }

    /// What `repoUrl` names: the namespace and project, or the path or id in `project`.
    fn named(&self, input: &Input<'_>) -> Result<BTreeMap<String, String>, Stop> {
        let written = input.need("repoUrl")?;
        let url = url::Url::parse(&format!("https://{written}"));
        let Ok(url) = url else {
            return blocked(format!("{written} does not name a project"));
        };
        let host = &url[url::Position::BeforeHost..url::Position::AfterPort];
        if host != self.web() {
            return blocked(format!(
                "{host} is not {}, which this connector serves",
                self.web()
            ));
        }
        let parts = url.query_pairs();
        let parts =
            parts.map(|(key, value)| (key.into_owned(), value.trim_matches('/').to_owned()));
        Ok(parts.filter(|(_, value)| !value.is_empty()).collect())
    }

    /// The path of the project that a step is about, if the operator lets this template change it.
    async fn existing(
        &self,
        context: &Context<'_>,
        input: &Input<'_>,
        made: &Made,
    ) -> Result<String, Stop> {
        let named = self.named(input)?;
        let id = match &input.0["projectId"] {
            Value::Number(id) => Some(id.to_string()),
            Value::String(id) if !id.is_empty() => Some(id.clone()),
            _ => named.get("project").cloned(),
        };
        let slug = match (id, named.get("owner"), named.get("repo")) {
            (Some(id), ..) => id,
            (None, Some(owner), Some(name)) => format!("{owner}/{name}"),
            _ => return blocked("it does not name a project".into()),
        };
        if let Some(created) = made.projects.get(&slug) {
            return Ok(created.clone());
        }
        if made.branches.contains_key(&place("gitlab", &slug)) {
            return Ok(slug);
        }
        let there = self.project(&slug).await?;
        // GitLab also finds a project by its number, and says what its path is.
        let path = there
            .as_ref()
            .and_then(|p| p["path_with_namespace"].as_str());
        let Some(path) = path.filter(|path| self.names(path)) else {
            return blocked(format!(
                "{slug} does not exist, or the connector cannot see it"
            ));
        };
        let owner = path.rsplit_once('/').map_or("", |(owner, _)| owner);
        context.may_change(self, owner, path)?;
        Ok(path.to_owned())
    }

    async fn publish(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        made: &mut Made,
    ) -> Result<(String, Vec<Act>, Outputs), Stop> {
        let input = Input(&operation.input);
        let named = self.named(&input)?;
        let (Some(owner), Some(name)) = (named.get("owner"), named.get("repo")) else {
            return blocked("its repoUrl needs an owner and a repo".into());
        };
        if !valid_group(owner) {
            return blocked(format!("{owner:?} is not the path of a group"));
        }
        let (slug, create) = creation(&input, owner, name)?;
        context.may_change(self, owner, &slug)?;
        let branch = input.text("defaultBranch").unwrap_or("master");
        if !valid_ref(branch) {
            return blocked(format!("{branch:?} is not a branch name"));
        }
        let key = place("gitlab", &slug);
        if made.branches.contains_key(&key) {
            return blocked(format!("{slug} already exists"));
        }
        if let Some(there) = self.project(&slug).await? {
            if !input.flag("skipExisting", false) {
                return blocked(format!("{slug} already exists"));
            }
            let web = there["web_url"].as_str().unwrap_or_default();
            let branch = there["default_branch"].as_str().unwrap_or_default();
            let mut outputs = published(web, branch, there["id"].clone(), None);
            set(&mut outputs, "created", json!(false));
            return Ok((slug, vec![], outputs));
        }
        match meaning(&self.web(), &slug) {
            Some(Meaning::Certain(what)) => {
                return blocked(format!(
                    "GitLab uses the project {slug} for the {what} of all of {owner}; create it by hand"
                ));
            }
            Some(Meaning::Possible) => made.warnings.push(format!(
                "step {}: if this GitLab serves Pages at the domain that {slug} ends with, the \
                 project becomes the website of all of {owner}",
                operation.step
            )),
            None => {}
        }
        let new_group = made.groups.contains_key(&owner.to_lowercase());
        if !new_group && self.namespace(owner).await?.is_none() {
            return blocked(format!(
                "the group {owner} does not exist, or the connector cannot see it"
            ));
        }
        let mut acts = vec![create];
        acts.extend(self.owner(&input, &slug, made).await?);
        let sends = operation.input["sourcePath"] != false;
        if sends {
            acts.push(first_commit(context, operation, &slug, branch)?);
            acts.extend(branches(&input, &slug)?);
        }
        acts.extend(variables(&input, &slug));
        let id = json!(UNKNOWN_PROJECT + made.branches.len());
        made.branches.insert(key, branch.to_owned());
        made.projects.insert(id.to_string(), slug.clone());
        let web = format!("{}/{slug}", self.url);
        let commit = sends.then_some(UNKNOWN_COMMIT);
        Ok((slug, acts, published(&web, branch, id, commit)))
    }

    async fn namespace(&self, path: &str) -> Result<Option<Value>, String> {
        self.get(&format!("/namespaces/{}", segment(path))).await
    }

    /// The id of a person. GitLab finds only the exact name.
    async fn person(&self, name: &str) -> Result<Option<Value>, String> {
        let found = self
            .get(&format!("/users?username={}", segment(name)))
            .await?;
        let id = found.map(|found| found[0]["id"].clone());
        Ok(id.filter(Value::is_number))
    }

    /// The person that `ownerUsername` makes an owner of a new project.
    async fn owner(
        &self,
        input: &Input<'_>,
        slug: &str,
        made: &mut Made,
    ) -> Result<Option<Act>, Stop> {
        let Some(name) = input.text("ownerUsername") else {
            return Ok(None);
        };
        let Some(id) = self.person(name).await? else {
            made.warnings.push(format!(
                "GitLab has no user {name}, so {slug} gets no owner of that name"
            ));
            return Ok(None);
        };
        let effect = effect(
            format!("user/{name}"),
            Does::Grant,
            json!({"project": slug, "permission": "owner"}),
            format!("Make {name} an owner of {slug}"),
        );
        let sent = json!({"user_id": id, "access_level": OWNER});
        let sent = call(format!("{}/members", at(slug)), sent);
        Ok(Some(calls(false, effect, vec![sent])))
    }

    async fn default_branch(&self, slug: &str, made: &Made) -> Result<String, String> {
        if let Some(branch) = made.branches.get(&place("gitlab", slug)) {
            return Ok(branch.clone());
        }
        let project = self.project(slug).await?.unwrap_or_default();
        let branch = project["default_branch"].as_str().map(str::to_owned);
        branch.ok_or_else(|| format!("{slug} has no default branch"))
    }

    async fn branch(&self, slug: &str, name: &str) -> Result<Option<Value>, String> {
        let path = format!("{}/repository/branches/{}", at(slug), segment(name));
        self.get(&path).await
    }

    async fn merge_request(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        slug: String,
        made: &mut Made,
    ) -> Result<(String, Vec<Act>, Outputs), Stop> {
        let input = Input(&operation.input);
        let (branch, title) = (input.need("branchName")?, input.need("title")?);
        let base = match input.text("targetBranchName") {
            Some(base) => base.to_owned(),
            None => self.default_branch(&slug, made).await?,
        };
        if ![branch, &base].into_iter().all(valid_ref) || branch == base {
            return blocked(format!("{branch:?} to {base:?} are not two branch names"));
        }
        let (mut files, how) = changes(operation)?;
        // What an earlier step changed is known when this one runs.
        let here = place("gitlab", &slug);
        let new =
            made.branches.contains_key(&here) || made.pushed.contains(&format!("{here} {base}"));
        let (mut there, mut head) = (None, Value::Null);
        let mut from = Some(base.clone());
        if !new {
            if self.branch(&slug, &base).await?.is_none() {
                return blocked(format!("{slug} has no branch {base}"));
            }
            let listing = self.files(&slug, &base).await?;
            files = differing(files, &listing, how);
            there = Some(listing);
            if let Some(found) = self.branch(&slug, branch).await? {
                if !files.is_empty() {
                    return blocked(format!("{slug} already has a branch {branch}"));
                }
                from = None;
                head = found["commit"]["id"].clone();
            }
        }
        if !made.pushed.insert(format!("{here} {branch}")) {
            return blocked(format!("an earlier step already uses the branch {branch}"));
        }
        let sent = self.request_body(&input, made).await?;
        let auto_merge = input.flag("autoMerge", false);
        let (mut after, counted) = shown(&files, there.as_ref(), how);
        for (key, value) in sent.as_object().into_iter().flatten() {
            after[key] = value.clone();
        }
        after["target_branch"] = json!(base);
        after["auto_merge"] = json!(auto_merge);
        let merged = match auto_merge {
            true => ", and merge it when its checks pass",
            false => "",
        };
        let counted = match &head {
            Value::Null => counted,
            head => {
                after["proposes"] = head.clone();
                "what that branch already holds".to_owned()
            }
        };
        let detail = format!(
            "Open a merge request in {slug} from {branch} to {base} with {counted}{merged}"
        );
        let act = Act {
            effect: effect(
                format!("merge-request/{slug}/{branch}"),
                Does::Create,
                after,
                detail,
            ),
            must: true,
            todo: Todo::MergeRequest(Box::new(MergeRequest {
                commit: Commit {
                    branch: branch.to_owned(),
                    from,
                    message: format!("{title}\n\n{}", trailers(context.command)),
                    author: None,
                    files,
                    how,
                    empty: false,
                },
                body: {
                    let mut body = sent;
                    body["source_branch"] = json!(branch);
                    body["target_branch"] = json!(base);
                    body
                },
                auto_merge,
                head,
            })),
        };
        let web = format!("{}/{slug}/-/merge_requests/{UNKNOWN_NUMBER}", self.url);
        let outputs = vec![
            output("projectid", slug.as_str()),
            output("targetBranchName", base),
            output("projectPath", slug.as_str()),
            output("mergeRequestUrl", web),
        ];
        Ok((slug, vec![act], outputs))
    }

    /// What a merge request says, and who it is for.
    async fn request_body(&self, input: &Input<'_>, made: &mut Made) -> Result<Value, Stop> {
        let mut people = BTreeMap::new();
        let assignee = input.text("assignee");
        for name in input.texts("reviewers").into_iter().chain(assignee) {
            match self.person(name).await? {
                Some(id) => _ = people.insert(name, id),
                None => made
                    .warnings
                    .push(format!("GitLab has no user {name}, so nobody is asked")),
            }
        }
        let reviewers: Vec<&Value> = input
            .texts("reviewers")
            .iter()
            .filter_map(|name| people.get(name))
            .collect();
        let labels = match &input.0["labels"] {
            Value::Array(_) => json!(input.texts("labels").join(",")),
            labels => labels.clone(),
        };
        Ok(body(json!({
            "title": input.0["title"], "description": input.0["description"], "labels": labels,
            "remove_source_branch": input.flag("removeSourceBranch", false),
            "assignee_id": assignee.and_then(|name| people.get(name)),
            "reviewer_ids": if reviewers.is_empty() { Value::Null } else { json!(reviewers) },
        })))
    }

    async fn push(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        slug: String,
        made: &mut Made,
    ) -> Result<(String, Vec<Act>, Outputs), Stop> {
        let input = Input(&operation.input);
        let (branch, said) = (input.need("branchName")?, input.need("commitMessage")?);
        if !valid_ref(branch) {
            return blocked(format!("{branch:?} is not a branch name"));
        }
        let (mut files, how) = changes(operation)?;
        let base = self.default_branch(&slug, made).await?;
        let mut from = (branch != base).then_some(base);
        let mut there = None;
        // Whether a branch is there that this pass made is known when the step runs.
        let here = place("gitlab", &slug);
        let pushed = |branch: &str| made.pushed.contains(&format!("{here} {branch}"));
        let new = made.branches.contains_key(&here)
            || (from.as_deref().is_some_and(pushed) && self.branch(&slug, branch).await?.is_none());
        if pushed(branch) {
            from = None;
        } else if !new {
            if self.branch(&slug, branch).await?.is_some() {
                from = None;
            }
            let listing = self.files(&slug, from.as_deref().unwrap_or(branch)).await?;
            files = differing(files, &listing, how);
            there = Some(listing);
        }
        made.pushed.insert(format!("{here} {branch}"));
        let empty = input.flag("allowEmpty", false);
        let mut outputs = vec![
            output("projectid", slug.as_str()),
            output("projectPath", slug.as_str()),
        ];
        if files.is_empty() && !empty && from.is_none() {
            made.warnings.push(format!(
                "{slug} already has these files on {branch}, so nothing is committed"
            ));
            return Ok((slug, vec![], outputs));
        }
        if !files.is_empty() || empty {
            outputs.push(output("commitHash", UNKNOWN_COMMIT));
        }
        let (mut after, counted) = shown(&files, there.as_ref(), how);
        after["branch"] = json!(branch);
        after["message"] = json!(said);
        after["from"] = json!(from);
        let act = Act {
            effect: effect(
                format!("contents/{slug}/{branch}"),
                Does::Update,
                after,
                format!("Commit {counted} to the branch {branch} of {slug}"),
            ),
            must: true,
            todo: Todo::Commit(Commit {
                branch: branch.to_owned(),
                from,
                message: format!("{said}\n\n{}", trailers(context.command)),
                author: None,
                files,
                how,
                empty,
            }),
        };
        Ok((slug, vec![act], outputs))
    }

    /// The groups of a path that do not exist yet.
    async fn groups(
        &self,
        context: &Context<'_>,
        input: &Input<'_>,
        made: &mut Made,
    ) -> Result<(String, Vec<Act>, Outputs), Stop> {
        self.named(input)?;
        let mut parts: Vec<(String, String)> = vec![];
        for part in input.0["path"].as_array().into_iter().flatten() {
            match part.as_str() {
                Some(text) => parts.extend(text.split('/').map(|p| (p.to_owned(), p.to_owned()))),
                None => {
                    let text = |key: &str| part[key].as_str().unwrap_or_default().to_owned();
                    parts.push((text("name"), text("slug")));
                }
            }
        }
        let (mut path, mut acts, mut id) = (String::new(), vec![], Value::Null);
        let last = parts.len().saturating_sub(1);
        for (at, (name, slug)) in parts.into_iter().enumerate() {
            if !valid_name(&slug) {
                return blocked(format!("{slug:?} is not the path of a group"));
            }
            let parent = path.clone();
            path = match parent.is_empty() {
                true => slug.clone(),
                false => format!("{parent}/{slug}"),
            };
            if let Some(known) = made.groups.get(&path.to_lowercase()) {
                id = known.clone();
                continue;
            }
            if let Some(there) = self.get(&format!("/groups/{}", segment(&path))).await? {
                id = there["id"].clone();
                continue;
            }
            context.may_change(self, &path, &path)?;
            id = json!(UNKNOWN_NUMBER);
            made.groups.insert(path.to_lowercase(), id.clone());
            let mut body = json!({"name": name, "path": slug});
            if let Some(description) = input.text("description").filter(|_| at == last) {
                body["description"] = json!(description);
            }
            acts.push(Act {
                effect: effect(
                    format!("group/{path}"),
                    Does::Create,
                    body.clone(),
                    format!("Create the group {path}"),
                ),
                must: true,
                todo: Todo::Group { parent, body },
            });
        }
        let outputs = (!id.is_null()).then(|| output("groupId", id));
        Ok((path, acts, outputs.into_iter().collect()))
    }

    fn project_variable(
        &self,
        input: &Input<'_>,
        slug: String,
    ) -> Result<(String, Vec<Act>, Outputs), Stop> {
        input.need("key")?;
        for flag in ["variableProtected", "masked", "maskedAndHidden", "raw"] {
            if !(input.0[flag].is_null() || input.0[flag].is_boolean()) {
                return blocked(format!("its input {flag} must be true or false"));
            }
        }
        let body = body(json!({
            "key": input.0["key"], "value": input.0["value"],
            "variable_type": input.or("variableType", json!("env_var")),
            "protected": input.flag("variableProtected", false),
            "masked": input.flag("masked", false),
            "masked_and_hidden": input.flag("maskedAndHidden", false),
            "raw": input.flag("raw", false),
            "environment_scope": input.or("environmentScope", json!("*")),
        }));
        let act = variable(&slug, &body);
        Ok((slug, vec![act], vec![]))
    }

    fn issue(
        &self,
        operation: &Operation,
        slug: String,
    ) -> Result<(String, Vec<Act>, Outputs), Stop> {
        let input = Input(&operation.input);
        let title = input.need("title")?;
        let given = |key: &str| input.text(key).map_or(Value::Null, |text| json!(text));
        let after = body(json!({
            "title": title, "description": given("description"),
            "assignee_ids": input.0["assignees"], "confidential": input.0["confidential"],
            "created_at": given("createdAt"), "due_date": given("dueDate"),
            "labels": given("labels"), "issue_type": given("issueType"),
            "milestone_id": input.0["milestoneId"], "weight": input.0["weight"],
        }));
        let mut sent = call(format!("{}/issues", at(&slug)), after.clone());
        sent.returns = &[
            ("issueUrl", "web_url"),
            ("issueId", "id"),
            ("issueIid", "iid"),
        ];
        let effect = effect(
            format!("issue/{slug}/{}", operation.step),
            Does::Create,
            after,
            format!("Create the issue \"{title}\" in {slug}"),
        );
        let web = format!("{}/{slug}/-/issues/{UNKNOWN_NUMBER}", self.url);
        let outputs = vec![
            output("issueUrl", web),
            output("issueId", UNKNOWN_NUMBER),
            output("issueIid", UNKNOWN_NUMBER),
        ];
        Ok((slug, vec![calls(true, effect, vec![sent])], outputs))
    }

    fn pipeline(
        &self,
        operation: &Operation,
        slug: String,
    ) -> Result<(String, Vec<Act>, Outputs), Stop> {
        let input = Input(&operation.input);
        let branch = input.need("branch")?;
        let body = json!({"ref": branch, "variables": input.or("variables", json!({}))});
        let act = Act {
            effect: effect(
                format!("pipeline/{slug}/{}", operation.step),
                Does::Create,
                body.clone(),
                format!("Start a pipeline of {slug} on {branch}"),
            ),
            must: true,
            todo: Todo::Pipeline { body },
        };
        let web = format!("{}/{slug}/-/pipelines/{UNKNOWN_NUMBER}", self.url);
        Ok((slug, vec![act], vec![output("pipelineUrl", web)]))
    }

    /// Start the pipeline that stands in for a step. It reads the step's input from its variables.
    pub(super) async fn start_pipeline(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        (project, reference): (&str, &str),
        sent: Value,
        made: &mut Made,
        out: Option<&mut Out>,
    ) -> Result<Outputs, Stop> {
        let Operation { step, action, .. } = operation;
        let variables: Map<String, Value> = [
            ("SEIKIKA_ACTION", action.clone()),
            ("SEIKIKA_STEP", step.clone()),
            ("SEIKIKA_INPUT", sent.to_string()),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), json!(value)))
        .collect();
        let act = Act {
            effect: effect(
                format!("pipeline/{project}/{step}"),
                Does::Create,
                json!({"ref": reference, "input": sent}),
                format!("Start a pipeline of {project} for {action}"),
            ),
            must: true,
            todo: Todo::Pipeline {
                body: json!({"ref": reference, "variables": variables}),
            },
        };
        let slug = project.to_owned();
        let step = Step { gitlab: self, slug };
        carry_out(&step, context, vec![act], vec![], made, out).await
    }
}

/// The outputs of `publish:gitlab`.
fn published(web: &str, branch: &str, id: Value, commit: Option<&str>) -> Outputs {
    let mut outputs: Outputs = vec![];
    outputs.extend(commit.map(|commit| output("commitHash", commit)));
    outputs.push(output("remoteUrl", web));
    outputs.push(output("repoContentsUrl", format!("{web}/-/blob/{branch}")));
    outputs.push(output("projectId", id));
    outputs.push(output("created", true));
    outputs
}

fn first_commit(
    context: &Context<'_>,
    operation: &Operation,
    slug: &str,
    branch: &str,
) -> Result<Act, Stop> {
    let input = Input(&operation.input);
    let mut files = without_links(sendable(operation)?)?;
    if let Some(marker) = &context.marker {
        files.insert(MARKER.into(), Change::Write(marker.clone()));
    }
    let said = input.text("gitCommitMessage").unwrap_or("initial commit");
    let mut after = described(&files);
    after["branch"] = json!(branch);
    after["message"] = json!(said);
    if let Some(author) = input.author() {
        after["author"] = author;
    }
    let detail = format!("Commit {} files to {slug}", files.len());
    Ok(Act {
        effect: effect(format!("contents/{slug}"), Does::Create, after, detail),
        must: true,
        todo: Todo::Commit(Commit {
            branch: branch.to_owned(),
            from: None,
            message: format!("{said}\n\n{}", trailers(context.command)),
            author: input.author(),
            files,
            how: How::Create,
            empty: true,
        }),
    })
}

/// A step that changes one project.
struct Step<'a> {
    gitlab: &'a GitLab,
    slug: String,
}

impl Doer<Todo> for Step<'_> {
    fn files<'a>(&self, todo: &'a Todo) -> Option<&'a Files> {
        match todo {
            Todo::Commit(commit) => Some(&commit.files),
            Todo::MergeRequest(asked) => Some(&asked.commit.files),
            _ => None,
        }
    }

    async fn act(
        &self,
        todo: Todo,
        made: &mut Made,
        outputs: &mut Outputs,
        out: &mut Out,
    ) -> Result<bool, String> {
        match todo {
            Todo::Project { namespace, body } => {
                self.create(&namespace, body, made, outputs, out).await?;
            }
            Todo::Group { parent, mut body } => {
                let mut path = body["path"].as_str().unwrap_or_default().to_owned();
                if !parent.is_empty() {
                    let at = format!("/groups/{}", segment(&parent));
                    // Without its parent it would become a group of its own.
                    let id = self.gitlab.get(&at).await?.map(|found| found["id"].clone());
                    let id = id.filter(Value::is_number);
                    body["parent_id"] = id.ok_or(format!("the group {parent} is not there"))?;
                    path = format!("{parent}/{path}");
                }
                let created = self.gitlab.write(Method::POST, "/groups", &body).await?;
                made.groups
                    .insert(path.to_lowercase(), created["id"].clone());
                set(outputs, "groupId", created["id"].clone());
            }
            Todo::Commit(commit) => match self.commit(&commit, made).await? {
                Some(id) => set(outputs, "commitHash", json!(id)),
                None => {
                    outputs.retain(|(name, _)| name != "commitHash");
                    return Ok(made.begun);
                }
            },
            Todo::MergeRequest(asked) => self.open(&asked, made, outputs, out).await?,
            Todo::Pipeline { body } => self.trigger(body, made, outputs, out).await?,
            Todo::Calls(calls) => {
                for call in calls {
                    let sent = self.gitlab.send(Method::POST, &call.path, Some(&call.body));
                    let answer = match sent.await {
                        Err(refused) if refused.status == 409 && call.there => continue,
                        answer => answer.map_err(|refused| refused.message)?,
                    };
                    made.begun = true;
                    for (name, field) in call.returns {
                        set(outputs, name, answer[field].clone());
                    }
                }
            }
        }
        Ok(true)
    }
}

impl Step<'_> {
    async fn create(
        &self,
        namespace: &str,
        mut body: Value,
        made: &mut Made,
        outputs: &mut Outputs,
        out: &mut Out,
    ) -> Result<(), String> {
        let found = self.gitlab.namespace(namespace).await?;
        let found = found.ok_or_else(|| format!("the group {namespace} does not exist"))?;
        body["namespace_id"] = found["id"].clone();
        let created = self.gitlab.write(Method::POST, "/projects", &body).await?;
        let text = |key: &str| created[key].as_str().unwrap_or_default();
        let (web, slug) = (text("web_url"), text("path_with_namespace"));
        out.external(slug, Some(web));
        let shown = outputs.iter().find(|(name, _)| name == "repoContentsUrl");
        let branch = shown.and_then(|(_, url)| url.as_str()?.rsplit_once("/-/blob/"));
        let contents = format!("{web}/-/blob/{}", branch.map_or("master", |(_, b)| b));
        set(outputs, "remoteUrl", json!(web));
        set(outputs, "repoContentsUrl", json!(contents));
        set(outputs, "projectId", created["id"].clone());
        made.projects.insert(created["id"].to_string(), slug.into());
        made.repositories.push(Repository {
            kind: "gitlab",
            id: created["id"].clone(),
            slug: slug.into(),
            url: web.into(),
            default_branch: None,
        });
        Ok(())
    }

    /// Send a commit, and its branch when it is new. Returns the commit, if there was one to make.
    async fn commit(&self, asked: &Commit, made: &mut Made) -> Result<Option<String>, String> {
        let gitlab = self.gitlab;
        let repository = format!("{}/repository", at(&self.slug));
        // The first commit has no branch to compare with.
        let first = asked.from.is_none() && asked.how == How::Create;
        let there = match first {
            true => Listing::new(),
            false => {
                let reference = asked.from.as_deref().unwrap_or(&asked.branch);
                let listing = gitlab.files(&self.slug, reference).await;
                listing.map_err(|_| format!("{} could not be read", self.slug))?
            }
        };
        let files = differing(asked.files.clone(), &there, asked.how);
        if files.is_empty() && !asked.empty {
            if let Some(from) = &asked.from {
                let body = json!({"branch": asked.branch, "ref": from});
                let path = format!("{repository}/branches");
                gitlab.write(Method::POST, &path, &body).await?;
                made.begun = true;
            }
            return Ok(None);
        }
        let mut sent = json!({
            "branch": asked.branch, "commit_message": asked.message, "stats": false,
            "actions": actions(&files, &there, asked.how),
        });
        if let Some(from) = &asked.from {
            sent["start_branch"] = json!(from);
        }
        if files.is_empty() {
            sent["allow_empty"] = json!(true);
        }
        if let Some(author) = &asked.author {
            sent["author_name"] = author["name"].clone();
            sent["author_email"] = author["email"].clone();
        }
        let path = format!("{repository}/commits");
        let commit = gitlab.write(Method::POST, &path, &sent).await?;
        made.begun = true;
        let id = commit["id"].as_str().map(str::to_owned);
        id.map(Some)
            .ok_or_else(|| "GitLab's answer has no commit".into())
    }

    async fn open(
        &self,
        asked: &MergeRequest,
        made: &mut Made,
        outputs: &mut Outputs,
        out: &mut Out,
    ) -> Result<(), String> {
        let commit = &asked.commit;
        if commit.from.is_some() {
            self.commit(commit, made).await?;
        }
        let path = format!("{}/merge_requests", at(&self.slug));
        let opened = self.gitlab.write(Method::POST, &path, &asked.body).await?;
        made.begun = true;
        let web = opened["web_url"].as_str();
        let number = &opened["iid"];
        out.external(&format!("{}!{number}", self.slug), web);
        set(outputs, "mergeRequestUrl", opened["web_url"].clone());
        if asked.auto_merge {
            let path = format!("{path}/{number}/merge");
            let body = body(json!({"auto_merge": true, "sha": asked.head}));
            // GitLab refuses until it has checked whether the branches can be merged.
            for wait in [1, 2, 4, 0] {
                let merged = self.gitlab.send(Method::PUT, &path, Some(&body)).await;
                match merged {
                    Ok(_) => break,
                    Err(refused) if wait > 0 && [405, 406, 422].contains(&refused.status) => {
                        tokio::time::sleep(Duration::from_secs(wait)).await;
                    }
                    Err(refused) => return Err(refused.message),
                }
            }
        }
        Ok(())
    }

    async fn trigger(
        &self,
        mut body: Value,
        made: &mut Made,
        outputs: &mut Outputs,
        out: &mut Out,
    ) -> Result<(), String> {
        let triggers = format!("{}/triggers", at(&self.slug));
        let named = json!({"description": "Seikika, for one pipeline"});
        let trigger = self.gitlab.write(Method::POST, &triggers, &named).await?;
        body["token"] = trigger["token"].clone();
        out.hide(trigger["token"].as_str().unwrap_or_default());
        let path = format!("{}/trigger/pipeline", at(&self.slug));
        let started = self.gitlab.write(Method::POST, &path, &body).await;
        let old = format!("{triggers}/{}", trigger["id"]);
        let mut left = self.gitlab.send(Method::DELETE, &old, None).await;
        if left.is_err() {
            left = self.gitlab.send(Method::DELETE, &old, None).await;
        }
        if let Err(e) = left
            .map(drop)
            .or_else(|e| if e.status == 404 { Ok(()) } else { Err(e) })
        {
            made.begun = true;
            let left = format!("the trigger token {} is still there", trigger["id"]);
            out.log("warn", &format!("{left}: {}", e.message));
        }
        let started = started?;
        made.begun = true;
        let web = started["web_url"].as_str();
        out.external(&format!("{}#{}", self.slug, started["id"]), web);
        if outputs.iter().any(|(name, _)| name == "pipelineUrl") {
            set(outputs, "pipelineUrl", started["web_url"].clone());
        }
        Ok(())
    }
}

/// The files of a commit in the form that GitLab takes.
fn actions(files: &Files, there: &Listing, how: How) -> Vec<Value> {
    let action = |path: &str| match how {
        How::Create => "create",
        How::Update => "update",
        How::Auto if there.contains_key(path) => "update",
        How::Auto => "create",
    };
    files
        .iter()
        .map(|(path, change)| match change {
            Change::Write(File::Regular {
                content,
                executable,
            }) => {
                let mut sent = json!({"action": action(path), "file_path": path,
                                      "encoding": "base64", "content": BASE64.encode(content)});
                // GitLab ignores the mode of a file that it updates.
                if sent["action"] == "create" {
                    sent["execute_filemode"] = json!(executable);
                }
                sent
            }
            _ => json!({"action": "delete", "file_path": path}),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_has_the_hash_that_git_gives_it() {
        assert_eq!(blob_id(b"hi"), "32f95c0d1244a78b2be1bab8de17906fabb2c4a8");
    }

    #[test]
    fn a_name_with_a_meaning_for_the_group_is_known() {
        let certain = |what| Some(Meaning::Certain(what));
        for (host, slug, expected) in [
            (
                "git.acme.dev",
                "acme/eng/GitLab-Profile",
                certain("profile"),
            ),
            ("gitlab.com", "Acme/acme.GitLab.io", certain("website")),
            (
                "git.acme.dev",
                "acme/Acme.pages.acme.dev",
                Some(Meaning::Possible),
            ),
            // Only a top-level group has a website, and only at the domain of Pages.
            ("gitlab.com", "acme/eng/eng.gitlab.io", None),
            ("gitlab.com", "acme/Acme.Billing.Api", None),
            ("git.acme.dev", "acme/Acme.Billing", None),
            ("git.acme.dev", "acme/other.gitlab.io", None),
            ("git.acme.dev", "acme/gitlab-profiles", None),
        ] {
            assert_eq!(meaning(host, slug), expected, "{host} {slug}");
        }
    }

    #[test]
    fn a_setting_cannot_move_a_project_out_of_its_group() {
        for key in ["namespace_id", "namespaceId", "import_url"] {
            let input = json!({"settings": {key: 7}});
            assert!(creation(&Input(&input), "acme", "ledger").is_err(), "{key}");
        }
        let input = json!({"settings": {"path": "../other/ledger"}});
        assert!(creation(&Input(&input), "acme", "ledger").is_err());
        let input = json!({"settings": {"path": "books", "visibility": "public"}});
        let (slug, act) = creation(&Input(&input), "acme/eng", "ledger").ok().unwrap();
        assert_eq!(slug, "acme/eng/books");
        assert_eq!(
            act.effect["detail"],
            "Create the public project acme/eng/books"
        );
    }

    #[test]
    fn a_new_project_knows_its_default_branch_before_its_first_commit() {
        for (input, expected) in [
            (json!({"defaultBranch": "trunk"}), json!("trunk")),
            (json!({}), json!("master")),
            // Without a commit, only a branch that the template names is worth telling.
            (json!({"sourcePath": false}), Value::Null),
        ] {
            let (_, act) = creation(&Input(&input), "acme", "ledger").ok().unwrap();
            let Todo::Project { body, .. } = act.todo else {
                panic!("a project is made first")
            };
            assert_eq!(body["default_branch"], expected, "{input}");
        }
    }

    #[test]
    fn a_masked_variable_is_not_shown() {
        let wanted = json!({"key": "KEY", "value": "hunter2", "masked": true});
        assert!(
            !variable("a/b", &wanted)
                .effect
                .to_string()
                .contains("hunter2")
        );
        let wanted = json!({"key": "KEY", "value": "plain", "masked": false});
        assert!(
            variable("a/b", &wanted)
                .effect
                .to_string()
                .contains("plain")
        );
    }
}
