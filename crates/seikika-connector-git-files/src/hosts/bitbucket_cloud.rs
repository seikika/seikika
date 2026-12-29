//! Bitbucket Cloud.
//!
//! One request lists a hundred repositories with the newest commit of each. That matters here: an
//! access token has 1,000 requests an hour. After a push, one request names the changed files, and
//! only those are read again.

use super::cache::Kept;
use super::http::{Auth, Http, Refusal};
use super::{Kind, Listing, Repo, encode, encode_path};
use serde_json::Value;
use std::collections::BTreeMap;

const API: &str = "https://api.bitbucket.org/2.0";
/// Folders deeper than this are not listed.
const DEPTH: usize = 50;
/// Most pages of a folder's files, of a hundred each.
const MAX_PAGES: usize = 500;
/// Most pages of changed files, of five hundred each. More is as good as everything.
const MAX_CHANGES: usize = 4;

/// A Bitbucket Cloud workspace.
pub struct Cloud {
    pub(super) api: String,
    workspace: String,
    projects: Option<Vec<String>>,
}

/// The host these settings name, and how its requests are signed.
pub fn connect(
    workspace: &str,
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
    if let Some(key) = projects.iter().flatten().find(|k| k.contains(['"', '\\'])) {
        return Err(format!("`projects`: {key} is not a project key"));
    }
    let host = Cloud {
        api: API.into(),
        workspace: workspace.to_owned(),
        projects,
    };
    Ok((Kind::Cloud(host), Http::new(auth)?))
}

fn is_missing(refusal: &Refusal) -> bool {
    let said = refusal.body["error"]["message"].as_str();
    refusal.status == 404 && said.is_some_and(|m| m.starts_with("No such file or directory"))
}

impl Cloud {
    /// The page after `answer`, which must be on the same server: the token goes with it.
    fn next(&self, answer: &Value) -> Result<Option<String>, String> {
        let Some(next) = answer["next"].as_str() else {
            return Ok(None);
        };
        if !next.starts_with(&format!("{}/", self.api)) {
            return Err("Bitbucket's next page is on another server".into());
        }
        Ok(Some(next.to_owned()))
    }

    /// Its repositories, without archived ones.
    pub async fn repos(&self, http: &Http) -> Result<Vec<Repo>, String> {
        let list = format!(
            "{}/repositories/{}?pagelen=100&sort=slug&fields=next,values.slug,values.uuid,\
             values.parent.uuid,values.links.html.href,values.mainbranch.name,\
             values.mainbranch.target.hash",
            self.api,
            encode(&self.workspace)
        );
        let searches: Vec<String> = match &self.projects {
            None => vec![list],
            Some(keys) => keys
                .iter()
                .map(|key| format!("{list}&q={}", encode(&format!("project.key=\"{key}\""))))
                .collect(),
        };
        let mut found = Vec::new();
        for search in searches {
            let mut page = Some(search);
            while let Some(url) = page {
                let answer = http.json(&url).await;
                let what = format!("the repositories of {}", self.workspace);
                let answer = answer.map_err(|e| format!("{what}: {}", e.message))?;
                let list = answer["values"].as_array();
                for item in list.ok_or("Bitbucket did not list repositories")? {
                    found.push(repository(item)?);
                }
                page = self.next(&answer)?;
            }
        }
        Ok(found)
    }

    fn repository(&self, repo: &Repo) -> String {
        format!(
            "{}/repositories/{}/{}",
            self.api,
            encode(&self.workspace),
            encode(&repo.key)
        )
    }

    /// The files that differ between two commits, and whether each kept its path. `None` when
    /// Bitbucket cannot say, as after a rewritten history.
    pub async fn changed(
        &self,
        http: &Http,
        repo: &Repo,
        before: &str,
        after: &str,
    ) -> Result<Option<BTreeMap<String, bool>>, String> {
        let mut changed = BTreeMap::new();
        let mut page = Some(format!(
            "{}/diffstat/{after}..{before}?topic=false&pagelen=500&fields=next,values.status,\
             values.old.path,values.new.path",
            self.repository(repo)
        ));
        for _ in 0..MAX_CHANGES {
            let Some(url) = page else {
                return Ok(Some(changed));
            };
            let answer = match http.json(&url).await {
                Err(e) if e.status == 404 => return Ok(None),
                answer => answer.map_err(|e| format!("{}: {}", repo.name, e.message))?,
            };
            for file in answer["values"].as_array().into_iter().flatten() {
                let content_only = file["status"] == "modified";
                for side in ["old", "new"] {
                    if let Some(path) = file[side]["path"].as_str() {
                        changed.insert(path.to_owned(), content_only);
                    }
                }
            }
            page = self.next(&answer)?;
        }
        Ok(None)
    }

    /// The files under `dir` at a commit.
    pub async fn under(
        &self,
        http: &Http,
        repo: &Repo,
        head: &str,
        dir: &str,
    ) -> Result<Listing, String> {
        let mut listing = Listing::default();
        let at = if dir.is_empty() {
            String::new()
        } else {
            format!("{}/", encode_path(dir))
        };
        let mut page = Some(format!(
            "{}/src/{head}/{at}?max_depth={DEPTH}&pagelen=100&fields=next,values.path,values.type,\
             values.attributes",
            self.repository(repo)
        ));
        for _ in 0..MAX_PAGES {
            let Some(url) = page else {
                return Ok(listing);
            };
            let answer = match http.json(&url).await {
                Err(e) if is_missing(&e) => return Ok(listing),
                answer => answer?,
            };
            for item in answer["values"].as_array().ok_or("no list of files")? {
                let mut attributes = item["attributes"].as_array().into_iter().flatten();
                // A symbolic link's content is a path, not a document.
                if item["type"] == "commit_file"
                    && !attributes.any(|a| a == "link")
                    && let Some(path) = item["path"].as_str()
                {
                    listing.files.insert(path.to_owned(), None);
                }
            }
            page = self.next(&answer)?;
        }
        listing.partial = true;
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
        let url = format!("{}/src/{head}/{}", self.repository(repo), encode_path(path));
        // A folder is answered with the list of its files. A file is never sent as JSON, not even
        // one that holds JSON.
        let folder = |headers: &reqwest::header::HeaderMap| {
            let kind = headers.get("content-type").and_then(|v| v.to_str().ok());
            kind.is_some_and(|kind| kind.starts_with("application/json"))
        };
        match http.file(&url, limit, folder).await {
            Err(e) if is_missing(&e) => Ok(Kept::Missing),
            answer => Ok(answer?),
        }
    }
}

fn repository(item: &Value) -> Result<Repo, String> {
    let slug = item["slug"].as_str().ok_or("a repository has no slug")?;
    let branch = item["mainbranch"]["name"].as_str();
    let head = item["mainbranch"]["target"]["hash"].as_str();
    if branch.is_some() && head.is_none() {
        return Err(format!("{slug}: Bitbucket did not name its newest commit"));
    }
    let web = item["links"]["html"]["href"].as_str().unwrap_or_default();
    Ok(Repo {
        name: slug.to_owned(),
        key: slug.to_owned(),
        branch: branch.map(Into::into),
        head: head.map(Into::into),
        web: web.to_owned(),
        fork: !item["parent"].is_null(),
    })
}
