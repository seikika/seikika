//! Azure DevOps Services and Azure DevOps Server 2020 or later.
//!
//! One request lists the repositories of every project, and one more per repository names its
//! newest commit. A personal access token needs Code (Read). A service principal signs in through
//! Microsoft Entra instead.

use super::cache::Kept;
use super::http::{Auth, Http, Refusal, cause};
use super::{Kind, Listing, Repo, encode, text};
use serde_json::Value;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

/// The oldest version with every request used here. Newer servers still answer it.
const VERSION: &str = "api-version=6.0";
/// Azure DevOps itself, as Entra knows it.
const SCOPE: &str = "499b84ac-1321-427f-aa17-267ca6975798/.default";

/// An organization of Azure DevOps Services, or a collection of a server.
pub struct Azure {
    /// The organization or collection.
    base: String,
    projects: Option<Vec<String>>,
}

/// An application that Entra knows.
pub struct App {
    tenant: String,
    client: String,
    secret: String,
}

impl App {
    /// The application that the settings name, if they do.
    pub fn parse(cfg: &Value) -> Result<Option<Self>, String> {
        let keys = ["tenantId", "clientId", "clientSecret"];
        let [tenant, client, secret] = keys.map(|key| text(cfg, key));
        match (tenant?, client?, secret?) {
            (None, None, None) => Ok(None),
            (Some(tenant), Some(client), Some(secret)) => {
                let plain = |c: char| c.is_ascii_alphanumeric() || "-.".contains(c);
                if !tenant.chars().all(plain) {
                    return Err("`tenantId` must be a directory's id or domain".into());
                }
                Ok(Some(App {
                    tenant,
                    client,
                    secret,
                }))
            }
            _ => Err("`tenantId`, `clientId` and `clientSecret` go together".into()),
        }
    }
}

/// Tokens for an [`App`].
pub struct Entra {
    app: App,
    login: String,
    /// The current token, and when to ask for the next.
    token: Mutex<Option<(String, Instant)>>,
}

impl Entra {
    /// An application that signs in at `login`.
    pub(super) fn new(app: App, login: &str) -> Self {
        Entra {
            app,
            login: login.to_owned(),
            token: Mutex::default(),
        }
    }

    /// A token that is still good for a while.
    pub async fn token(&self, client: &reqwest::Client) -> Result<String, String> {
        let mut kept = self.token.lock().await;
        if let Some((token, until)) = &*kept
            && Instant::now() < *until
        {
            return Ok(token.clone());
        }
        let url = format!("{}/{}/oauth2/v2.0/token", self.login, self.app.tenant);
        let form = [
            ("grant_type", "client_credentials"),
            ("client_id", &self.app.client),
            ("client_secret", &self.app.secret),
            ("scope", SCOPE),
        ];
        let mut body = reqwest::Url::parse("form:").expect("a valid URL");
        body.query_pairs_mut().extend_pairs(form);
        let body = body.query().unwrap_or_default().to_owned();
        let answer = client
            .post(url)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await
            .map_err(|e| format!("Microsoft Entra: {}", cause(&e)))?;
        let status = answer.status().as_u16();
        let said: Value = answer.json().await.unwrap_or(Value::Null);
        let Some(token) = said["access_token"].as_str() else {
            let why = said["error_description"].as_str().unwrap_or_default();
            let why = why.split(" Trace ID:").next().unwrap_or_default();
            let why = why.lines().next().unwrap_or_default();
            return Err(format!(
                "Microsoft Entra gave no token (HTTP {status}): {why}"
            ));
        };
        let secs = said["expires_in"].as_u64().unwrap_or(300);
        // Ask again before it ends, so that no read is under way with a token about to expire.
        let until = Instant::now() + Duration::from_secs(secs.saturating_sub(300).max(30));
        *kept = Some((token.to_owned(), until));
        Ok(token.to_owned())
    }
}

/// The host these settings name, and how its requests are signed.
pub fn connect(
    org: &str,
    url: Option<String>,
    projects: Option<Vec<String>>,
    token: Option<String>,
    app: Option<App>,
) -> Result<(Kind, Http), String> {
    if app.is_some() && url.is_some() {
        return Err(
            "Microsoft Entra signs in to Azure DevOps Services only; use a `token` with `url`"
                .into(),
        );
    }
    let auth = match (app, token) {
        (Some(app), _) => Auth::Entra(Entra::new(app, "https://login.microsoftonline.com")),
        (None, Some(token)) => Auth::Basic(String::new(), token),
        (None, None) => Auth::None,
    };
    let url = url.unwrap_or_else(|| "https://dev.azure.com".into());
    let host = Azure {
        base: format!("{url}/{}", encode(org)),
        projects,
    };
    Ok((Kind::Azure(host), Http::new(auth)?))
}

/// Whether a 404 is about the file or folder, and not about the repository or the commit.
fn is_missing(refusal: &Refusal) -> bool {
    refusal.status == 404 && refusal.body["typeKey"] == "GitItemNotFoundException"
}

impl Azure {
    /// Its repositories, without archived ones.
    pub async fn repos(&self, http: &Http) -> Result<Vec<Repo>, String> {
        let mut found = Vec::new();
        let areas: Vec<String> = match &self.projects {
            None => vec![self.base.clone()],
            Some(projects) => projects
                .iter()
                .map(|p| format!("{}/{}", self.base, encode(p)))
                .collect(),
        };
        for area in areas {
            let answer = http
                .json(&format!("{area}/_apis/git/repositories?{VERSION}"))
                .await
                .map_err(|e| format!("the repositories of {area}: {}", e.message))?;
            let list = answer["value"].as_array();
            for item in list.ok_or("Azure DevOps did not list repositories")? {
                if item["isDisabled"] == true {
                    continue;
                }
                let part = |v: &Value| v.as_str().map(str::to_owned);
                let (Some(area), Some(project), Some(name), Some(id)) = (
                    part(&item["project"]["id"]),
                    part(&item["project"]["name"]),
                    part(&item["name"]),
                    part(&item["id"]),
                ) else {
                    return Err("a repository has no project, name or id".into());
                };
                let branch = item["defaultBranch"].as_str();
                found.push(Repo {
                    name: format!("{project}/{name}"),
                    // Under its project, or a caller who may see only that is turned away.
                    key: format!("{}/_apis/git/repositories/{id}", encode(&area)),
                    branch: branch.map(|b| b.trim_start_matches("refs/heads/").to_owned()),
                    head: None,
                    web: part(&item["webUrl"]).unwrap_or_default(),
                    fork: item["isFork"] == true,
                });
            }
        }
        Ok(found)
    }

    fn repository(&self, repo: &Repo) -> String {
        format!("{}/{}", self.base, repo.key)
    }

    /// The newest commit of a repository's default branch.
    pub async fn head(
        &self,
        http: &Http,
        repo: &Repo,
        branch: &str,
    ) -> Result<Option<String>, String> {
        let url = format!(
            "{}/refs?filter={}&{VERSION}",
            self.repository(repo),
            encode(&format!("heads/{branch}"))
        );
        let answer = http.json(&url).await;
        let answer = answer.map_err(|e| format!("{}: {}", repo.name, e.message))?;
        let refs = answer["value"].as_array();
        let refs = refs.ok_or_else(|| format!("{}: no list of branches", repo.name))?;
        // The filter is a prefix: `heads/main` also finds `heads/main-2`.
        let full = format!("refs/heads/{branch}");
        let head = refs.iter().find(|r| r["name"] == full.as_str());
        let head = head.and_then(|r| r["objectId"].as_str());
        head.map(|id| Some(id.to_owned()))
            .ok_or_else(|| format!("{}: its default branch {branch} does not exist", repo.name))
    }

    fn items(&self, repo: &Repo, head: &str) -> String {
        format!(
            "{}/items?{VERSION}&versionDescriptor.versionType=commit&versionDescriptor.version={head}",
            self.repository(repo)
        )
    }

    /// The files under `dir` at a commit.
    pub async fn under(
        &self,
        http: &Http,
        repo: &Repo,
        head: &str,
        dir: &str,
    ) -> Result<Listing, String> {
        let url = format!(
            "{}&recursionLevel=full&scopePath={}",
            self.items(repo, head),
            encode(&format!("/{dir}"))
        );
        let mut listing = Listing::default();
        let answer = match http.json(&url).await {
            Err(e) if is_missing(&e) => return Ok(listing),
            answer => answer?,
        };
        for item in answer["value"].as_array().ok_or("no list of files")? {
            // A symbolic link is also a blob; its content is a path, not a document.
            if item["gitObjectType"] == "blob"
                && item["isSymLink"] != true
                && let Some(path) = item["path"].as_str()
            {
                let id = item["objectId"].as_str().map(str::to_owned);
                let path = path.trim_start_matches('/').to_owned();
                listing.files.insert(path, id);
            }
        }
        Ok(listing)
    }

    /// A file at a commit.
    pub async fn file(
        &self,
        http: &Http,
        repo: &Repo,
        head: &str,
        path: &str,
        limit: u64,
    ) -> Result<Kept, String> {
        let url = format!(
            "{}&%24format=octetStream&path={}",
            self.items(repo, head),
            encode(&format!("/{path}"))
        );
        // A folder is answered as an archive or a description.
        let folder = |headers: &reqwest::header::HeaderMap| {
            let kind = headers.get("content-type").and_then(|v| v.to_str().ok());
            !kind.is_some_and(|kind| kind.starts_with("application/octet-stream"))
        };
        match http.file(&url, limit, folder).await {
            Err(e) if is_missing(&e) => Ok(Kept::Missing),
            answer => Ok(answer?),
        }
    }
}
