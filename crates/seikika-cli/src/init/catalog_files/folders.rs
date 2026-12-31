//! The catalog files in the folders of a repository, and which of them the portal would read.
//!
//! A file in a folder is read when a `Location` or a configured path names it. The others are
//! often examples and templates, so they are told to the operator and not added.

use super::{DESCRIPTOR, documents, is_yaml};
use globset::{GlobBuilder, GlobMatcher};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// How deep a repository is searched.
const DEPTH: usize = 6;

/// The Backstage documents of a repository's YAML files, by path.
#[derive(Default)]
pub(super) struct Folders {
    files: BTreeMap<String, Vec<Value>>,
}

impl Folders {
    pub(super) fn read(repo: &Path) -> Self {
        let mut found = Self::default();
        found.collect(repo, "", DEPTH);
        found
    }

    /// Collect the files below `dir`, without following links.
    fn collect(&mut self, dir: &Path, at: &str, depth: usize) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if name.starts_with('.') || name == "node_modules" {
                continue;
            }
            let path = format!("{at}{name}");
            if kind.is_dir() && depth > 0 {
                self.collect(&entry.path(), &format!("{path}/"), depth - 1);
            } else if kind.is_file() && is_yaml(&name) {
                let documents = documents(&entry.path());
                if !documents.is_empty() {
                    self.files.insert(path, documents);
                }
            }
        }
    }

    pub(super) fn documents(&self) -> impl Iterator<Item = &Value> {
        self.files.values().flatten()
    }

    /// The files that the portal reads: those at the top, those that `also` matches, and those that
    /// a `Location` in one of them names.
    fn read_files(&self, also: &[GlobMatcher]) -> BTreeSet<&str> {
        let matched = |path: &str| also.iter().any(|glob| glob.is_match(path));
        let mut read: BTreeSet<&str> = BTreeSet::new();
        let mut next: Vec<&str> = self.files.keys().map(String::as_str).collect();
        next.retain(|path| !path.contains('/') || matched(path));
        while let Some(path) = next.pop() {
            if !read.insert(path) {
                continue;
            }
            let targets: Vec<GlobMatcher> = self.files[path]
                .iter()
                .flat_map(targets)
                .filter_map(|target| glob(&within(parent(path), target)?).ok())
                .collect();
            let named = |path: &&str| targets.iter().any(|glob| glob.is_match(path));
            next.extend(self.files.keys().map(String::as_str).filter(named));
        }
        read
    }

    /// The Backstage documents of the files that the portal reads.
    pub(super) fn read_documents(&self, also: &[GlobMatcher]) -> impl Iterator<Item = &Value> {
        let read = self.read_files(also);
        read.into_iter().flat_map(|path| &self.files[path])
    }

    /// Whether `also` matches a file, and the descriptor files that nothing names.
    pub(super) fn sorted(&self, also: &[GlobMatcher]) -> (bool, Vec<String>) {
        let read = self.read_files(also);
        let unread = self.files.iter().filter(|(path, documents)| {
            !read.contains(path.as_str()) && is_descriptor(path) && documents.iter().any(is_entity)
        });
        (
            self.files
                .keys()
                .any(|path| also.iter().any(|glob| glob.is_match(path))),
            unread.map(|(path, _)| path.clone()).collect(),
        )
    }
}

/// The patterns an operator gave, or what is wrong with one.
pub(super) fn patterns(given: &[String]) -> Result<Vec<GlobMatcher>, String> {
    given
        .iter()
        .map(|path| {
            let inside = within("", path).ok_or(format!(
                "--also-path {path}: give a path inside a repository, such as services/**/{DESCRIPTOR}"
            ))?;
            glob(&inside).map_err(|e| format!("--also-path {path}: {e}"))
        })
        .collect()
}

/// A pattern that matches `file`, given as `repository/folder/.../name`, and its neighbors.
pub(super) fn pattern(file: &str) -> String {
    let folder = file.split('/').nth(1).unwrap_or_default();
    let name = file.rsplit('/').next().unwrap_or(DESCRIPTOR);
    format!("{folder}/**/{name}")
}

/// As the connector matches: `*` stays within a folder, and `**` does not.
fn glob(pattern: &str) -> Result<GlobMatcher, globset::Error> {
    let glob = GlobBuilder::new(pattern).literal_separator(true).build()?;
    Ok(glob.compile_matcher())
}

/// The files that a `Location` names.
fn targets(document: &Value) -> impl Iterator<Item = &str> {
    let spec = (document["kind"] == "Location").then(|| &document["spec"]);
    spec.into_iter().flat_map(|spec| {
        let many = spec["targets"].as_array().into_iter().flatten();
        std::iter::once(&spec["target"])
            .chain(many)
            .filter_map(Value::as_str)
    })
}

fn is_descriptor(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.trim_end_matches(".yaml").trim_end_matches(".yml") == "catalog-info"
}

/// Whether a document is an entity, and not a template's file with a name still to fill in.
fn is_entity(document: &Value) -> bool {
    let name = document["metadata"]["name"].as_str();
    name.is_some_and(|name| !name.contains("{{"))
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// The path of `to`, seen from the folder `dir`, unless it leaves the repository.
fn within(dir: &str, to: &str) -> Option<String> {
    if to.starts_with('/') || to.contains("://") || to.contains('\\') {
        return None;
    }
    let mut parts: Vec<&str> = dir.split('/').filter(|part| !part.is_empty()).collect();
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
