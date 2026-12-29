//! The `github` connector (in-image, stdio). Configuration arrives as JSON in
//! `SEIKIKA_CONNECTOR_CONFIG` (secrets already resolved by the server):
//! `{"org", "apiVersion"?, "token"? | "appId"+"privateKey"+"installationId"?, "apiUrl"?,
//! "inventory"?, "actions"?, "templates"?}`. `inventory` defaults to all four inventory kinds, accepts a list
//! of those kinds, or takes `false` for an instance that only summarises workflow runs.
//! `repository-inventory` is available by explicit selection and supports full snapshots.
//!
//! Record kinds (shapes match examples/reference-portal/fixtures/github.ndjson):
//! - `repository` `github:repo/<id>`: id, name, archived, default_branch_protected, admins
//! - `repository-inventory` `github:repo/<id>`: id, path (owner/name), web_url
//! - `codeowners` `github:codeowners/<repo id>`: repo, rules [{pattern, owners}]
//! - `installation` `github:installation/<id>`: id, app_slug, repository_selection, repositories
//! - `app` `github:app/<slug>`: slug, owner, permissions
//! - `workflow-runs` `github:workflow-runs/<repo>/<path>` (with `actions: {repos, branch?, runs?}`):
//!   per workflow, failure rate, reruns, failing streak and run times over its recent runs on one
//!   branch (`runs::stats`)
//! - `repository-template` `github:template/<action>` (with `templates`): one configured template
//! - `generated-repository` `github:generated/<repo id>` (with `templates`): a repository created
//!   from a template, with the template commit and values it records
//!
//! Actions: each name in `templates` creates a repository from a template repository (`templates`),
//! or runs a Backstage software template (`seikika-templates`, `steps`).
//!
//! Endpoints are from GitHub's REST description (github/rest-api-description). Listing another
//! app's installation repositories needs a suitable user token (Q14).

mod runs;
mod steps;
mod templates;

use seikika_connect::github_app::Installation;
use seikika_connect::sdk::{Out, Source, run_stdio};
use seikika_templates::Places;
use seikika_templates::{GENERATED, TEMPLATE};
use serde_json::{Value, json};
use templates::{SoftwareTemplates, Templates};

struct GitHub {
    http: reqwest::Client,
    api: String,
    org: String,
    version: String,
    token: Option<String>,
    app: Installation,
    /// `actions`: repositories whose workflow runs to summarise, the branch, and how many runs.
    actions: Option<(Vec<String>, String, u64)>,
    /// The enabled inventory kinds.
    inventory: Vec<&'static str>,
    /// `templates`: the action that creates a repository, and the template it creates from.
    templates: Templates,
    /// `templates` with a `template` file: the action that runs a Backstage template.
    scaffolds: SoftwareTemplates,
    /// What templates can change besides GitHub.
    places: Places,
}

/// The default inventory kinds. The catalog inventory is opt-in.
const INVENTORY: [&str; 4] = ["repository", "codeowners", "installation", "app"];
const REPOSITORY_INVENTORY: &str = "repository-inventory";

impl GitHub {
    fn from_env() -> Result<GitHub, String> {
        let cfg: Value = serde_json::from_str(
            &std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into()),
        )
        .map_err(|e| format!("SEIKIKA_CONNECTOR_CONFIG: {e}"))?;
        GitHub::from_config(&cfg)
    }

    fn from_config(cfg: &Value) -> Result<GitHub, String> {
        let s = |k: &str| cfg.get(k).and_then(Value::as_str).map(str::to_owned);
        let inventory = match &cfg["inventory"] {
            Value::Bool(false) => Vec::new(),
            Value::Array(kinds) => kinds
                .iter()
                .map(|kind| {
                    INVENTORY
                        .into_iter()
                        .chain([REPOSITORY_INVENTORY])
                        .find(|candidate| Some(*candidate) == kind.as_str())
                        .ok_or(
                            "inventory kinds must be repository, repository-inventory, codeowners, installation or app",
                        )
                })
                .collect::<Result<Vec<_>, _>>()?,
            _ => INVENTORY.to_vec(),
        };
        let (templates, scaffolds) = templates::parse(&cfg["templates"])?;
        Ok(GitHub {
            http: reqwest::Client::new(),
            api: s("apiUrl")
                .or_else(|| std::env::var("GITHUB_API_URL").ok())
                .unwrap_or_else(|| "https://api.github.com".into()),
            org: s("org").ok_or("config needs `org`")?,
            version: s("apiVersion").unwrap_or_else(|| "2022-11-28".into()),
            token: s("token").or_else(|| std::env::var("GITHUB_TOKEN").ok()),
            actions: cfg.get("actions").map(|a| {
                let repos = a["repos"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|r| r.as_str().map(str::to_owned))
                    .collect();
                let branch = a["branch"].as_str().unwrap_or("main").to_owned();
                (
                    repos,
                    branch,
                    a["runs"].as_u64().unwrap_or(50).clamp(1, 100),
                )
            }),
            inventory,
            templates,
            scaffolds,
            places: Places::parse(cfg, "github")?,
            app: match (s("appId"), s("privateKey"), s("installationId")) {
                (Some(a), Some(k), id) => Installation::with_optional_installation_id(a, k, id),
                _ => Installation::default(),
            },
        })
    }

    /// An access token: the configured token, or a GitHub App installation token.
    async fn token(&self) -> Result<Option<String>, String> {
        if let Some(t) = &self.token {
            return Ok(Some(t.clone()));
        }
        self.app
            .token_for_org(&self.http, &self.api, &self.version, &self.org)
            .await
    }

    /// A request with GitHub's headers and the connector's credential.
    async fn request(
        &self,
        method: reqwest::Method,
        path: &str,
    ) -> Result<reqwest::RequestBuilder, String> {
        let req = self
            .http
            .request(method, format!("{}{path}", self.api))
            .header("accept", "application/vnd.github+json")
            .header("x-github-api-version", &self.version)
            .header("user-agent", "seikika-connector-github");
        Ok(match self.token().await? {
            Some(t) => req.bearer_auth(t),
            None => req,
        })
    }

    /// GET a path; `Ok(None)` on 404.
    async fn get(&self, path: &str) -> Result<Option<Value>, String> {
        let req = self.request(reqwest::Method::GET, path).await?;
        let resp = req.send().await.map_err(|e| format!("GET {path}: {e}"))?;
        let header = |name| resp.headers().get(name).and_then(|v| v.to_str().ok());
        // GitHub answers 403 to too many requests too, and then nothing else can be read either.
        let limited =
            header("retry-after").is_some() || header("x-ratelimit-remaining") == Some("0");
        match resp.status().as_u16() {
            404 => Ok(None),
            403 if limited => Err(format!("GET {path}: HTTP 403, too many requests")),
            s if (200..300).contains(&s) => resp
                .json()
                .await
                .map(Some)
                .map_err(|e| format!("GET {path}: {e}")),
            s => Err(format!("GET {path}: HTTP {s}")),
        }
    }

    /// GET every page of a list endpoint (`per_page=100`). A 404 is an error: GitHub answers it
    /// for a wrong name and for a credential that lost access, and neither is an empty list.
    async fn list(&self, path: &str, key: Option<&str>) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        for page in 1..=1000 {
            let sep = if path.contains('?') { '&' } else { '?' };
            let Some(v) = self
                .get(&format!("{path}{sep}per_page=100&page={page}"))
                .await?
            else {
                return Err(format!("GET {path}: HTTP 404"));
            };
            let items = match key {
                Some(k) => v[k].as_array().cloned().unwrap_or_default(),
                None => v.as_array().cloned().unwrap_or_default(),
            };
            let n = items.len();
            out.extend(items);
            if n < 100 {
                break;
            }
        }
        Ok(out)
    }

    async fn repository(&self, repo: &Value) -> Result<Value, String> {
        let name = repo["name"].as_str().unwrap_or_default();
        let branch = repo["default_branch"].as_str().unwrap_or("main");
        let protected = self
            .get(&format!("/repos/{}/{name}/branches/{branch}", self.org))
            .await?
            .and_then(|b| b["protected"].as_bool())
            .unwrap_or(false);
        let admins: Vec<Value> = self
            .list(
                &format!(
                    "/repos/{}/{name}/collaborators?permission=admin&affiliation=direct",
                    self.org
                ),
                None,
            )
            .await?
            .into_iter()
            .filter_map(|c| c.get("login").cloned())
            .collect();
        Ok(
            json!({"id": repo["id"], "name": name, "archived": repo["archived"].as_bool().unwrap_or(false),
                  "default_branch_protected": protected, "admins": admins}),
        )
    }

    /// Read the complete organization inventory before publishing its snapshot.
    async fn repository_inventory(&self) -> Result<Vec<(String, Value)>, String> {
        let mut records = Vec::new();
        for page in 1..=1000 {
            let path = format!("/orgs/{}/repos?per_page=100&page={page}", self.org);
            let Some(Value::Array(repositories)) = self.get(&path).await? else {
                return Err(format!("GET {path}: expected an array of repositories"));
            };
            let complete = repositories.len() < 100;
            for repository in repositories {
                records.push(repository_inventory_record(repository)?);
            }
            if complete {
                return Ok(records);
            }
        }
        Err("repository-inventory exceeded the pagination limit".into())
    }

    async fn codeowners(&self, repo: &Value) -> Result<Option<Value>, String> {
        let name = repo["name"].as_str().unwrap_or_default();
        for path in [".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"] {
            if let Some(file) = self
                .get(&format!("/repos/{}/{name}/contents/{path}", self.org))
                .await?
            {
                let text = decode_base64(file["content"].as_str().unwrap_or_default());
                return Ok(Some(
                    json!({"repo": name, "rules": parse_codeowners(&text)}),
                ));
            }
        }
        Ok(None)
    }

    async fn installations(&self) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        for inst in self
            .list(
                &format!("/orgs/{}/installations", self.org),
                Some("installations"),
            )
            .await?
        {
            let id = inst["id"].as_u64().unwrap_or_default();
            let repos: Vec<Value> = self
                .list(
                    &format!("/user/installations/{id}/repositories"),
                    Some("repositories"),
                )
                .await?
                .into_iter()
                .filter_map(|r| r.get("name").cloned())
                .collect();
            out.push(json!({"id": id, "app_slug": inst["app_slug"], "repository_selection": inst["repository_selection"], "repositories": repos}));
        }
        Ok(out)
    }

    async fn app(&self, slug: &str) -> Result<Option<Value>, String> {
        Ok(self.get(&format!("/apps/{slug}")).await?.map(|a| json!({"slug": a["slug"], "owner": a["owner"]["login"], "permissions": a["permissions"]})))
    }

    /// Per workflow of each configured repository: run statistics on the configured branch.
    async fn workflow_runs(&self) -> Result<Vec<(String, Value)>, String> {
        let Some((repos, branch, n)) = &self.actions else {
            return Ok(vec![]);
        };
        let mut out = Vec::new();
        for repo in repos {
            let base = format!("/repos/{}/{repo}/actions", self.org);
            let workflows = self
                .get(&format!("{base}/workflows?per_page=100"))
                .await?
                .map(|v| v["workflows"].as_array().cloned().unwrap_or_default())
                .unwrap_or_default();
            for w in workflows {
                let path = w["path"].as_str().unwrap_or_default().to_owned();
                let runs = self
                    .get(&format!(
                        "{base}/workflows/{}/runs?branch={branch}&per_page={n}",
                        w["id"]
                    ))
                    .await?
                    .map(|v| v["workflow_runs"].as_array().cloned().unwrap_or_default())
                    .unwrap_or_default();
                let mut data = runs::stats(&runs);
                data["repo"] = json!(repo);
                data["path"] = json!(path);
                data["name"] = w["name"].clone();
                data["state"] = w["state"].clone();
                data["branch"] = json!(branch);
                out.push((format!("github:workflow-runs/{repo}/{path}"), data));
            }
        }
        Ok(out)
    }

    /// The organization's repositories, or the ones whose numeric id ends each external id.
    async fn repositories(&self, ids: Option<&[String]>) -> Result<Vec<Value>, String> {
        let Some(ids) = ids else {
            return self.list(&format!("/orgs/{}/repos", self.org), None).await;
        };
        let mut repos = Vec::new();
        for ext in ids {
            let id = ext.rsplit('/').next().unwrap_or_default();
            if let Some(repo) = self.get(&format!("/repositories/{id}")).await? {
                repos.push(repo);
            }
        }
        Ok(repos)
    }

    /// Fetch and emit repository or CODEOWNERS records, respecting scoped refreshes. GitHub can
    /// refuse one repository, such as one it has blocked. The others are read all the same.
    async fn emit_repositories(
        &self,
        kind: &str,
        ids: Option<&[String]>,
        out: &mut Out,
        seen: &mut Vec<String>,
    ) -> Result<bool, String> {
        let (mut read, mut refusals) = (0, Vec::new());
        for repo in self.repositories(ids).await? {
            let id = repo["id"].as_u64().unwrap_or_default();
            let ext = if kind == "repository" {
                format!("github:repo/{id}")
            } else {
                format!("github:codeowners/{id}")
            };
            if !wants(ids, &ext) {
                continue;
            }
            let data = if kind == "repository" {
                self.repository(&repo).await.map(Some)
            } else {
                self.codeowners(&repo).await
            };
            let data = match data {
                Err(e) if e.ends_with("HTTP 403") || e.ends_with("HTTP 451") => {
                    refusals.push((ext, e));
                    // A credential that may read none is no fault of one repository.
                    if read == 0 && refusals.len() == 3 {
                        break;
                    }
                    continue;
                }
                data => data?,
            };
            read += 1;
            if let Some(data) = data {
                out.record(kind, &ext, data);
                seen.push(ext);
            }
        }
        match refusals.pop() {
            Some((_, e)) if read == 0 => return Err(e),
            last => refusals.extend(last),
        }
        for (ext, e) in &refusals {
            out.error("repository-refused", e, Some(ext));
            seen.push(ext.clone());
        }
        Ok(refusals.is_empty())
    }

    async fn emit_installations(
        &self,
        ids: Option<&[String]>,
        selector: Option<&Value>,
        out: &mut Out,
        seen: &mut Vec<String>,
    ) -> Result<(), String> {
        for inst in self.installations().await? {
            let ext = format!("github:installation/{}", inst["id"]);
            let selected = selector.is_none_or(|sel| {
                sel.as_object().is_none_or(|m| {
                    m.iter().all(|(k, v)| {
                        let field = if k == "app" { "app_slug" } else { k.as_str() };
                        &inst[field] == v
                    })
                })
            });
            if wants(ids, &ext) && selected {
                out.record("installation", &ext, inst);
                seen.push(ext);
            }
        }
        Ok(())
    }

    async fn emit_apps(
        &self,
        ids: Option<&[String]>,
        out: &mut Out,
        seen: &mut Vec<String>,
    ) -> Result<(), String> {
        let insts = self.installations().await?;
        let mut slugs: Vec<String> = insts
            .iter()
            .filter_map(|i| i["app_slug"].as_str().map(str::to_owned))
            .collect();
        if let Some(ids) = ids {
            slugs.extend(
                ids.iter()
                    .filter_map(|e| e.strip_prefix("github:app/").map(str::to_owned)),
            );
        }
        slugs.sort();
        slugs.dedup();
        for slug in slugs {
            let ext = format!("github:app/{slug}");
            if wants(ids, &ext)
                && let Some(data) = self.app(&slug).await?
            {
                out.record("app", &ext, data);
                seen.push(ext);
            }
        }
        Ok(())
    }

    /// Emit the records of a kind. `false` when some could not be read.
    async fn emit_kind(
        &self,
        kind: &str,
        ids: Option<&[String]>,
        selector: Option<&Value>,
        out: &mut Out,
    ) -> Result<bool, String> {
        let mut seen = Vec::new();
        let mut whole = true;
        if INVENTORY.contains(&kind) && !self.inventory.contains(&kind) {
            return Err(format!("{kind} is disabled by the inventory configuration"));
        }
        match kind {
            "repository" | "codeowners" => {
                whole = self.emit_repositories(kind, ids, out, &mut seen).await?;
            }
            "installation" => {
                self.emit_installations(ids, selector, out, &mut seen)
                    .await?
            }
            "app" => self.emit_apps(ids, out, &mut seen).await?,
            "workflow-runs" => {
                for (ext, data) in self.workflow_runs().await? {
                    if wants(ids, &ext) {
                        out.record("workflow-runs", &ext, data);
                        seen.push(ext);
                    }
                }
            }
            TEMPLATE => self.emit_templates(ids, out, &mut seen).await?,
            GENERATED => self.emit_generated(ids, out, &mut seen).await?,
            other => return Err(format!("unknown record kind {other}")),
        }
        if let Some(ids) = ids {
            for ext in ids.iter().filter(|e| !seen.contains(e)) {
                out.not_found(kind, ext);
            }
        }
        Ok(whole)
    }
}

fn repository_inventory_record(repository: Value) -> Result<(String, Value), String> {
    let id = repository["id"]
        .as_u64()
        .filter(|id| *id > 0)
        .ok_or("repository-inventory: expected a positive repository ID")?;
    let field = |name: &str| {
        repository[name]
            .as_str()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("repository-inventory: repository {id} is missing {name}"))
    };
    Ok((
        format!("github:repo/{id}"),
        json!({"id": id, "path": field("full_name")?, "web_url": field("html_url")?}),
    ))
}

fn wants(ids: Option<&[String]>, ext: &str) -> bool {
    ids.is_none_or(|ids| ids.iter().any(|id| id == ext))
}

fn decode_base64(s: &str) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut out, mut buf, mut bits) = (Vec::new(), 0u32, 0u32);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let Some(v) = T.iter().position(|&t| t == c) else {
            continue;
        };
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// CODEOWNERS lines → [{pattern, owners}], in file order (the last match wins when evaluating).
fn parse_codeowners(text: &str) -> Vec<Value> {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or_default().trim())
        .filter(|l| !l.is_empty())
        .filter_map(|l| {
            let mut parts = l.split_whitespace();
            let pattern = parts.next()?;
            let owners: Vec<&str> = parts.collect();
            Some(json!({"pattern": pattern, "owners": owners}))
        })
        .collect()
}

impl Source for GitHub {
    fn name(&self) -> &str {
        "github"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        // Only the kinds this instance is configured for (`inventory`, `actions`): capabilities
        // name only kinds it can produce, and the conformance kit checks them against the
        // manifest's `records` (`seikika connector test --all`).
        let mut refresh = serde_json::Map::new();
        for &kind in self
            .inventory
            .iter()
            .filter(|&&kind| kind != REPOSITORY_INVENTORY)
        {
            let by = if kind == "installation" {
                json!(["external_ids", "selector"])
            } else {
                json!(["external_ids"])
            };
            refresh.insert(kind.to_owned(), by);
        }
        if self.actions.is_some() {
            refresh.insert("workflow-runs".to_owned(), json!(["external_ids"]));
        }
        let offered = self.templates.keys().chain(self.scaffolds.keys());
        let offered: Vec<&String> = offered.collect();
        if !offered.is_empty() {
            for kind in [TEMPLATE, GENERATED] {
                refresh.insert(kind.to_owned(), json!(["external_ids"]));
            }
        }
        let mut resync: Vec<_> = refresh.keys().cloned().collect();
        if self.inventory.contains(&REPOSITORY_INVENTORY) {
            resync.push(REPOSITORY_INVENTORY.to_owned());
        }
        let mut capabilities = json!({"refresh": refresh, "resync": resync, "max_concurrency": 1});
        if !offered.is_empty() {
            let actions = offered.into_iter();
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
                    if kind == REPOSITORY_INVENTORY && self.inventory.contains(&kind) {
                        for (id, data) in self.repository_inventory().await? {
                            out.record(kind, &id, data);
                        }
                    } else if !self.emit_kind(kind, None, None, out).await? {
                        // Without the rest, a missing repository could be a removed one.
                        continue;
                    }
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
                self.emit_kind(kind, ids.as_deref(), cmd.get("selector"), out)
                    .await
                    .map(drop)
            }
            Some("preview") => self.preview_create(cmd, out).await,
            Some("run") => self.run_create(cmd, out).await,
            other => Err(format!("unsupported command {other:?}")),
        }
    }
}

#[tokio::main]
async fn main() {
    match GitHub::from_env() {
        Ok(src) => run_stdio(src).await,
        Err(e) => {
            eprintln!("seikika-connector-github: {e}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capabilities_name_only_the_configured_kinds() {
        let caps = |cfg: Value| GitHub::from_config(&cfg).unwrap().capabilities()["resync"].clone();
        assert_eq!(
            caps(json!({"org": "o"})),
            json!(["app", "codeowners", "installation", "repository"])
        );
        let actions = json!({"repos": ["r"]});
        assert_eq!(
            caps(json!({"org": "o", "actions": actions})),
            json!([
                "app",
                "codeowners",
                "installation",
                "repository",
                "workflow-runs"
            ])
        );
        assert_eq!(
            caps(json!({"org": "o", "inventory": false, "actions": actions})),
            json!(["workflow-runs"])
        );
        assert_eq!(
            caps(
                json!({"org": "o", "inventory": ["repository", "codeowners"], "actions": actions})
            ),
            json!(["codeowners", "repository", "workflow-runs"])
        );
        assert!(GitHub::from_config(&json!({"org": "o", "inventory": ["unknown"]})).is_err());
    }

    #[test]
    fn repository_inventory_is_opt_in_and_snapshot_only() {
        let connector =
            GitHub::from_config(&json!({"org": "o", "inventory": [REPOSITORY_INVENTORY]})).unwrap();
        assert_eq!(
            connector.capabilities()["resync"],
            json!([REPOSITORY_INVENTORY])
        );
        assert_eq!(connector.capabilities()["refresh"], json!({}));
    }

    #[test]
    fn repository_inventory_has_stable_id_and_display_fields() {
        let repo = json!({"id": 42, "full_name": "acme/checkout", "html_url": "https://github.com/acme/checkout"});
        assert_eq!(
            repository_inventory_record(repo).unwrap(),
            (
                "github:repo/42".into(),
                json!({"id": 42, "path": "acme/checkout", "web_url": "https://github.com/acme/checkout"})
            )
        );
        assert!(repository_inventory_record(json!({"id": 0})).is_err());
        assert!(
            repository_inventory_record(json!({"id": 42, "full_name": "acme/checkout"})).is_err()
        );
    }

    #[test]
    fn codeowners_and_base64() {
        let rules = parse_codeowners(
            "# owners\n*  @acme/checkout\n/catalog-info.yaml @acme/checkout @acme/platform # infra\n",
        );
        assert_eq!(
            rules,
            vec![
                json!({"pattern": "*", "owners": ["@acme/checkout"]}),
                json!({"pattern": "/catalog-info.yaml", "owners": ["@acme/checkout", "@acme/platform"]})
            ]
        );
        assert_eq!(
            decode_base64("KiBAYWNtZS9wYXltZW50cwo="),
            "* @acme/payments\n"
        );
    }
}
