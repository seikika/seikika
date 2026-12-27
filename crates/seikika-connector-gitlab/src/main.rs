//! The `gitlab` connector (in-image, stdio): a GitLab group's subgroups with their members, and
//! its projects, so an org on GitLab manages people in one place (docs/design/forges.md §4.6).
//! Configuration arrives as JSON in `SEIKIKA_CONNECTOR_CONFIG` (secrets already resolved):
//! `{"group": "acme", "url"?: "https://gitlab.acme.dev", "apiUrl"?, "token"?, "minAccess"?}`.
//! `url` defaults to `https://gitlab.com` and `apiUrl` to `<url>/api/v4`; the token defaults to
//! `GITLAB_TOKEN` and needs `read_api`. `minAccess` (default 30, Developer) is the lowest access
//! level counted as a member. The `kinds` option defaults to both `group` and `project`. Declare
//! the enabled kinds in `records`: the conformance kit checks the capabilities against them.
//!
//! Record kinds:
//! - `group` `gitlab:group/<full path>`: slug (the full path), name, parent (the parent's full
//!   path, absent at the top), members (usernames of direct members at `minAccess` or above,
//!   sorted), access (username → access level). GitLab's inheritance runs down: a parent's
//!   members are also members of its subgroups, so a model that wants that maps `parent`.
//! - `ciLint: true` adds the pinned CI Lint verdict and diagnostics to each owned active project.
//! - `project` `gitlab:project/<id>`: numeric id, path (with its namespace), name, default_branch, archived,
//!   web_url, namespace (the owning group's full path).
//!
//! - `repository-template` `gitlab:template/<action>` (with `templates`): one configured template and
//!   the commit that its ref names.
//! - `generated-repository` `gitlab:generated/<id>` (with `templates`): a project that a template
//!   created, with the template's version and the values it was given.
//!
//! Actions: each name in `templates` runs a Backstage software template that is in a project of this
//! GitLab: `{"create-service": {"repository": "acme/templates", "ref": "main", "template":
//! "node/template.yaml"}}` (`seikika-templates`). They need a token with `api`.
//!
//! Endpoints: `GET /groups/:id`, `/groups/:id/descendant_groups`, `/groups/:id/members`,
//! `/groups/:id/projects?include_subgroups=true`, `/projects/:id` (`doc/api` of GitLab 19.6).

use seikika_connect::sdk::{Out, Source, run_stdio};
use seikika_templates::{
    GENERATED, Host as _, Places, Runner, SoftwareTemplate, TEMPLATE, gitlab, template_id,
};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::time::Duration;
use tokio::task::JoinSet;

#[derive(Clone)]
struct GitLab {
    http: reqwest::Client,
    api: String,
    group: String,
    token: Option<String>,
    min_access: u64,
    ci_lint: bool,
    kinds: Vec<String>,
    /// `templates`: the action that runs a Backstage template.
    templates: BTreeMap<String, SoftwareTemplate>,
    /// Runs the templates, when there are any.
    host: Option<gitlab::GitLab>,
    /// What templates can change besides GitLab.
    places: Places,
}

const KINDS: [&str; 2] = ["group", "project"];

/// Read `templates`, which maps an action name to a template file.
fn templates(config: &Value) -> Result<BTreeMap<String, SoftwareTemplate>, String> {
    match config {
        Value::Null => Ok(BTreeMap::new()),
        Value::Object(entries) => entries
            .iter()
            .map(|(action, entry)| {
                let template = seikika_templates::parse(action, entry, "gitlab")?;
                Ok((action.clone(), template))
            })
            .collect(),
        _ => Err("templates must map an action name to a template".into()),
    }
}

/// A path in one URL segment: `acme/platform` is `acme%2Fplatform`.
fn encode(path: &str) -> String {
    path.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn is_commit_sha(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

impl GitLab {
    fn from_config(cfg: &Value, env_token: Option<String>) -> Result<GitLab, String> {
        let s = |k: &str| cfg.get(k).and_then(Value::as_str).map(str::to_owned);
        let ci_lint = match cfg.get("ciLint") {
            None => false,
            Some(value) => value.as_bool().ok_or("ciLint must be a boolean")?,
        };
        let api = match (s("apiUrl"), s("url")) {
            (Some(api), _) => api,
            (_, Some(url)) => format!("{}/api/v4", url.trim_end_matches('/')),
            _ if ci_lint => return Err("ciLint requires an explicit GitLab url or apiUrl".into()),
            _ => "https://gitlab.com/api/v4".to_owned(),
        };
        let token = s("token")
            .filter(|value| !value.trim().is_empty())
            .or(env_token)
            .filter(|value| !value.trim().is_empty());
        if ci_lint && token.is_none() {
            return Err("ciLint requires an authenticated GitLab token".into());
        }
        let templates = templates(&cfg["templates"])?;
        let kinds: Vec<String> = match cfg.get("kinds") {
            // A connector that only runs templates reads no inventory.
            Some(Value::Array(none)) if none.is_empty() && !templates.is_empty() => vec![],
            None => KINDS.map(str::to_owned).to_vec(),
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|_| "kinds must be a list containing group, project, or both")?,
        };
        let none = kinds.is_empty() && templates.is_empty();
        if none || kinds.iter().any(|kind| !KINDS.contains(&kind.as_str())) {
            return Err("kinds must contain group, project, or both".into());
        }
        let group = s("group").ok_or("config needs `group` (a GitLab group's full path)")?;
        let host = match templates.is_empty() {
            true => None,
            false => {
                let token = token.as_deref().ok_or("templates need a GitLab token")?;
                let url = s("url").unwrap_or_else(|| api.trim_end_matches("/api/v4").to_owned());
                Some(gitlab::GitLab::new(&url, Some(&api), token, &group)?)
            }
        };
        Ok(GitLab {
            http: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(30))
                .build()
                .map_err(|e| e.to_string())?,
            api,
            group,
            token,
            ci_lint,
            kinds,
            templates,
            host,
            places: Places::parse(cfg, "gitlab")?,
            min_access: cfg.get("minAccess").and_then(Value::as_u64).unwrap_or(30),
        })
    }

    /// GET a path; `Ok(None)` on 404.
    async fn get(&self, path: &str) -> Result<Option<Value>, String> {
        let request = || {
            let mut req = self.http.get(format!("{}{path}", self.api));
            if let Some(t) = &self.token {
                req = req.header("PRIVATE-TOKEN", t);
            }
            req
        };
        let mut resp = request()
            .send()
            .await
            .map_err(|e| format!("GET {path}: {e}"))?;
        if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
            && let Some(seconds) = resp
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|n| *n <= 60)
        {
            tokio::time::sleep(Duration::from_secs(seconds)).await;
            resp = request()
                .send()
                .await
                .map_err(|e| format!("GET {path}: {e}"))?;
        }
        match resp.status().as_u16() {
            404 => Ok(None),
            s if (200..300).contains(&s) => resp
                .json()
                .await
                .map(Some)
                .map_err(|e| format!("GET {path}: {e}")),
            s => Err(format!("GET {path}: HTTP {s}")),
        }
    }

    /// GET every page of a list endpoint (`per_page=100`).
    async fn list(&self, path: &str) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        for page in 1.. {
            let sep = if path.contains('?') { '&' } else { '?' };
            let items = self
                .get(&format!("{path}{sep}per_page=100&page={page}"))
                .await?
                .ok_or_else(|| format!("GET {path}: not found"))?;
            let Value::Array(items) = items else {
                return Err(format!("GET {path}: expected a list"));
            };
            let n = items.len();
            out.extend(items);
            if n < 100 {
                break;
            }
        }
        Ok(out)
    }

    // Keep a project in the denominator even when its branch or lint result cannot be read.
    async fn project_record(&self, project: &Value) -> Value {
        let mut data = project_data(project);
        if self.ci_lint {
            let mut revision = None;
            let result = self.lint(project, &mut revision).await;
            let (valid, diagnostics) = match result {
                Ok((valid, messages)) => (Some(valid), messages),
                Err(error) => (None, vec![error]),
            };
            data["ciLint"] =
                json!({"revision": revision, "valid": valid, "diagnostics": diagnostics});
        }
        data
    }

    async fn lint(
        &self,
        project: &Value,
        revision: &mut Option<String>,
    ) -> Result<(bool, Vec<String>), String> {
        let id = project["id"].as_u64().ok_or("missing project id")?;
        let branch = project["default_branch"]
            .as_str()
            .ok_or("no default branch")?;
        let branch = self
            .get(&format!(
                "/projects/{id}/repository/branches/{}",
                encode(branch)
            ))
            .await?
            .ok_or("default branch unavailable")?;
        let sha = branch["commit"]["id"]
            .as_str()
            .filter(|s| is_commit_sha(s))
            .ok_or("branch has no commit SHA")?;
        *revision = Some(sha.to_owned());
        let lint = self
            .get(&format!("/projects/{id}/ci/lint?content_ref={sha}"))
            .await?
            .ok_or("CI configuration or lint endpoint unavailable")?;
        let valid = lint["valid"].as_bool().ok_or("missing CI lint verdict")?;
        let mut messages = Vec::new();
        for key in ["errors", "warnings"] {
            for item in lint[key]
                .as_array()
                .ok_or("malformed CI lint diagnostics")?
            {
                messages.push(item.as_str().ok_or("malformed CI lint message")?.to_owned());
            }
        }
        Ok((valid, messages))
    }

    async fn group_record(&self, g: &Value) -> Result<Value, String> {
        let path = g["full_path"].as_str().unwrap_or_default();
        let members = self
            .list(&format!("/groups/{}/members", encode(path)))
            .await?;
        Ok(group_data(g, &members, self.min_access))
    }

    fn owns_active_project(&self, project: &Value) -> bool {
        project["archived"] == false
            && project["path_with_namespace"]
                .as_str()
                .is_some_and(|p| p.starts_with(&format!("{}/", self.group)))
    }

    async fn emit_projects(&self, top: &str, out: &mut Out) -> Result<(), String> {
        let scope = if self.ci_lint {
            "&with_shared=false&order_by=id&sort=asc"
        } else {
            ""
        };
        let projects = self
            .list(&format!(
                "/groups/{top}/projects?include_subgroups=true&archived=false{scope}"
            ))
            .await?;
        let mut pending = JoinSet::new();
        for project in projects {
            if !self.ci_lint {
                out.record(
                    "project",
                    &format!("gitlab:project/{}", project["id"]),
                    project_data(&project),
                );
                continue;
            }
            let source = self.clone();
            pending.spawn(async move { source.project_record(&project).await });
            if pending.len() == 4 {
                emit_next_project(&mut pending, out).await?;
            }
        }
        while !pending.is_empty() {
            emit_next_project(&mut pending, out).await?;
        }
        Ok(())
    }

    /// Emit the configured templates, or the projects that they created.
    async fn emit_templates(
        &self,
        kind: &str,
        ids: Option<&[String]>,
        out: &mut Out,
    ) -> Result<(), String> {
        let host = self.host.as_ref().ok_or("no templates are configured")?;
        let mut seen = vec![];
        if kind == GENERATED {
            seen = host.emit_generated(ids, out).await?;
            seen.extend(self.places.emit_generated(ids, out).await?);
        } else {
            for (action, t) in &self.templates {
                let id = template_id("gitlab", action);
                if ids.is_some_and(|ids| !ids.contains(&id)) {
                    continue;
                }
                let commit = host.commit(&t.repository, &t.reference).await?;
                let commit = commit.ok_or_else(|| {
                    format!(
                        "the template {}@{} was not found",
                        t.repository, t.reference
                    )
                })?;
                let data = json!({"name": action, "repository": t.repository, "ref": t.reference,
                                  "path": t.file, "commit": commit});
                out.record(TEMPLATE, &id, data);
                seen.push(id);
            }
        }
        for id in ids.into_iter().flatten().filter(|id| !seen.contains(id)) {
            out.not_found(kind, id);
        }
        Ok(())
    }

    /// The template that a command names, and what runs it.
    fn template(&self, command: &Value) -> Result<(&str, &SoftwareTemplate, Runner<'_>), String> {
        let action = command["action"].as_str().unwrap_or_default();
        let found = self.templates.get_key_value(action).zip(self.host.as_ref());
        let ((action, template), host) = found.ok_or(format!("unknown action {action:?}"))?;
        Ok((action, template, Runner::new(host, &self.places)))
    }

    async fn emit(&self, kind: &str, ids: Option<&[String]>, out: &mut Out) -> Result<(), String> {
        if KINDS.contains(&kind) && !self.kinds.iter().any(|enabled| enabled == kind) {
            return Err(format!("{kind} is disabled by the kinds configuration"));
        }
        let top = encode(&self.group);
        match (kind, ids) {
            (TEMPLATE | GENERATED, ids) => self.emit_templates(kind, ids, out).await?,
            ("group", None) => {
                let root = self.get(&format!("/groups/{top}")).await?.ok_or_else(|| {
                    format!("no GitLab group {} (or the token can't see it)", self.group)
                })?;
                let mut groups = vec![root];
                groups.extend(
                    self.list(&format!("/groups/{top}/descendant_groups"))
                        .await?,
                );
                for g in &groups {
                    let ext = format!(
                        "gitlab:group/{}",
                        g["full_path"].as_str().unwrap_or_default()
                    );
                    out.record("group", &ext, self.group_record(g).await?);
                }
            }
            ("group", Some(ids)) => {
                for ext in ids {
                    let path = ext.strip_prefix("gitlab:group/").unwrap_or(ext);
                    match self.get(&format!("/groups/{}", encode(path))).await? {
                        Some(g) => out.record("group", ext, self.group_record(&g).await?),
                        None => out.not_found("group", ext),
                    }
                }
            }
            ("project", None) => self.emit_projects(&top, out).await?,
            ("project", Some(ids)) => {
                for ext in ids {
                    let id = ext.rsplit('/').next().unwrap_or_default();
                    match self.get(&format!("/projects/{}", encode(id))).await? {
                        Some(p) if !self.ci_lint || self.owns_active_project(&p) => {
                            out.record("project", ext, self.project_record(&p).await)
                        }
                        Some(_) => out.not_found("project", ext),
                        None => out.not_found("project", ext),
                    }
                }
            }
            (other, _) => return Err(format!("unknown record kind {other:?}")),
        }
        Ok(())
    }
}

/// Drain one of the bounded set of reads while the remaining requests keep running.
async fn emit_next_project(pending: &mut JoinSet<Value>, out: &mut Out) -> Result<(), String> {
    if let Some(result) = pending.join_next().await {
        let project = result.map_err(|error| format!("project audit interrupted: {error}"))?;
        out.record(
            "project",
            &format!("gitlab:project/{}", project["id"]),
            project,
        );
    }
    Ok(())
}

/// A group record from GitLab's group and its direct members.
fn group_data(g: &Value, members: &[Value], min_access: u64) -> Value {
    let path = g["full_path"].as_str().unwrap_or_default();
    let mut access = serde_json::Map::new();
    let mut names: Vec<String> = Vec::new();
    for m in members {
        let (Some(u), Some(level)) = (m["username"].as_str(), m["access_level"].as_u64()) else {
            continue;
        };
        if m["state"].as_str().is_some_and(|s| s != "active") {
            continue;
        }
        access.insert(u.into(), json!(level));
        if level >= min_access {
            names.push(u.into());
        }
    }
    names.sort();
    let mut data = json!({"slug": path, "name": g["name"], "members": names, "access": access});
    if let Some((parent, _)) = path.rsplit_once('/') {
        data["parent"] = json!(parent);
    }
    data
}

fn project_data(p: &Value) -> Value {
    let namespace = p["path_with_namespace"]
        .as_str()
        .and_then(|path| path.rsplit_once('/'))
        .map(|(group, _)| group);
    json!({"id": p["id"], "path": p["path_with_namespace"], "namespace": namespace, "name": p["name"], "default_branch": p["default_branch"],
           "archived": p["archived"].as_bool().unwrap_or(false), "web_url": p["web_url"]})
}

impl Source for GitLab {
    fn name(&self) -> &str {
        "gitlab"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        let templates = match self.templates.is_empty() {
            true => vec![],
            false => vec![TEMPLATE, GENERATED],
        };
        let kinds = self.kinds.iter().map(String::as_str).chain(templates);
        let refresh: Map<String, Value> = kinds
            .map(|kind| (kind.to_owned(), json!(["external_ids"])))
            .collect();
        let resync: Vec<&String> = refresh.keys().collect();
        let mut capabilities = json!({"refresh": refresh, "resync": resync, "max_concurrency": 1});
        if !self.templates.is_empty() {
            let actions = self.templates.keys();
            capabilities["actions"] = actions
                .map(|action| (action.clone(), json!({"preview": true, "cancel": false})))
                .collect();
        }
        capabilities
    }

    async fn handle(&mut self, cmd: &Value, out: &mut Out) -> Result<(), String> {
        match cmd["command"].as_str() {
            Some("resync") => {
                for kind in cmd["kinds"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    self.emit(kind, None, out).await?;
                    out.snapshot_complete(kind);
                }
                Ok(())
            }
            Some("refresh") => {
                let kind = cmd["kind"].as_str().ok_or("refresh needs kind")?;
                let ids: Option<Vec<String>> = cmd["external_ids"].as_array().map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                });
                self.emit(kind, ids.as_deref(), out).await
            }
            Some("preview") => {
                let (action, template, runner) = self.template(cmd)?;
                runner.preview(action, template, cmd, out).await
            }
            Some("run") => {
                let (action, template, runner) = self.template(cmd)?;
                runner.run(action, template, cmd, out).await
            }
            other => Err(format!("unsupported command {other:?}")),
        }
    }
}

#[tokio::main]
async fn main() {
    let cfg: Value =
        match std::env::var("SEIKIKA_CONNECTOR_CONFIG").map(|c| serde_json::from_str(&c)) {
            Ok(Ok(v)) => v,
            Ok(Err(e)) => {
                eprintln!("seikika-connector-gitlab: SEIKIKA_CONNECTOR_CONFIG: {e}");
                std::process::exit(2);
            }
            Err(_) => json!({}),
        };
    match GitLab::from_config(&cfg, std::env::var("GITLAB_TOKEN").ok()) {
        Ok(src) => run_stdio(src).await,
        Err(e) => {
            eprintln!("seikika-connector-gitlab: {e}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capabilities_name_only_the_configured_kinds() {
        let default = GitLab::from_config(&json!({"group": "acme"}), None).unwrap();
        assert_eq!(
            default.capabilities()["resync"],
            json!(["group", "project"])
        );
        let project =
            GitLab::from_config(&json!({"group": "acme", "kinds": ["project"]}), None).unwrap();
        assert_eq!(project.capabilities()["resync"], json!(["project"]));
        assert_eq!(
            project.capabilities()["refresh"],
            json!({"project": ["external_ids"]})
        );
        assert!(
            GitLab::from_config(&json!({"group": "acme", "kinds": ["unknown"]}), None).is_err()
        );
    }

    #[test]
    fn audit_requires_a_destination_even_when_a_token_is_available() {
        let config = json!({"ciLint":true,"group":"acme","token":"synthetic"});
        assert!(GitLab::from_config(&config, None).is_err());
    }

    #[test]
    fn audit_requires_a_token_even_when_the_destination_is_set() {
        let config = json!({"ciLint":true,"group":"acme","url":"https://gitlab.example"});
        assert!(GitLab::from_config(&config, None).is_err());
    }

    #[test]
    fn recognizes_sha1_and_sha256_commit_ids() {
        assert!(is_commit_sha(&"a".repeat(40)));
        assert!(is_commit_sha(&"f".repeat(64)));
        assert!(!is_commit_sha(&"z".repeat(64)));
        assert!(!is_commit_sha("main"));
    }

    #[tokio::test]
    async fn audit_pins_lint_to_the_branch_commit_and_keeps_provider_failures_unknown() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        use tokio::net::TcpListener;
        let sha = "0123456789abcdef0123456789abcdef01234567";
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = format!("http://{}", listener.local_addr().unwrap());
        let requests = [
            (
                "/projects/7/repository/branches/main".to_string(),
                "200 OK",
                json!({"commit":{"id":sha}}),
            ),
            (
                format!("/projects/7/ci/lint?content_ref={sha}"),
                "429 Too Many Requests",
                json!({}),
            ),
            (
                format!("/projects/7/ci/lint?content_ref={sha}"),
                "403 Forbidden",
                json!({}),
            ),
        ];
        let server = tokio::spawn(async move {
            for (path, status, body) in requests {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = String::new();
                BufReader::new(&mut stream)
                    .read_line(&mut request)
                    .await
                    .unwrap();
                assert_eq!(request.trim(), format!("GET {path} HTTP/1.1"));
                let body = body.to_string();
                let response = format!(
                    "HTTP/1.1 {status}\r\nConnection: close\r\nRetry-After: 0\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(response.as_bytes()).await.unwrap();
            }
        });
        let config = json!({"group":"acme", "apiUrl":api, "ciLint":true});
        let source = GitLab::from_config(&config, Some("synthetic".into())).unwrap();
        let project = json!({"id":7,"default_branch":"main"});
        let record = source.project_record(&project).await;
        server.await.unwrap();
        assert_eq!(record["ciLint"]["revision"], sha);
        assert!(record["ciLint"]["valid"].is_null());
        assert!(
            record["ciLint"]["diagnostics"][0]
                .as_str()
                .unwrap()
                .contains("HTTP 403")
        );
        let inventory = GitLab::from_config(&json!({"group":"acme"}), None).unwrap();
        assert!(
            inventory
                .project_record(&project)
                .await
                .get("ciLint")
                .is_none()
        );
    }

    #[test]
    fn projects_keep_the_immediate_namespace_at_any_depth() {
        let project =
            project_data(&json!({"path_with_namespace": "acme/eng/payments/runtime/api"}));
        assert_eq!(project["namespace"], "acme/eng/payments/runtime");
    }

    #[test]
    fn a_group_lists_active_members_at_the_minimum_access_with_its_parent() {
        let g = json!({"full_path": "acme/release", "name": "Release"});
        let members = [
            json!({"username": "erin", "access_level": 30, "state": "active"}),
            json!({"username": "dave", "access_level": 40, "state": "active"}),
            json!({"username": "guest", "access_level": 10, "state": "active"}),
            json!({"username": "gone", "access_level": 50, "state": "blocked"}),
        ];
        assert_eq!(
            group_data(&g, &members, 30),
            json!({"slug": "acme/release", "name": "Release", "members": ["dave", "erin"],
                   "access": {"erin": 30, "dave": 40, "guest": 10}, "parent": "acme"})
        );
        let top = group_data(&json!({"full_path": "acme", "name": "Acme"}), &[], 30);
        assert!(top.get("parent").is_none());
    }

    #[test]
    fn config_defaults_to_gitlab_com_and_the_environment_token() {
        let c = GitLab::from_config(&json!({"group": "acme"}), Some("t".into())).unwrap();
        assert_eq!(
            (c.api.as_str(), c.token.as_deref(), c.min_access),
            ("https://gitlab.com/api/v4", Some("t"), 30)
        );
        let c = GitLab::from_config(
            &json!({"group": "acme", "url": "http://127.0.0.1:8929/", "token": "x"}),
            None,
        )
        .unwrap();
        assert_eq!(
            (c.api.as_str(), c.token.as_deref()),
            ("http://127.0.0.1:8929/api/v4", Some("x"))
        );
        assert!(GitLab::from_config(&json!({}), None).is_err());
        assert_eq!(encode("acme/platform"), "acme%2Fplatform");
    }
}
