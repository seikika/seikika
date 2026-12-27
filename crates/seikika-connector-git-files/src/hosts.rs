//! `host`: catalog files and documents from GitLab, Azure DevOps and Bitbucket, over their APIs.
//!
//! What a host has to answer is small ([`Kind`]): its repositories, the newest commit of each
//! default branch, the files under a folder and one file, both at that commit. The rest is shared:
//!
//! - **One look, one commit.** Everything a command reads of a repository comes from the same
//!   commit, so a push in the middle cannot mix two versions.
//! - **Only what changed is read again.** Answers are kept by commit or by the file's own id
//!   ([`Cache`]), so a repository without a new commit costs no file request.
//! - **Missing is not unreadable.** A file is missing only when the host says that this file does
//!   not exist. Any other 404 fails the read, because a portal removes what a complete read
//!   leaves out.
//! - **A host that asks to wait is waited for** ([`Http`]), briefly here and otherwise by the portal.

mod azure;
mod bitbucket_cloud;
mod bitbucket_data_center;
mod cache;
mod gitlab;
mod http;
#[cfg(test)]
pub(crate) mod tests;

use crate::backstage::glob;
use crate::documents::ReadError;
use cache::{Cache, Kept};
use futures_util::{StreamExt as _, TryStreamExt as _};
use globset::GlobMatcher;
use http::Http;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long one listing of the repositories may serve reads that nobody waits for. A portal asks
/// for each kind in its own command.
const SHARE: Duration = Duration::from_secs(60);
/// Requests under way at once.
const PARALLEL: usize = 8;

/// One repository.
#[derive(Debug, Clone, Default)]
pub struct Repo {
    /// Its name below `org`, such as `payments/api`.
    pub name: String,
    /// How the host's API addresses it.
    key: String,
    /// Its default branch. `None` when it has no commits.
    branch: Option<String>,
    /// The branch's newest commit, when the listing says it.
    head: Option<String>,
    /// Its page in a browser.
    web: String,
    fork: bool,
}

/// The files under a folder.
#[derive(Debug, Default)]
pub struct Listing {
    /// Each file's path, and its content id where the host gives one.
    files: BTreeMap<String, Option<String>>,
    /// Whether there are more than the host or this reader lists.
    pub partial: bool,
}

enum Kind {
    GitLab(gitlab::GitLab),
    Azure(azure::Azure),
    Cloud(bitbucket_cloud::Cloud),
    DataCenter(bitbucket_data_center::DataCenter),
}

/// The repositories and their commits, as one command or a few that follow each other see them.
#[derive(Default)]
struct Look {
    at: Option<Instant>,
    repos: Option<Arc<BTreeMap<String, Repo>>>,
    /// The newest commit by [`Repo::key`]; `None` for a repository without commits.
    heads: BTreeMap<String, Option<String>>,
    /// The record kinds this look has answered.
    answered: Vec<String>,
}

/// A code host.
pub struct Remote {
    kind: Kind,
    http: Http,
    keep: Vec<GlobMatcher>,
    skip: Vec<GlobMatcher>,
    skip_forks: bool,
    /// The settings that decide which repositories are read, without credentials.
    scope: Value,
    look: Mutex<Look>,
    cache: Mutex<Cache>,
}

/// The settings that only make sense with a `host` other than GitHub.
const ONLY_HOSTS: [&str; 8] = [
    "url",
    "groups",
    "projects",
    "skipForks",
    "username",
    "tenantId",
    "clientId",
    "clientSecret",
];

/// The settings that decide which repositories are read.
const SCOPE: [&str; 7] = [
    "host",
    "url",
    "groups",
    "projects",
    "repos",
    "skipRepos",
    "skipForks",
];

fn text(cfg: &Value, key: &str) -> Result<Option<String>, String> {
    match cfg.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("`{key}` must be text")),
    }
}

fn names(cfg: &Value, key: &str) -> Result<Option<Vec<String>>, String> {
    let list = match cfg.get(key) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Array(list)) if !list.is_empty() => list,
        Some(_) => return Err(format!("`{key}` must be a list of names")),
    };
    let one = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(str::to_owned);
    let names: Option<Vec<String>> = list.iter().map(one).collect();
    names
        .map(Some)
        .ok_or(format!("`{key}` must be a list of names"))
}

/// The matchers of `repos` or `skipRepos`.
fn matchers(cfg: &Value, key: &str) -> Result<Vec<GlobMatcher>, String> {
    let patterns = names(cfg, key)?.unwrap_or_default();
    let matchers = patterns.iter().map(|p| glob(p));
    matchers
        .collect::<Result<_, _>>()
        .map_err(|e| format!("`{key}`: {e}"))
}

/// A server's address without its last slash, refusing one that holds credentials.
fn server(url: &str) -> Result<String, String> {
    let parsed = reqwest::Url::parse(url).map_err(|_| "`url` is not a valid URL")?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err("`url` must be an http or https URL".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("put credentials in `token`, not in `url`".into());
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("`url` must be the address of the server alone".into());
    }
    Ok(url.trim_end_matches('/').to_owned())
}

/// A name or path as one URL segment, and in ids: `payments/api` is `payments%2Fapi`.
pub fn encode(name: &str) -> String {
    name.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// A path whose slashes stay.
fn encode_path(path: &str) -> String {
    path.split('/').map(encode).collect::<Vec<_>>().join("/")
}

/// The kind of host that `cfg` names, and how its requests are signed.
fn connect(cfg: &Value, host: &str, org: &str) -> Result<(Kind, Http), String> {
    // Only the token meant for this host: another host's must never be sent to it.
    let token = |variable: &str| -> Result<Option<String>, String> {
        let given = text(cfg, "token")?;
        Ok(given.or_else(|| {
            std::env::var(variable)
                .ok()
                .filter(|t| !t.trim().is_empty())
        }))
    };
    let url = text(cfg, "url")?.map(|u| server(&u)).transpose()?;
    let refuse = |keys: &[&str]| match keys.iter().find(|k| !cfg[**k].is_null()) {
        Some(key) => Err(format!("`host: {host}` has no setting `{key}`")),
        None => Ok(()),
    };
    let entra = ["tenantId", "clientId", "clientSecret"];
    match host {
        "gitlab" => {
            refuse(&["projects", "username"])?;
            refuse(&entra)?;
            gitlab::connect(org, url, names(cfg, "groups")?, token("GITLAB_TOKEN")?)
        }
        "azure-devops" => {
            refuse(&["groups", "username"])?;
            let app = azure::App::parse(cfg)?;
            let projects = names(cfg, "projects")?;
            azure::connect(org, url, projects, token("AZURE_DEVOPS_TOKEN")?, app)
        }
        "bitbucket-cloud" => {
            refuse(&["groups", "url"])?;
            refuse(&entra)?;
            let user = text(cfg, "username")?;
            let projects = names(cfg, "projects")?;
            bitbucket_cloud::connect(org, projects, user, token("BITBUCKET_TOKEN")?)
        }
        "bitbucket-data-center" => {
            refuse(&["groups"])?;
            refuse(&entra)?;
            let url = url.ok_or("`host: bitbucket-data-center` needs the server's `url`")?;
            let user = text(cfg, "username")?;
            let projects = names(cfg, "projects")?;
            bitbucket_data_center::connect(url, projects, user, token("BITBUCKET_TOKEN")?)
        }
        other => Err(format!(
            "`host` {other} is not one of github, gitlab, azure-devops, bitbucket-cloud \
                 and bitbucket-data-center"
        )),
    }
}

impl Remote {
    /// The host that `cfg` names; `None` for GitHub and local checkouts, which `main` reads.
    pub fn from_config(cfg: &Value, org: &str) -> Result<Option<Self>, String> {
        let host = text(cfg, "host")?.unwrap_or_else(|| "github".into());
        if host == "github" {
            if let Some(key) = ONLY_HOSTS.iter().find(|k| !cfg[**k].is_null()) {
                return Err(format!(
                    "`{key}` needs a `host`: gitlab, azure-devops, bitbucket-cloud or \
                     bitbucket-data-center"
                ));
            }
            return Ok(None);
        }
        for key in ["root", "apiUrl"] {
            if !cfg[key].is_null() {
                return Err(format!(
                    "use `{key}` or `host: {host}`, not both; `url` names a server of your own"
                ));
            }
        }
        let (kind, http) = connect(cfg, &host, org)?;
        let skip_forks = match cfg.get("skipForks") {
            None | Some(Value::Null) => false,
            Some(value) => value.as_bool().ok_or("`skipForks` must be true or false")?,
        };
        Ok(Some(Remote {
            kind,
            http,
            keep: matchers(cfg, "repos")?,
            skip: matchers(cfg, "skipRepos")?,
            skip_forks,
            scope: SCOPE.iter().map(|key| cfg[*key].clone()).collect(),
            look: Mutex::default(),
            cache: Mutex::default(),
        }))
    }

    /// The settings that decide which repositories are read. What was read under others may not be
    /// in this host at all.
    pub fn scope(&self) -> &Value {
        &self.scope
    }

    /// Start a command that reads `kinds`. A read that nobody waits for may use the repositories
    /// and commits another kind's read just listed; every other one asks the host again.
    pub fn begin(&self, kinds: &[String], priority: &str) {
        let mut look = self.look.lock().expect("no holder panics");
        let recent = look.at.is_some_and(|at| at.elapsed() < SHARE);
        let shared = recent
            && matches!(priority, "background" | "freshness")
            && !kinds.iter().any(|k| look.answered.contains(k));
        if !shared {
            *look = Look::default();
        }
        look.answered.extend(kinds.iter().cloned());
    }

    /// Seconds the host asked to be left alone, when a read failed for that reason.
    pub fn asked_to_wait(&self) -> Option<u64> {
        self.http.asked_to_wait()
    }

    /// The repositories to read, by name.
    pub async fn repos(&self) -> Result<Arc<BTreeMap<String, Repo>>, String> {
        if let Some(repos) = &self.look.lock().expect("no holder panics").repos {
            return Ok(repos.clone());
        }
        let found = match &self.kind {
            Kind::GitLab(host) => host.repos(&self.http).await?,
            Kind::Azure(host) => host.repos(&self.http).await?,
            Kind::Cloud(host) => host.repos(&self.http).await?,
            Kind::DataCenter(host) => host.repos(&self.http).await?,
        };
        if found.is_empty() {
            // Read as an empty catalog, this would remove every entity.
            return Err(
                "the host lists no repository that the token may read; check `org`, `groups` or \
                 `projects`, and what the token has access to"
                    .into(),
            );
        }
        let any = |list: &[GlobMatcher], name: &str| list.iter().any(|g| g.is_match(name));
        let wanted = found.into_iter().filter(|r| {
            (self.keep.is_empty() || any(&self.keep, &r.name))
                && !any(&self.skip, &r.name)
                && !(self.skip_forks && r.fork)
        });
        let repos: BTreeMap<String, Repo> = wanted.map(|r| (r.name.clone(), r)).collect();
        if repos.is_empty() {
            return Err(
                "`repos`, `skipRepos` and `skipForks` leave none of the repositories that the \
                 host lists"
                    .into(),
            );
        }
        let repos = Arc::new(repos);
        let mut look = self.look.lock().expect("no holder panics");
        look.at = Some(Instant::now());
        look.repos = Some(repos.clone());
        Ok(repos)
    }

    async fn repo(&self, name: &str) -> Result<Repo, String> {
        let repos = self.repos().await?;
        let repo = repos.get(name).cloned();
        repo.ok_or_else(|| format!("{name} is not among the repositories read"))
    }

    /// The name of the repository that an id's segment stands for, if it is one that is read.
    pub async fn named(&self, segment: &str) -> Result<Option<String>, String> {
        let repos = self.repos().await?;
        Ok(repos.keys().find(|name| encode(name) == segment).cloned())
    }

    /// The commit to read `repo` at; `None` when it has none.
    async fn head(&self, repo: &Repo) -> Result<Option<String>, String> {
        let Some(branch) = &repo.branch else {
            return Ok(None);
        };
        let known = {
            let look = self.look.lock().expect("no holder panics");
            look.heads.get(&repo.key).cloned()
        };
        if let Some(head) = known {
            return Ok(head);
        }
        let head = match (&self.kind, &repo.head) {
            (_, Some(head)) => Some(head.clone()),
            (Kind::Azure(host), None) => host.head(&self.http, repo, branch).await?,
            (Kind::DataCenter(host), None) => host.head(&self.http, repo).await?,
            (Kind::GitLab(_) | Kind::Cloud(_), None) => None,
        };
        if let Some(head) = &head {
            self.carry(repo, head).await?;
        }
        let mut look = self.look.lock().expect("no holder panics");
        look.heads.insert(repo.key.clone(), head.clone());
        Ok(head)
    }

    /// Keep what a new commit did not change, on the host whose hourly limit makes it matter.
    async fn carry(&self, repo: &Repo, head: &str) -> Result<(), String> {
        let Kind::Cloud(host) = &self.kind else {
            return Ok(());
        };
        let before = {
            let cache = self.cache.lock().expect("no holder panics");
            cache.worth_carrying(&repo.key, head)
        };
        let Some(before) = before else {
            return Ok(());
        };
        let changed = host.changed(&self.http, repo, &before, head).await?;
        let mut cache = self.cache.lock().expect("no holder panics");
        cache.carry(&repo.key, &before, head, changed.as_ref());
        Ok(())
    }

    /// The files under `dir`, which is empty for the whole repository.
    pub async fn under(&self, name: &str, dir: &str) -> Result<Arc<Listing>, String> {
        let repo = self.repo(name).await?;
        let Some(head) = self.head(&repo).await? else {
            return Ok(Arc::default());
        };
        let known = {
            let mut cache = self.cache.lock().expect("no holder panics");
            cache.listing(&repo.key, &head, dir)
        };
        if let Some(listing) = known {
            return Ok(listing);
        }
        let listing = match &self.kind {
            Kind::GitLab(host) => host.under(&self.http, &repo, &head, dir).await,
            Kind::Azure(host) => host.under(&self.http, &repo, &head, dir).await,
            Kind::Cloud(host) => host.under(&self.http, &repo, &head, dir).await,
            Kind::DataCenter(host) => host.under(&self.http, &repo, &head, dir).await,
        };
        let listing = Arc::new(listing.map_err(|e| format!("{name}: {e}"))?);
        let mut cache = self.cache.lock().expect("no holder panics");
        cache.keep_listing(&repo.key, &head, dir, listing.clone());
        Ok(listing)
    }

    /// A file's bytes; `None` when the repository does not have it.
    pub async fn file(
        &self,
        name: &str,
        path: &str,
        limit: u64,
    ) -> Result<Option<Arc<[u8]>>, ReadError> {
        let repo = self.repo(name).await.map_err(ReadError::Source)?;
        let head = self.head(&repo).await.map_err(ReadError::Source)?;
        let Some(head) = head else {
            return Ok(None);
        };
        let known = {
            let mut cache = self.cache.lock().expect("no holder panics");
            cache.file(&repo.key, &head, path)
        };
        let kept = match known {
            Some(kept) if kept.answers(limit) => kept,
            _ => {
                let read = match &self.kind {
                    Kind::GitLab(host) => host.file(&self.http, &repo, &head, path, limit).await,
                    Kind::Azure(host) => host.file(&self.http, &repo, &head, path, limit).await,
                    Kind::Cloud(host) => host.file(&self.http, &repo, &head, path, limit).await,
                    Kind::DataCenter(host) => {
                        host.file(&self.http, &repo, &head, path, limit).await
                    }
                };
                let kept = read.map_err(|e| ReadError::Source(format!("{name}/{path}: {e}")))?;
                let mut cache = self.cache.lock().expect("no holder panics");
                cache.keep_file(&repo.key, &head, path, kept.clone());
                kept
            }
        };
        match kept {
            Kept::Missing => Ok(None),
            Kept::Bytes(bytes) if bytes.len() as u64 <= limit => Ok(Some(bytes)),
            Kept::Bytes(_) | Kept::Over(_) => Err(ReadError::File(format!(
                "{path} has more than {limit} bytes"
            ))),
        }
    }

    /// Read these files and folders of each repository, several at once. What comes after finds
    /// the answers kept.
    pub async fn warm(&self, wanted: Vec<Want>) -> Result<(), String> {
        let reads = wanted.into_iter().map(|want| async move {
            match want {
                Want::File(repo, path, limit) => match self.file(&repo, &path, limit).await {
                    Err(ReadError::Source(e)) => Err(e),
                    // Said where the file is used.
                    Ok(_) | Err(ReadError::File(_) | ReadError::Unread(_)) => Ok(()),
                },
                Want::Folder(repo, dir) => self.under(&repo, &dir).await.map(|_| ()),
            }
        });
        let reads = futures_util::stream::iter(reads).buffer_unordered(PARALLEL);
        reads.try_collect().await
    }

    /// Where a reader can open a file.
    pub fn web_url(&self, name: &str, path: &str) -> Option<String> {
        let look = self.look.lock().expect("no holder panics");
        let repo = look.repos.as_ref()?.get(name)?;
        let mut url = reqwest::Url::parse(&repo.web)
            .ok()
            .filter(|u| matches!(u.scheme(), "http" | "https"))?;
        let parts: &[&str] = match &self.kind {
            Kind::GitLab(_) => &["-", "blob", "HEAD"],
            Kind::Cloud(_) => &["src", "HEAD"],
            Kind::DataCenter(_) => &["browse"],
            Kind::Azure(_) => {
                url.query_pairs_mut()
                    .clear()
                    .append_pair("path", &format!("/{path}"));
                return Some(url.into());
            }
        };
        let mut segments = url.path_segments_mut().ok()?;
        segments
            .pop_if_empty()
            .extend(parts)
            .extend(path.split('/'));
        drop(segments);
        Some(url.into())
    }

    /// The folder of the repository `name` that a web address names, whichever branch it says.
    pub fn folder(&self, name: &str, address: &str) -> Option<String> {
        let look = self.look.lock().expect("no holder panics");
        let repo = look.repos.as_ref()?.get(name)?;
        let (url, web) = (
            reqwest::Url::parse(address).ok()?,
            reqwest::Url::parse(&repo.web).ok()?,
        );
        if url.origin() != web.origin() {
            return None;
        }
        let parts = |url: &reqwest::Url| -> Option<Vec<String>> {
            let parts = url.path_segments()?.filter(|p| !p.is_empty());
            Some(parts.map(decode).collect())
        };
        let (at, home) = (parts(&url)?, parts(&web)?);
        let same =
            at.len() >= home.len() && at.iter().zip(&home).all(|(a, b)| a.eq_ignore_ascii_case(b));
        let rest = same.then(|| &at[home.len()..])?;
        // A branch can hold slashes, so the default one is looked for by name.
        let branch = repo.branch.as_deref()?;
        let after = |rest: &[String]| -> String {
            let joined = rest.join("/");
            match joined.strip_prefix(branch) {
                Some("") => String::new(),
                Some(path) if path.starts_with('/') => path[1..].to_owned(),
                _ => rest.get(1..).unwrap_or_default().join("/"),
            }
        };
        let word = |at: usize| rest.get(at).map(String::as_str);
        match &self.kind {
            Kind::GitLab(_) if word(0) == Some("-") && matches!(word(1), Some("tree" | "blob")) => {
                Some(after(&rest[2..]))
            }
            Kind::Cloud(_) if word(0) == Some("src") => Some(after(&rest[1..])),
            Kind::DataCenter(_) if word(0) == Some("browse") => Some(rest[1..].join("/")),
            Kind::Azure(_) if rest.is_empty() => {
                let (_, path) = url.query_pairs().find(|(k, _)| k == "path")?;
                Some(path.trim_matches('/').to_owned())
            }
            _ => None,
        }
    }
}

/// Something [`Remote::warm`] reads ahead, by repository.
pub enum Want {
    File(String, String, u64),
    Folder(String, String),
}

impl Listing {
    /// The paths under `dir`, without hidden files.
    pub fn paths(&self, dir: &str) -> Vec<String> {
        let prefix = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        let shown = self.files.keys().filter(|path| {
            path.strip_prefix(&prefix)
                .is_some_and(|rest| !rest.starts_with('.') && !rest.contains("/."))
        });
        shown.cloned().collect()
    }
}

fn decode(part: &str) -> String {
    let bytes = part.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%')
            .then(|| part.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        out.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}
