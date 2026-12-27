//! The `git-files` connector (in-image, stdio): one `catalog-info` record per repository file.
//! `SEIKIKA_CONNECTOR_CONFIG`: `{"org", "paths": ["catalog-info.yaml"], "root"?: "/dir"}` reads
//! `<root>/<repo>/<path>` from a local checkout; without `root` it lists the org's repositories
//! and reads files through the GitHub contents API (`token`, `apiUrl` as for `github`).
//! `host` reads GitLab, Azure DevOps or Bitbucket instead ([`hosts`]).
//! Record: `git:<org>/<repo>/<path>` → `{repo, path, content}` (content parsed from YAML).
//!
//! `splitKinds: true` emits one record per Backstage document (`component`, `api`, `system`,
//! `domain`, `resource`) so a multi-document `catalog-info.yaml` becomes one entity per kind.
//! `files` (for example `["README.md"]`) emits `file` records `{repo, path, present: true}`.
//! On those hosts a repository's name can hold a slash, written `%2F` in an id.
//! The external id of a split document is `git:<org>/<repo>/<path>#<kind>:<name>`.
//! `documents: true` also emits the TechDocs pages and API definitions those entities point to,
//! as `document` records ([`documents`]), with their decision records. `readmes: true` adds each
//! component's README.
//!
//! `backstage: {deployment: acme}` instead emits the `backstage-<kind>` records that
//! `seikika-connector-backstage` reads from a running Backstage, groups and users included
//! ([`backstage`]).
//!
//! With `root`, a change to a file it read is reported by itself, without a schedule ([`watch`]).

mod backstage;
mod documents;
mod hosts;
mod watch;

use documents::ReadError;
use seikika_connect::sdk::{Out, Source, run_stdio};
use seikika_connector_backstage::model::PREFIX;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Seconds a full read of a `host` may take. Later ones ask only for what changed.
const FIRST_READ: u64 = 3600;

struct GitFiles {
    org: String,
    paths: Vec<String>,
    files: Vec<String>,
    split: bool,
    documents: bool,
    /// With `documents`, also each component's README.
    readmes: bool,
    /// The `backstage` setting, in place of `splitKinds`.
    backstage: Option<backstage::Config>,
    state: backstage::State,
    /// Whether the log already names the kinds `splitKinds` leaves out.
    told_skipped: bool,
    /// The repositories without a descriptor file that the log already names.
    told_without: BTreeSet<String>,
    /// Whether the current command met a file whose records are not known.
    unknown: AtomicBool,
    /// Whether it met a folder or a page whose documents are not known.
    unknown_documents: AtomicBool,
    root: Option<PathBuf>,
    watch: watch::Watch,
    api: String,
    token: Option<String>,
    http: reqwest::Client,
    /// A code host other than GitHub, which answers in place of `api`.
    remote: Option<hosts::Remote>,
}

fn ext(org: &str, repo: &str, path: &str) -> String {
    format!("git:{org}/{repo}/{path}")
}

/// The parts of a catalog file that are not empty. A leading `---` and a line that is exactly `---`
/// separate documents, which is how Backstage writes several entities in one `catalog-info.yaml`.
fn yaml_parts(text: &str) -> impl Iterator<Item = &str> {
    let parts = text.split("\n---");
    let parts = parts.map(|part| part.trim().trim_start_matches("---").trim());
    parts.filter(|part| !part.is_empty())
}

/// The entities in a catalog file, and anything else that has fields.
fn yaml_documents(text: &str) -> Vec<Value> {
    let read = yaml_parts(text).filter_map(|doc| serde_norway::from_str(doc).ok());
    read.filter(Value::is_object).collect()
}

/// Why some of a catalog file is not YAML. [`yaml_documents`] leaves it out.
fn yaml_problem(text: &str) -> Option<String> {
    yaml_parts(text).find_map(|doc| {
        serde_norway::from_str::<Value>(doc)
            .err()
            .map(|e| e.to_string())
    })
}

/// The connector record kind for one Backstage entity, when it is one of the five catalog kinds.
fn catalog_kind(doc: &Value) -> Option<String> {
    let kind = doc.get("kind")?.as_str()?.to_ascii_lowercase();
    let name = doc.pointer("/metadata/name")?.as_str()?;
    if name.is_empty() {
        return None;
    }
    is_read(&kind).then_some(kind)
}

/// Whether `kind` is one of the five catalog kinds, in any case.
fn is_read(kind: &str) -> bool {
    let kinds = ["component", "api", "system", "domain", "resource"];
    kinds.iter().any(|k| k.eq_ignore_ascii_case(kind))
}

/// What is wrong with the kind or the name of an entry that seems to be an entity which is read.
fn slip(doc: &Value, backstage: bool) -> Option<String> {
    let Some(kind) = doc["kind"].as_str() else {
        // Such as a file that was cut down to its first word.
        if !doc.is_object() && !doc.is_null() {
            return Some("an entry is not a set of fields".to_owned());
        }
        let entity = doc["metadata"].is_object();
        return entity.then(|| "an entry has no kind".to_owned());
    };
    match doc["metadata"]["name"].as_str() {
        _ if !is_read(kind) => backstage::meant(kind)
            .filter(|read| is_read(read))
            .map(|read| format!("kind {kind:?} is not read, but {read} is")),
        None | Some("") => Some(format!("{kind} without a metadata.name")),
        Some(name) if backstage && !backstage::is_name(name) => {
            Some(format!("{kind} {name:?} has no valid name"))
        }
        Some(_) => None,
    }
}

impl GitFiles {
    fn from_env() -> Result<Self, String> {
        let cfg: Value = serde_json::from_str(
            &std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into()),
        )
        .map_err(|e| format!("SEIKIKA_CONNECTOR_CONFIG: {e}"))?;
        Self::from_config(&cfg)
    }

    fn from_config(cfg: &Value) -> Result<Self, String> {
        let s = |k: &str| cfg.get(k).and_then(Value::as_str).map(str::to_owned);
        let list = |k: &str| -> Option<Vec<String>> {
            cfg[k].as_array().map(|a| {
                a.iter()
                    .filter_map(|p| p.as_str().map(str::to_owned))
                    .collect()
            })
        };
        let flag = |k: &str| cfg.get(k).and_then(Value::as_bool).unwrap_or(false);
        let backstage = match cfg.get("backstage") {
            None | Some(Value::Null) => None,
            Some(value) => Some(backstage::Config::parse(value, cfg["host"].is_string())?),
        };
        let org = s("org").ok_or("config needs `org`")?;
        let remote = hosts::Remote::from_config(cfg, &org)?;
        let paths = list("paths").unwrap_or_else(|| vec!["catalog-info.yaml".into()]);
        if backstage.is_some() {
            if flag("splitKinds") {
                return Err("use `backstage` or `splitKinds`, not both".into());
            }
            backstage::check_paths(&paths)?;
        }
        if flag("documents") && !flag("splitKinds") && backstage.is_none() {
            return Err("`documents: true` needs `splitKinds: true` or `backstage`".into());
        }
        if flag("readmes") && !flag("documents") {
            return Err("`readmes: true` needs `documents: true`".into());
        }
        Ok(GitFiles {
            org,
            paths,
            files: list("files").unwrap_or_default(),
            split: flag("splitKinds"),
            documents: flag("documents"),
            readmes: flag("readmes"),
            backstage,
            state: backstage::State::default(),
            told_skipped: false,
            told_without: BTreeSet::new(),
            unknown: false.into(),
            unknown_documents: false.into(),
            root: s("root").map(PathBuf::from),
            watch: watch::Watch::default(),
            api: s("apiUrl")
                .or_else(|| std::env::var("GITHUB_API_URL").ok())
                .unwrap_or_else(|| "https://api.github.com".into()),
            token: s("token").or_else(|| std::env::var("GITHUB_TOKEN").ok()),
            http: reqwest::Client::new(),
            remote,
        })
    }

    fn kinds(&self) -> Vec<String> {
        let mut kinds: Vec<String> = if self.backstage.is_some() {
            backstage::kinds()
        } else if self.split {
            ["component", "api", "system", "domain", "resource"]
                .map(Into::into)
                .to_vec()
        } else {
            return vec!["catalog-info".into()];
        };
        if !self.files.is_empty() {
            kinds.push("file".into());
        }
        if self.documents {
            kinds.push(documents::KIND.into());
        }
        kinds
    }

    async fn get(&self, path: &str) -> Result<Option<Value>, String> {
        let mut req = self
            .http
            .get(format!("{}{path}", self.api))
            .header("user-agent", "seikika-connector-git-files")
            .header("accept", "application/vnd.github+json");
        if let Some(t) = &self.token {
            req = req.bearer_auth(t);
        }
        let r = req.send().await.map_err(|e| e.to_string())?;
        match r.status().as_u16() {
            // GitHub answers 409 for the files of a repository without commits.
            404 | 409 => Ok(None),
            s if (200..300).contains(&s) => r.json().await.map(Some).map_err(|e| e.to_string()),
            s => Err(format!("GET {path}: HTTP {s}")),
        }
    }

    async fn repos(&self) -> Result<Vec<String>, String> {
        if let Some(remote) = &self.remote {
            return Ok(remote.repos().await?.keys().cloned().collect());
        }
        if let Some(root) = &self.root {
            self.watch.saw(root);
            let mut v: Vec<String> = std::fs::read_dir(root)
                .map_err(|e| {
                    // A relative `root` starts where the portal was started, not at its manifest.
                    let from = match std::env::current_dir() {
                        Ok(dir) if root.is_relative() => format!(", from {}", dir.display()),
                        _ => String::new(),
                    };
                    format!("`root` {}{from}: {e}", root.display())
                })?
                .flatten()
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            v.sort();
            return Ok(v);
        }
        let mut out = Vec::new();
        for page in 1..=1000 {
            let Some(list) = self
                .get(&format!(
                    "/orgs/{}/repos?per_page=100&page={page}",
                    self.org
                ))
                .await?
            else {
                // A wrong name, or a credential that lost access: not an organization without
                // repositories.
                return Err(format!("GET /orgs/{}/repos: HTTP 404", self.org));
            };
            let items = list.as_array().cloned().unwrap_or_default();
            out.extend(
                items
                    .iter()
                    .filter_map(|r| r["name"].as_str().map(str::to_owned)),
            );
            if items.len() < 100 {
                break;
            }
        }
        Ok(out)
    }

    async fn read(&self, repo: &str, path: &str) -> Result<Option<String>, String> {
        if let Some(root) = &self.root {
            let base = root.join(repo);
            let file = base.join(path);
            self.watch.saw_in(&base, &file);
            // A link in the checkout must not reach outside it.
            match std::fs::metadata(&file) {
                Ok(meta) if meta.is_file() && documents::inside(&base, &file) => {}
                Err(e) if !documents::is_absent(&e) => {
                    return Err(format!("{repo}/{path}: {e}"));
                }
                _ => return Ok(None),
            }
            let text = std::fs::read(&file).map_err(|e| format!("{repo}/{path}: {e}"))?;
            return Ok(Some(String::from_utf8_lossy(&text).into_owned()));
        }
        if let Some(remote) = &self.remote {
            return match remote.file(repo, path, backstage::MAX_DESCRIPTOR).await {
                Ok(bytes) => Ok(bytes.map(|b| String::from_utf8_lossy(&b).into_owned())),
                Err(ReadError::File(e) | ReadError::Unread(e) | ReadError::Source(e)) => {
                    Err(format!("{repo}: {e}"))
                }
            };
        }
        let file = self.contents(repo, path).await?;
        Ok(file.and_then(|f| f["content"].as_str().map(decode_base64)))
    }

    /// One file from GitHub, with its content.
    async fn contents(&self, repo: &str, path: &str) -> Result<Option<Value>, String> {
        // A catalog file can name the path. Whatever it holds, it stays one path in this repository.
        let path = escaped(path);
        let file = self
            .get(&format!("/repos/{}/{repo}/contents/{path}", self.org))
            .await?;
        // The contents API leaves out the content of a file over 1 MB. Read as empty, every entity
        // in it would look deleted.
        if let Some(f) = &file
            && f["encoding"] == "none"
            && let Some(sha) = f["sha"].as_str()
        {
            let blob = format!("/repos/{}/{repo}/git/blobs/{sha}", self.org);
            return self.get(&blob).await;
        }
        Ok(file)
    }

    async fn emit(&self, repo: &str, path: &str, out: &mut Out) -> Result<bool, String> {
        let Some(text) = self.read(repo, path).await? else {
            return Ok(false);
        };
        match serde_norway::from_str::<Value>(&text) {
            Ok(content) => out.record(
                "catalog-info",
                &self.ext(repo, path),
                json!({"repo": repo, "path": path, "content": content}),
            ),
            // Several documents are valid, and only `splitKinds` reads them.
            Err(e) if yaml_problem(&text).is_none() => {
                out.log("warn", &format!("{repo}/{path}: not valid YAML: {e}"));
            }
            Err(e) => self.broken(repo, path, &format!("not valid YAML: {e}"), out),
        }
        Ok(true)
    }

    /// Emit the documents of one file. Returns whether it exists.
    async fn emit_docs(
        &self,
        repo: &str,
        path: &str,
        kinds: &[String],
        skipped: &mut BTreeSet<String>,
        out: &mut Out,
    ) -> Result<bool, String> {
        let Some(text) = self.read(repo, path).await? else {
            return Ok(false);
        };
        if let Some(why) = self.problem(&text) {
            self.broken(repo, path, &why, out);
        }
        for doc in yaml_documents(&text) {
            let Some(kind) = catalog_kind(&doc) else {
                if let Some(kind) = doc["kind"].as_str() {
                    skipped.insert(kind.to_owned());
                }
                continue;
            };
            if !kinds.iter().any(|k| k == &kind) {
                continue;
            }
            out.record(
                &kind,
                &self.doc_id(repo, path, &kind, &doc),
                json!({"repo": repo, "path": path, "content": doc}),
            );
        }
        Ok(true)
    }

    /// Report a file whose records are not known, so that none of them is taken for deleted.
    fn broken(&self, repo: &str, path: &str, why: &str, out: &mut Out) {
        self.unread(&format!("{repo}/{path}: {why}"), out);
    }

    /// Why a catalog file may declare more than what can be read from it: it is not all YAML, or
    /// an entry has a slip in its kind or name.
    fn problem(&self, text: &str) -> Option<String> {
        let invalid = yaml_problem(text).map(|e| format!("not valid YAML: {e}"));
        invalid.or_else(|| {
            let mut docs = yaml_parts(text).filter_map(|doc| serde_norway::from_str(doc).ok());
            docs.find_map(|doc| slip(&doc, self.backstage.is_some()))
        })
    }

    /// Report something that was not read, so that nothing is taken for deleted.
    fn unread(&self, why: &str, out: &mut Out) {
        self.unknown.store(true, Relaxed);
        let why = format!("{why}; nothing is removed until it is repaired");
        out.log("warn", &why);
        out.error("source", &why, None);
    }

    /// Report documents that were not read. Entities do not depend on them, so only documents are
    /// kept.
    fn unread_documents(&self, why: &str, out: &mut Out) {
        self.unknown_documents.store(true, Relaxed);
        let why = format!("{why}; no document is removed until this is solved");
        out.log("warn", &why);
        out.error("source", &why, None);
    }

    async fn emit_file(&self, repo: &str, path: &str, out: &mut Out) -> Result<bool, String> {
        if self.read(repo, path).await?.is_none() {
            return Ok(false);
        }
        out.record(
            "file",
            &self.ext(repo, path),
            json!({"repo": repo, "path": path, "present": true}),
        );
        Ok(true)
    }

    /// The external id of one split document: `git:<org>/<repo>/<path>#<kind>:<name>`.
    fn doc_id(&self, repo: &str, path: &str, kind: &str, doc: &Value) -> String {
        let name = doc["metadata"]["name"].as_str().unwrap_or_default();
        format!("{}#{kind}:{name}", self.ext(repo, path))
    }

    /// The external id of a file.
    fn ext(&self, repo: &str, path: &str) -> String {
        match &self.remote {
            Some(_) => ext(&self.org, &hosts::encode(repo), path),
            None => ext(&self.org, repo, path),
        }
    }

    /// The repository that the segment of an id names, if one like it can exist.
    async fn repo_of(&self, segment: &str) -> Result<Option<String>, String> {
        match &self.remote {
            Some(remote) => remote.named(segment).await,
            None => Ok(Some(segment.to_owned()).filter(|repo| repo_name(repo))),
        }
    }

    /// Where a reader can open a file, when the repositories are on github.com or another `host`.
    fn web_url(&self, repo: &str, path: &str) -> Option<String> {
        if let Some(remote) = &self.remote {
            return remote.web_url(repo, path);
        }
        let on_github = self.root.is_none() && self.api == "https://api.github.com";
        let mut url = reqwest::Url::parse("https://github.com").ok()?;
        url.path_segments_mut()
            .ok()?
            .extend([self.org.as_str(), repo, "blob", "HEAD"])
            .extend(path.split('/'));
        on_github.then(|| url.into())
    }

    /// The repositories. With a `host`, what each is asked for is read ahead, several at once.
    async fn warm_repos(&self) -> Result<Vec<String>, String> {
        let repos = self.repos().await?;
        if let Some(remote) = &self.remote {
            let paths = self.paths.iter().chain(&self.files);
            let paths: Vec<String> = paths.cloned().collect();
            let wanted = repos.iter().flat_map(|r| backstage::first_reads(r, &paths));
            remote.warm(wanted.collect()).await?;
        }
        Ok(repos)
    }

    /// A file as Backstage writes a location. In checkouts it starts at `root`.
    fn location(&self, repo: &str, path: &str) -> String {
        match self.web_url(repo, path) {
            Some(url) => format!("url:{url}"),
            None => format!("file:{repo}/{path}"),
        }
    }

    /// The descriptor files of one repository, with their text.
    async fn catalog_files(
        &self,
        repo: &str,
        out: &mut Out,
    ) -> Result<Vec<(String, String)>, String> {
        if self.backstage.is_some() {
            let found = backstage::Descriptors::read(self, repo).await?;
            if !found.unread.is_empty() {
                self.unknown.store(true, Relaxed);
            }
            for problem in found.missing.values().chain(found.unread.values()) {
                out.log("warn", problem);
            }
            return Ok(found.files.into_iter().collect());
        }
        let mut files = Vec::new();
        for path in &self.paths {
            if let Some(text) = self.read(repo, path).await? {
                files.push((path.clone(), text));
            }
        }
        Ok(files)
    }

    /// Which repository holds each entity, when the connector decides that.
    fn known(&self) -> Option<&backstage::Known> {
        self.backstage.is_some().then_some(&self.state.known)
    }

    /// Answer a command about documents, once it is known which repository holds each entity.
    async fn learn(&mut self, out: &mut Out) -> Result<(), String> {
        let mut state = std::mem::take(&mut self.state);
        let result = match &self.backstage {
            Some(config) => backstage::learn(self, config, &mut state, out).await,
            None => Ok(()),
        };
        self.state = state;
        result
    }

    /// Refresh `document` ids: each repository they name is searched once, and only documents
    /// its own catalog files point to can match, so an id cannot name any other file.
    async fn refresh_documents(&self, ids: &[&str], out: &mut Out) -> Result<(), String> {
        let prefix = format!("git:{}/", self.org);
        let mut by_repo: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
        for id in ids {
            let segment = id
                .strip_prefix(&prefix)
                .and_then(|rest| rest.split_once('/'))
                .map(|(segment, _)| segment);
            let repo = match segment {
                Some(segment) => self.repo_of(segment).await?,
                None => None,
            };
            match repo {
                Some(repo) => {
                    by_repo.entry(repo).or_default().insert(id);
                }
                None => out.not_found(documents::KIND, id),
            }
        }
        for (repo, wanted) in by_repo {
            self.unknown.store(false, Relaxed);
            self.unknown_documents.store(false, Relaxed);
            let sent = documents::emit(self, &repo, Some(&wanted), self.known(), out).await?;
            if self.unknown.load(Relaxed) || self.unknown_documents.load(Relaxed) {
                continue;
            }
            for id in wanted.into_iter().filter(|id| !sent.contains(*id)) {
                out.not_found(documents::KIND, id);
            }
        }
        Ok(())
    }

    /// Every record of `kinds` in one repository. Returns whether it has a descriptor file, when
    /// `kinds` needed one.
    async fn resync_repo(
        &self,
        repo: &str,
        kinds: &[String],
        skipped: &mut BTreeSet<String>,
        out: &mut Out,
    ) -> Result<bool, String> {
        if self.split || self.backstage.is_some() {
            return self.resync_split(repo, kinds, skipped, out).await;
        }
        let mut found = false;
        for path in &self.paths {
            found |= self.emit(repo, path, out).await?;
        }
        Ok(found)
    }

    /// Log which repositories have no descriptor file, unless the log says so already.
    fn tell_without(&mut self, without: BTreeSet<String>, all: usize, out: &mut Out) {
        // Empty also after a command for kinds that need no descriptor file.
        if !without.is_empty() && without != self.told_without {
            backstage::tell_without(&without, all, &self.paths, out);
            self.told_without = without;
        }
    }

    /// [`Self::resync_repo`] in split mode, and for what `backstage` leaves to this one.
    async fn resync_split(
        &self,
        repo: &str,
        kinds: &[String],
        skipped: &mut BTreeSet<String>,
        out: &mut Out,
    ) -> Result<bool, String> {
        let catalog: Vec<String> = kinds
            .iter()
            .filter(|k| !["file", documents::KIND].contains(&k.as_str()))
            .cloned()
            .collect();
        let mut found = catalog.is_empty() || self.backstage.is_some();
        if !found {
            for path in &self.paths {
                found |= self.emit_docs(repo, path, &catalog, skipped, out).await?;
            }
        }
        if kinds.iter().any(|k| k == "file") {
            for path in &self.files {
                self.emit_file(repo, path, out).await?;
            }
        }
        if self.documents && kinds.iter().any(|k| k == documents::KIND) {
            documents::emit(self, repo, None, self.known(), out).await?;
        }
        Ok(found)
    }

    fn file_path(id_path: &str) -> &str {
        id_path.split('#').next().unwrap_or(id_path)
    }

    /// Whether a refresh id may name `path`: one the config lists for this kind. With
    /// [`Self::repo_of`], which takes only a repository's name (not `.` or `..`), this keeps an id
    /// such as `git:acme/../secret` from reading outside the checkout or calling another API path:
    /// ids can come from an action's inputs (#508).
    fn refreshable(&self, kind: &str, path: &str) -> bool {
        let configured = if kind == "file" {
            &self.files
        } else {
            &self.paths
        };
        configured.iter().any(|p| p == path)
    }

    async fn refresh_one(&self, kind: &str, id: &str, out: &mut Out) -> Result<bool, String> {
        let prefix = format!("git:{}/", self.org);
        let Some((segment, raw)) = id
            .strip_prefix(&prefix)
            .and_then(|rest| rest.split_once('/'))
        else {
            return Ok(false);
        };
        let path = Self::file_path(raw);
        if !self.refreshable(kind, path) {
            return Ok(false);
        }
        let Some(repo) = &self.repo_of(segment).await? else {
            return Ok(false);
        };
        // A scoped refresh re-reads exactly the ids it names (connector-control §4), so only the
        // requested record is emitted, never its siblings in the same file.
        if kind == "file" && (self.split || self.backstage.is_some()) {
            return Ok(id == self.ext(repo, path) && self.emit_file(repo, path, out).await?);
        }
        if self.split {
            let Some(text) = self.read(repo, path).await? else {
                return Ok(false);
            };
            // Resync emits every document in order, so a repeated name ends with the last one.
            let found = yaml_documents(&text).into_iter().rev().find(|doc| {
                catalog_kind(doc).as_deref() == Some(kind)
                    && id == self.doc_id(repo, path, kind, doc)
            });
            let Some(doc) = found else {
                if let Some(why) = self.problem(&text) {
                    self.broken(repo, path, &why, out);
                }
                return Ok(false);
            };
            out.record(
                kind,
                id,
                json!({"repo": repo, "path": path, "content": doc}),
            );
            return Ok(true);
        }
        if kind == "catalog-info" && id == self.ext(repo, path) {
            return self.emit(repo, path, out).await;
        }
        Ok(false)
    }
}

impl GitFiles {
    async fn resync(
        &mut self,
        kinds: Vec<String>,
        priority: &str,
        out: &mut Out,
    ) -> Result<(), String> {
        let (catalog, kinds): (Vec<String>, Vec<String>) = kinds
            .into_iter()
            .partition(|k| self.backstage.is_some() && k.starts_with(PREFIX));
        if let Some(config) = &self.backstage
            && !catalog.is_empty()
        {
            let mut state = std::mem::take(&mut self.state);
            let done = backstage::resync(self, config, &catalog, priority, &mut state, out).await;
            self.state = state;
            done?;
        }
        if kinds.is_empty() {
            return Ok(());
        }
        if kinds.iter().any(|k| k == documents::KIND) {
            self.learn(out).await?;
        }
        self.unknown.store(false, Relaxed);
        self.unknown_documents.store(false, Relaxed);
        let mut skipped = BTreeSet::new();
        let mut without = BTreeSet::new();
        let repos = self.warm_repos().await?;
        for repo in &repos {
            if !self.resync_repo(repo, &kinds, &mut skipped, out).await? {
                without.insert(repo.clone());
            }
        }
        self.tell_without(without, repos.len(), out);
        if !self.state.vanished(self, &repos).is_empty() {
            self.unknown.store(true, Relaxed);
        }
        if !skipped.is_empty() && !self.told_skipped {
            self.told_skipped = true;
            out.log("warn", &told(&skipped));
        }
        self.complete(&kinds, out);
        Ok(())
    }

    /// Say which of `kinds` were read in full.
    fn complete(&self, kinds: &[String], out: &mut Out) {
        let all_known = !self.unknown.load(Relaxed);
        let documents_known = all_known && !self.unknown_documents.load(Relaxed);
        if self.split || self.backstage.is_some() {
            for kind in kinds {
                let known = match kind.as_str() {
                    "file" => true,
                    documents::KIND => documents_known,
                    _ => all_known,
                };
                if known {
                    out.snapshot_complete(kind);
                }
            }
        } else if all_known {
            out.snapshot_complete("catalog-info");
        }
    }

    async fn refresh(&mut self, kind: &str, ids: &[String], out: &mut Out) -> Result<(), String> {
        if self.documents && kind == documents::KIND {
            self.learn(out).await?;
            let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
            return self.refresh_documents(&ids, out).await;
        }
        for id in ids {
            self.unknown.store(false, Relaxed);
            if !self.refresh_one(kind, id, out).await? && !self.unknown.load(Relaxed) {
                out.not_found(kind, id);
            }
        }
        Ok(())
    }
}

/// What `splitKinds` leaves out, and what reads it.
fn told(skipped: &BTreeSet<String>) -> String {
    let kinds: Vec<&str> = skipped.iter().map(String::as_str).collect();
    let hint = if skipped.contains("Group") || skipped.contains("User") {
        "; to read groups and users, use `backstage` in place of `splitKinds`"
    } else {
        ""
    };
    format!(
        "`splitKinds` does not read these kinds: {}{hint}",
        kinds.join(", ")
    )
}

/// A path in an address of GitHub's API.
fn escaped(path: &str) -> String {
    path.replace('%', "%25")
        .replace('#', "%23")
        .replace('?', "%3F")
}

/// Whether GitHub allows `repo` as a repository name, which `.` and `..` are not.
fn repo_name(repo: &str) -> bool {
    !matches!(repo, "" | "." | "..")
        && repo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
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

impl Source for GitFiles {
    fn name(&self) -> &str {
        "git-files"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        if !self.split && self.backstage.is_none() {
            return self.timed(json!({"refresh": {"catalog-info": ["external_ids"]}, "resync": ["catalog-info"], "max_concurrency": 1}));
        }
        let kinds = self.kinds();
        let mut refresh = serde_json::Map::new();
        for kind in &kinds {
            // An entity's relations come from every file, so one cannot be read again alone.
            if kind.starts_with(PREFIX) {
                continue;
            }
            refresh.insert(kind.clone(), json!(["external_ids"]));
        }
        self.timed(json!({"refresh": refresh, "resync": kinds, "max_concurrency": 1}))
    }

    fn welcome(&mut self, welcome: &Value) {
        // One that has read the files knows more than the portal kept of it.
        // What it kept under other settings still says which repository holds each entity.
        let kept = welcome["state"].as_str();
        let kept = kept.or_else(|| welcome["previous_state"].as_str());
        if let (Some(config), Some(kept)) = (&self.backstage, kept)
            && self.state.is_new()
        {
            self.state = backstage::State::restore(self, config, kept);
        } else if welcome["new"] == true && self.state.is_new() {
            self.state = backstage::State::of_a_new_portal();
        }
    }

    async fn handle(&mut self, cmd: &Value, out: &mut Out) -> Result<(), String> {
        let names = |key: &str| -> Vec<String> {
            let given = cmd[key].as_array().into_iter().flatten();
            given.filter_map(Value::as_str).map(Into::into).collect()
        };
        let result = match cmd["command"].as_str() {
            Some("resync") => {
                let priority = cmd["priority"].as_str().unwrap_or("background");
                let mut kinds = names("kinds");
                if kinds.is_empty() {
                    kinds = self.kinds();
                }
                self.watch.wants(&kinds);
                if let Some(remote) = &self.remote {
                    remote.begin(&kinds, priority);
                }
                self.resync(kinds, priority, out).await
            }
            Some("refresh") => {
                let kind = cmd["kind"].as_str().unwrap_or("catalog-info");
                if let Some(remote) = &self.remote {
                    remote.begin(&[], "interactive");
                }
                self.refresh(kind, &names("external_ids"), out).await
            }
            other => Err(format!("unsupported command {other:?}")),
        };
        let wait = self.remote.as_ref().and_then(|r| r.asked_to_wait());
        if let Some(secs) = wait
            && result.is_err()
        {
            out.retry_after(secs);
        }
        result
    }

    async fn changed(&mut self) -> Vec<String> {
        self.wait_for_change().await
    }
}

impl GitFiles {
    /// The capabilities, with time for the first read of a host that limits requests.
    fn timed(&self, mut capabilities: Value) -> Value {
        if self.remote.is_some() {
            capabilities["durations"] = json!({"resync": FIRST_READ});
        }
        capabilities
    }

    /// Wait for a file or directory of the last read to change. Never ends without `root`.
    async fn wait_for_change(&mut self) -> Vec<String> {
        if self.root.is_none() {
            return std::future::pending().await;
        }
        let kinds = self.watch.changed().await;
        // The files have changed, so an answer from the last look at them would be old.
        self.state.forget();
        kinds
    }
}

#[tokio::main]
async fn main() {
    match GitFiles::from_env() {
        Ok(src) => run_stdio(src).await,
        Err(e) => {
            eprintln!("seikika-connector-git-files: {e}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_document_catalog_keeps_each_kind() {
        let text = "\
---
apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: payments-api
spec:
  owner: group:payments
---
apiVersion: backstage.io/v1alpha1
kind: API
metadata:
  name: payments
spec:
  owner: group:payments
";
        let docs = yaml_documents(text);
        assert_eq!(docs.len(), 2);
        assert_eq!(catalog_kind(&docs[0]).as_deref(), Some("component"));
        assert_eq!(catalog_kind(&docs[1]).as_deref(), Some("api"));
        assert_eq!(docs[0]["metadata"]["name"], "payments-api");
    }

    /// A split connector over `<tmp>/web/catalog-info.yaml` holding two components and an API,
    /// and a `README.md` file record.
    fn split_checkout(dir: &str) -> GitFiles {
        let root =
            std::env::temp_dir().join(format!("seikika-git-files-{dir}-{}", std::process::id()));
        let repo = root.join("web");
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::write(
            repo.join("catalog-info.yaml"),
            "\
---
kind: Component
metadata:
  name: alpha
---
kind: Component
metadata:
  name: beta
---
kind: API
metadata:
  name: alpha
",
        )
        .unwrap();
        std::fs::write(repo.join("README.md"), "# web\n").unwrap();
        GitFiles {
            org: "acme".into(),
            paths: vec!["catalog-info.yaml".into()],
            files: vec!["README.md".into()],
            split: true,
            documents: true,
            readmes: false,
            backstage: None,
            state: backstage::State::default(),
            told_skipped: false,
            told_without: BTreeSet::new(),
            unknown: false.into(),
            unknown_documents: false.into(),
            root: Some(root),
            watch: watch::Watch::default(),
            api: String::new(),
            token: None,
            http: reqwest::Client::new(),
            remote: None,
        }
    }

    /// The `record` and `not_found` lines a `refresh` of `ids` of `kind` emits.
    async fn refresh(src: &mut GitFiles, kind: &str, ids: &[&str]) -> Vec<Value> {
        let welcome = json!({"features": ["open"]});
        let mut opened = seikika_connect::sdk::Opened::refresh(&welcome, kind, ids).unwrap();
        let cmd = json!({"command": "refresh", "kind": kind, "external_ids": ids});
        let result = src.handle(&cmd, opened.out()).await;
        opened
            .finish(result)
            .into_iter()
            .filter(|m| m["type"] == "record" || m["type"] == "not_found")
            .map(|mut m| {
                m.as_object_mut().unwrap().remove("command_id");
                m
            })
            .collect()
    }

    #[tokio::test]
    async fn split_kinds_says_once_what_it_leaves_out() {
        let mut src = split_checkout("skipped");
        let file = src.root.as_ref().unwrap().join("web/catalog-info.yaml");
        std::fs::write(file, "kind: Group\nmetadata:\n  name: a\n").unwrap();
        for expected in [1, 0] {
            let welcome = json!({"features": ["open"]});
            let kinds = ["component"];
            let mut opened = seikika_connect::sdk::Opened::resync(&welcome, &kinds).unwrap();
            let cmd = json!({"command": "resync", "kinds": kinds});
            let result = src.handle(&cmd, opened.out()).await;
            let lines = opened.finish(result);
            let logs: Vec<_> = lines.iter().filter(|m| m["type"] == "log").collect();
            assert_eq!(logs.len(), expected, "{logs:?}");
            if let Some(log) = logs.first() {
                let said = log["message"].as_str().unwrap();
                assert!(said.contains("Group") && said.contains("`backstage`"));
            }
        }
        std::fs::remove_dir_all(src.root.unwrap()).unwrap();
    }

    #[tokio::test]
    async fn split_kinds_says_once_which_repositories_have_no_file() {
        let mut src = split_checkout("without");
        let api = src.root.as_ref().unwrap().join("api/service");
        std::fs::create_dir_all(&api).unwrap();
        std::fs::write(api.join("catalog-info.yaml"), "kind: API\n").unwrap();
        // The second command needs no descriptor file, and is no reason to say it again.
        for (kind, expected) in [("component", 1), ("file", 0), ("component", 0)] {
            let welcome = json!({"features": ["open"]});
            let mut opened = seikika_connect::sdk::Opened::resync(&welcome, &[kind]).unwrap();
            let cmd = json!({"command": "resync", "kinds": [kind]});
            let result = src.handle(&cmd, opened.out()).await;
            let lines = opened.finish(result);
            let logs: Vec<_> = lines.iter().filter(|m| m["type"] == "log").collect();
            assert_eq!(logs.len(), expected, "{kind}: {logs:?}");
            if let Some(log) = logs.first() {
                let said = log["message"].as_str().unwrap();
                assert!(said.contains("1 of 2 repositories") && said.ends_with(": api"));
                assert_eq!(log["level"], "info");
            }
        }
        std::fs::remove_dir_all(src.root.unwrap()).unwrap();
    }

    #[tokio::test]
    async fn scoped_refresh_of_a_split_document_emits_only_that_id() {
        let mut src = split_checkout("one-id");
        let id = "git:acme/web/catalog-info.yaml#component:alpha";
        let lines = refresh(&mut src, "component", &[id]).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["type"], "record");
        assert_eq!(lines[0]["kind"], "component");
        assert_eq!(lines[0]["externalId"], id);
        assert_eq!(lines[0]["data"]["content"]["metadata"]["name"], "alpha");

        // The API of the same name is another kind; a sibling missing from the file is not found.
        let missing = "git:acme/web/catalog-info.yaml#component:gamma";
        let lines = refresh(&mut src, "component", &[missing]).await;
        assert_eq!(
            lines,
            vec![json!({"type": "not_found", "kind": "component", "externalId": missing})]
        );
        std::fs::remove_dir_all(src.root.unwrap()).unwrap();
    }

    #[tokio::test]
    async fn scoped_refresh_of_a_file_emits_only_an_exact_id() {
        let mut src = split_checkout("file-id");
        let id = "git:acme/web/README.md";
        let lines = refresh(&mut src, "file", &[id]).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["externalId"], id);

        // An id with a fragment names no file record, so the file's own record is not emitted.
        let fragment = "git:acme/web/README.md#component:alpha";
        let lines = refresh(&mut src, "file", &[fragment]).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["type"], "not_found");
        assert_eq!(lines[0]["externalId"], fragment);
        std::fs::remove_dir_all(src.root.unwrap()).unwrap();
    }

    #[tokio::test]
    async fn a_file_that_is_not_yaml_removes_nothing() {
        for split in [true, false] {
            let mut src = split_checkout(&format!("typo-{split}"));
            src.split = split;
            let file = src.root.as_ref().unwrap().join("web/catalog-info.yaml");
            std::fs::write(&file, "kind: [\n---\nkind: API\nmetadata: {name: alpha}\n").unwrap();
            let (kind, id) = match split {
                true => (
                    "component",
                    "git:acme/web/catalog-info.yaml#component:alpha",
                ),
                false => ("catalog-info", "git:acme/web/catalog-info.yaml"),
            };
            assert!(refresh(&mut src, kind, &[id]).await.is_empty());
            let mut closed = Vec::new();
            for _ in 0..2 {
                let welcome = json!({"features": ["open"]});
                let kinds = if split {
                    ["component", "file"]
                } else {
                    ["catalog-info"; 2]
                };
                let mut opened = seikika_connect::sdk::Opened::resync(&welcome, &kinds).unwrap();
                let cmd = json!({"command": "resync", "kinds": kinds});
                let result = src.handle(&cmd, opened.out()).await;
                let lines = opened.finish(result);
                let ends = lines.iter().filter(|m| m["type"] == "snapshot_complete");
                closed.push(ends.map(|m| m["kind"].clone()).collect::<Vec<_>>());
                let done = lines.iter().find(|m| m["type"] == "complete").unwrap();
                let whole = done["status"] == "succeeded";
                assert_eq!(whole, closed.len() == 2, "{lines:?}");
                std::fs::write(&file, "kind: Component\nmetadata: {name: alpha}\n---\n").unwrap();
            }
            assert_eq!(closed[0], if split { vec![json!("file")] } else { vec![] });
            assert!(closed[1].len() > closed[0].len());
            std::fs::remove_dir_all(src.root.unwrap()).unwrap();
        }
    }

    #[tokio::test]
    async fn a_slip_in_a_kind_or_a_name_removes_nothing() {
        let mut src = split_checkout("slip");
        let file = src.root.as_ref().unwrap().join("web/catalog-info.yaml");
        let good = "kind: Component\nmetadata: {name: alpha}\n";
        for (text, slipped) in [
            (good.to_owned(), None),
            (
                good.replace("name", "nmae"),
                Some("Component without a metadata.name"),
            ),
            (good.replace("kind", "knid"), Some("an entry has no kind")),
            (
                good.replace("Component", "Componnet"),
                Some("but Component is"),
            ),
            ("Component\n".into(), Some("not a set of fields")),
            // A file with nothing in it declares nothing, on purpose.
            ("# moved\n".into(), None),
            // Neither another kind nor a file of something else is a slip.
            ("kind: Template\nmetadata: {name: alpha}\n".into(), None),
            ("steps: []\n".into(), None),
        ] {
            std::fs::write(&file, &text).unwrap();
            let welcome = json!({"features": ["open"]});
            let kinds = ["component"];
            let mut opened = seikika_connect::sdk::Opened::resync(&welcome, &kinds).unwrap();
            let cmd = json!({"command": "resync", "kinds": kinds});
            let result = src.handle(&cmd, opened.out()).await;
            let lines = opened.finish(result);
            let closed = lines.iter().any(|m| m["type"] == "snapshot_complete");
            assert_eq!(closed, slipped.is_none(), "{text}: {lines:?}");
            let done = lines.iter().find(|m| m["type"] == "complete").unwrap();
            let why = done["errors"][0]["message"].as_str().unwrap_or_default();
            assert!(why.contains(slipped.unwrap_or_default()), "{why}");
            let id = "git:acme/web/catalog-info.yaml#component:alpha";
            let answer = refresh(&mut src, "component", &[id]).await;
            assert_eq!(answer.is_empty(), slipped.is_some(), "{answer:?}");
        }
        std::fs::remove_dir_all(src.root.unwrap()).unwrap();
    }

    #[tokio::test]
    async fn scoped_refresh_of_an_unsplit_catalog_emits_only_an_exact_id() {
        let mut src = split_checkout("unsplit-id");
        src.split = false;
        // Without `splitKinds`, the file is one YAML document.
        let file = src.root.as_ref().unwrap().join("web/catalog-info.yaml");
        std::fs::write(file, "kind: Component\nmetadata:\n  name: alpha\n").unwrap();
        let id = "git:acme/web/catalog-info.yaml";
        let lines = refresh(&mut src, "catalog-info", &[id]).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["type"], "record");
        assert_eq!(lines[0]["externalId"], id);

        let fragment = "git:acme/web/catalog-info.yaml#component:alpha";
        let lines = refresh(&mut src, "catalog-info", &[fragment]).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["type"], "not_found");
        std::fs::remove_dir_all(src.root.unwrap()).unwrap();
    }

    #[tokio::test]
    async fn refresh_reads_only_configured_paths_inside_the_checkout() {
        let mut src = split_checkout("escape");
        let root = src.root.clone().unwrap();
        // A file beside the checkout, which a `..` segment would otherwise reach.
        let outside = root.with_extension("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("README.md"), "secret\n").unwrap();
        std::fs::write(root.join("web/notes.md"), "not configured\n").unwrap();
        let escape = format!(
            "../{}/README.md",
            outside.file_name().unwrap().to_str().unwrap()
        );
        for (kind, id) in [
            ("file", format!("git:acme/web/{escape}")),
            (
                "file",
                format!("git:acme/../{}/README.md", outside.display()),
            ),
            ("file", "git:acme/./README.md".to_string()),
            ("file", "git:acme/web//etc/hostname".to_string()),
            ("file", "git:acme/web/notes.md".to_string()),
            (
                "component",
                "git:acme/../web/catalog-info.yaml#component:alpha".to_string(),
            ),
            (
                "component",
                "git:acme/web/../web/catalog-info.yaml#component:alpha".to_string(),
            ),
        ] {
            let lines = refresh(&mut src, kind, &[&id]).await;
            assert_eq!(
                lines,
                vec![json!({"type": "not_found", "kind": kind, "externalId": id})],
                "{id}"
            );
        }
        let mut unsplit = split_checkout("escape-unsplit");
        unsplit.split = false;
        let id = "git:acme/../web/catalog-info.yaml";
        let lines = refresh(&mut unsplit, "catalog-info", &[id]).await;
        assert_eq!(lines[0]["type"], "not_found", "{lines:?}");
        for dir in [root, outside, unsplit.root.unwrap()] {
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_catalog_file_that_links_out_of_its_checkout_is_not_read() {
        let mut src = split_checkout("link");
        let web = src.root.clone().unwrap().join("web");
        let id = "git:acme/web/catalog-info.yaml#component:alpha";
        let file = web.join("catalog-info.yaml");
        // Moved inside the checkout, it is still the repository's own.
        std::fs::rename(&file, web.join("moved.yaml")).unwrap();
        std::os::unix::fs::symlink("moved.yaml", &file).unwrap();
        assert_eq!(
            refresh(&mut src, "component", &[id]).await[0]["type"],
            "record"
        );
        std::fs::rename(web.join("moved.yaml"), web.join("../outside.yaml")).unwrap();
        std::fs::remove_file(&file).unwrap();
        std::os::unix::fs::symlink("../outside.yaml", &file).unwrap();
        assert_eq!(
            refresh(&mut src, "component", &[id]).await[0]["type"],
            "not_found"
        );
        std::fs::remove_dir_all(src.root.unwrap()).unwrap();
    }

    #[test]
    fn external_ids_name_org_repo_and_path() {
        assert_eq!(
            ext("acme", "web", "catalog-info.yaml"),
            "git:acme/web/catalog-info.yaml"
        );
    }

    #[test]
    fn contents_api_base64_decodes_across_line_breaks_and_padding() {
        // GitHub wraps base64 content at 60 characters and pads with `=`.
        assert_eq!(decode_base64("b3duZXI6\nIHRlYW0tYQ=="), "owner: team-a");
        assert_eq!(decode_base64(""), "");
        assert_eq!(decode_base64("YQ"), "a");
    }
}
