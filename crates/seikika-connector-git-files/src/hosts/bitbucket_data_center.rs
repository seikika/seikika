//! Bitbucket Data Center, formerly Bitbucket Server.
//!
//! Repositories are listed a thousand at a time, and one more request for each names its newest
//! commit. An HTTP access token needs to read the projects, and nothing else.

use super::cache::Kept;
use super::http::{Auth, Http, Refusal};
use super::{Kind, Listing, Repo, encode, encode_path};
use serde_json::Value;

/// Most pages of a list, of a thousand entries each.
const MAX_PAGES: usize = 100;

/// A Bitbucket Data Center server.
pub struct DataCenter {
    api: String,
    url: String,
    projects: Option<Vec<String>>,
}

/// The host these settings name, and how its requests are signed.
pub fn connect(
    url: String,
    projects: Option<Vec<String>>,
    user: Option<String>,
    token: Option<String>,
) -> Result<(Kind, Http), String> {
    let auth = match (user, token) {
        (Some(user), Some(token)) => Auth::Basic(user, token),
        (None, Some(token)) => Auth::Bearer(token),
        (Some(_), None) => return Err("`username` needs a `token`".into()),
        (None, None) => Auth::None,
    };
    let host = DataCenter {
        api: format!("{url}/rest/api/1.0"),
        url,
        projects,
    };
    Ok((Kind::DataCenter(host), Http::new(auth)?))
}

/// The Java class a refusal names.
fn exception(refusal: &Refusal) -> &str {
    let name = refusal.body["errors"][0]["exceptionName"].as_str();
    name.and_then(|n| n.rsplit('.').next()).unwrap_or_default()
}

fn is_missing(refusal: &Refusal) -> bool {
    refusal.status == 404 && exception(refusal) == "NoSuchPathException"
}

/// Whether a repository has no commits on its default branch.
fn is_empty(refusal: &Refusal) -> bool {
    refusal.status == 404
        && matches!(
            exception(refusal),
            "NoDefaultBranchException" | "EmptyRepositoryException"
        )
}

impl DataCenter {
    /// Every entry of a paged list, and whether it was cut short.
    async fn list(&self, http: &Http, url: &str) -> Result<(Vec<Value>, bool), Refusal> {
        let mut found = Vec::new();
        let mut start = 0;
        for _ in 0..MAX_PAGES {
            let mark = if url.contains('?') { '&' } else { '?' };
            let page = format!("{url}{mark}limit=1000&start={start}");
            let mut answer = http.json(&page).await?;
            let Value::Array(values) = answer["values"].take() else {
                return Err(Refusal::from(
                    "Bitbucket did not answer with a list".to_owned(),
                ));
            };
            found.extend(values);
            if answer["isLastPage"] == true {
                return Ok((found, false));
            }
            let next = answer["nextPageStart"].as_u64().filter(|n| *n > start);
            start = next.ok_or_else(|| "Bitbucket's list has no next page".to_owned())?;
        }
        Ok((found, true))
    }

    /// Its repositories, without archived ones.
    pub async fn repos(&self, http: &Http) -> Result<Vec<Repo>, String> {
        let areas: Vec<(&str, String)> = match &self.projects {
            None => vec![("the repositories", format!("{}/repos", self.api))],
            Some(keys) => keys
                .iter()
                .map(|key| {
                    let url = format!("{}/projects/{}/repos", self.api, encode(key));
                    (key.as_str(), url)
                })
                .collect(),
        };
        let mut found = Vec::new();
        for (what, url) in areas {
            let list = self.list(http, &url).await;
            let (list, cut) = list.map_err(|e| format!("{what}: {}", e.message))?;
            if cut {
                return Err(format!("{what}: too many; name some in `projects`"));
            }
            for item in &list {
                let project = &item["project"];
                // Somebody's own repositories count only when their project is named.
                let own = self.projects.is_none() && project["type"] == "PERSONAL";
                if item["archived"] == true || own {
                    continue;
                }
                let (Some(key), Some(slug)) = (project["key"].as_str(), item["slug"].as_str())
                else {
                    return Err("a repository has no project or slug".into());
                };
                let key_and_slug = format!("projects/{}/repos/{}", encode(key), encode(slug));
                found.push(Repo {
                    name: format!("{key}/{slug}"),
                    web: format!("{}/{key_and_slug}", self.url),
                    key: key_and_slug,
                    // Its name is not needed: requests without one mean the default branch.
                    branch: Some(String::new()),
                    head: None,
                    fork: !item["origin"].is_null(),
                });
            }
        }
        Ok(found)
    }

    /// The newest commit of a repository's default branch.
    pub async fn head(&self, http: &Http, repo: &Repo) -> Result<Option<String>, String> {
        let url = format!("{}/{}/commits?limit=1", self.api, repo.key);
        let answer = match http.json(&url).await {
            Err(e) if is_empty(&e) => return Ok(None),
            answer => answer.map_err(|e| format!("{}: {}", repo.name, e.message))?,
        };
        let commits = answer["values"].as_array();
        let commits = commits.ok_or_else(|| format!("{}: no list of commits", repo.name))?;
        match commits.first() {
            None => Ok(None),
            Some(commit) => {
                let id = commit["id"].as_str().map(str::to_owned);
                id.map(Some)
                    .ok_or_else(|| format!("{}: a commit has no id", repo.name))
            }
        }
    }

    /// The files under `dir` at a commit.
    pub async fn under(
        &self,
        http: &Http,
        repo: &Repo,
        head: &str,
        dir: &str,
    ) -> Result<Listing, String> {
        let at = encode_path(dir);
        let url = format!("{}/{}/files/{at}?at={head}", self.api, repo.key);
        let (paths, partial) = match self.list(http, url.trim_end_matches('/')).await {
            Err(e) if is_missing(&e) => return Ok(Listing::default()),
            answer => answer?,
        };
        let paths = paths.iter().filter_map(Value::as_str);
        // Paths come relative to the folder.
        let files = paths.map(|path| match dir {
            "" => (path.to_owned(), None),
            dir => (format!("{dir}/{path}"), None),
        });
        Ok(Listing {
            files: files.collect(),
            partial,
        })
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
        let at = encode_path(path);
        let url = format!("{}/{}/raw/{at}?at={head}", self.api, repo.key);
        match http.file(&url, limit, |_| false).await {
            Err(e) if is_missing(&e) => Ok(Kept::Missing),
            answer => Ok(answer?),
        }
    }
}
