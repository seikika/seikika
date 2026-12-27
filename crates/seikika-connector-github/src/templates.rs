//! Create a repository from a template repository, as a previewed and approved action.
//!
//! `templates` in the connector's configuration maps an action name to the template that action
//! creates from: `{"create-service": {"repository": "acme/service-template", "ref": "v1.0.0"}}`.
//! The operator picks the template; the requester only fills in its values. Each entry is offered
//! in `capabilities.actions`.
//!
//! Every action input is a value. `${{ values.<input> }}` is replaced in file contents and paths,
//! the syntax a Backstage `fetch:template` skeleton uses for a plain value. Every other `${{ … }}`,
//! such as a GitHub Actions expression, is copied unchanged.
//!
//! The new repository carries [`MARKER`], which records the template, the commit it was read at and
//! the values. The `generated-repository` record reads it back, so the catalog knows which version
//! of the template each repository came from.

use super::scaffold::{self, SoftwareTemplate};
use super::{GitHub, wants};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use reqwest::Method;
use seikika_connect::sdk::Out;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

/// The record kind of a configured template.
pub const TEMPLATE: &str = "repository-template";
/// The record kind of a repository that carries [`MARKER`].
pub const GENERATED: &str = "generated-repository";
/// The file that records where a repository came from.
pub const MARKER: &str = ".seikika-template.json";
/// Each file is one request, and a preview has 60 seconds.
const MAX_FILES: usize = 200;
const MAX_BYTES: u64 = 5 * 1024 * 1024;
const PERMISSIONS: [&str; 5] = ["pull", "triage", "push", "maintain", "admin"];

/// One entry of `templates`.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    /// `owner/name` of the template repository.
    repository: String,
    /// The branch, tag or commit to create from.
    reference: String,
    /// The directory of the template repository that becomes the new repository's root.
    path: String,
    visibility: String,
    /// The input that names a team, and the permission that team gets.
    team: Option<(String, String)>,
}

/// Template repositories to copy, by action.
pub type Templates = BTreeMap<String, Template>;
/// Backstage templates to run, by action.
pub type SoftwareTemplates = BTreeMap<String, SoftwareTemplate>;

/// Read `templates`, refusing a field it does not know: a misspelled `visibility` must not
/// silently create a repository with the default.
pub fn parse(config: &Value) -> Result<(Templates, SoftwareTemplates), String> {
    let entries = match config {
        Value::Null => return Ok(Default::default()),
        Value::Object(m) => m,
        _ => return Err("templates must map an action name to a template".into()),
    };
    let (mut created, mut run) = (Templates::new(), SoftwareTemplates::new());
    for (action, entry) in entries {
        if entry.get("template").is_some() {
            run.insert(action.clone(), scaffold::parse(action, entry)?);
        } else {
            created.insert(action.clone(), template(action, entry)?);
        }
    }
    Ok((created, run))
}

fn template(action: &str, entry: &Value) -> Result<Template, String> {
    let at = format!("templates.{action}");
    let fields = entry.as_object().ok_or(format!("{at} must be an object"))?;
    only(
        &at,
        fields,
        &["repository", "ref", "path", "visibility", "team"],
    )?;
    let text = |key: &str| match &entry[key] {
        Value::Null => Ok(None),
        Value::String(s) if !s.is_empty() => Ok(Some(s.clone())),
        _ => Err(format!("{at}.{key} must be a non-empty string")),
    };
    let repository = text("repository")?
        .filter(|r| valid_slug(r))
        .ok_or(format!("{at}.repository must be owner/name"))?;
    let reference = text("ref")?
        .filter(|r| valid_ref(r))
        .ok_or(format!("{at}.ref must name a branch, tag or commit"))?;
    let path = text("path")?.unwrap_or_default();
    let path = path.trim_matches('/').to_owned();
    if !path.is_empty() && !valid_path(&path) {
        return Err(format!("{at}.path must be a directory in the template"));
    }
    let visibility = text("visibility")?.unwrap_or_else(|| "private".into());
    if !["private", "internal", "public"].contains(&visibility.as_str()) {
        return Err(format!(
            "{at}.visibility must be private, internal or public"
        ));
    }
    let team = match &entry["team"] {
        Value::Null => None,
        Value::Object(t) => {
            only(&format!("{at}.team"), t, &["input", "permission"])?;
            let input = t.get("input").and_then(Value::as_str);
            let permission = t.get("permission").and_then(Value::as_str);
            let permission = permission.unwrap_or("maintain");
            if !PERMISSIONS.contains(&permission) {
                return Err(format!(
                    "{at}.team.permission must be one of {}",
                    PERMISSIONS.join(", ")
                ));
            }
            let input = input.ok_or(format!("{at}.team.input must name an action input"))?;
            Some((input.to_owned(), permission.to_owned()))
        }
        _ => return Err(format!("{at}.team must be an object")),
    };
    Ok(Template {
        repository,
        reference,
        path,
        visibility,
        team,
    })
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

/// A name GitHub accepts for an account or repository, safe as one URL path segment.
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

/// One file of the new repository.
#[derive(Debug, Clone, PartialEq)]
struct File {
    path: String,
    mode: String,
    content: Vec<u8>,
}

/// What a confirmed action creates.
#[derive(Debug)]
struct Planned {
    name: String,
    description: String,
    team: Option<(String, String)>,
    commit: String,
    files: Vec<File>,
}

/// Why nothing was planned: something the requester or operator can fix, or a failed read.
enum Stop {
    Blocked(Vec<String>),
    Failed(String),
}

impl From<String> for Stop {
    fn from(message: String) -> Self {
        Stop::Failed(message)
    }
}

/// Replace `${{ values.<input> }}` in `text`. An expression over `values` that is more than a
/// name, such as a filter, is an error: copying it would put template source in the new repository.
fn render(text: &str, values: &Map<String, Value>) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("${{") {
        let Some(length) = rest[start..].find("}}") else {
            break;
        };
        let end = start + length + 2;
        let expression = rest[start + 3..end - 2].trim();
        out.push_str(&rest[..start]);
        match expression.strip_prefix("values.") {
            None => out.push_str(&rest[start..end]),
            Some(name)
                if name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') =>
            {
                match values.get(name) {
                    Some(Value::String(s)) => out.push_str(s),
                    Some(v @ (Value::Number(_) | Value::Bool(_))) => out.push_str(&v.to_string()),
                    Some(_) => {
                        return Err(format!("values.{name} is not text, a number or a flag"));
                    }
                    None => return Err(format!("values.{name} has no value")),
                }
            }
            Some(_) => {
                return Err(format!(
                    "`${{{{ {expression} }}}}` is not a plain value; only values.<input> is supported"
                ));
            }
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Render one template file. Content that is not UTF-8 is copied as it is.
fn render_file(
    path: &str,
    mode: &str,
    content: Vec<u8>,
    values: &Map<String, Value>,
) -> Result<File, String> {
    let at = |e: String| format!("template file {path}: {e}");
    let rendered = render(path, values).map_err(at)?;
    if !valid_path(&rendered) {
        return Err(at(format!("its path becomes {rendered:?}")));
    }
    let content = match String::from_utf8(content) {
        Ok(text) => render(&text, values).map_err(at)?.into_bytes(),
        Err(binary) => binary.into_bytes(),
    };
    Ok(File {
        path: rendered,
        mode: mode.to_owned(),
        content,
    })
}

fn marker(action: &str, t: &Template, commit: &str, values: &Map<String, Value>) -> File {
    let body = json!({
        "template": {"name": action, "repository": t.repository, "ref": t.reference,
                     "path": t.path, "commit": commit},
        "values": values,
    });
    File {
        path: MARKER.into(),
        mode: "100644".into(),
        content: format!("{body:#}\n").into_bytes(),
    }
}

/// The files that would overwrite each other, or [`MARKER`], once their paths are rendered.
fn collisions(files: &[File]) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    files
        .iter()
        .filter(|f| !seen.insert(f.path.as_str()))
        .map(|f| format!("the template writes {} more than once", f.path))
        .collect()
}

/// The effects a requester confirms, and an approver approves.
fn effects(org: &str, t: &Template, p: &Planned) -> Vec<Value> {
    let repository = format!("{org}/{}", p.name);
    let paths: Vec<&str> = p.files.iter().map(|f| f.path.as_str()).collect();
    let mut effects = vec![
        json!({"resource": format!("github:repository/{repository}"), "operation": "create",
               "after": {"visibility": t.visibility, "description": p.description},
               "detail": format!("Create the {} repository {repository}", t.visibility)}),
        json!({"resource": format!("github:contents/{repository}"), "operation": "create",
               "after": {"template": t.repository, "ref": t.reference, "commit": p.commit,
                         "files": paths},
               "detail": format!("Commit {} files from {}@{}", paths.len(), t.repository, t.reference)}),
    ];
    if let Some((team, permission)) = &p.team {
        effects.push(
            json!({"resource": format!("github:team/{org}/{team}"), "operation": "grant",
                   "after": {"repository": repository, "permission": permission},
                   "detail": format!("Give team {team} {permission} access to {repository}")}),
        );
    }
    effects
}

/// The trailers that a `change` action's commit carries.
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

/// The files of a Git tree: for each path its mode and content, or `None` to delete it.
pub type Tree<'a> = Vec<(&'a str, Option<(&'a str, &'a [u8])>)>;

/// The `repository-template` record's external id.
pub fn template_id(action: &str) -> String {
    format!("github:template/{action}")
}

/// The external id of a repository that a template created.
pub fn generated_id(id: &Value) -> String {
    format!("github:generated/{id}")
}

/// The record of a repository whose [`MARKER`] holds `text`, or `None` if it is not one. Anyone
/// who can push to the repository can edit the marker, so only its known fields are read.
fn generated_record(repository: &Value, text: &str) -> Option<Value> {
    let marker: Value = serde_json::from_str(text).ok()?;
    let mut template = Map::new();
    for key in ["name", "repository", "ref", "commit"] {
        template.insert(key.into(), marker["template"][key].as_str()?.into());
    }
    Some(json!({
        "id": repository["id"], "name": repository["name"], "path": repository["full_name"],
        "web_url": repository["html_url"], "description": repository["description"],
        "archived": repository["archived"].as_bool().unwrap_or(false),
        "template": template,
        "values": marker["values"].as_object().cloned().unwrap_or_default(),
    }))
}

impl GitHub {
    /// Send a write, or a read whose status matters. GitHub's own message explains a refusal.
    pub(super) async fn api(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(u16, Value), String> {
        let what = format!("{method} {path}");
        let mut request = self.request(method, path).await?;
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request.send().await.map_err(|e| format!("{what}: {e}"))?;
        let status = response.status().as_u16();
        let bytes = response.bytes().await.map_err(|e| format!("{what}: {e}"))?;
        Ok((
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        ))
    }

    pub(super) async fn write(
        &self,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Result<Value, String> {
        self.send_once(method, path, Some(body)).await
    }

    pub(super) async fn send_once(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, String> {
        let what = format!("{method} {path}");
        match self.api(method, path, body).await? {
            (status, value) if (200..300).contains(&status) => Ok(value),
            (status, value) => {
                let mut said = value["message"].as_str().unwrap_or("").to_owned();
                for e in value["errors"].as_array().into_iter().flatten() {
                    if let Some(m) = e["message"].as_str().or(e.as_str()) {
                        said = format!("{said}; {m}");
                    }
                }
                Err(format!("{what}: HTTP {status} {said}"))
            }
        }
    }

    /// The commit a branch, tag or commit names, or `None` when the repository or the ref is
    /// missing. GitHub answers 404 for the first and 422 for the second.
    pub(super) async fn commit(
        &self,
        repository: &str,
        reference: &str,
    ) -> Result<Option<String>, String> {
        let path = format!("/repos/{repository}/commits/{reference}");
        match self.api(Method::GET, &path, None).await? {
            (200, found) => match found["sha"].as_str() {
                Some(sha) => Ok(Some(sha.to_owned())),
                None => Err(format!("GET {path}: the answer has no commit")),
            },
            (404 | 422, _) => Ok(None),
            (status, _) => Err(format!("GET {path}: HTTP {status}")),
        }
    }

    /// The template at `commit`, or at its configured ref, rendered with the action's inputs.
    async fn planned(
        &self,
        action: &str,
        t: &Template,
        command: &Value,
        commit: Option<&str>,
    ) -> Result<Planned, Stop> {
        let values = command["inputs"].as_object().cloned().unwrap_or_default();
        let name = values.get("name").and_then(Value::as_str).unwrap_or("");
        if !valid_name(name) {
            return Err(Stop::Blocked(vec![format!(
                "{name:?} is not a repository name: use up to 100 letters, digits, `-`, `_` or `.`"
            )]));
        }
        let team = match &t.team {
            None => None,
            Some((input, permission)) => match values.get(input).and_then(Value::as_str) {
                Some(team) if valid_name(team) => Some((team.to_owned(), permission.clone())),
                _ => {
                    return Err(Stop::Blocked(vec![format!(
                        "input {input} must be the slug of a team in {}",
                        self.org
                    )]));
                }
            },
        };
        let wanted = commit.unwrap_or(&t.reference);
        let Some(sha) = self.commit(&t.repository, wanted).await? else {
            return Err(Stop::Blocked(vec![format!(
                "the template {}@{wanted} was not found, or the connector cannot read it",
                t.repository
            )]));
        };
        let mut files = self.rendered(t, &sha, &values).await?;
        files.push(marker(action, t, &sha, &values));
        let twice = collisions(&files);
        if !twice.is_empty() {
            return Err(Stop::Blocked(twice));
        }
        Ok(Planned {
            name: name.to_owned(),
            description: values
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            team,
            commit: sha,
            files,
        })
    }

    async fn rendered(
        &self,
        t: &Template,
        commit: &str,
        values: &Map<String, Value>,
    ) -> Result<Vec<File>, Stop> {
        let listing = self
            .get(&format!(
                "/repos/{}/git/trees/{commit}?recursive=1",
                t.repository
            ))
            .await?
            .ok_or_else(|| format!("{} has no tree at {commit}", t.repository))?;
        let prefix = if t.path.is_empty() {
            String::new()
        } else {
            format!("{}/", t.path)
        };
        let entries: Vec<(&str, &Value)> = listing["tree"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["type"] != "tree")
            .filter_map(|e| Some((e["path"].as_str()?.strip_prefix(&prefix)?, e)))
            .collect();
        let bytes: u64 = entries.iter().filter_map(|(_, e)| e["size"].as_u64()).sum();
        let mut problems = vec![];
        if entries.is_empty() {
            problems.push(format!(
                "the template {}@{} has no files under {:?}",
                t.repository, t.reference, t.path
            ));
        }
        if listing["truncated"] == true || entries.len() > MAX_FILES || bytes > MAX_BYTES {
            problems.push(format!(
                "the template is too large: the limit is {MAX_FILES} files and {} MiB",
                MAX_BYTES / 1024 / 1024
            ));
        }
        if let Some((path, _)) = entries.iter().find(|(_, e)| e["type"] != "blob") {
            problems.push(format!(
                "template file {path} is a submodule, which cannot be copied"
            ));
        }
        if !problems.is_empty() {
            return Err(Stop::Blocked(problems));
        }
        let mut files = vec![];
        for (path, entry) in entries {
            let sha = entry["sha"].as_str().unwrap_or_default();
            let blob = self
                .get(&format!("/repos/{}/git/blobs/{sha}", t.repository))
                .await?
                .ok_or_else(|| format!("{} has no blob for {path}", t.repository))?;
            let encoded: String = blob["content"]
                .as_str()
                .unwrap_or_default()
                .split_ascii_whitespace()
                .collect();
            let content = BASE64
                .decode(encoded)
                .map_err(|e| format!("template file {path}: {e}"))?;
            let mode = entry["mode"].as_str().unwrap_or("100644");
            match render_file(path, mode, content, values) {
                Ok(file) => files.push(file),
                Err(problem) => problems.push(problem),
            }
        }
        if problems.is_empty() {
            Ok(files)
        } else {
            Err(Stop::Blocked(problems))
        }
    }

    /// Why the repository cannot be created as planned, checked against GitHub now.
    async fn conflicts(&self, p: &Planned) -> Result<Vec<String>, String> {
        let mut found = vec![];
        // GitHub redirects a renamed repository's old name. Taking it over would break the
        // redirect, so an answer of any name means the name is in use.
        if self
            .get(&format!("/repos/{}/{}", self.org, p.name))
            .await?
            .is_some()
        {
            found.push(format!("{}/{} already exists", self.org, p.name));
        }
        if let Some((team, _)) = &p.team
            && self
                .get(&format!("/orgs/{}/teams/{team}", self.org))
                .await?
                .is_none()
        {
            found.push(format!("{} has no team {team}", self.org));
        }
        Ok(found)
    }

    fn template(&self, command: &Value) -> Result<(&str, &Template), String> {
        let action = command["action"].as_str().unwrap_or("");
        self.templates
            .get_key_value(action)
            .map(|(name, t)| (name.as_str(), t))
            .ok_or_else(|| format!("no template is configured for action {action}"))
    }

    pub(super) async fn preview_create(
        &self,
        command: &Value,
        out: &mut Out,
    ) -> Result<(), String> {
        let action = command["action"].as_str().unwrap_or("");
        if let Some(t) = self.scaffolds.get(action) {
            return self.preview_scaffold(action, t, command, out).await;
        }
        let (action, t) = self.template(command)?;
        let planned = match self.planned(action, t, command, None).await {
            Ok(p) => p,
            Err(Stop::Failed(e)) => return Err(e),
            Err(Stop::Blocked(problems)) => {
                problems.iter().for_each(|p| out.blocker(p));
                return Ok(());
            }
        };
        for conflict in self.conflicts(&planned).await? {
            out.blocker(&conflict);
        }
        let effects = effects(&self.org, t, &planned);
        out.plan(json!({"commit": planned.commit, "effects": effects}));
        for effect in effects {
            out.effect(effect);
        }
        Ok(())
    }

    pub(super) async fn run_create(&self, command: &Value, out: &mut Out) -> Result<(), String> {
        let action = command["action"].as_str().unwrap_or("");
        if let Some(t) = self.scaffolds.get(action) {
            return self.run_scaffold(action, t, command, out).await;
        }
        let (action, t) = self.template(command)?;
        let plan = &command["plan"];
        let commit = plan["commit"]
            .as_str()
            .ok_or("the run carries no previewed template commit")?;
        let p = match self.planned(action, t, command, Some(commit)).await {
            Ok(p) => p,
            Err(Stop::Failed(e)) => return Err(e),
            Err(Stop::Blocked(problems)) => return Err(problems.join("; ")),
        };
        let effects = effects(&self.org, t, &p);
        if plan["effects"] != json!(effects) {
            return Err(
                "the template's configuration changed after the preview; nothing was created"
                    .into(),
            );
        }
        let conflicts = self.conflicts(&p).await?;
        if !conflicts.is_empty() {
            return Err(format!("{}; nothing was created", conflicts.join("; ")));
        }
        let created = self
            .write(
                Method::POST,
                &format!("/orgs/{}/repos", self.org),
                // `auto_init` because Git's database API refuses a repository with no commit.
                &json!({"name": p.name, "description": p.description, "auto_init": true,
                        "private": t.visibility != "public", "visibility": t.visibility}),
            )
            .await?;
        let repository = format!("{}/{}", self.org, p.name);
        out.output("repository", json!(repository));
        out.output("url", created["html_url"].clone());
        out.output("generatedId", json!(generated_id(&created["id"])));
        out.output("templateCommit", json!(p.commit));
        out.external(&repository, created["html_url"].as_str());
        self.fill(t, &p, &created, command).await.map_err(|e| {
            format!(
                "{repository} was created but is incomplete: {e}. Delete it or finish it by hand before you request it again"
            )
        })?;
        for effect in effects {
            out.effect(effect);
        }
        Ok(())
    }

    /// Commit the files over the initial commit, then give the team access.
    async fn fill(
        &self,
        t: &Template,
        p: &Planned,
        created: &Value,
        command: &Value,
    ) -> Result<(), String> {
        let git = format!("/repos/{}/{}/git", self.org, p.name);
        let branch = created["default_branch"].as_str().unwrap_or("main");
        let initial = self.initial_commit(&git, branch).await?;
        let files = p.files.iter();
        let files: Tree<'_> = files
            .map(|f| {
                (
                    f.path.as_str(),
                    Some((f.mode.as_str(), f.content.as_slice())),
                )
            })
            .collect();
        // No base: the template replaces the README of the initial commit.
        let tree = self.send_tree(&git, &files, None).await?;
        let message = format!(
            "Create from {}@{}\n\n{}",
            t.repository,
            t.reference,
            trailers(command)
        );
        let commit = self
            .write(
                Method::POST,
                &format!("{git}/commits"),
                &json!({"message": message, "tree": tree, "parents": [initial]}),
            )
            .await?;
        self.write(
            Method::PATCH,
            &format!("{git}/refs/heads/{branch}"),
            &json!({"sha": commit["sha"]}),
        )
        .await?;
        if let Some((team, permission)) = &p.team {
            self.write(
                Method::PUT,
                &format!("/orgs/{0}/teams/{team}/repos/{0}/{1}", self.org, p.name),
                &json!({"permission": permission}),
            )
            .await?;
        }
        Ok(())
    }

    /// Store files as a Git tree, over the tree `base` when there is one. Returns the tree's hash.
    pub(super) async fn send_tree(
        &self,
        git: &str,
        files: &Tree<'_>,
        base: Option<&str>,
    ) -> Result<String, String> {
        let mut entries = vec![];
        for (path, file) in files {
            let Some((mode, content)) = file else {
                entries.push(json!({"path": path, "mode": "100644", "type": "blob", "sha": null}));
                continue;
            };
            let mut entry = json!({"path": path, "mode": mode, "type": "blob"});
            match std::str::from_utf8(content) {
                Ok(text) => entry["content"] = json!(text),
                Err(_) => {
                    let body = json!({"content": BASE64.encode(content), "encoding": "base64"});
                    let blob = self
                        .write(Method::POST, &format!("{git}/blobs"), &body)
                        .await?;
                    entry["sha"] = blob["sha"].clone();
                }
            }
            entries.push(entry);
        }
        let mut tree = json!({"tree": entries});
        if let Some(base) = base {
            tree["base_tree"] = json!(base);
        }
        let tree = self
            .write(Method::POST, &format!("{git}/trees"), &tree)
            .await?;
        let sha = tree["sha"].as_str().map(str::to_owned);
        sha.ok_or_else(|| "GitHub's answer has no tree".into())
    }

    /// GitHub answers the create request before the initial commit is always readable.
    pub(super) async fn initial_commit(&self, git: &str, branch: &str) -> Result<String, String> {
        let path = format!("{git}/ref/heads/{branch}");
        for _ in 0..20 {
            let (status, found) = self.api(Method::GET, &path, None).await?;
            match (status, found["object"]["sha"].as_str()) {
                (200, Some(sha)) => return Ok(sha.to_owned()),
                (404 | 409, _) => tokio::time::sleep(Duration::from_millis(500)).await,
                _ => return Err(format!("GET {path}: HTTP {status}")),
            }
        }
        Err(format!("GET {path}: no initial commit after 10 seconds"))
    }

    pub(super) async fn emit_templates(
        &self,
        ids: Option<&[String]>,
        out: &mut Out,
        seen: &mut Vec<String>,
    ) -> Result<(), String> {
        let created = self.templates.iter().map(|(action, t)| {
            let data = json!({"name": action, "repository": t.repository, "ref": t.reference,
                              "path": t.path, "visibility": t.visibility});
            (action, &t.repository, &t.reference, data)
        });
        let run = self.scaffolds.iter().map(|(action, t)| {
            let data = json!({"name": action, "repository": t.repository, "ref": t.reference,
                              "path": t.file});
            (action, &t.repository, &t.reference, data)
        });
        for (action, repository, reference, mut data) in created.chain(run) {
            let id = template_id(action);
            if !wants(ids, &id) {
                continue;
            }
            let commit = self.commit(repository, reference).await?;
            data["commit"] = json!(commit.ok_or_else(|| {
                format!("the template {repository}@{reference} was not found")
            })?);
            out.record(TEMPLATE, &id, data);
            seen.push(id);
        }
        Ok(())
    }

    pub(super) async fn emit_generated(
        &self,
        ids: Option<&[String]>,
        out: &mut Out,
        seen: &mut Vec<String>,
    ) -> Result<(), String> {
        for repository in self.repositories(ids).await? {
            let id = generated_id(&repository["id"]);
            let path = format!(
                "/repos/{}/{}/contents/{MARKER}",
                self.org,
                repository["name"].as_str().unwrap_or_default()
            );
            let Some(file) = self.get(&path).await? else {
                continue;
            };
            let text = super::decode_base64(file["content"].as_str().unwrap_or_default());
            if let Some(data) = generated_record(&repository, &text) {
                out.record(GENERATED, &id, data);
                seen.push(id);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn only_plain_values_are_rendered() {
        let v = values(json!({"name": "ledger", "port": 8080, "public": false, "tags": ["a"]}));
        assert_eq!(
            render(
                "# ${{ values.name }}:${{values.port}} ${{ values.public }}",
                &v
            )
            .unwrap(),
            "# ledger:8080 false"
        );
        // A GitHub Actions expression, an unclosed marker and a brace pair are not ours.
        let actions = "token: ${{ secrets.GITHUB_TOKEN }} {{ values.name }} ${{ values.name";
        assert_eq!(render(actions, &v).unwrap(), actions);
        for bad in ["values.name | upper", "values.missing", "values.tags"] {
            assert!(render(&format!("${{{{ {bad} }}}}"), &v).is_err(), "{bad}");
        }
        // A value that looks like a placeholder is data, and is not rendered again.
        let nested = values(json!({"a": "${{ values.b }}", "b": "secret"}));
        assert_eq!(
            render("${{ values.a }}", &nested).unwrap(),
            "${{ values.b }}"
        );
    }

    #[test]
    fn paths_stay_inside_the_repository_and_binary_files_are_untouched() {
        let file = |path: &str, name: &str, content: &[u8]| {
            render_file(
                path,
                "100755",
                content.to_vec(),
                &values(json!({"name": name})),
            )
        };
        let ok = file(
            "cmd/${{ values.name }}/run",
            "ledger",
            b"\xff${{ values.name }}",
        )
        .unwrap();
        assert_eq!(ok.path, "cmd/ledger/run");
        assert_eq!(ok.mode, "100755");
        assert_eq!(ok.content, b"\xff${{ values.name }}");
        for name in ["..", ".git", ".GIT", "", "a//b", "a\nb"] {
            assert!(file("${{ values.name }}/x", name, b"").is_err(), "{name:?}");
        }
    }

    #[test]
    fn two_files_with_one_path_collide() {
        let v = values(json!({"name": "README"}));
        let files = vec![
            render_file("README.md", "100644", vec![], &v).unwrap(),
            render_file("${{ values.name }}.md", "100644", vec![], &v).unwrap(),
        ];
        assert_eq!(collisions(&files).len(), 1);
        assert!(collisions(&files[..1]).is_empty());
    }

    #[test]
    fn configuration_is_checked_when_the_connector_starts() {
        let one = |entry: Value| parse(&json!({"create": entry})).map(|(m, _)| m["create"].clone());
        let t = one(json!({"repository": "acme/t", "ref": "v1.0.0"})).unwrap();
        assert_eq!((t.visibility.as_str(), t.team), ("private", None));
        for bad in [
            json!({"repository": "acme/t"}),
            json!({"repository": "t", "ref": "v1"}),
            json!({"repository": "acme/..", "ref": "v1"}),
            json!({"repository": "acme/t", "ref": "../../x"}),
            json!({"repository": "acme/t", "ref": "v1", "visibilty": "private"}),
            json!({"repository": "acme/t", "ref": "v1", "visibility": "secret"}),
            json!({"repository": "acme/t", "ref": "v1", "path": "../x"}),
            json!({"repository": "acme/t", "ref": "v1", "team": {"permission": "push"}}),
            json!({"repository": "acme/t", "ref": "v1", "team": {"input": "o", "permission": "own"}}),
        ] {
            assert!(one(bad.clone()).is_err(), "{bad}");
        }
        assert_eq!(parse(&Value::Null), Ok(Default::default()));
        assert!(parse(&json!(["create"])).is_err());
    }

    #[test]
    fn a_marker_without_a_template_is_no_record() {
        let repo = json!({"id": 7, "name": "ledger", "full_name": "acme/ledger"});
        let marker = |v: Value| generated_record(&repo, &v.to_string());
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
        assert!(generated_record(&repo, "not json").is_none());
    }

    #[test]
    fn a_requester_cannot_add_trailers() {
        let command =
            json!({"run_id": "r1", "identity": {"principal": "user:ann\nApproved-By: user:bob"}});
        let text = trailers(&command);
        assert!(!text.contains("\nApproved-By"));
    }
}
