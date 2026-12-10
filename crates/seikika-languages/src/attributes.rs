//! The `linguist-*` attributes `.gitattributes` files give a path: the root file and every nested
//! one on the way to the path, read once each.

use crate::adapter::{self, GitAttributes};
use crate::classify::Attributes;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The `.gitattributes` files of one checkout, read on first use.
pub struct Files {
    root: PathBuf,
    /// Git-relative prefix of a component inside the work tree, including its trailing slash.
    prefix: String,
    inherited: Rc<GitAttributes>,
    /// Directories known to hold a `.gitattributes` file; `None` means "look on disk".
    known: Option<Vec<String>>,
    /// Directory (checkout-relative, "" for the root) → every file that applies in it, the root's
    /// first, so a deeper file's `!attr` can reset what a shallower one set, as in git.
    combined: RefCell<BTreeMap<String, Rc<GitAttributes>>>,
}

impl Files {
    /// Look for `.gitattributes` on disk in each directory a resolved path passes through.
    pub fn for_root(root: &Path) -> Self {
        Self::new(root, None)
    }

    /// Read the scoped `.gitattributes` files in `files` and inherit Git ancestor files.
    pub fn from_list(root: &Path, files: &[String]) -> Self {
        let known = files
            .iter()
            .filter_map(|f| {
                if f == ".gitattributes" {
                    Some(String::new())
                } else {
                    f.strip_suffix("/.gitattributes").map(str::to_owned)
                }
            })
            .collect();
        Self::new(root, Some(known))
    }

    fn new(root: &Path, known: Option<Vec<String>>) -> Self {
        let (prefix, inherited) = inherited_attributes(root);
        Self {
            root: root.to_path_buf(),
            prefix,
            inherited: Rc::new(inherited),
            known,
            combined: RefCell::default(),
        }
    }

    /// The attributes that apply to `path` (checkout-relative, `/`-separated). Deeper files win
    /// over shallower ones, and later lines over earlier ones, as in git.
    pub fn for_path(&self, path: &str) -> Attributes {
        let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
        adapter::attributes_for(&self.combined(dir), &self.git_path(path))
    }

    fn git_path<'a>(&self, path: &'a str) -> Cow<'a, str> {
        if self.prefix.is_empty() {
            Cow::Borrowed(path)
        } else {
            Cow::Owned(format!("{}{path}", self.prefix))
        }
    }

    /// The files that apply in `dir`: its parent's, then its own.
    fn combined(&self, dir: &str) -> Rc<GitAttributes> {
        if let Some(found) = self.combined.borrow().get(dir) {
            return Rc::clone(found);
        }
        let parent = if dir.is_empty() {
            Rc::clone(&self.inherited)
        } else {
            self.combined(dir.rsplit_once('/').map_or("", |(d, _)| d))
        };
        let listed = self
            .known
            .as_ref()
            .is_none_or(|k| k.iter().any(|d| d == dir));
        let own = listed
            .then(|| std::fs::read_to_string(self.root.join(dir).join(".gitattributes")).ok())
            .flatten();
        let here = match own {
            Some(text) => {
                let mut all = (*parent).clone();
                all.add(&text, self.git_path(dir).trim_end_matches('/'));
                Rc::new(all)
            }
            None => parent,
        };
        self.combined
            .borrow_mut()
            .insert(dir.to_owned(), Rc::clone(&here));
        here
    }
}

/// Read attributes above the scoped root up to the Git work tree boundary. Their path patterns
/// continue to be relative to the directories where Git would read them.
fn inherited_attributes(root: &Path) -> (String, GitAttributes) {
    let mut attributes = GitAttributes::new();
    let Some((git_root, scope)) = crate::git_root(root).and_then(|git_root| {
        let git_root = git_root.canonicalize().ok()?;
        let root = root.canonicalize().ok()?;
        let scope = root.strip_prefix(&git_root).ok()?.to_path_buf();
        Some((git_root, scope))
    }) else {
        return (String::new(), attributes);
    };
    let mut directory = PathBuf::new();
    for component in scope.components() {
        if let Ok(text) = std::fs::read_to_string(git_root.join(&directory).join(".gitattributes"))
        {
            attributes.add(&text, &directory.to_string_lossy().replace('\\', "/"));
        }
        directory.push(component);
    }
    let mut prefix = directory.to_string_lossy().replace('\\', "/");
    if !prefix.is_empty() {
        prefix.push('/');
    }
    (prefix, attributes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checkout(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let full = dir.path().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        dir
    }

    #[test]
    fn nested_files_win_over_the_root() {
        let dir = checkout(&[
            (
                ".gitattributes",
                "*.inc linguist-language=PHP\ngen/** linguist-generated\n",
            ),
            ("lib/.gitattributes", "*.inc linguist-language=C++\n"),
        ]);
        let files = Files::for_root(dir.path());
        assert_eq!(files.for_path("a.inc").language.as_deref(), Some("PHP"));
        assert_eq!(
            files.for_path("lib/x/a.inc").language.as_deref(),
            Some("C++")
        );
        assert_eq!(files.for_path("gen/a.rs").generated, Some(true));
        assert_eq!(files.for_path("src/a.rs"), Attributes::default());
    }

    #[test]
    fn a_listed_checkout_reads_only_the_files_listed() {
        let dir = checkout(&[
            (".gitattributes", "*.md linguist-documentation=false\n"),
            ("docs/.gitattributes", "*.md -linguist-detectable\n"),
        ]);
        let listed = Files::from_list(dir.path(), &[".gitattributes".into()]);
        let read = listed.for_path("docs/a.md");
        assert_eq!(read.documentation, Some(false));
        assert_eq!(read.detectable, None);
        let all = Files::for_root(dir.path()).for_path("docs/a.md");
        assert_eq!(all.detectable, Some(false));
    }

    #[test]
    fn a_deeper_file_can_unset_what_the_root_set() {
        let dir = checkout(&[
            (".gitattributes", "*.js linguist-vendored\n"),
            ("src/.gitattributes", "*.js !linguist-vendored\n"),
        ]);
        let files = Files::for_root(dir.path());
        assert_eq!(files.for_path("lib/a.js").vendored, Some(true));
        assert_eq!(files.for_path("src/a.js").vendored, None);
        assert_eq!(files.for_path("src/deep/a.js").vendored, None);
    }
}
