//! Which files of a repository are descriptors: those `paths` names or matches, and those their
//! `Location` entities add.

use super::documents;
use crate::GitFiles;
use crate::documents::{Files, ReadError, parent, within};
use globset::{GlobBuilder, GlobMatcher};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Largest descriptor file read from a checkout, or through a glob or a `Location`. An export of
/// a large organization is one file of several megabytes.
const MAX_DESCRIPTOR: u64 = 8 << 20;
/// Most descriptor files read from one repository, which bounds a `Location` that names many.
const MAX_FILES: usize = 2000;
/// Characters that make a path a pattern.
const GLOB: [char; 4] = ['*', '?', '[', '{'];

/// A matcher whose `*` stays within a directory and whose `**` does not, as in Backstage's
/// discovery patterns.
fn glob(pattern: &str) -> Result<GlobMatcher, String> {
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

/// The descriptor files of one repository, and what went wrong.
#[derive(Default)]
pub struct Descriptors {
    /// Each file's text, by its path in the repository.
    pub files: BTreeMap<String, String>,
    pub problems: Vec<String>,
    /// Paths and patterns still to read.
    wanted: Vec<String>,
}

impl Descriptors {
    /// Read the configured paths of a repository, then the files its `Location` entities name.
    pub async fn read(source: &GitFiles, repo: &str) -> Result<Self, String> {
        let mut found = Self::default();
        for path in &source.paths {
            let path =
                within("", path.trim_start_matches('/')).ok_or("a path leaves the repository")?;
            if path.contains(GLOB) {
                found.wanted.push(path);
            } else if source.root.is_some() {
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
            let files = Files::list(source, repo).await?;
            found.follow(repo, &files).await?;
        }
        Ok(found)
    }

    /// Read the wanted paths, and those the files among them add.
    async fn follow(&mut self, repo: &str, files: &Files<'_>) -> Result<(), String> {
        let mut asked = BTreeSet::new();
        while let Some(target) = self.wanted.pop() {
            if !asked.insert(target.clone()) {
                continue;
            }
            for path in self.matching(repo, files, &target) {
                if self.files.contains_key(&path) {
                    continue;
                }
                if self.files.len() >= MAX_FILES {
                    self.problems.push(format!(
                        "{repo}: only {MAX_FILES} descriptor files are read"
                    ));
                    return Ok(());
                }
                let text = files.text(&path, MAX_DESCRIPTOR).await;
                if !self.add(repo, &path, text)? {
                    self.problems.push(format!("{repo}/{path}: no such file"));
                }
            }
        }
        Ok(())
    }

    /// The paths a target stands for: itself, or the files a pattern matches.
    fn matching(&mut self, repo: &str, files: &Files<'_>, target: &str) -> Vec<String> {
        let Some(first) = target.find(GLOB) else {
            return vec![target.to_owned()];
        };
        match glob(target) {
            Ok(glob) => {
                let mut paths = files.under(parent(&target[..first]));
                paths.retain(|p| glob.is_match(p));
                paths
            }
            Err(e) => {
                self.problems.push(format!("{repo}: {e}"));
                Vec::new()
            }
        }
    }

    /// Keep one file and the targets of its `Location` entities. False when it does not exist.
    fn add(
        &mut self,
        repo: &str,
        path: &str,
        text: Result<Option<String>, ReadError>,
    ) -> Result<bool, String> {
        match text {
            Ok(Some(text)) => {
                self.locate(repo, path, &text);
                self.files.insert(path.to_owned(), text);
                Ok(true)
            }
            Ok(None) => Ok(false),
            Err(ReadError::File(e)) => {
                self.problems.push(format!("{repo}: {e}; skipped"));
                Ok(true)
            }
            Err(ReadError::Source(e)) => Err(e),
        }
    }

    /// Want the paths a file's `Location` entities name, within the repository. Anything else is
    /// reported and not followed: a repository cannot add another one's files to the catalog.
    fn locate(&mut self, repo: &str, path: &str, text: &str) {
        for doc in documents(text).into_iter().flatten() {
            if doc["kind"] != "Location" {
                continue;
            }
            let one = doc["spec"]["target"].as_str();
            let many = doc["spec"]["targets"].as_array().into_iter().flatten();
            for target in one.into_iter().chain(many.filter_map(Value::as_str)) {
                match within(parent(path), target).filter(|_| !target.contains("://")) {
                    Some(target) => self.wanted.push(target),
                    None => self.problems.push(format!(
                        "{repo}/{path}: Location target {target} is outside the repository and is \
                         not followed"
                    )),
                }
            }
        }
    }
}
