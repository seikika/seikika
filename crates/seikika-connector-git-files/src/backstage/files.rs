//! Which files of a repository are descriptors: those `paths` names or matches, and those their
//! `Location` entities add.

use super::{Catalog, DEFAULT_KINDS, Dead, documents};
use crate::GitFiles;
use crate::documents::{Files, ReadError, parent, within};
use crate::hosts::Want;
use globset::{GlobBuilder, GlobMatcher};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Largest descriptor file read from a checkout, or through a glob or a `Location`. An export of
/// a large organization is one file of several megabytes.
pub const MAX_DESCRIPTOR: u64 = 8 << 20;
/// Most descriptor files read from one repository, which bounds a `Location` that names many.
const MAX_FILES: usize = 2000;
/// Most text kept of one repository's descriptor files, in bytes.
const MAX_TEXT: usize = 64 << 20;
/// Most problems reported for one repository.
const MAX_PROBLEMS: usize = 100;
/// Characters that make a path a pattern.
const GLOB: [char; 4] = ['*', '?', '[', '{'];

/// A matcher whose `*` stays within a directory and whose `**` does not, as in Backstage's
/// discovery patterns.
pub fn glob(pattern: &str) -> Result<GlobMatcher, String> {
    GlobBuilder::new(pattern)
        .literal_separator(true)
        .build()
        .map(|g| g.compile_matcher())
        .map_err(|e| format!("{pattern}: {e}"))
}

/// Check the globs of `paths` when the connector starts.
pub fn check_paths(paths: &[String]) -> Result<(), String> {
    for path in paths {
        let pattern = within("", path.trim_start_matches('/'));
        glob(&pattern.ok_or(format!("`paths`: {path} leaves the repository"))?)
            .map_err(|e| format!("`paths`: {e}"))?;
    }
    Ok(())
}

/// What the configured `paths` first ask of a repository on a `host`: each file, and the folder
/// that holds what a pattern can match.
pub fn first_reads(repo: &str, paths: &[String]) -> Vec<Want> {
    let paths = paths.iter();
    let paths = paths.filter_map(|p| within("", p.trim_start_matches('/')));
    let reads = paths.map(|path| match path.find(GLOB) {
        Some(first) => Want::Folder(repo.to_owned(), parent(&path[..first]).to_owned()),
        None => Want::File(repo.to_owned(), path, MAX_DESCRIPTOR),
    });
    reads.collect()
}

/// What went wrong in one repository, as far as anyone would read it.
#[derive(Default)]
pub struct Problems {
    said: Vec<String>,
}

impl Problems {
    /// Add a problem, unless there are more than anyone would read.
    pub fn push(&mut self, problem: String) {
        if self.said.len() < MAX_PROBLEMS {
            self.said.push(problem);
        } else if self.said.len() == MAX_PROBLEMS {
            self.said
                .push("more problems in this repository are not shown".into());
        }
    }

    /// The problem to name when one is enough.
    pub fn first(&self) -> Option<String> {
        self.said.first().cloned()
    }

    /// The problems to report.
    pub fn said(&self) -> &[String] {
        &self.said
    }
}

/// The descriptor files of one repository, and what went wrong.
#[derive(Default)]
pub struct Descriptors {
    /// Each file's text, by its path in the repository.
    pub files: BTreeMap<String, String>,
    /// Files that exist and could not be read, and targets that are not followed, with the reason.
    pub unread: BTreeMap<String, String>,
    /// Whether a target is not followed, so that nobody knows which files are left out.
    pub is_cut: bool,
    /// Paths that a `Location` names and that do not exist, and files whose `Location` names
    /// nothing, with the reason.
    pub missing: BTreeMap<String, String>,
    /// Whether a `Location` names a file that is `missing` now, was not before, and may stand for
    /// one that was read before.
    pub lost: bool,
    /// The files that hold a `Location`.
    pub indexes: BTreeSet<String>,
    /// `Location` targets outside the repository, which are never followed.
    pub outside: Vec<String>,
    /// Paths and patterns still to read, and the file that names each.
    wanted: Vec<(String, String)>,
    /// Bytes of text kept.
    size: usize,
}

impl Descriptors {
    /// Read the configured paths of a repository, then the files its `Location` entities name.
    pub async fn read(source: &GitFiles, repo: &str) -> Result<Self, String> {
        let mut found = Self::default();
        for path in &source.paths {
            let path =
                within("", path.trim_start_matches('/')).ok_or("a path leaves the repository")?;
            if path.contains(GLOB) {
                found.wanted.push((path, "`paths`".into()));
            } else if source.root.is_some() || source.remote.is_some() {
                // From disk, so that a link in the checkout cannot reach outside it.
                let files = Files::list(source, repo).await?;
                let text = files.text(&path, MAX_DESCRIPTOR).await;
                found.add(repo, &path, text)?;
            } else {
                let text = source.read(repo, &path).await?;
                found.add(repo, &path, Ok(text))?;
            }
        }
        if !found.wanted.is_empty() {
            // What `paths` matches has to be known completely, or its entities would look deleted.
            // What a file of the repository adds must not keep others from being read.
            let files = if source.paths.iter().any(|p| p.contains(GLOB)) {
                Files::list(source, repo).await?
            } else {
                Files::known(source, repo).await?
            };
            for want in first_reads(repo, &source.paths) {
                if let Want::Folder(_, dir) = want
                    && files.under(&dir).await?.partial
                {
                    return Err(Files::too_many(repo));
                }
            }
            found.follow(repo, &files).await?;
        }
        Ok(found)
    }

    /// Read the files that entities were in `before`, when a file that named others cannot be read
    /// now, or names one that does not exist and was not `dead` before. One that is gone too may
    /// have been taken out on purpose or not, so nothing is said.
    pub(super) async fn read_again(
        &mut self,
        source: &GitFiles,
        repo: &str,
        before: &Catalog,
        dead: &Dead,
    ) -> Result<(), String> {
        let entities = before.entities.iter().filter(|e| e.repo == repo);
        let gone: BTreeSet<&String> = entities
            .map(|e| &e.path)
            .filter(|p| !self.files.contains_key(*p) && !self.unread.contains_key(*p))
            .collect();
        let is_new = |path: &String| !dead.contains(&(repo.to_owned(), path.clone()));
        self.lost = !gone.is_empty() && self.missing.keys().any(is_new);
        if !self.lost && !self.lost_an_index(repo, before) {
            return Ok(());
        }
        let files = Files::known(source, repo).await?;
        // A path is plain text here, whatever pattern matched it. What these files name is not
        // followed: `before` has it.
        for path in gone {
            let text = files.text(path, MAX_DESCRIPTOR).await;
            self.add(repo, path, text)?;
        }
        Ok(())
    }

    /// Whether a file that named others `before` cannot be read now.
    fn lost_an_index(&self, repo: &str, before: &Catalog) -> bool {
        let mut indexes = before.indexes.iter().filter(|(r, _)| r == repo);
        indexes.any(|(_, path)| {
            self.unread.contains_key(path)
                || self
                    .files
                    .get(path)
                    .is_some_and(|text| documents(text).iter().any(Result::is_err))
        })
    }

    /// Read the wanted paths, and those the files among them add.
    async fn follow(&mut self, repo: &str, files: &Files<'_>) -> Result<(), String> {
        let mut asked = BTreeSet::new();
        while let Some((target, by)) = self.wanted.pop() {
            if !asked.insert(target.clone()) {
                continue;
            }
            if asked.len() > MAX_FILES {
                let why = format!("{repo}: only {MAX_FILES} Location targets are followed");
                self.cut(&target, why);
                return Ok(());
            }
            for path in self.matching(repo, files, &target).await? {
                if self.files.contains_key(&path) {
                    continue;
                }
                if self.files.len() >= MAX_FILES {
                    let why = format!("{repo}: only {MAX_FILES} descriptor files are read");
                    self.cut(&target, why);
                    return Ok(());
                }
                let text = files.text(&path, MAX_DESCRIPTOR).await;
                if !self.add(repo, &path, text)? {
                    let why = format!("{repo}/{path}: no such file, but {by} names it");
                    self.missing.insert(path, why);
                }
            }
        }
        Ok(())
    }

    /// Give up on a target. What it led to before is not known to be gone, so it counts as a file
    /// that names others and cannot be read.
    fn cut(&mut self, target: &str, why: String) {
        self.indexes.insert(target.to_owned());
        self.unread.insert(target.to_owned(), why);
        self.is_cut = true;
    }

    /// The paths a target stands for: itself, or the files a pattern matches.
    async fn matching(
        &mut self,
        repo: &str,
        files: &Files<'_>,
        target: &str,
    ) -> Result<Vec<String>, String> {
        let Some(first) = target.find(GLOB) else {
            return Ok(vec![target.to_owned()]);
        };
        let glob = match glob(target) {
            Ok(glob) => glob,
            Err(e) => {
                self.cut(target, format!("{repo}: {e}"));
                return Ok(Vec::new());
            }
        };
        let mut found = files.under(parent(&target[..first])).await?;
        if found.partial {
            let why = format!(
                "{repo}: {} lists only part of its files, so the Location target {target} is not \
                 followed; name each file",
                files.lister()
            );
            self.cut(target, why);
            return Ok(Vec::new());
        }
        if let Some(why) = found.problem {
            self.cut(target, why);
        }
        found.paths.retain(|p| glob.is_match(p));
        Ok(found.paths)
    }

    /// Keep one file and the targets of its `Location` entities. False when it does not exist.
    fn add(
        &mut self,
        repo: &str,
        path: &str,
        text: Result<Option<String>, ReadError>,
    ) -> Result<bool, String> {
        match text {
            Ok(Some(text)) if self.size + text.len() > MAX_TEXT => {
                let why = format!(
                    "{repo}/{path}: the descriptor files have more than {} MiB; skipped",
                    MAX_TEXT >> 20
                );
                self.unread.insert(path.to_owned(), why);
                Ok(true)
            }
            Ok(Some(text)) => {
                self.size += text.len();
                self.locate(repo, path, &text);
                self.files.insert(path.to_owned(), text);
                Ok(true)
            }
            Ok(None) => Ok(false),
            Err(ReadError::File(e) | ReadError::Unread(e)) => {
                self.unread.insert(path.to_owned(), format!("{repo}: {e}"));
                Ok(true)
            }
            Err(ReadError::Source(e)) => Err(e),
        }
    }

    /// Want the paths a file's `Location` entities name, within the repository. Anything else is
    /// reported and not followed: a repository cannot add another one's files to the catalog.
    fn locate(&mut self, repo: &str, path: &str, text: &str) {
        for doc in documents(text).into_iter().flatten() {
            let targets = match targets(&doc) {
                Ok(targets) => targets,
                Err(e) => {
                    let why = format!("{repo}/{path}: {e}");
                    self.missing.insert(path.to_owned(), why);
                    continue;
                }
            };
            if doc["kind"] == "Location" {
                self.indexes.insert(path.to_owned());
            }
            for target in targets {
                match within(parent(path), target).filter(|_| !target.contains("://")) {
                    Some(target) => self.wanted.push((target, path.to_owned())),
                    None => self.outside.push(format!(
                        "{repo}/{path}: Location target {target} is outside the repository and is \
                         not followed"
                    )),
                }
            }
        }
    }
}

/// The files a `Location` names. Another entity names none, and one that looks like a `Location`
/// is an error, because all it named would look deleted.
fn targets(doc: &Value) -> Result<Vec<&str>, String> {
    let (one, many) = (&doc["spec"]["target"], &doc["spec"]["targets"]);
    let kind = doc["kind"].as_str().unwrap_or_default();
    if kind != "Location" {
        return match DEFAULT_KINDS.contains(&kind) || (one.is_null() && many.is_null()) {
            true => Ok(Vec::new()),
            false => Err(format!(
                "kind {kind:?} is not read, but names files as a Location does"
            )),
        };
    }
    let list = many.as_array().map(Vec::as_slice).unwrap_or_default();
    let named: Vec<&str> = list.iter().chain([one]).filter_map(Value::as_str).collect();
    let given = list.len() + usize::from(!one.is_null());
    if named.len() < given || (one.is_null() && !many.is_array()) {
        return Err("a Location needs a `target` or a list of `targets`, each a text".into());
    }
    Ok(named)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_repository_keeps_and_says_only_so_much() {
        let mut found = Descriptors::default();
        let text = "x".repeat(MAX_TEXT / 2);
        for path in ["a", "b", "c"] {
            assert!(found.add("web", path, Ok(Some(text.clone()))).unwrap());
        }
        assert_eq!(found.files.len(), 2);
        // Skipped and not absent, so what it declared before is not taken for deleted.
        assert!(found.unread["c"].contains("64 MiB"));
        let mut problems = Problems::default();
        for _ in 0..2 * MAX_PROBLEMS {
            problems.push("again".into());
        }
        assert_eq!(problems.said().len(), MAX_PROBLEMS + 1);
    }
}
