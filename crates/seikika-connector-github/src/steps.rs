//! Carry out the steps of a Backstage template that change something in GitHub.
//!
//! Each step becomes a list of [`Act`]s: the effect that a requester confirms, and the requests that
//! cause it. A preview collects the effects and a run also sends the requests, so neither can say
//! something else than the other. Defaults and requests follow
//! `@backstage/plugin-scaffolder-backend-module-github` 0.9.

use super::GitHub;
use super::requests;
use super::scaffold::{SoftwareTemplate, Stand, Stop};
use super::templates::{self, MARKER, Tree, valid_name, valid_ref};
use reqwest::Method;
use seikika_connect::sdk::Out;
use seikika_scaffold::publish::{self, Files, Target};
use seikika_scaffold::run::Outputs;
use seikika_scaffold::{Change, File, Operation};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// What the steps of one pass have done so far, or would do.
#[derive(Default)]
pub struct Made {
    pub effects: Vec<Value>,
    pub warnings: Vec<String>,
    /// GitHub's answer for each repository that was created.
    pub repositories: Vec<Value>,
    /// The default branch of each repository that this template creates.
    branches: BTreeMap<String, String>,
    /// The branches that pull requests of this pass pushed, as `owner/name branch`.
    pushed: BTreeSet<String>,
    /// The steps that sent a web request whose answer a preview does not know.
    pub asked: BTreeSet<String>,
    /// What GitHub answered in place of what the preview predicted, such as a commit.
    answered: Vec<(Value, Value)>,
    /// Whether the change in progress has altered something already.
    begun: bool,
}

impl Made {
    /// A change that was made. It is reported at once: a run that is cut off still says so.
    pub fn record(&mut self, effect: Value, out: &mut Out) {
        out.effect(effect.clone());
        self.effects.push(effect);
    }

    /// Keep what GitHub answered in place of what the preview predicted.
    fn learn(&mut self, predicted: &Outputs, outputs: &Outputs) {
        for (name, real) in outputs {
            let shown = predicted.iter().find(|(found, _)| found == name);
            if let Some((_, shown)) = shown.filter(|(_, shown)| shown != real) {
                self.answered.push((real.clone(), shown.clone()));
            }
        }
    }
}

/// What a step's changes depend on besides the step.
pub struct Context<'a> {
    pub template: &'a SoftwareTemplate,
    pub command: &'a Value,
    /// The record of origin that a new repository carries.
    pub marker: Option<File>,
    /// The confirmed effects, when the step is to be carried out.
    pub confirmed: Option<&'a [Value]>,
}

impl Context<'_> {
    /// Refuse an effect that the requester did not confirm. It may differ from the confirmed one
    /// only where GitHub's answer took the place of a predicted one.
    pub fn confirm(&self, effect: &Value, files: Option<&Files>, made: &Made) -> Result<(), Stop> {
        let confirmed = self.confirmed.unwrap_or_default();
        // A number such as 7 can also stand in a file by chance, so try without them first.
        let known = [false, true].into_iter().any(|numbers| {
            let predicted = Predicted::of(&made.answered, numbers);
            let mut effect = predicted.value(effect);
            if let Some(files) = files {
                let described = described(&predicted.files(files));
                for (key, value) in described.as_object().into_iter().flatten() {
                    effect["after"][key] = value.clone();
                }
            }
            let same = |c: &Value| {
                ["resource", "operation", "after"]
                    .iter()
                    .all(|key| c[key] == effect[key])
            };
            confirmed.iter().any(same)
        });
        let detail = effect["detail"].as_str().unwrap_or_default();
        known
            .then_some(())
            .ok_or_else(|| Stop::Failed(format!("{detail}: this is not what the preview showed")))
    }
}

/// Text with GitHub's answers turned back into what the preview predicted.
struct Predicted(Vec<(String, String)>);

impl Predicted {
    fn of(answered: &[(Value, Value)], numbers: bool) -> Predicted {
        let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
        let mut pairs: Vec<(String, String)> = answered
            .iter()
            .filter(|(real, _)| numbers || real.is_string())
            .map(|(real, predicted)| (text(real), text(predicted)))
            .filter(|(real, _)| !real.is_empty())
            .collect();
        // An address holds the number of what it leads to.
        pairs.sort_by_key(|(real, _)| std::cmp::Reverse(real.len()));
        Predicted(pairs)
    }

    fn text(&self, text: &str) -> String {
        let back = |text: String, (real, predicted): &(String, String)| {
            text.replace(real.as_str(), predicted)
        };
        self.0.iter().fold(text.to_owned(), back)
    }

    fn value(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => json!(self.text(s)),
            Value::Number(n) => {
                let n = n.to_string();
                let back = self.0.iter().find(|(real, _)| *real == n);
                back.and_then(|(_, predicted)| serde_json::from_str(predicted).ok())
                    .unwrap_or_else(|| value.clone())
            }
            Value::Array(items) => items.iter().map(|i| self.value(i)).collect(),
            Value::Object(fields) => fields
                .iter()
                .map(|(key, item)| (key.clone(), self.value(item)))
                .collect(),
            other => other.clone(),
        }
    }

    fn files(&self, files: &Files) -> Files {
        let back = |change: &Change| match change {
            Change::Write(File::Regular {
                content,
                executable,
            }) => match std::str::from_utf8(content) {
                Ok(text) => Change::Write(File::Regular {
                    content: self.text(text).into_bytes(),
                    executable: *executable,
                }),
                Err(_) => change.clone(),
            },
            other => other.clone(),
        };
        files
            .iter()
            .map(|(path, change)| (self.text(path), back(change)))
            .collect()
    }
}

struct Act {
    effect: Value,
    /// Backstage goes on when some settings fail, such as branch protection on a free plan.
    must: bool,
    todo: Todo,
}

enum Todo {
    Create(Value),
    Commit(Commit),
    PullRequest(Box<PullRequest>),
    Calls(Vec<Call>),
}

struct Call {
    method: Method,
    path: String,
    body: Value,
    /// Which field of the answer each output takes.
    returns: &'static [(&'static str, &'static str)],
}

struct Commit {
    branch: String,
    message: String,
    author: Option<Value>,
    files: Files,
}

struct PullRequest {
    base: String,
    commit: Commit,
    title: String,
    body: Option<String>,
    draft: bool,
    update: bool,
    create_when_empty: bool,
    reviewers: Value,
    team_reviewers: Value,
    assignees: Value,
}

const REPOSITORY: [&str; 30] = [
    "repoUrl",
    "description",
    "homepage",
    "access",
    "repoVisibility",
    "deleteBranchOnMerge",
    "allowMergeCommit",
    "allowSquashMerge",
    "squashMergeCommitTitle",
    "squashMergeCommitMessage",
    "allowRebaseMerge",
    "allowAutoMerge",
    "allowUpdateBranch",
    "collaborators",
    "hasProjects",
    "hasWiki",
    "hasIssues",
    "token",
    "topics",
    "repoVariables",
    "secrets",
    "oidcCustomization",
    "customProperties",
    "subscribe",
    "defaultBranch",
    "gitCommitMessage",
    "gitAuthorName",
    "gitAuthorEmail",
    "sourcePath",
    "autoInit",
];
const PROTECTION: [&str; 15] = [
    "protectDefaultBranch",
    "protectEnforceAdmins",
    "requireCodeOwnerReviews",
    "dismissStaleReviews",
    "bypassPullRequestAllowances",
    "requiredApprovingReviewCount",
    "restrictions",
    "requiredStatusCheckContexts",
    "requireBranchesToBeUpToDate",
    "requiredConversationResolution",
    "requireLastPushApproval",
    "requiredCommitSigning",
    "requiredLinearHistory",
    "blockCreations",
    "branch",
];
const OTHERS: [(&str, &[&str]); 6] = [
    (
        "publish:github:pull-request",
        &[
            "repoUrl",
            "branchName",
            "targetBranchName",
            "title",
            "description",
            "draft",
            "sourcePath",
            "targetPath",
            "filesToDelete",
            "token",
            "reviewers",
            "assignees",
            "teamReviewers",
            "commitMessage",
            "update",
            "forceFork",
            "gitAuthorName",
            "gitAuthorEmail",
            "forceEmptyGitAuthor",
            "createWhenEmpty",
        ],
    ),
    (
        "github:actions:dispatch",
        &[
            "repoUrl",
            "workflowId",
            "branchOrTagName",
            "workflowInputs",
            "returnWorkflowRunDetails",
            "token",
        ],
    ),
    (
        "github:issues:label",
        &["repoUrl", "number", "labels", "token"],
    ),
    (
        "github:issues:create",
        &[
            "repoUrl",
            "title",
            "body",
            "assignees",
            "milestone",
            "labels",
            "token",
        ],
    ),
    (
        "github:environment:create",
        &[
            "repoUrl",
            "name",
            "deploymentBranchPolicy",
            "customBranchPolicyNames",
            "customTagPolicyNames",
            "environmentVariables",
            "secrets",
            "token",
            "waitTimer",
            "preventSelfReview",
            "reviewers",
        ],
    ),
    (
        "github:webhook",
        &[
            "repoUrl",
            "webhookUrl",
            "webhookSecret",
            "events",
            "active",
            "contentType",
            "insecureSsl",
            "token",
        ],
    ),
];

fn knows(action: &str, input: &str) -> bool {
    match OTHERS.iter().find(|(name, _)| *name == action) {
        Some((_, inputs)) => inputs.contains(&input),
        None => REPOSITORY.contains(&input) || PROTECTION.contains(&input),
    }
}

fn blocked<T>(why: String) -> Result<T, Stop> {
    Err(Stop::Blocked(vec![why]))
}

/// The rendered input of a step, with the reading that GitHub's module does.
struct Input<'a>(&'a Value);

impl<'a> Input<'a> {
    fn text(&self, key: &str) -> Option<&'a str> {
        self.0[key].as_str().filter(|s| !s.is_empty())
    }

    fn need(&self, key: &str) -> Result<&'a str, Stop> {
        self.text(key)
            .ok_or_else(|| Stop::Blocked(vec![format!("the step needs {key}")]))
    }

    fn flag(&self, key: &str, otherwise: bool) -> bool {
        self.0[key].as_bool().unwrap_or(otherwise)
    }

    fn or(&self, key: &str, otherwise: Value) -> Value {
        match &self.0[key] {
            Value::Null => otherwise,
            value => value.clone(),
        }
    }

    fn texts(&self, key: &str) -> Vec<&'a str> {
        let items = self.0[key].as_array().into_iter().flatten();
        items.filter_map(Value::as_str).collect()
    }

    fn pairs(&self, key: &str) -> impl Iterator<Item = (&'a String, &'a Value)> {
        self.0[key].as_object().into_iter().flatten()
    }

    fn author(&self) -> Option<Value> {
        let (name, email) = (self.text("gitAuthorName"), self.text("gitAuthorEmail"));
        (name.is_some() || email.is_some()).then(|| {
            json!({"name": name.unwrap_or("Scaffolder"),
                   "email": email.unwrap_or("scaffolder@backstage.io")})
        })
    }

    /// The branch that a repository's first commit goes to.
    fn branch(&self) -> &'a str {
        self.text("defaultBranch").unwrap_or("main")
    }
}

/// An object without its nulls, which GitHub reads as a value to set.
fn body(fields: Value) -> Value {
    match fields {
        Value::Object(m) => m.into_iter().filter(|(_, v)| !v.is_null()).collect(),
        other => other,
    }
}

/// The name in an entity reference or a login.
fn short(name: &str) -> &str {
    name.rsplit([':', '/']).next().unwrap_or(name)
}

/// One path segment of a URL.
fn segment(text: &str) -> String {
    let safe = |b: u8| b.is_ascii_alphanumeric() || b"-_.~".contains(&b);
    text.bytes()
        .map(|b| match safe(b) {
            true => char::from(b).to_string(),
            false => format!("%{b:02X}"),
        })
        .collect()
}

/// What an effect does: the operations that the connector protocol has.
pub enum Does {
    Create,
    Update,
    Delete,
    Grant,
}

fn effect(resource: String, operation: Does, after: Value, detail: String) -> Value {
    effect_on(format!("github:{resource}"), operation, after, detail)
}

/// One change, as a requester confirms it.
pub fn effect_on(resource: String, operation: Does, after: Value, detail: String) -> Value {
    let operation = match operation {
        Does::Create => "create",
        Does::Update => "update",
        Does::Delete => "delete",
        Does::Grant => "grant",
    };
    json!({"resource": resource, "operation": operation, "after": after, "detail": detail})
}

/// The requests and the effect of a step that only sends calls.
fn calls(must: bool, effect: Value, calls: Vec<Call>) -> Act {
    let todo = Todo::Calls(calls);
    Act { effect, must, todo }
}

fn call(method: Method, path: String, body: Value) -> Call {
    let returns = &[];
    Call {
        method,
        path,
        body,
        returns,
    }
}

/// The paths of a change, and a hash of all of it for the comparison with the preview.
fn described(files: &Files) -> Value {
    let mut hash = Sha256::new();
    for (path, change) in files {
        hash.update(path);
        match change {
            Change::Write(File::Link(to)) => hash.update(format!("\0link\0{to}\0")),
            Change::Write(File::Regular {
                content,
                executable,
            }) => {
                hash.update(format!("\0{executable}\0{}\0", content.len()));
                hash.update(content);
            }
            Change::Delete => hash.update("\0delete\0"),
        }
    }
    let of = |deleted: bool| {
        let matching = files
            .iter()
            .filter(move |(_, c)| (**c == Change::Delete) == deleted);
        matching.map(|(path, _)| path).collect::<Vec<_>>()
    };
    let hash: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let mut after = json!({"files": of(false), "sha256": hash});
    if !of(true).is_empty() {
        after["deleted"] = json!(of(true));
    }
    after
}

fn protection(input: &Input<'_>, slug: &str, branch: &str) -> Act {
    let path = format!("/repos/{slug}/branches/{}/protection", segment(branch));
    let rules = json!({
        "required_status_checks": {
            "strict": input.flag("requireBranchesToBeUpToDate", true),
            "contexts": input.or("requiredStatusCheckContexts", json!([])),
        },
        "restrictions": input.0["restrictions"],
        "enforce_admins": input.flag("protectEnforceAdmins", true),
        "required_pull_request_reviews": body(json!({
            "required_approving_review_count": input.or("requiredApprovingReviewCount", json!(1)),
            "require_code_owner_reviews": input.flag("requireCodeOwnerReviews", false),
            "bypass_pull_request_allowances": input.0["bypassPullRequestAllowances"],
            "dismiss_stale_reviews": input.flag("dismissStaleReviews", false),
            "require_last_push_approval": input.flag("requireLastPushApproval", false),
        })),
        "required_conversation_resolution": input.flag("requiredConversationResolution", false),
        "required_linear_history": input.flag("requiredLinearHistory", false),
        "block_creations": input.flag("blockCreations", false),
    });
    let mut after = rules.clone();
    after["required_signatures"] = json!(input.flag("requiredCommitSigning", false));
    let effect = effect(
        format!("branch-protection/{slug}/{branch}"),
        Does::Update,
        after,
        format!("Protect the branch {branch} of {slug}"),
    );
    let mut sent = vec![call(Method::PUT, path.clone(), rules)];
    if input.flag("requiredCommitSigning", false) {
        let signatures = format!("{path}/required_signatures");
        sent.push(call(Method::POST, signatures, Value::Null));
    }
    calls(false, effect, sent)
}

/// Start the workflow that stands in for a step: its repository, its file and the ref to run.
fn workflow_run(context: &Context<'_>, operation: &Operation, started: [&str; 3]) -> Act {
    let [repository, workflow, reference] = started;
    let Operation { step, action, .. } = operation;
    // Everyone who can read the repository sees a workflow's inputs.
    let sent = context.template.without_secrets(&operation.input);
    let inputs = json!({"action": action, "step": step, "input": sent.to_string()});
    let effect = effect(
        format!("workflow-run/{repository}/{workflow}/{step}"),
        Does::Create,
        json!({"ref": reference, "input": sent}),
        format!("Start {workflow} in {repository} for {action}"),
    );
    let path = format!("/repos/{repository}/actions/workflows/{workflow}/dispatches");
    let body = json!({"ref": reference, "inputs": inputs});
    calls(true, effect, vec![call(Method::POST, path, body)])
}

fn issue(operation: &Operation, slug: &str) -> Result<Act, Stop> {
    let input = Input(&operation.input);
    let title = input.need("title")?;
    let after = body(json!({
        "title": title, "body": input.0["body"], "assignees": input.0["assignees"],
        "milestone": input.0["milestone"], "labels": input.0["labels"],
    }));
    let mut sent = call(Method::POST, format!("/repos/{slug}/issues"), after.clone());
    sent.returns = &[("issueUrl", "html_url"), ("issueNumber", "number")];
    let detail = format!("Create the issue \"{title}\" in {slug}");
    let resource = format!("issue/{slug}/{}", operation.step);
    let effect = effect(resource, Does::Create, after, detail);
    Ok(calls(true, effect, vec![sent]))
}

fn label(operation: &Operation, slug: &str) -> Act {
    let input = Input(&operation.input);
    let number = match &input.0["number"] {
        Value::String(s) => s.parse().unwrap_or(0),
        value => value.as_u64().unwrap_or(0),
    };
    let labels = input.texts("labels");
    let effect = effect(
        format!("issue-labels/{slug}/{}", operation.step),
        Does::Update,
        json!({"number": number, "labels": labels}),
        format!("Label #{number} of {slug}"),
    );
    let path = format!("/repos/{slug}/issues/{number}/labels");
    let sent = call(Method::POST, path, json!({"labels": labels}));
    calls(false, effect, vec![sent])
}

fn webhook(input: &Input<'_>, slug: &str) -> Result<Act, Stop> {
    let url = input.need("webhookUrl")?;
    let kind = input.or("contentType", json!("form"));
    let insecure = input.flag("insecureSsl", false);
    let config = body(json!({
        "url": url, "content_type": kind, "secret": input.0["webhookSecret"],
        "insecure_ssl": if insecure { "1" } else { "0" },
    }));
    let events = input.or("events", json!(["push"]));
    let active = input.flag("active", true);
    let after = json!({"url": url, "events": events, "active": active,
                       "content_type": kind, "insecure_ssl": insecure});
    let effect = effect(
        format!("webhook/{slug}/{url}"),
        Does::Create,
        after,
        format!("Send events of {slug} to {url}"),
    );
    let sent = json!({"config": config, "events": events, "active": active});
    let sent = call(Method::POST, format!("/repos/{slug}/hooks"), sent);
    Ok(calls(false, effect, vec![sent]))
}

/// What a requester sees of a pull request.
fn shown_pull(input: &Input<'_>, files: &Files, base: &str) -> Value {
    let mut after = described(files);
    after["base"] = json!(base);
    if let Some(author) = input.author() {
        after["author"] = author;
    }
    for (field, name) in [
        ("description", "description"),
        ("draft", "draft"),
        ("reviewers", "reviewers"),
        ("team_reviewers", "teamReviewers"),
        ("assignees", "assignees"),
    ] {
        if !input.0[name].is_null() {
            after[field] = input.0[name].clone();
        }
    }
    after
}

/// The settings of a new repository, and what else `publish:github` sets on it.
fn settings(input: &Input<'_>, at: &Target, slug: &str) -> Vec<Act> {
    let owner = &at.owner;
    let mut acts = vec![];
    let team = |team: &str, permission: &str, must: bool| {
        let detail = format!("Give team {team} {permission} access to {slug}");
        let effect = effect(
            format!("team/{owner}/{team}"),
            Does::Grant,
            json!({"repository": slug, "permission": permission}),
            detail,
        );
        let path = format!("/orgs/{owner}/teams/{}/repos/{slug}", segment(team));
        let sent = call(Method::PUT, path, json!({"permission": permission}));
        calls(must, effect, vec![sent])
    };
    let user = |user: &str, permission: &str, must: bool| {
        let detail = format!("Give {user} {permission} access to {slug}");
        let effect = effect(
            format!("user/{user}"),
            Does::Grant,
            json!({"repository": slug, "permission": permission}),
            detail,
        );
        let path = format!("/repos/{slug}/collaborators/{}", segment(user));
        let sent = call(Method::PUT, path, json!({"permission": permission}));
        calls(must, effect, vec![sent])
    };
    if let Some(access) = input.text("access") {
        match access.strip_prefix(&format!("{owner}/")) {
            Some(name) => acts.push(team(name, "admin", true)),
            None if access != owner => acts.push(user(access, "admin", true)),
            None => {}
        }
    }
    for collaborator in input.0["collaborators"].as_array().into_iter().flatten() {
        let permission = collaborator["access"].as_str().unwrap_or("push");
        if let Some(name) = collaborator["user"].as_str() {
            acts.push(user(short(name), permission, false));
        } else if let Some(name) = collaborator["team"].as_str() {
            acts.push(team(short(name), permission, false));
        }
    }
    let topics = input.texts("topics");
    let topics: Vec<String> = topics.iter().map(|t| t.to_lowercase()).collect();
    if !topics.is_empty() {
        let after = json!({"names": topics});
        let detail = format!("Set the topics {}", topics.join(", "));
        let sent = call(Method::PUT, format!("/repos/{slug}/topics"), after.clone());
        let effect = effect(format!("topics/{slug}"), Does::Update, after, detail);
        acts.push(calls(false, effect, vec![sent]));
    }
    for (name, value) in input.pairs("repoVariables") {
        let after = json!({"name": name, "value": value});
        let detail = format!("Create the Actions variable {name}");
        let sent = format!("/repos/{slug}/actions/variables");
        let sent = call(Method::POST, sent, after.clone());
        let effect = effect(
            format!("actions-variable/{slug}/{name}"),
            Does::Create,
            after,
            detail,
        );
        acts.push(calls(true, effect, vec![sent]));
    }
    if input.0["oidcCustomization"].is_object() {
        let wanted = &input.0["oidcCustomization"];
        let after = body(json!({"use_default": wanted["useDefault"],
                                "include_claim_keys": wanted["includeClaimKeys"]}));
        let sent = format!("/repos/{slug}/actions/oidc/customization/sub");
        let sent = call(Method::PUT, sent, after.clone());
        let detail = "Set the subject of its OpenID Connect tokens".to_owned();
        let effect = effect(format!("oidc-subject/{slug}"), Does::Update, after, detail);
        acts.push(calls(true, effect, vec![sent]));
    }
    acts
}

fn creation(input: &Input<'_>, at: &Target, slug: &str) -> Act {
    let visibility = input.text("repoVisibility").unwrap_or("private");
    // GitHub refuses line breaks, which YAML's block text ends with.
    let description = input.text("description").unwrap_or("");
    let description = description.split_whitespace().collect::<Vec<_>>().join(" ");
    let named = [
        ("homepage", "homepage", Value::Null),
        (
            "delete_branch_on_merge",
            "deleteBranchOnMerge",
            json!(false),
        ),
        ("allow_merge_commit", "allowMergeCommit", json!(true)),
        ("allow_squash_merge", "allowSquashMerge", json!(true)),
        (
            "squash_merge_commit_title",
            "squashMergeCommitTitle",
            json!("COMMIT_OR_PR_TITLE"),
        ),
        (
            "squash_merge_commit_message",
            "squashMergeCommitMessage",
            json!("COMMIT_MESSAGES"),
        ),
        ("allow_rebase_merge", "allowRebaseMerge", json!(true)),
        ("allow_auto_merge", "allowAutoMerge", json!(false)),
        ("has_projects", "hasProjects", Value::Null),
        ("has_wiki", "hasWiki", Value::Null),
        ("has_issues", "hasIssues", Value::Null),
        ("custom_properties", "customProperties", Value::Null),
    ];
    let mut after = json!({"visibility": visibility, "description": description});
    // `auto_init` because Git's database API refuses a repository with no commit.
    let mut sent = json!({
        "name": at.repository, "description": description, "auto_init": true,
        "private": visibility != "public", "visibility": visibility,
    });
    for (field, name, otherwise) in named {
        if !input.0[name].is_null() {
            after[field] = input.0[name].clone();
        }
        sent[field] = input.or(name, otherwise);
    }
    let detail = format!("Create the {visibility} repository {slug}");
    Act {
        effect: effect(format!("repository/{slug}"), Does::Create, after, detail),
        must: true,
        todo: Todo::Create(body(sent)),
    }
}

impl GitHub {
    /// Collect what a step changes, and with `out` carry it out. Returns the step's outputs.
    pub(super) async fn operate(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        made: &mut Made,
        mut out: Option<&mut Out>,
    ) -> Result<Outputs, Stop> {
        let Operation { step, action, .. } = operation;
        let input = Input(&operation.input);
        let named = |stop: Stop| match stop {
            Stop::Blocked(why) => {
                let why = why.iter().map(|w| format!("step {step} ({action}): {w}"));
                Stop::Blocked(why.collect())
            }
            failed => failed,
        };
        let stand = context.template.actions.get(action);
        let (acts, mut outputs) = match stand {
            Some(Stand::Skip) => {
                made.warnings.push(format!(
                    "step {step} does nothing here: {action} is skipped"
                ));
                return Ok(vec![]);
            }
            Some(Stand::Workflow {
                repository,
                workflow,
                reference,
            }) => {
                let started = [repository.as_str(), workflow, reference];
                (vec![workflow_run(context, operation, started)], vec![])
            }
            None if action == requests::REQUEST => {
                return requests::request(context, operation, made, out).await;
            }
            None if !publish::GITHUB.contains(&action.as_str()) => {
                return blocked(format!(
                    "step {step} uses {action}, which this connector does not run. Under the template's `actions`, map it to a workflow, or to \"skip\""
                ));
            }
            None => {
                let target = self.target(context, &input).map_err(named)?;
                self.noted(action, &input, made).map_err(named)?;
                let acts = self.acts(context, operation, &target, made).await;
                let outputs = publish::predict(action, input.0).map_err(Stop::Failed)?;
                (acts.map_err(named)?, outputs)
            }
        };
        for act in &acts {
            if let Todo::PullRequest(asked) = &act.todo {
                set(&mut outputs, "targetBranchName", json!(asked.base));
            }
        }
        let predicted = outputs.clone();
        for act in acts {
            let Some(out) = out.as_deref_mut() else {
                made.effects.push(act.effect);
                continue;
            };
            let slug = Target::parse(input.0).map(|t| t.slug()).unwrap_or_default();
            self.carry_out(context, &slug, act, made, &mut outputs, out)
                .await?;
        }
        if out.is_some() {
            made.learn(&predicted, &outputs);
        }
        Ok(outputs)
    }

    /// Make one confirmed change, and record it, also when only a part of it was made.
    async fn carry_out(
        &self,
        context: &Context<'_>,
        slug: &str,
        act: Act,
        made: &mut Made,
        outputs: &mut Outputs,
        out: &mut Out,
    ) -> Result<(), Stop> {
        let files = match &act.todo {
            Todo::Commit(commit) => Some(&commit.files),
            Todo::PullRequest(asked) => Some(&asked.commit.files),
            Todo::Create(_) | Todo::Calls(_) => None,
        };
        context.confirm(&act.effect, files, made)?;
        made.begun = false;
        let e = match self.act(slug, act.todo, made, outputs, out).await {
            Ok(true) => {
                made.record(act.effect, out);
                return Ok(());
            }
            Ok(false) => return Ok(()),
            Err(e) => e,
        };
        let detail = act.effect["detail"].as_str().unwrap_or_default().to_owned();
        if made.begun {
            let mut effect = act.effect;
            effect["detail"] = json!(format!("{detail} (only a part of it)"));
            made.record(effect, out);
        }
        if act.must {
            return Err(Stop::Failed(e));
        }
        let left = if made.begun { "unfinished" } else { "skipped" };
        out.log("warn", &format!("{left}: {detail}: {e}"));
        Ok(())
    }

    /// The repository that a step changes, if the operator lets this template change it.
    fn target(&self, context: &Context<'_>, input: &Input<'_>) -> Result<Target, Stop> {
        let target = Target::parse(input.0).map_err(|e| Stop::Blocked(vec![e]))?;
        if target.host != self.web() {
            return blocked(format!(
                "{} is not in {}, which this connector serves",
                target.web(),
                self.web()
            ));
        }
        if !valid_name(&target.owner) || !valid_name(&target.repository) {
            return blocked(format!(
                "{:?} is not a repository name: use up to 100 letters, digits, `-`, `_` or `.`",
                target.slug()
            ));
        }
        let owners = context.template.owners.iter().chain([&self.org]);
        if !owners
            .into_iter()
            .any(|o| o.eq_ignore_ascii_case(&target.owner))
        {
            return blocked(format!(
                "it changes {}, and only {} is allowed: add {} to the template's `owners` to allow that",
                target.slug(),
                self.org,
                target.owner
            ));
        }
        Ok(target)
    }

    /// Say which inputs do nothing here, and refuse those whose absence would matter.
    fn noted(&self, action: &str, input: &Input<'_>, made: &mut Made) -> Result<(), Stop> {
        for (name, value) in input.0.as_object().into_iter().flatten() {
            let empty =
                [json!(null), json!(false), json!(""), json!({}), json!([])].contains(value);
            match name.as_str() {
                "token" if !empty => made.warnings.push(format!(
                    "{action} uses the connector's own access, not the token of the person who asks"
                )),
                "secrets" | "forceFork" if !empty => {
                    return blocked(format!("its input {name} is not supported"));
                }
                "subscribe" | "autoInit" => {}
                name if !knows(action, name) => made
                    .warnings
                    .push(format!("{action} has no input {name}, so it is ignored")),
                _ => {}
            }
        }
        Ok(())
    }

    async fn acts(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        at: &Target,
        made: &mut Made,
    ) -> Result<Vec<Act>, Stop> {
        let input = Input(&operation.input);
        let slug = at.slug();
        let key = slug.to_lowercase();
        let new = made.branches.contains_key(&key);
        let action = operation.action.as_str();
        if matches!(action, "publish:github" | "github:repo:create") {
            return self.new_repository(context, operation, at, made).await;
        }
        if !new && self.get(&format!("/repos/{slug}")).await?.is_none() {
            return blocked(format!(
                "{slug} does not exist, or the connector cannot see it"
            ));
        }
        Ok(match action {
            // Backstage overwrites what is there, which nobody can see in a preview.
            "github:repo:push" if !new => {
                return blocked(format!(
                    "it replaces everything in {slug}, which this template did not create"
                ));
            }
            "github:repo:push" => {
                made.branches.insert(key, input.branch().to_owned());
                self.first_commit(context, operation, &slug)?
            }
            "publish:github:pull-request" => {
                let base = input.text("targetBranchName");
                let base = self.branch_or_default(base, &slug, made).await?;
                vec![
                    self.pull_request(context, operation, &slug, base, made)
                        .await?,
                ]
            }
            "github:actions:dispatch" => {
                vec![self.dispatch(operation, &slug, new).await?]
            }
            "github:issues:create" => vec![issue(operation, &slug)?],
            "github:issues:label" => vec![label(operation, &slug)],
            "github:environment:create" => vec![self.environment(&input, at, &slug).await?],
            "github:webhook" => vec![webhook(&input, &slug)?],
            "github:branch-protection:create" => {
                let branch = input.text("branch");
                let branch = self.branch_or_default(branch, &slug, made).await?;
                vec![protection(&input, &slug, &branch)]
            }
            other => return blocked(format!("{other} is not supported")),
        })
    }

    /// Create a repository, set it up and for `publish:github` fill it.
    async fn new_repository(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        at: &Target,
        made: &mut Made,
    ) -> Result<Vec<Act>, Stop> {
        let input = Input(&operation.input);
        let slug = at.slug();
        let key = slug.to_lowercase();
        let there = made.branches.contains_key(&key);
        if there || self.get(&format!("/repos/{slug}")).await?.is_some() {
            return blocked(format!("{slug} already exists"));
        }
        made.branches.insert(key, input.branch().to_owned());
        let mut acts = vec![creation(&input, at, &slug)];
        acts.extend(settings(&input, at, &slug));
        if operation.action == "publish:github" {
            acts.extend(self.first_commit(context, operation, &slug)?);
        }
        Ok(acts)
    }

    /// The branch that a step names, or the default one, also of a repository that this template
    /// creates.
    async fn branch_or_default(
        &self,
        named: Option<&str>,
        slug: &str,
        made: &Made,
    ) -> Result<String, String> {
        match (named, made.branches.get(&slug.to_lowercase())) {
            (Some(branch), _) => Ok(branch.to_owned()),
            (None, Some(branch)) => Ok(branch.clone()),
            (None, None) => self.default_branch(slug).await,
        }
    }

    async fn dispatch(&self, operation: &Operation, slug: &str, new: bool) -> Result<Act, Stop> {
        let input = Input(&operation.input);
        let workflow = match &input.0["workflowId"] {
            Value::Number(id) => id.to_string(),
            _ => input.need("workflowId")?.to_owned(),
        };
        let reference = input.need("branchOrTagName")?;
        let inputs = input.or("workflowInputs", json!({}));
        let path = format!("/repos/{slug}/actions/workflows/{}", segment(&workflow));
        if !new && self.get(&path).await?.is_none() {
            return blocked(format!("{slug} has no workflow {workflow}"));
        }
        let mut sent = json!({"ref": reference, "inputs": inputs});
        if input.flag("returnWorkflowRunDetails", false) {
            sent["return_run_details"] = json!(true);
        }
        let mut sent = call(Method::POST, format!("{path}/dispatches"), sent);
        sent.returns = &[
            ("workflowRunId", "workflow_run_id"),
            ("workflowRunUrl", "run_url"),
            ("workflowRunHtmlUrl", "html_url"),
        ];
        let effect = effect(
            format!("workflow-run/{slug}/{workflow}/{}", operation.step),
            Does::Create,
            json!({"ref": reference, "inputs": inputs}),
            format!("Start the workflow {workflow} of {slug} on {reference}"),
        );
        Ok(calls(true, effect, vec![sent]))
    }

    async fn default_branch(&self, slug: &str) -> Result<String, String> {
        let repository = self.get(&format!("/repos/{slug}")).await?;
        let branch = repository.and_then(|r| r["default_branch"].as_str().map(str::to_owned));
        branch.ok_or_else(|| format!("{slug} has no default branch"))
    }

    /// The first commit of a new repository, and the protection of its branch.
    fn first_commit(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        slug: &str,
    ) -> Result<Vec<Act>, Stop> {
        let input = Input(&operation.input);
        let mut files = sendable(operation)?;
        if let Some(marker) = &context.marker {
            files.insert(MARKER.into(), Change::Write(marker.clone()));
        }
        let branch = input.branch().to_owned();
        if !valid_ref(&branch) {
            return blocked(format!("{branch:?} is not a branch name"));
        }
        let mut after = described(&files);
        let said = input.text("gitCommitMessage").unwrap_or("initial commit");
        after["branch"] = json!(branch);
        after["message"] = json!(said);
        if let Some(author) = input.author() {
            after["author"] = author;
        }
        let detail = format!("Commit {} files to {slug}", files.len());
        let mut acts = vec![Act {
            effect: effect(format!("contents/{slug}"), Does::Create, after, detail),
            must: true,
            todo: Todo::Commit(Commit {
                message: format!("{said}\n\n{}", templates::trailers(context.command)),
                author: input.author(),
                branch: branch.clone(),
                files,
            }),
        }];
        if input.flag("protectDefaultBranch", true) {
            acts.push(protection(&input, slug, &branch));
        }
        Ok(acts)
    }

    async fn pull_request(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        slug: &str,
        base: String,
        made: &mut Made,
    ) -> Result<Act, Stop> {
        let new = made.branches.contains_key(&slug.to_lowercase());
        let input = Input(&operation.input);
        let (branch, title) = (input.need("branchName")?, input.need("title")?);
        for name in [branch, &base] {
            if !valid_ref(name) {
                return blocked(format!("{name:?} is not a branch name"));
            }
        }
        let update = input.flag("update", false);
        if branch == base {
            return blocked(format!("its branch and its target are both {branch}"));
        }
        let replaced = match new {
            true => None,
            false => self.replaced(slug, &base, branch, update).await?,
        };
        let pushed = !made.pushed.insert(format!("{slug} {branch}"));
        if pushed && !update {
            return blocked(format!("an earlier step already uses the branch {branch}"));
        }
        let files = sendable(operation)?;
        let said = input.text("commitMessage").unwrap_or(title);
        let mut after = shown_pull(&input, &files, &base);
        after["title"] = json!(title);
        after["message"] = json!(said);
        let mut detail = format!(
            "Open a pull request in {slug} from {branch} to {base} with {} files",
            files.len()
        );
        if pushed {
            detail += &format!(", replacing what an earlier step put in {branch}");
        } else if let Some(commit) = replaced {
            after["replaces"] = commit;
            detail += &format!(", replacing what {branch} holds");
        }
        Ok(Act {
            effect: effect(
                format!("pull-request/{slug}/{branch}"),
                Does::Create,
                after,
                detail,
            ),
            must: true,
            todo: Todo::PullRequest(Box::new(PullRequest {
                commit: Commit {
                    branch: branch.to_owned(),
                    message: format!("{said}\n\n{}", templates::trailers(context.command)),
                    author: input.author(),
                    files,
                },
                title: title.to_owned(),
                body: input.text("description").map(str::to_owned),
                draft: input.flag("draft", false),
                update,
                create_when_empty: input.flag("createWhenEmpty", true),
                reviewers: input.or("reviewers", json!([])),
                team_reviewers: input.or("teamReviewers", json!([])),
                assignees: input.or("assignees", json!([])),
                base,
            })),
        })
    }

    /// The commit of `branch` that a pull request to `base` replaces, if the branch is there and may
    /// be replaced.
    async fn replaced(
        &self,
        slug: &str,
        base: &str,
        branch: &str,
        update: bool,
    ) -> Result<Option<Value>, Stop> {
        let heads = format!("/repos/{slug}/git/ref/heads");
        // A tag of that name would only be refused after the branch was pushed.
        if self.get(&format!("{heads}/{base}")).await?.is_none() {
            return blocked(format!("{slug} has no branch {base}"));
        }
        let Some(head) = self.get(&format!("{heads}/{branch}")).await? else {
            return Ok(None);
        };
        if !update {
            return blocked(format!("{slug} already has a branch {branch}"));
        }
        if self.default_branch(slug).await? == branch {
            return blocked(format!("{branch} is the default branch of {slug}"));
        }
        Ok(Some(head["object"]["sha"].clone()))
    }

    async fn environment(&self, input: &Input<'_>, at: &Target, slug: &str) -> Result<Act, Stop> {
        let name = input.need("name")?;
        let mut reviewers = vec![];
        for reference in input.texts("reviewers") {
            let who = segment(short(reference));
            let (kind, path) = match reference.starts_with("group:") {
                true => ("Team", format!("/orgs/{}/teams/{who}", at.owner)),
                false => ("User", format!("/users/{who}")),
            };
            match self.get(&path).await? {
                Some(found) => reviewers.push(json!({"type": kind, "id": found["id"]})),
                None => return blocked(format!("GitHub has no reviewer {reference}")),
            }
        }
        let path = format!("/repos/{slug}/environments/{}", segment(name));
        let rules = body(json!({
            "deployment_branch_policy": input.0["deploymentBranchPolicy"],
            "wait_timer": input.0["waitTimer"],
            "prevent_self_review": input.0["preventSelfReview"],
            "reviewers": if reviewers.is_empty() { Value::Null } else { json!(reviewers) },
        }));
        let mut sent = vec![call(Method::PUT, path.clone(), rules)];
        for (names, kind) in [
            ("customBranchPolicyNames", "branch"),
            ("customTagPolicyNames", "tag"),
        ] {
            for pattern in input.texts(names) {
                let body = json!({"name": pattern, "type": kind});
                let path = format!("{path}/deployment-branch-policies");
                sent.push(call(Method::POST, path, body));
            }
        }
        for (variable, value) in input.pairs("environmentVariables") {
            let body = json!({"name": variable, "value": value});
            sent.push(call(Method::POST, format!("{path}/variables"), body));
        }
        let shown = input.0.as_object().into_iter().flatten();
        let after: Map<String, Value> = shown
            .filter(|(key, _)| !["repoUrl", "token"].contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let detail = format!("Create the environment {name} in {slug}");
        let effect = effect(
            format!("environment/{slug}/{name}"),
            Does::Create,
            json!(after),
            detail,
        );
        Ok(calls(true, effect, sent))
    }

    /// Send the requests. False when there was nothing to change.
    async fn act(
        &self,
        slug: &str,
        todo: Todo,
        made: &mut Made,
        outputs: &mut Outputs,
        out: &mut Out,
    ) -> Result<bool, String> {
        match todo {
            Todo::Create(body) => {
                let owner = slug.split('/').next().unwrap_or_default();
                let created = self
                    .write(Method::POST, &format!("/orgs/{owner}/repos"), &body)
                    .await?;
                out.external(slug, created["html_url"].as_str());
                if let Some(address) = created["clone_url"].as_str() {
                    set(outputs, "remoteUrl", json!(address));
                }
                made.repositories.push(created);
            }
            Todo::Commit(commit) => {
                let sent = self.commit_first(slug, &commit, made).await?;
                set(outputs, "commitHash", json!(sent));
            }
            Todo::PullRequest(asked) => {
                return self.open(slug, &asked, made, outputs, out).await;
            }
            Todo::Calls(calls) => {
                for call in calls {
                    let answer = self.send(&call).await?;
                    made.begun = true;
                    for (name, field) in call.returns {
                        if !answer[field].is_null() {
                            set(outputs, name, answer[field].clone());
                        }
                    }
                }
            }
        }
        Ok(true)
    }

    /// GitHub answers some requests about a new repository before it is ready for them.
    async fn send(&self, call: &Call) -> Result<Value, String> {
        let body = (!call.body.is_null()).then_some(&call.body);
        for wait in [500, 1500, 0] {
            match self.send_once(call.method.clone(), &call.path, body).await {
                Err(e) if wait > 0 && e.contains(": HTTP 404") => {
                    tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
                }
                answer => return answer,
            }
        }
        unreachable!("the last attempt returns")
    }

    async fn commit_first(
        &self,
        slug: &str,
        asked: &Commit,
        made: &mut Made,
    ) -> Result<String, String> {
        let git = format!("/repos/{slug}/git");
        let created = made.repositories.iter();
        let created = created.rev().find(|r| {
            let name = r["full_name"].as_str().unwrap_or_default();
            name.eq_ignore_ascii_case(slug)
        });
        let there = created.and_then(|r| r["default_branch"].as_str());
        let there = there.unwrap_or("main");
        let initial = self.initial_commit(&git, there).await?;
        // No base: the template replaces the README of the initial commit.
        let tree = self.send_tree(&git, &entries(&asked.files), None).await?;
        let commit = self.send_commit(&git, asked, &tree, &initial).await?;
        let sha = json!({"sha": commit});
        if there == asked.branch {
            let path = format!("{git}/refs/heads/{there}");
            self.write(Method::PATCH, &path, &sha).await?;
            made.begun = true;
        } else {
            let reference = format!("refs/heads/{}", asked.branch);
            let body = json!({"ref": reference, "sha": commit});
            self.write(Method::POST, &format!("{git}/refs"), &body)
                .await?;
            made.begun = true;
            let body = json!({"default_branch": asked.branch});
            self.write(Method::PATCH, &format!("/repos/{slug}"), &body)
                .await?;
            let old = format!("{git}/refs/heads/{there}");
            self.send_once(Method::DELETE, &old, None).await?;
        }
        Ok(commit)
    }

    async fn send_commit(
        &self,
        git: &str,
        asked: &Commit,
        tree: &str,
        parent: &str,
    ) -> Result<String, String> {
        let commit = body(
            json!({"message": asked.message, "tree": tree, "parents": [parent],
                                 "author": asked.author}),
        );
        let sent = self
            .write(Method::POST, &format!("{git}/commits"), &commit)
            .await?;
        let sha = sent["sha"].as_str().map(str::to_owned);
        sha.ok_or_else(|| "GitHub's answer has no commit".into())
    }

    async fn open(
        &self,
        slug: &str,
        asked: &PullRequest,
        made: &mut Made,
        outputs: &mut Outputs,
        out: &mut Out,
    ) -> Result<bool, String> {
        let git = format!("/repos/{slug}/git");
        let base = self
            .get(&format!("/repos/{slug}/commits/{}", asked.base))
            .await?
            .ok_or_else(|| format!("{slug} has no branch {}", asked.base))?;
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let (parent, below) = (text(&base["sha"]), text(&base["commit"]["tree"]["sha"]));
        let mut files = asked.commit.files.clone();
        if files.values().any(|change| *change == Change::Delete) {
            let listing = self
                .get(&format!("{git}/trees/{parent}?recursive=1"))
                .await?
                .unwrap_or_default();
            let there = listing["tree"].as_array().into_iter().flatten();
            let there: BTreeSet<&str> = there.filter_map(|e| e["path"].as_str()).collect();
            files.retain(|path, c| *c != Change::Delete || there.contains(path.as_str()));
        }
        let tree = match files.is_empty() {
            true => below.clone(),
            false => self.send_tree(&git, &entries(&files), Some(&below)).await?,
        };
        if tree == below && !asked.create_when_empty {
            out.log("info", "nothing to change, so no pull request was opened");
            outputs.clear();
            return Ok(false);
        }
        let commit = self
            .send_commit(&git, &asked.commit, &tree, &parent)
            .await?;
        self.push_branch(&git, &asked.commit.branch, &commit)
            .await?;
        made.begun = true;
        let opened = self.pull(slug, asked).await?;
        let number = &opened["number"];
        out.external(&format!("{slug}#{number}"), opened["html_url"].as_str());
        set(outputs, "remoteUrl", opened["html_url"].clone());
        set(outputs, "pullRequestNumber", number.clone());
        self.ask_people(slug, asked, number, out).await;
        Ok(true)
    }

    async fn push_branch(&self, git: &str, branch: &str, commit: &str) -> Result<(), String> {
        let there = self.get(&format!("{git}/ref/heads/{branch}")).await?;
        if there.is_some() {
            let body = json!({"sha": commit, "force": true});
            let path = format!("{git}/refs/heads/{branch}");
            self.write(Method::PATCH, &path, &body).await?;
        } else {
            let body = json!({"ref": format!("refs/heads/{branch}"), "sha": commit});
            self.write(Method::POST, &format!("{git}/refs"), &body)
                .await?;
        }
        Ok(())
    }

    /// Open the pull request, or with `update` change the one that is open for its branch.
    async fn pull(&self, slug: &str, asked: &PullRequest) -> Result<Value, String> {
        let branch = &asked.commit.branch;
        let owner = slug.split('/').next().unwrap_or_default();
        let pulls = format!("/repos/{slug}/pulls");
        let mut content = body(json!({"title": asked.title, "body": asked.body}));
        if asked.update {
            let query = format!("{pulls}?state=open&head={owner}:{}", segment(branch));
            let found = self.get(&query).await?.unwrap_or_default();
            if let Some(number) = found[0]["number"].as_u64() {
                let path = format!("{pulls}/{number}");
                return self.write(Method::PATCH, &path, &content).await;
            }
        }
        content["head"] = json!(branch);
        content["base"] = json!(asked.base);
        content["draft"] = json!(asked.draft);
        self.write(Method::POST, &pulls, &content).await
    }

    /// Ask for reviews and assign people. The pull request stays open when that fails.
    async fn ask_people(&self, slug: &str, asked: &PullRequest, number: &Value, out: &mut Out) {
        let empty = |v: &Value| v.as_array().is_none_or(Vec::is_empty);
        let mut people = vec![];
        if !empty(&asked.reviewers) || !empty(&asked.team_reviewers) {
            let body =
                json!({"reviewers": asked.reviewers, "team_reviewers": asked.team_reviewers});
            let path = format!("/repos/{slug}/pulls/{number}/requested_reviewers");
            people.push((path, body));
        }
        if !empty(&asked.assignees) {
            let path = format!("/repos/{slug}/issues/{number}/assignees");
            people.push((path, json!({"assignees": asked.assignees})));
        }
        for (path, body) in people {
            if let Err(e) = self.write(Method::POST, &path, &body).await {
                out.log("warn", &format!("the pull request is open, but {e}"));
            }
        }
    }
}

fn set(outputs: &mut Outputs, name: &str, value: Value) {
    match outputs.iter_mut().find(|(found, _)| found == name) {
        Some((_, there)) => *there = value,
        None => outputs.push((name.to_owned(), value)),
    }
}

/// The files of a step, if a repository can hold them.
fn sendable(operation: &Operation) -> Result<Files, Stop> {
    let files = operation.files.clone().unwrap_or_default();
    match files.keys().find(|path| !GitHub::sendable(path)) {
        Some(path) => blocked(format!("{path:?} cannot be a file in a repository")),
        None => Ok(files),
    }
}

fn entries(files: &Files) -> Tree<'_> {
    files
        .iter()
        .map(|(path, change)| {
            let found = match change {
                Change::Delete => None,
                Change::Write(File::Link(to)) => Some(("120000", to.as_bytes())),
                Change::Write(File::Regular {
                    content,
                    executable: true,
                }) => Some(("100755", content.as_slice())),
                Change::Write(File::Regular { content, .. }) => {
                    Some(("100644", content.as_slice()))
                }
            };
            (path.as_str(), found)
        })
        .collect()
}
