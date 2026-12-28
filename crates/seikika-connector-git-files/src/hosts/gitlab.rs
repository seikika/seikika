//! GitLab.com and self-managed GitLab.
//!
//! One GraphQL query lists a hundred projects with the newest commit of each, so an unchanged
//! group costs a request per hundred projects. Files come from the REST API at that commit. A
//! token with `read_api` covers both.

use super::cache::Kept;
use super::http::{Auth, Http, Refusal};
use super::{Kind, Listing, Repo, encode};
use serde_json::{Value, json};

const PROJECTS: &str = "pageInfo{hasNextPage endCursor} nodes{id fullPath webUrl archived isForked \
     markedForDeletionOn group{id} repository{rootRef empty tree{lastCommit{sha}}}}";
/// Most pages of a folder's files, of a hundred each.
const MAX_PAGES: usize = 1000;

/// A GitLab server and the groups to read.
pub struct GitLab {
    url: String,
    from: From,
}

enum From {
    /// One group, below which projects are named.
    Group(String),
    /// Several groups. Projects have their full path.
    Groups(Vec<String>),
    /// Every group the token can see.
    All,
}

/// The host these settings name, and how its requests are signed.
pub fn connect(
    org: &str,
    url: Option<String>,
    groups: Option<Vec<String>>,
    token: Option<String>,
) -> Result<(Kind, Http), String> {
    let trim = |path: &str| path.trim_matches('/').to_owned();
    let from = match groups {
        None => From::Group(trim(org)),
        Some(groups) if groups == ["*"] => {
            if url.is_none() {
                return Err("`groups: [\"*\"]` needs the `url` of a server of your own".into());
            }
            From::All
        }
        Some(groups) if groups.iter().any(|g| g.contains('*')) => {
            return Err(
                "`groups` holds full paths, or only \"*\" for every group; choose projects with \
                 `repos`"
                    .into(),
            );
        }
        Some(groups) => From::Groups(groups.iter().map(|g| trim(g)).collect()),
    };
    let host = GitLab {
        url: url.unwrap_or_else(|| "https://gitlab.com".into()),
        from,
    };
    let http = Http::new(token.map_or(Auth::None, Auth::Bearer))?;
    Ok((Kind::GitLab(host), http))
}

/// Whether a 404 is about the file or folder, and not about the project.
///
/// For a folder, GitLab does not say whether the commit or the path is unknown. The commit was a
/// branch's newest a moment ago, and git keeps one for two weeks after nothing points to it.
fn is_missing(refusal: &Refusal) -> bool {
    let said = refusal.body["message"].as_str().unwrap_or_default();
    refusal.status == 404
        && matches!(
            said,
            "404 File Not Found" | "404 Tree Not Found" | "404 invalid revision or path Not Found"
        )
}

impl GitLab {
    /// Its repositories, without archived ones.
    pub async fn repos(&self, http: &Http) -> Result<Vec<Repo>, String> {
        let mut found = Vec::new();
        match &self.from {
            From::Group(group) => self.projects(http, Some(group), true, &mut found).await?,
            From::Groups(groups) => {
                for group in groups {
                    self.projects(http, Some(group), false, &mut found).await?;
                }
            }
            From::All => self.projects(http, None, false, &mut found).await?,
        }
        Ok(found)
    }

    /// Add the projects of `group` and its subgroups, or of every group.
    async fn projects(
        &self,
        http: &Http,
        group: Option<&str>,
        relative: bool,
        found: &mut Vec<Repo>,
    ) -> Result<(), String> {
        let query = match group {
            Some(_) => format!(
                "query($group:ID!,$after:String){{group(fullPath:$group){{fullPath \
                 projects(includeSubgroups:true,first:100,after:$after){{{PROJECTS}}}}}}}"
            ),
            None => {
                format!("query($after:String){{projects(first:100,after:$after){{{PROJECTS}}}}}")
            }
        };
        let what = group.map_or("the projects".to_owned(), |g| format!("group {g}"));
        let mut after = Value::Null;
        loop {
            let mut variables = json!({"after": after});
            if let Some(group) = group {
                variables["group"] = group.into();
            }
            let body = json!({"query": query, "variables": variables});
            let answer = http.post(&format!("{}/api/graphql", self.url), &body).await;
            let answer = answer.map_err(|e| format!("{what}: {}", e.message))?;
            // GraphQL answers in part, with the reason beside it. A project without its commit
            // would look empty.
            if let Some(error) = answer["errors"].get(0) {
                let why = error["message"]
                    .as_str()
                    .unwrap_or("an error without a reason");
                return Err(format!("{what}: GitLab answered: {why}"));
            }
            let (prefix, projects) = match group {
                Some(group) => {
                    let data = &answer["data"]["group"];
                    let full = data["fullPath"].as_str().ok_or_else(|| {
                        format!("no GitLab group {group}, or the token cannot see it")
                    })?;
                    let prefix = if relative { full } else { "" };
                    (prefix, &data["projects"])
                }
                None => ("", &answer["data"]["projects"]),
            };
            let nodes = projects["nodes"].as_array();
            let nodes = nodes.ok_or_else(|| format!("{what}: GitLab did not list projects"))?;
            for node in nodes {
                if let Some(repo) = self.project(http, node, prefix).await? {
                    found.push(repo);
                }
            }
            if projects["pageInfo"]["hasNextPage"] != true {
                return Ok(());
            }
            after = projects["pageInfo"]["endCursor"].clone();
            if !after.is_string() {
                return Err(format!(
                    "{what}: GitLab's list of projects has no next page"
                ));
            }
        }
    }

    /// One listed project, unless it is archived, about to be deleted, somebody's own, or keeps no
    /// repository.
    async fn project(
        &self,
        http: &Http,
        node: &Value,
        prefix: &str,
    ) -> Result<Option<Repo>, String> {
        let full = node["fullPath"].as_str().ok_or("a project has no path")?;
        if node["archived"] == true
            || !node["markedForDeletionOn"].is_null()
            || node["group"].is_null()
        {
            return Ok(None);
        }
        let id = node["id"].as_str().and_then(|id| id.rsplit('/').next());
        let id = id.ok_or("a project has no id")?;
        let repository = &node["repository"];
        if repository.is_null() {
            let project = http
                .json(&format!("{}/api/v4/projects/{id}", self.url))
                .await;
            let project = project.map_err(|e| format!("{full}: {}", e.message))?;
            if project["repository_access_level"] == "disabled" {
                return Ok(None);
            }
            return Err(format!(
                "{full}: the token may not read its files. Give the token the Reporter role, or \
                 name the project in `skipRepos`"
            ));
        }
        let empty = repository["empty"] == true;
        let head = repository["tree"]["lastCommit"]["sha"].as_str();
        if !empty && head.is_none() {
            return Err(format!("{full}: GitLab did not name its newest commit"));
        }
        let name = full.strip_prefix(prefix).unwrap_or(full);
        Ok(Some(Repo {
            name: name.trim_start_matches('/').to_owned(),
            key: id.to_owned(),
            branch: repository["rootRef"]
                .as_str()
                .filter(|_| !empty)
                .map(Into::into),
            head: head.map(Into::into),
            web: node["webUrl"].as_str().unwrap_or_default().to_owned(),
            fork: node["isForked"] == true,
        }))
    }

    fn repository(&self, repo: &Repo) -> String {
        format!("{}/api/v4/projects/{}/repository", self.url, repo.key)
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
        let mut page = Some(format!(
            "{}/tree?ref={head}&path={}&recursive=true&per_page=100&pagination=keyset",
            self.repository(repo),
            encode(dir)
        ));
        for _ in 0..MAX_PAGES {
            let Some(url) = page else {
                return Ok(listing);
            };
            let (entries, next) = match http.page(&url).await {
                Err(e) if is_missing(&e) => return Ok(listing),
                answer => answer?,
            };
            for entry in entries.as_array().ok_or("GitLab did not list files")? {
                // A symbolic link is also a blob; its content is a path, not a document.
                if entry["type"] == "blob"
                    && entry["mode"] != "120000"
                    && let Some(path) = entry["path"].as_str()
                {
                    let id = entry["id"].as_str().map(str::to_owned);
                    listing.files.insert(path.to_owned(), id);
                }
            }
            page = next;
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
        let url = format!(
            "{}/files/{}/raw?ref={head}",
            self.repository(repo),
            encode(path)
        );
        match http.file(&url, limit, |_| false).await {
            Err(e) if is_missing(&e) => Ok(Kept::Missing),
            answer => Ok(answer?),
        }
    }
}
