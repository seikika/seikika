//! `documents: true`: the pages and API definitions Backstage catalog files point to, as
//! `document` records.
//!
//! - A `backstage.io/techdocs-ref: dir:<path>` annotation names a TechDocs folder: `mkdocs.yml`
//!   beside a `docs` directory. Every Markdown page and image in it becomes a record, placed by
//!   the file's `nav`, or by directory when it has none.
//! - A `backstage.io/adr-location: <path>` annotation names a folder of decision records. Its pages
//!   become records under `decisions/`, unless the TechDocs folder already has them.
//! - An API's `spec.definition`, written inline or as `$text: ./openapi.yaml`, is one record.
//!
//! `readmes: true` adds the `README.md` beside a catalog file that declares one component.
//!
//! Files are read as they are written; MkDocs and its plugins never run. A path that leaves the
//! repository, through `..` or a link, is skipped, and no address in a catalog file is fetched.

use crate::backstage::Known;
use crate::hosts::Want;
use crate::watch::Watch;
use crate::{GitFiles, catalog_kind, escaped, yaml_documents};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use seikika_connect::sdk::Out;
use seikika_connector_backstage::model::EntityRef;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The record kind.
pub const KIND: &str = "document";
/// Where an API's definition sits among its entity's documents.
const DEFINITION: &str = "api-definition";
/// Where an entity's decision records sit among its documents, and the heading they share.
const DECISIONS: (&str, &str) = ("decisions/", "Decisions");
const README: &str = "README.md";
/// Positions of the pages that no `nav` places: a README opens the list, decisions follow the pages.
const FIRST: i64 = -1;
const AFTER_PAGES: i64 = 1_000_000;
const IMAGES: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "avif", "svg"];

/// Largest files read. A record must also fit in one protocol message of 8 MiB.
const MAX_PAGE: u64 = 1 << 20;
const MAX_IMAGE: u64 = 2 << 20;
const MAX_DEFINITION: u64 = 3 << 20;
/// Longest navigation title kept, in characters, and deepest section. Every page of a section
/// repeats its titles.
const MAX_TITLE: usize = 200;
const MAX_SECTIONS: usize = 16;
/// Most files read for one entity.
const MAX_FILES: usize = 5000;

/// A document found in a repository, before its content is read.
#[derive(Debug, Clone)]
struct Found {
    id: String,
    /// The record without `content`.
    data: Value,
    content: Content,
}

#[derive(Debug, Clone)]
pub(crate) enum Content {
    Inline(String),
    File { path: String, limit: u64 },
}

/// Why a file could not be read.
pub(crate) enum ReadError {
    /// This file will not do: it is too large. The read goes on without it.
    File(String),
    /// The file is there, and what it holds is not known. Its documents are kept.
    Unread(String),
    /// The source did not answer. The read fails, or its documents would look deleted.
    Source(String),
}

/// The files under a folder.
pub(crate) struct Under {
    pub(crate) paths: Vec<String>,
    /// Whether the host listed only part of them.
    pub(crate) partial: bool,
    /// Why a folder of the checkout could not be listed.
    pub(crate) problem: Option<String>,
}

/// One repository's files: paths under a directory, and their bytes.
pub(crate) struct Files<'a> {
    source: &'a GitFiles,
    repo: String,
    /// Whether GitHub listed only part of the files.
    partial: bool,
    /// From GitHub: every file's blob id and size. Empty for a local checkout, read from disk.
    blobs: Blobs,
}

/// Files by path, each with its blob id and size.
type Blobs = BTreeMap<String, (String, u64)>;

impl<'a> Files<'a> {
    /// The repository's files, all of them: a missing entity would look deleted.
    pub(crate) async fn list(source: &'a GitFiles, repo: &str) -> Result<Self, String> {
        let files = Self::known(source, repo).await?;
        if files.partial {
            return Err(Self::too_many(repo));
        }
        Ok(files)
    }

    pub(crate) fn too_many(repo: &str) -> String {
        format!(
            "{repo}: its files are listed only in part, so patterns there cannot be read; name its \
             descriptor files in `paths`"
        )
    }

    /// Who lists the files, for a message.
    pub(crate) fn lister(&self) -> &'static str {
        if self.source.remote.is_some() {
            "the host"
        } else {
            "GitHub"
        }
    }

    /// The repository's files, as far as GitHub lists them.
    pub(crate) async fn known(source: &'a GitFiles, repo: &str) -> Result<Self, String> {
        let mut blobs = BTreeMap::new();
        let mut partial = false;
        if source.root.is_none() && source.remote.is_none() {
            (blobs, partial) = tree(source, repo, "HEAD").await?;
        }
        Ok(Files {
            source,
            repo: repo.to_owned(),
            partial,
            blobs,
        })
    }

    /// Files under `dir`, in path order, without hidden ones, and why some may be missing.
    pub(crate) async fn under(&self, dir: &str) -> Result<Under, String> {
        if let Some(remote) = &self.source.remote {
            let listing = remote.under(&self.repo, dir).await?;
            return Ok(Under {
                paths: listing.paths(dir),
                partial: listing.partial,
                problem: None,
            });
        }
        let mut paths = Vec::new();
        let mut problem = None;
        let mut partial = self.partial;
        if let Some(root) = &self.source.root {
            let base = root.join(&self.repo);
            self.source.watch.saw_in(&base, &base.join(dir));
            let found = match std::fs::metadata(base.join(dir)) {
                Ok(_) if !inside(&base, &base.join(dir)) => Ok(()),
                Ok(_) => walk(&self.source.watch, &base, dir, &mut paths),
                Err(e) if is_absent(&e) => Ok(()),
                Err(e) => Err(format!("{dir}: {e}")),
            };
            problem = found.err().map(|e| format!("{}/{e}", self.repo));
        } else {
            let prefix = join(dir, "");
            // A folder of a repository with too many files can still be listed by itself.
            let mut own = BTreeMap::new();
            if partial && !dir.is_empty() {
                let at = format!("HEAD:{}", escaped(dir));
                (own, partial) = tree(self.source, &self.repo, &at).await?;
                own = own.into_iter().map(|(p, b)| (join(dir, &p), b)).collect();
            }
            let blobs = if own.is_empty() { &self.blobs } else { &own };
            paths.extend(
                blobs
                    .keys()
                    .filter(|p| p.starts_with(&prefix) && !p[prefix.len()..].contains("/."))
                    .filter(|p| !p[prefix.len()..].starts_with('.'))
                    .cloned(),
            );
        }
        paths.sort();
        Ok(Under {
            paths,
            partial,
            problem,
        })
    }

    /// Whether the repository has the page `path`.
    async fn has_page(&self, path: &str) -> Result<bool, String> {
        if let Some(remote) = &self.source.remote {
            return match remote.file(&self.repo, path, MAX_PAGE).await {
                Ok(found) => Ok(found.is_some()),
                Err(ReadError::File(_) | ReadError::Unread(_)) => Ok(true),
                Err(ReadError::Source(e)) => Err(e),
            };
        }
        if self.partial && !self.has(path) {
            let asked = self.source.contents(&self.repo, path).await?;
            return Ok(asked.is_some());
        }
        Ok(self.has(path))
    }

    /// Whether the checkout, or what GitHub lists, has `path`, a file.
    fn has(&self, path: &str) -> bool {
        let Some(root) = &self.source.root else {
            return self.blobs.contains_key(path);
        };
        let base = root.join(&self.repo);
        let file = base.join(path);
        self.source.watch.saw_in(&base, &file);
        file.is_file() && inside(&base, &file)
    }

    /// A file's bytes, or `None` when it does not exist.
    async fn read(&self, path: &str, limit: u64) -> Result<Option<Vec<u8>>, ReadError> {
        if let Some(remote) = &self.source.remote {
            let bytes = remote.file(&self.repo, path, limit).await?;
            return Ok(bytes.map(|b| b.to_vec()));
        }
        let too_large =
            |size: u64| ReadError::File(format!("{path} has {size} bytes, more than {limit}"));
        if let Some(root) = &self.source.root {
            let base = root.join(&self.repo);
            let file = base.join(path);
            self.source.watch.saw_in(&base, &file);
            let meta = match std::fs::metadata(&file) {
                Ok(meta) => meta,
                Err(e) if is_absent(&e) => return Ok(None),
                Err(e) => return Err(ReadError::Unread(format!("{path}: {e}"))),
            };
            if !meta.is_file() || !inside(&base, &file) {
                return Ok(None);
            }
            if meta.len() > limit {
                return Err(too_large(meta.len()));
            }
            return std::fs::read(&file)
                .map(Some)
                .map_err(|e| ReadError::Unread(format!("{path}: {e}")));
        }
        let Some((sha, size)) = self.blobs.get(path) else {
            if !self.partial {
                return Ok(None);
            }
            // It may still be there. This way of asking says so for one file at a time.
            let file = self.source.contents(&self.repo, path).await;
            let bytes = file.map_err(ReadError::Source)?.map(|f| decoded(path, &f));
            return match bytes.transpose()?.flatten() {
                Some(bytes) if bytes.len() as u64 > limit => Err(too_large(bytes.len() as u64)),
                bytes => Ok(bytes),
            };
        };
        if *size > limit {
            return Err(too_large(*size));
        }
        let blob = self
            .source
            .get(&format!(
                "/repos/{}/{}/git/blobs/{sha}",
                self.source.org, self.repo
            ))
            .await
            .map_err(ReadError::Source)?;
        blob.map_or(Ok(None), |blob| decoded(path, &blob))
    }

    pub(crate) async fn text(&self, path: &str, limit: u64) -> Result<Option<String>, ReadError> {
        let bytes = self.read(path, limit).await?;
        Ok(bytes.map(|b| String::from_utf8_lossy(&b).into_owned()))
    }
}

/// The bytes of a `blob` or a file from GitHub, which wraps base64 in lines.
fn decoded(path: &str, file: &Value) -> Result<Option<Vec<u8>>, ReadError> {
    let Some(encoded) = file["content"].as_str() else {
        return Ok(None);
    };
    BASE64
        .decode(encoded.split_ascii_whitespace().collect::<String>())
        .map(Some)
        .map_err(|e| ReadError::Source(format!("{path}: {e}")))
}

/// Whether `file` is one of the repository's own files at `base`, once symbolic links are
/// followed. Git's directory is not: its configuration can hold the checkout's credentials.
pub(crate) fn inside(base: &Path, file: &Path) -> bool {
    let (Ok(base), Ok(file)) = (base.canonicalize(), file.canonicalize()) else {
        return false;
    };
    file.strip_prefix(base).is_ok_and(|path| {
        path.components()
            .all(|part| !part.as_os_str().eq_ignore_ascii_case(".git"))
    })
}

/// Whether nothing is there that can be read, such as a link that leads to itself. A refused
/// permission or a failing disk leaves open what is there.
pub(crate) fn is_absent(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::{PermissionDenied, StaleNetworkFileHandle, TimedOut};
    const INPUT_OUTPUT: i32 = 5;
    !matches!(
        e.kind(),
        PermissionDenied | StaleNetworkFileHandle | TimedOut
    ) && e.raw_os_error() != Some(INPUT_OUTPUT)
}

/// Collect the files under `dir`, and return the first problem that may have hidden some. Links
/// are not followed, so a loop cannot trap the walk.
fn walk(watch: &Watch, base: &Path, dir: &str, out: &mut Vec<String>) -> Result<(), String> {
    watch.saw(&base.join(dir));
    let failed = |e: std::io::Error| format!("{dir}: {e}");
    let entries = match std::fs::read_dir(base.join(dir)) {
        Ok(entries) => entries,
        Err(e) if is_absent(&e) => return Ok(()),
        Err(e) => return Err(failed(e)),
    };
    let mut whole = Ok(());
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                whole = whole.and(Err(failed(e)));
                continue;
            }
        };
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let path = join(dir, &name);
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => whole = whole.and(walk(watch, base, &path, out)),
            Ok(kind) if kind.is_file() => out.push(path),
            _ => {}
        }
    }
    whole
}

/// `name` under `dir`, where an empty `dir` is the repository itself.
fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

/// `to`, relative to `dir`, as a path within the repository; `None` when it leaves it, or holds
/// characters that a URL reads differently.
pub(crate) fn within(dir: &str, to: &str) -> Option<String> {
    if to.starts_with('/') || to.contains('\\') || to.contains(char::is_control) {
        return None;
    }
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for part in to.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

pub(crate) fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn extension(path: &str) -> String {
    path.rsplit_once('.')
        .map_or(String::new(), |(_, e)| e.to_ascii_lowercase())
}

/// Whether `repo` is the repository that holds the entity `doc` declares.
fn holds(known: &Known, repo: &str, doc: &Value) -> bool {
    EntityRef::of(doc).and_then(|r| known.get(&r.canonical()).map(String::as_str)) == Some(repo)
}

/// The files of a tree on GitHub by path, each with its blob id and size, and whether there are
/// more than GitHub lists.
async fn tree(source: &GitFiles, repo: &str, at: &str) -> Result<(Blobs, bool), String> {
    let url = format!("/repos/{}/{repo}/git/trees/{at}?recursive=1", source.org);
    let Some(tree) = source.get(&url).await? else {
        return Ok(Default::default());
    };
    let mut blobs = BTreeMap::new();
    for entry in tree["tree"].as_array().into_iter().flatten() {
        // A symbolic link is also a blob; its content is a path, not a document.
        if entry["type"] == "blob"
            && entry["mode"] != "120000"
            && let (Some(path), Some(sha)) = (entry["path"].as_str(), entry["sha"].as_str())
        {
            let size = entry["size"].as_u64().unwrap_or(0);
            blobs.insert(path.to_owned(), (sha.to_owned(), size));
        }
    }
    Ok((blobs, tree["truncated"] == true))
}

/// Emit the documents of `repo`: all of them, or only the ids in `wanted`. Returns the ids sent.
/// With `known`, only for the entities this repository holds, so a second repository that
/// declares an entity cannot add pages to it.
pub async fn emit(
    source: &GitFiles,
    repo: &str,
    wanted: Option<&BTreeSet<&str>>,
    known: Option<&Known>,
    out: &mut Out,
) -> Result<BTreeSet<String>, String> {
    let mut sent = BTreeSet::new();
    let mut files = None;
    for (path, text) in &source.catalog_files(repo, out).await? {
        if let Some(why) = source.problem(text) {
            source.broken(repo, path, &why, out);
        }
        let docs = yaml_documents(text);
        let component = |doc: &&Value| catalog_kind(doc).as_deref() == Some("component");
        // Beside a file that declares several components, a README is about none in particular.
        let has_readme = source.readmes && docs.iter().filter(component).count() == 1;
        for doc in docs {
            let Some(kind) = catalog_kind(&doc) else {
                continue;
            };
            let readme = has_readme && kind == "component";
            if !has_documents(&doc) && !readme {
                continue;
            }
            if known.is_some_and(|known| !holds(known, repo, &doc)) {
                continue;
            }
            // List the repository's files once, and only when an entity has documents.
            if files.is_none() {
                files = Some(Files::known(source, repo).await?);
            }
            let files = files.as_ref().expect("opened above");
            let owner = source.doc_id(repo, path, &kind, &doc);
            let mut documents = find(files, path, &kind, &owner, &doc, out).await?;
            if readme {
                add_readme(
                    files,
                    path,
                    &owner,
                    &entity(files, &kind, &doc),
                    &mut documents,
                )
                .await?;
            }
            warm(files, wanted, &documents).await?;
            for found in documents {
                if wanted.is_some_and(|w| !w.contains(found.id.as_str()))
                    || sent.contains(&found.id)
                {
                    continue;
                }
                if let Some(data) = with_content(files, &found, out).await? {
                    out.record(KIND, &found.id, data);
                    sent.insert(found.id);
                }
            }
        }
    }
    Ok(sent)
}

/// With a `host`, read the files of these documents ahead, several at once.
async fn warm(
    files: &Files<'_>,
    wanted: Option<&BTreeSet<&str>>,
    documents: &[Found],
) -> Result<(), String> {
    let Some(remote) = &files.source.remote else {
        return Ok(());
    };
    let asked = documents
        .iter()
        .filter(|d| wanted.is_none_or(|w| w.contains(d.id.as_str())));
    let reads = asked.filter_map(|d| match &d.content {
        Content::File { path, limit } => Some(Want::File(files.repo.clone(), path.clone(), *limit)),
        Content::Inline(_) => None,
    });
    remote.warm(reads.collect()).await
}

fn techdocs_ref(doc: &Value) -> Option<&str> {
    doc["metadata"]["annotations"]["backstage.io/techdocs-ref"].as_str()
}

fn adr_location(doc: &Value) -> Option<&str> {
    doc["metadata"]["annotations"]["backstage.io/adr-location"].as_str()
}

fn has_documents(doc: &Value) -> bool {
    techdocs_ref(doc).is_some()
        || adr_location(doc).is_some()
        || !doc["spec"]["definition"].is_null()
}

/// What every document's record says about its entity.
fn entity(files: &Files<'_>, kind: &str, doc: &Value) -> Value {
    let name = doc["metadata"]["name"].as_str().unwrap_or_default();
    let namespace = doc["metadata"]["namespace"].as_str().unwrap_or("default");
    json!({"repo": files.repo, "entityKind": kind, "namespace": namespace, "name": name})
}

/// The README beside `catalog`, unless a page has its place.
async fn add_readme(
    files: &Files<'_>,
    catalog: &str,
    owner: &str,
    base: &Value,
    found: &mut Vec<Found>,
) -> Result<(), String> {
    if found.iter().any(|f| f.data["path"] == README) {
        return Ok(());
    }
    let path = join(parent(catalog), README);
    if !files.has_page(&path).await? {
        return Ok(());
    }
    let mut data = base.clone();
    data["position"] = FIRST.into();
    data["title"] = "README".into();
    found.push(page(files, owner, data, README, "markdown", path));
    Ok(())
}

/// The documents one catalog entity points to.
async fn find(
    files: &Files<'_>,
    catalog: &str,
    kind: &str,
    owner: &str,
    doc: &Value,
    out: &mut Out,
) -> Result<Vec<Found>, String> {
    let base = entity(files, kind, doc);
    let mut found = Vec::new();
    if let Some(content) = definition(&files.repo, catalog, doc, out) {
        let mut data = base.clone();
        data["path"] = DEFINITION.into();
        let openapi = doc["spec"]["type"] == "openapi";
        data["format"] = if openapi { "openapi" } else { "text" }.into();
        found.push(Found {
            id: format!("{owner}!{DEFINITION}"),
            data,
            content,
        });
    }
    if let Some(reference) = techdocs_ref(doc) {
        let dir = reference
            .strip_prefix("dir:")
            .and_then(|dir| within(parent(catalog), dir));
        match dir {
            Some(dir) => found.extend(techdocs(files, &dir, owner, &base, out).await?),
            None => out.log(
                "warn",
                &format!(
                    "{}/{catalog}: techdocs-ref {reference} is not a `dir:` path in the repository",
                    files.repo
                ),
            ),
        }
    }
    if let Some(location) = adr_location(doc) {
        match adr_folder(files, catalog, location) {
            Some(dir) => decisions(files, &dir, owner, &base, &mut found, out).await?,
            None => out.log(
                "warn",
                &format!(
                    "{}/{catalog}: adr-location {location} is not a path in the repository",
                    files.repo
                ),
            ),
        }
    }
    Ok(found)
}

/// The folder an `adr-location` names: a path beside the catalog file, or the address of a folder
/// of this repository on its host, which Backstage's plugin also takes.
fn adr_folder(files: &Files<'_>, catalog: &str, location: &str) -> Option<String> {
    if !location.contains("://") {
        return within(parent(catalog), location);
    }
    if let Some(remote) = &files.source.remote {
        return within("", &remote.folder(&files.repo, location)?);
    }
    let url = reqwest::Url::parse(location).ok()?;
    let here = [files.source.org.as_str(), &files.repo];
    let mut parts = url.path_segments()?.filter(|p| !p.is_empty());
    let same = url.host_str() == Some("github.com")
        && here
            .iter()
            .all(|name| parts.next().is_some_and(|p| p.eq_ignore_ascii_case(name)))
        && matches!(parts.next(), Some("tree" | "blob"));
    // The branch: files are read from the default one, whichever is named.
    parts.next().filter(|_| same)?;
    within("", &parts.collect::<Vec<_>>().join("/"))
}

/// Add the decision records in `dir` that are not among the pages already found.
async fn decisions(
    files: &Files<'_>,
    dir: &str,
    owner: &str,
    base: &Value,
    found: &mut Vec<Found>,
    out: &mut Out,
) -> Result<(), String> {
    let prefix = join(dir, "");
    let known: BTreeSet<String> = found
        .iter()
        .filter_map(|f| match &f.content {
            Content::File { path, .. } => Some(path.clone()),
            Content::Inline(_) => None,
        })
        .collect();
    let listed = folder(files, dir, out).await?;
    let paths = listed.into_iter().filter(|p| !known.contains(p));
    for (at, file) in paths.take(MAX_FILES).enumerate() {
        let Some(format) = format_of(&file) else {
            continue;
        };
        let mut data = base.clone();
        data["section"] = json!([DECISIONS.1]);
        data["position"] = (AFTER_PAGES + at as i64).into();
        let path = format!("{}{}", DECISIONS.0, &file[prefix.len()..]);
        found.push(page(files, owner, data, &path, format, file));
    }
    Ok(())
}

/// The files under `dir`. What cannot be listed is reported, and no document is removed.
async fn folder(files: &Files<'_>, dir: &str, out: &mut Out) -> Result<Vec<String>, String> {
    let found = files.under(dir).await?;
    if let Some(why) = found.problem {
        files.source.unread_documents(&why, out);
    }
    if found.partial {
        let (repo, lister) = (&files.repo, files.lister());
        let why = format!("{repo}/{dir}: {lister} lists only part of this folder's files");
        files.source.unread_documents(&why, out);
    }
    Ok(found.paths)
}

/// How a file of a documentation folder is shown, if it is.
fn format_of(path: &str) -> Option<&'static str> {
    match extension(path).as_str() {
        "md" | "markdown" => Some("markdown"),
        e if IMAGES.contains(&e) => Some("image"),
        _ => None,
    }
}

/// The document at `path` among an entity's documents, whose content is `file`.
fn page(
    files: &Files<'_>,
    owner: &str,
    mut data: Value,
    path: &str,
    format: &str,
    file: String,
) -> Found {
    data["path"] = path.into();
    data["format"] = format.into();
    if let Some(web) = files.source.web_url(&files.repo, &file) {
        data["source"] = web.into();
    }
    let image = format == "image";
    Found {
        id: format!("{owner}!{path}"),
        data,
        content: Content::File {
            path: file,
            limit: if image { MAX_IMAGE } else { MAX_PAGE },
        },
    }
}

/// An API's definition: inline, or a file named by a `$text`, `$yaml`, `$json` or similar key.
pub(crate) fn definition(repo: &str, catalog: &str, doc: &Value, out: &mut Out) -> Option<Content> {
    let given = &doc["spec"]["definition"];
    if let Some(text) = given.as_str() {
        return Some(Content::Inline(text.to_owned()));
    }
    let (key, target) = given.as_object()?.iter().next()?;
    let target = target.as_str().filter(|_| key.starts_with('$'))?;
    let path = (!target.contains("://"))
        .then(|| within(parent(catalog), target))
        .flatten();
    if path.is_none() {
        out.log(
            "warn",
            &format!("{repo}/{catalog}: definition {target} is not a path in the repository"),
        );
    }
    path.map(|path| Content::File {
        path,
        limit: MAX_DEFINITION,
    })
}

/// Where a page sits in the navigation.
#[derive(Debug, Clone, Default, PartialEq)]
struct Place {
    title: Option<String>,
    section: Vec<String>,
}

/// The TechDocs folder's configuration; null, with a warning, when it cannot be read.
async fn mkdocs(
    files: &Files<'_>,
    dir: &str,
    out: &mut Out,
) -> Result<serde_norway::Value, String> {
    for name in ["mkdocs.yml", "mkdocs.yaml"] {
        let path = join(dir, name);
        let text = match files.text(&path, MAX_PAGE).await {
            Ok(Some(text)) => text,
            Ok(None) => continue,
            Err(ReadError::File(e)) => {
                out.log("warn", &format!("{}: {e}", files.repo));
                continue;
            }
            // It may name another folder than `docs`.
            Err(ReadError::Unread(e)) => {
                let why = format!("{}: {e}", files.repo);
                files.source.unread_documents(&why, out);
                continue;
            }
            Err(ReadError::Source(e)) => return Err(e),
        };
        return Ok(serde_norway::from_str(&text).unwrap_or_else(|e| {
            let problem = format!("not valid YAML, so its nav is not used: {e}");
            out.log("warn", &format!("{}/{path}: {problem}", files.repo));
            serde_norway::Value::Null
        }));
    }
    Ok(serde_norway::Value::Null)
}

/// Add where the navigation puts `path`, if it does.
fn set_place(data: &mut Value, nav: &[(String, Place)], path: &str) {
    let Some(position) = nav.iter().position(|(p, _)| p == path) else {
        return;
    };
    let place = &nav[position].1;
    data["position"] = position.into();
    data["section"] = place.section.clone().into();
    if let Some(title) = &place.title {
        data["title"] = title.as_str().into();
    }
}

/// Every page and image of the TechDocs folder `dir`.
async fn techdocs(
    files: &Files<'_>,
    dir: &str,
    owner: &str,
    base: &Value,
    out: &mut Out,
) -> Result<Vec<Found>, String> {
    let config = mkdocs(files, dir, out).await?;
    let docs_dir = config
        .get("docs_dir")
        .and_then(|d| d.as_str())
        .unwrap_or("docs");
    let Some(docs) = within(dir, docs_dir) else {
        out.log(
            "warn",
            &format!(
                "{}: docs_dir {docs_dir} is outside the repository",
                files.repo
            ),
        );
        return Ok(Vec::new());
    };
    let prefix = join(&docs, "");
    let mut paths = folder(files, &docs, out).await?;
    if paths.len() > MAX_FILES {
        out.log(
            "warn",
            &format!(
                "{}/{docs}: only the first {MAX_FILES} files are read",
                files.repo
            ),
        );
        paths.truncate(MAX_FILES);
    }
    let paths: Vec<&str> = paths.iter().map(|p| &p[prefix.len()..]).collect();
    let nav = match config.get("nav").and_then(|n| n.as_sequence()) {
        Some(items) => {
            let mut nav = Vec::new();
            navigation(items, &mut Vec::new(), &mut nav);
            nav
        }
        None => by_directory(&paths),
    };
    let mut found = Vec::new();
    for path in paths {
        let Some(format) = format_of(path) else {
            continue;
        };
        let mut data = base.clone();
        set_place(&mut data, &nav, path);
        found.push(page(
            files,
            owner,
            data,
            path,
            format,
            format!("{prefix}{path}"),
        ));
    }
    Ok(found)
}

/// MkDocs' `nav`: a page, `Title: page`, or `Section:` with a list. Links elsewhere are left out.
fn navigation(
    items: &[serde_norway::Value],
    section: &mut Vec<String>,
    out: &mut Vec<(String, Place)>,
) {
    for item in items {
        if let Some(path) = item.as_str() {
            out.push((
                path.trim_start_matches("./").to_owned(),
                Place {
                    title: None,
                    section: section.clone(),
                },
            ));
        }
        for (title, value) in item.as_mapping().into_iter().flatten() {
            let Some(title) = title.as_str() else {
                continue;
            };
            if let Some(path) = value.as_str() {
                out.push((
                    path.trim_start_matches("./").to_owned(),
                    Place {
                        title: Some(title.chars().take(MAX_TITLE).collect()),
                        section: section.clone(),
                    },
                ));
            } else if let Some(items) = value.as_sequence()
                && section.len() < MAX_SECTIONS
            {
                section.push(title.chars().take(MAX_TITLE).collect());
                navigation(items, section, out);
                section.pop();
            }
        }
    }
}

/// MkDocs' own order without a `nav`: each directory's index, its pages, then its directories.
fn by_directory(paths: &[&str]) -> Vec<(String, Place)> {
    let mut pages: Vec<&str> = paths
        .iter()
        .copied()
        .filter(|p| matches!(extension(p).as_str(), "md" | "markdown"))
        .collect();
    pages.sort_by_key(|path| {
        path.split('/')
            .enumerate()
            .map(|(at, part)| {
                let file = at == path.matches('/').count();
                let index = matches!(part.to_ascii_lowercase().as_str(), "index.md" | "readme.md");
                (!file, !index, part.to_owned())
            })
            .collect::<Vec<_>>()
    });
    pages
        .into_iter()
        .map(|path| {
            let section = parent(path)
                .split('/')
                .filter(|p| !p.is_empty())
                .map(heading)
                .collect();
            (
                path.to_owned(),
                Place {
                    title: None,
                    section,
                },
            )
        })
        .collect()
}

/// A directory's name as a heading: `getting-started` is `Getting started`.
fn heading(name: &str) -> String {
    let words = name.replace(['-', '_'], " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => words,
    }
}

/// The finished record; `None`, with a warning, when its file is missing or too large.
async fn with_content(
    files: &Files<'_>,
    found: &Found,
    out: &mut Out,
) -> Result<Option<Value>, String> {
    let mut data = found.data.clone();
    let (path, limit) = match &found.content {
        Content::Inline(text) => {
            data["content"] = text.as_str().into();
            return Ok(Some(data));
        }
        Content::File { path, limit } => (path, *limit),
    };
    if data["path"] == DEFINITION
        && let Some(web) = files.source.web_url(&files.repo, path)
    {
        data["source"] = web.into();
    }
    let content = if data["format"] == "image" {
        let bytes = files.read(path, limit).await;
        bytes.map(|b| b.map(|b| BASE64.encode(b)))
    } else {
        files.text(path, limit).await
    };
    match content {
        Ok(Some(content)) => {
            data["content"] = content.into();
            return Ok(Some(data));
        }
        Ok(None) => out.log("warn", &format!("{}/{path}: no such file", files.repo)),
        Err(ReadError::Source(e)) => return Err(e),
        Err(ReadError::File(e)) => out.log("warn", &format!("{}: {e}; skipped", files.repo)),
        Err(ReadError::Unread(e)) => {
            let why = format!("{}: {e}", files.repo);
            files.source.unread_documents(&why, out);
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A checkout at `<tmp>/web` holding `files`, removed when dropped.
    struct Checkout(PathBuf);

    impl Checkout {
        fn new(name: &str, files: &[(&str, &str)]) -> Self {
            let root = std::env::temp_dir()
                .join(format!("seikika-documents-{name}-{}", std::process::id()));
            for (path, text) in files {
                let file = root.join("web").join(path);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, text).unwrap();
            }
            Checkout(root)
        }

        fn source(&self) -> GitFiles {
            source(Some(self.0.clone()), String::new())
        }
    }

    impl Drop for Checkout {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn source(root: Option<PathBuf>, api: String) -> GitFiles {
        GitFiles {
            org: "acme".into(),
            paths: vec!["catalog-info.yaml".into()],
            files: Vec::new(),
            split: true,
            documents: true,
            readmes: false,
            backstage: None,
            state: Default::default(),
            told_skipped: false,
            told_without: BTreeSet::new(),
            unknown: false.into(),
            unknown_documents: false.into(),
            root,
            watch: Watch::default(),
            api,
            token: None,
            http: reqwest::Client::new(),
            remote: None,
        }
    }

    /// The document records of `web`, and the warnings logged on the way.
    async fn read(
        source: &GitFiles,
        wanted: Option<&[&str]>,
    ) -> Result<(Vec<Value>, Vec<String>), String> {
        let welcome = json!({"features": ["open"]});
        let mut opened = seikika_connect::sdk::Opened::refresh(&welcome, KIND, &[]).unwrap();
        let wanted = wanted.map(|ids| ids.iter().copied().collect());
        emit(source, "web", wanted.as_ref(), None, opened.out()).await?;
        let lines = opened.finish(Ok(()));
        let logs = lines.iter().filter(|m| m["type"] == "log");
        let logs = logs.map(|m| m["message"].as_str().unwrap().to_owned());
        let records = lines.iter().filter(|m| m["type"] == "record").cloned();
        Ok((records.collect(), logs.collect()))
    }

    fn component(reference: &str) -> String {
        format!(
            "kind: Component\nmetadata:\n  name: web\n  annotations:\n    \
             backstage.io/techdocs-ref: {reference}\n"
        )
    }

    fn paths(records: &[Value]) -> Vec<&str> {
        let paths = records.iter().map(|r| r["data"]["path"].as_str().unwrap());
        paths.collect()
    }

    #[tokio::test]
    async fn a_techdocs_folder_keeps_its_navigation() {
        let checkout = Checkout::new(
            "nav",
            &[
                ("catalog-info.yaml", &component("dir:./handbook")),
                (
                    "handbook/mkdocs.yml",
                    "docs_dir: pages\nemoji: !!python/name:material.to_svg\nnav:\n  - index.md\n  - Guides:\n    - Deploy: \
                     guides/deploy.md\n  - Elsewhere: https://example.com\n",
                ),
                ("handbook/pages/index.md", "# Web"),
                ("handbook/pages/guides/deploy.md", "# D"),
                ("handbook/pages/unlisted.md", "# U"),
                ("handbook/pages/logo.PNG", "png"),
                ("handbook/pages/notes.txt", "not a page"),
                ("handbook/pages/.draft.md", "hidden"),
            ],
        );
        let (records, logs) = read(&checkout.source(), None).await.unwrap();
        assert_eq!(logs, [""; 0]);
        assert_eq!(
            paths(&records),
            ["guides/deploy.md", "index.md", "logo.PNG", "unlisted.md"]
        );
        let deploy = &records[0];
        assert_eq!(
            deploy["externalId"],
            "git:acme/web/catalog-info.yaml#component:web!guides/deploy.md"
        );
        assert_eq!(
            deploy["data"],
            json!({"repo": "web", "entityKind": "component", "namespace": "default", "name": "web",
                "path": "guides/deploy.md", "format": "markdown", "title": "Deploy",
                "section": ["Guides"], "position": 1, "content": "# D"})
        );
        assert_eq!(records[2]["data"]["format"], "image");
        assert_eq!(records[2]["data"]["content"], BASE64.encode("png"));
        assert!(records[3]["data"].get("position").is_none());

        // A refresh reads only what it was asked for, and nothing a folder does not hold.
        let id = records[1]["externalId"].as_str().unwrap();
        let outside = "git:acme/web/catalog-info.yaml#component:web!../mkdocs.yml";
        let (records, _) = read(&checkout.source(), Some(&[id, outside]))
            .await
            .unwrap();
        assert_eq!(paths(&records), ["index.md"]);
    }

    #[tokio::test]
    async fn decisions_and_a_readme_join_the_pages() {
        let catalog = |location: &str| {
            format!(
                "kind: Component\nmetadata:\n  name: web\n  annotations:\n    \
                 backstage.io/techdocs-ref: dir:.\n    backstage.io/adr-location: {location}\n---\n\
                 kind: System\nmetadata: {{name: shop}}\n"
            )
        };
        let files = [
            ("catalog-info.yaml", &*catalog("adr")),
            ("README.md", "# Web"),
            ("docs/index.md", "# Pages"),
            ("docs/adr/0009-inside.md", "# Listed as a page"),
            ("adr/0001-use-rust.md", "# Use Rust"),
            ("adr/flow.png", "png"),
            ("adr/template.txt", "not a page"),
        ];
        let checkout = Checkout::new("decisions", &files);
        let mut git = checkout.source();
        git.readmes = true;
        let (records, logs) = read(&git, None).await.unwrap();
        assert_eq!(logs, [""; 0]);
        let expected = [
            "adr/0009-inside.md",
            "index.md",
            "decisions/0001-use-rust.md",
            "decisions/flow.png",
            "README.md",
        ];
        assert_eq!(paths(&records), expected);
        assert_eq!(records[2]["data"]["section"], json!(["Decisions"]));
        assert_eq!(records[4]["data"]["name"], "web");
        assert_eq!(records[4]["data"]["position"], -1);

        // The address of this repository's folder works; another repository's is refused.
        for (location, expected) in [
            ("https://github.com/acme/web/tree/main/adr", 4),
            ("https://github.com/acme/other/tree/main/adr", 2),
            ("../../elsewhere", 2),
        ] {
            let checkout = Checkout::new(
                "location",
                &[
                    ("catalog-info.yaml", &*catalog(location)),
                    ("docs/a.md", "# A"),
                    ("docs/b.md", "# B"),
                    ("adr/1.md", "# 1"),
                    ("adr/2.md", "# 2"),
                ],
            );
            let (records, logs) = read(&checkout.source(), None).await.unwrap();
            assert_eq!(records.len(), expected, "{location}");
            assert_eq!(
                logs.len(),
                usize::from(expected == 2),
                "{location}: {logs:?}"
            );
        }
    }

    #[test]
    fn without_a_nav_pages_follow_their_directories() {
        let order = by_directory(&[
            "b.md",
            "getting-started/z.md",
            "getting-started/index.md",
            "a.md",
            "index.md",
            "a.png",
        ]);
        let paths: Vec<&str> = order.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            paths,
            [
                "index.md",
                "a.md",
                "b.md",
                "getting-started/index.md",
                "getting-started/z.md"
            ]
        );
        assert_eq!(order[3].1.section, ["Getting started"]);
    }

    #[tokio::test]
    async fn definitions_are_read_inline_or_from_the_repository() {
        let api = |name: &str, definition: &str| {
            format!(
                "---\nkind: API\nmetadata: {{name: {name}}}\nspec:\n  type: openapi\n  \
                 definition: {definition}\n"
            )
        };
        let catalog = [
            api("inline", "'openapi: 3.0.0'"),
            api("file", "{$text: ./api/openapi.yaml}"),
            api("remote", "{$text: 'https://evil.example/openapi.yaml'}"),
            api("escape", "{$text: ../../secret.yaml}"),
            api("missing", "{$text: ./gone.yaml}"),
        ]
        .concat();
        let checkout = Checkout::new(
            "definitions",
            &[
                ("catalog-info.yaml", &catalog),
                ("api/openapi.yaml", "openapi: 3.1.0"),
            ],
        );
        std::fs::write(checkout.0.join("secret.yaml"), "secret").unwrap();
        let (records, logs) = read(&checkout.source(), None).await.unwrap();
        let read: Vec<_> = records
            .iter()
            .map(|r| {
                (
                    r["data"]["name"].as_str().unwrap(),
                    r["data"]["content"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            read,
            [("inline", "openapi: 3.0.0"), ("file", "openapi: 3.1.0")]
        );
        assert_eq!(logs.len(), 3, "{logs:?}");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn nothing_outside_the_repository_is_read() {
        for (name, reference, config) in [
            ("ref", "dir:../../other", ""),
            ("absolute", "dir:/etc", ""),
            ("url", "url:https://evil.example/tree/docs", ""),
            ("docs-dir", "dir:.", "docs_dir: ../../other\n"),
            ("links", "dir:.", ""),
        ] {
            let checkout = Checkout::new(
                name,
                &[
                    ("catalog-info.yaml", &component(&format!("'{reference}'"))),
                    ("mkdocs.yml", config),
                    ("docs/index.md", "# Web"),
                ],
            );
            let outside = checkout.0.join("other");
            std::fs::create_dir_all(&outside).unwrap();
            std::fs::write(outside.join("secret.md"), "secret").unwrap();
            let docs = checkout.0.join("web/docs");
            std::os::unix::fs::symlink(&outside, docs.join("folder")).unwrap();
            std::os::unix::fs::symlink(outside.join("secret.md"), docs.join("page.md")).unwrap();
            let (records, logs) = read(&checkout.source(), None).await.unwrap();
            if name == "links" {
                assert_eq!(paths(&records), ["index.md"]);
            } else {
                assert!(records.is_empty(), "{name}: {records:?}");
                assert_eq!(logs.len(), 1, "{name}: {logs:?}");
            }
        }
        // A docs folder that is itself a link out of the repository.
        let checkout = Checkout::new("linked", &[("catalog-info.yaml", &component("dir:."))]);
        std::fs::write(checkout.0.join("secret.md"), "secret").unwrap();
        std::os::unix::fs::symlink(&checkout.0, checkout.0.join("web/docs")).unwrap();
        assert!(read(&checkout.source(), None).await.unwrap().0.is_empty());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn gits_own_files_are_not_read() {
        for target in ["./.git/config", "./.GIT/config", "./linked.yaml"] {
            let api = format!(
                "kind: API\nmetadata: {{name: a}}\nspec: {{type: openapi, definition: {{$text: {target}}}}}"
            );
            let checkout = Checkout::new(
                "git",
                &[
                    ("catalog-info.yaml", &api),
                    (".git/config", "token"),
                    (".GIT/config", "token"),
                ],
            );
            let link = checkout.0.join("web/linked.yaml");
            std::os::unix::fs::symlink(".git/config", link).unwrap();
            let (records, logs) = read(&checkout.source(), None).await.unwrap();
            assert!(records.is_empty(), "{target}: {records:?}");
            assert_eq!(logs.len(), 1, "{target}: {logs:?}");
        }
    }

    #[tokio::test]
    async fn a_file_over_the_limit_is_skipped_with_a_warning() {
        let long = "x".repeat(MAX_PAGE as usize + 1);
        let checkout = Checkout::new(
            "limit",
            &[
                ("catalog-info.yaml", &component("dir:.")),
                ("docs/index.md", "# Web"),
                ("docs/long.md", &long),
            ],
        );
        let (records, logs) = read(&checkout.source(), None).await.unwrap();
        assert_eq!(paths(&records), ["index.md"]);
        assert!(logs[0].contains("docs/long.md"), "{logs:?}");
        // It is left out on purpose, so the read is complete.
        let read = resync(&mut checkout.source()).await;
        assert_eq!(read, (vec!["index.md".into()], vec![]));
    }

    /// Answer each request from `answers` by path, or with 404.
    fn github(answers: Vec<(&'static str, u16, Value)>) -> String {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let request = lines.next().unwrap().unwrap();
                while lines.next().is_some_and(|l| !l.unwrap().is_empty()) {}
                let path = request.split(' ').nth(1).unwrap();
                let found = answers.iter().find(|(p, ..)| *p == path);
                let (status, body) = found.map_or((404, json!({})), |(_, s, b)| (*s, b.clone()));
                let body = body.to_string();
                write!(
                    stream,
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: \
                     {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        url
    }

    #[test]
    fn a_page_from_github_names_its_source() {
        let github = source(None, "https://api.github.com".into());
        assert_eq!(
            github.web_url("web", "docs/a b.md").as_deref(),
            Some("https://github.com/acme/web/blob/HEAD/docs/a%20b.md")
        );
        assert_eq!(
            source(None, "https://ghe.example/api".into()).web_url("web", "x"),
            None
        );
    }

    #[tokio::test]
    async fn from_github_a_large_file_is_read_whole() {
        let answers = vec![
            (
                "/repos/acme/web/contents/catalog-info.yaml",
                200,
                json!({"encoding": "none", "content": "", "sha": "f00"}),
            ),
            (
                "/repos/acme/web/git/blobs/f00",
                200,
                json!({"encoding": "base64", "content": BASE64.encode("kind: Group")}),
            ),
        ];
        let source = source(None, github(answers));
        let text = source.read("web", "catalog-info.yaml").await.unwrap();
        assert_eq!(text.as_deref(), Some("kind: Group"));
    }

    #[tokio::test]
    async fn from_github_a_failed_read_fails_instead_of_looking_deleted() {
        let catalog = json!({"content": BASE64.encode(component("dir:."))});
        let tree = json!({"tree": [
            {"type": "blob", "mode": "100644", "path": "docs/index.md", "sha": "a1", "size": 5},
            {"type": "blob", "mode": "120000", "path": "docs/link.md", "sha": "b2", "size": 9},
            {"type": "blob", "mode": "100644", "path": "src/x.md", "sha": "c3", "size": 1},
        ]});
        let answers = |status| {
            vec![
                (
                    "/repos/acme/web/contents/catalog-info.yaml",
                    200,
                    catalog.clone(),
                ),
                (
                    "/repos/acme/web/git/trees/HEAD?recursive=1",
                    200,
                    tree.clone(),
                ),
                (
                    "/repos/acme/web/git/blobs/a1",
                    status,
                    json!({"content": "IyBX\nZWI="}),
                ),
            ]
        };
        let (records, _) = read(&source(None, github(answers(200))), None)
            .await
            .unwrap();
        assert_eq!(paths(&records), ["index.md"]);
        assert_eq!(records[0]["data"]["content"], "# Web");
        assert!(
            read(&source(None, github(answers(500))), None)
                .await
                .is_err()
        );
    }

    /// The paths of the documents in a full read, and what it says it could not read. What it does
    /// not say must be nothing when the read counts as complete.
    async fn resync(source: &mut GitFiles) -> (Vec<String>, Vec<String>) {
        use seikika_connect::sdk::{Opened, Source as _};
        let kinds = ["component", KIND];
        let mut opened = Opened::resync(&json!({"features": ["open"]}), &kinds).unwrap();
        let command = json!({"command": "resync", "kinds": kinds});
        let result = source.handle(&command, opened.out()).await;
        let lines = opened.finish(result);
        let of = |ty: &'static str| lines.iter().filter(move |m| m["type"] == ty);
        let text = |v: &Value| v.as_str().unwrap().to_owned();
        let errors = of("complete").flat_map(|m| m["errors"].as_array().cloned());
        let unread: Vec<_> = errors.flatten().map(|e| text(&e["message"])).collect();
        let closed: Vec<_> = of("snapshot_complete").map(|m| text(&m["kind"])).collect();
        // Entities do not wait for documents.
        assert!(closed.contains(&"component".into()), "{lines:?}");
        assert_eq!(closed.contains(&KIND.into()), unread.is_empty());
        let pages = of("record").filter(|m| m["kind"] == KIND);
        (pages.map(|m| text(&m["data"]["path"])).collect(), unread)
    }

    #[tokio::test]
    async fn from_github_a_folder_of_a_large_repository_is_listed_by_itself() {
        let file = |text: &str| json!({"content": BASE64.encode(text)});
        let answers = |truncated| {
            let page = json!({"type": "blob", "mode": "100644", "path": "index.md", "sha": "a1"});
            let folder = json!({"tree": [page], "truncated": truncated});
            github(vec![
                (
                    "/orgs/acme/repos?per_page=100&page=1",
                    200,
                    json!([{"name": "web"}]),
                ),
                (
                    "/repos/acme/web/contents/catalog-info.yaml",
                    200,
                    file(&component("dir:.")),
                ),
                (
                    "/repos/acme/web/git/trees/HEAD?recursive=1",
                    200,
                    json!({"tree": [], "truncated": true}),
                ),
                (
                    "/repos/acme/web/git/trees/HEAD:docs?recursive=1",
                    200,
                    folder,
                ),
                ("/repos/acme/web/contents/docs/index.md", 200, file("# Web")),
                ("/repos/acme/web/contents/README.md", 200, file("# Read me")),
            ])
        };
        let mut large = source(None, answers(false));
        large.readmes = true;
        let (pages, unread) = resync(&mut large).await;
        assert_eq!(
            (pages, unread),
            (vec!["index.md".into(), README.into()], vec![])
        );
        // One folder with too many files.
        let (pages, unread) = resync(&mut source(None, answers(true))).await;
        assert_eq!(pages, ["index.md"]);
        assert!(
            unread[0].contains("web/docs: GitHub lists only part"),
            "{unread:?}"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_page_that_cannot_be_read_is_not_taken_for_deleted() {
        use std::os::unix::fs::PermissionsExt;
        let checkout = Checkout::new(
            "unread",
            &[
                ("catalog-info.yaml", &component("dir:.")),
                ("mkdocs.yml", "docs_dir: pages\n"),
                ("pages/index.md", "# Web"),
                ("pages/other.md", "# Other"),
            ],
        );
        let mut source = checkout.source();
        let whole = (vec!["index.md".into(), "other.md".into()], vec![]);
        assert_eq!(resync(&mut source).await, whole);
        for name in ["pages/other.md", "mkdocs.yml"] {
            let file = checkout.0.join("web").join(name);
            let mode = |mode| std::fs::set_permissions(&file, PermissionsExt::from_mode(mode));
            mode(0o000).unwrap();
            // The administrator may read every file.
            let refused = std::fs::read(&file).is_err();
            let (_, unread) = resync(&mut source).await;
            mode(0o644).unwrap();
            assert!(!refused || unread[0].contains(name), "{unread:?}");
        }
        assert_eq!(resync(&mut source).await, whole);
    }

    #[tokio::test]
    async fn from_github_a_location_costs_no_other_repository_its_read() {
        let file = |text: &str| json!({"content": BASE64.encode(text)});
        let location = "kind: Location\nspec: {targets: ['a/*.yaml', gone.yaml, b.yaml, \
                        '%2e%2e/%2e%2e/secret/contents/c.yaml', \
                        \".\t./.\t./secret/contents/c.yaml\"]}\n";
        let answers = vec![
            (
                "/repos/acme/web/contents/catalog-info.yaml",
                200,
                file(location),
            ),
            (
                "/repos/acme/web/git/trees/HEAD?recursive=1",
                200,
                json!({"tree": [], "truncated": true}),
            ),
            (
                "/repos/acme/web/git/trees/HEAD:a?recursive=1",
                200,
                json!({"tree": [], "truncated": true}),
            ),
            ("/repos/acme/web/contents/b.yaml", 200, file("kind: API")),
            (
                "/repos/acme/secret/contents/c.yaml",
                200,
                file("kind: Group"),
            ),
        ];
        let mut source = source(None, github(answers));
        let found = crate::backstage::Descriptors::read(&source, "web").await;
        let found = found.unwrap();
        let read: Vec<_> = found.files.keys().map(String::as_str).collect();
        assert_eq!(read, ["b.yaml", "catalog-info.yaml"]);
        // What it named before is not known to be gone.
        let said = &found.unread["a/*.yaml"];
        assert!(said.contains("a/*.yaml is not followed"), "{said}");
        assert!(found.indexes.contains("a/*.yaml") && found.is_cut);
        assert_eq!(
            found.missing["gone.yaml"],
            "web/gone.yaml: no such file, but catalog-info.yaml names it"
        );

        // A pattern of the operator's is another matter.
        source.paths = vec!["**/catalog-info.yaml".into()];
        assert!(
            crate::backstage::Descriptors::read(&source, "web")
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn from_github_a_repository_without_commits_has_no_files() {
        let tree = "/repos/acme/web/git/trees/HEAD?recursive=1";
        let source = source(None, github(vec![(tree, 409, json!({}))]));
        assert!(Files::list(&source, "web").await.is_ok());
    }
}
