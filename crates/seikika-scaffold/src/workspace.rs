//! The files that a template's steps work on. They stay in memory: a preview writes nothing, and no
//! path can leave the workspace, because there is no file system behind it.

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::collections::{BTreeMap, BTreeSet};

/// One file of a workspace or of a repository that a template reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum File {
    Regular {
        content: Vec<u8>,
        executable: bool,
    },
    /// A symbolic link and its target. It is carried, never followed out of the workspace.
    Link(String),
}

impl File {
    pub fn text(content: impl Into<String>) -> File {
        File::Regular {
            content: content.into().into_bytes(),
            executable: false,
        }
    }

    pub fn size(&self) -> usize {
        match self {
            File::Regular { content, .. } => content.len(),
            File::Link(to) => to.len(),
        }
    }
}

/// Files by path, with forward slashes and no leading one. A directory exists while it holds a file.
pub type Tree = BTreeMap<String, File>;

/// Resolve `path` against `base` inside a tree. `None` when it leaves the tree.
pub fn join(base: &str, path: &str) -> Option<String> {
    if path.starts_with('/') || path.contains('\0') {
        return None;
    }
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for part in path.split('/') {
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

/// The path of a step's input inside the workspace.
pub fn inside(path: &str) -> Result<String, String> {
    // Some actions return the absolute path of what they wrote, for a later step to use.
    let relative = path
        .strip_prefix(crate::run::ROOT)
        .filter(|rest| rest.is_empty() || rest.starts_with('/'))
        .map_or(path, |rest| rest.trim_start_matches('/'));
    join("", relative).ok_or_else(|| {
        format!("Relative path is not allowed to refer to a directory outside its parent: {path}")
    })
}

pub fn holds_git(path: &str) -> bool {
    path.split(['/', '\\'])
        .any(|part| part.eq_ignore_ascii_case(".git"))
}

/// Every directory that holds one of these paths, without the root.
pub fn directories<'a>(paths: impl Iterator<Item = &'a String>) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for path in paths {
        let mut rest = path.as_str();
        while let Some((parent, _)) = rest.rsplit_once('/') {
            if !found.insert(parent.to_owned()) {
                break;
            }
            rest = parent;
        }
    }
    found
}

/// The files under a directory, by their path in it.
pub fn under(tree: &Tree, directory: &str) -> Tree {
    if directory.is_empty() {
        return tree.clone();
    }
    let prefix = format!("{directory}/");
    tree.range(prefix.clone()..)
        .take_while(|(path, _)| path.starts_with(&prefix))
        .map(|(path, file)| (path[prefix.len()..].to_owned(), file.clone()))
        .collect()
}

pub fn exists(tree: &Tree, path: &str) -> bool {
    path.is_empty() || tree.contains_key(path) || is_directory(tree, path)
}

pub fn is_directory(tree: &Tree, path: &str) -> bool {
    let prefix = format!("{path}/");
    path.is_empty()
        || tree
            .range(prefix.clone()..)
            .next()
            .is_some_and(|(found, _)| found.starts_with(&prefix))
}

/// What `git add .` in this directory stages: every file that no `.gitignore` excludes.
pub fn committed(tree: &Tree) -> Tree {
    let ignores: Vec<(String, Gitignore)> = tree
        .iter()
        .filter_map(|(path, file)| {
            let directory = match path.rsplit_once('/') {
                Some((directory, ".gitignore")) => directory,
                None if path == ".gitignore" => "",
                _ => return None,
            };
            let File::Regular { content, .. } = file else {
                return None;
            };
            let mut rules = GitignoreBuilder::new("");
            for line in String::from_utf8_lossy(content).lines() {
                // A line that Git cannot read excludes nothing.
                let _ = rules.add_line(None, line);
            }
            Some((directory.to_owned(), rules.build().ok()?))
        })
        .collect();
    let excluded = |path: &str, directory: bool| {
        // The deepest file that says anything decides.
        ignores
            .iter()
            .filter_map(|(base, rules)| {
                let inner = match base.as_str() {
                    "" => path,
                    base => path.strip_prefix(base)?.strip_prefix('/')?,
                };
                let found = rules.matched(inner, directory);
                (!found.is_none()).then_some((base.len(), found.is_ignore()))
            })
            .max_by_key(|(depth, _)| *depth)
            .is_some_and(|(_, ignored)| ignored)
    };
    let shut: BTreeSet<String> = directories(tree.keys())
        .into_iter()
        .filter(|directory| excluded(directory, true))
        .collect();
    tree.iter()
        .filter(|(path, _)| {
            let parents = path.match_indices('/').map(|(at, _)| &path[..at]);
            !holds_git(path)
                && !excluded(path, false)
                && !parents.into_iter().any(|parent| shut.contains(parent))
        })
        .map(|(path, file)| (path.clone(), file.clone()))
        .collect()
}

/// Whether Backstage copies a file without rendering it: the rules of its `isbinaryfile` library.
pub fn is_binary(content: &[u8]) -> bool {
    const SCAN: usize = 512;
    let bytes = &content[..content.len().min(SCAN + 3)];
    let scanned = bytes.len().min(SCAN);
    if bytes.is_empty() {
        return false;
    }
    let marks: [&[u8]; 6] = [
        &[0xef, 0xbb, 0xbf],
        &[0x00, 0x00, 0xfe, 0xff],
        &[0xff, 0xfe, 0x00, 0x00],
        &[0x84, 0x31, 0x95, 0x33],
        &[0xfe, 0xff],
        &[0xff, 0xfe],
    ];
    if bytes.starts_with(b"%PDF-") {
        return true;
    }
    if marks.iter().any(|mark| bytes.starts_with(mark)) {
        return false;
    }
    let continues = |at: usize| bytes.get(at).is_some_and(|b| (0x80..=0xbf).contains(b));
    let mut suspicious = 0;
    let mut i = 0;
    while i < scanned {
        let byte = bytes[i];
        if byte == 0 {
            return true;
        }
        if !(7..=14).contains(&byte) && !(32..=127).contains(&byte) {
            let length = match byte {
                0xc0..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf7 => 4,
                _ => 0,
            };
            if length > 0 && i + length <= bytes.len() {
                if (1..length).all(|n| continues(i + n)) {
                    i += length;
                    continue;
                }
                i += 1;
            }
            suspicious += 1;
            if i >= 32 && suspicious * 100 / scanned > 10 {
                return true;
            }
        }
        i += 1;
    }
    suspicious * 100 / scanned > 10 || (suspicious > 1 && is_protobuf(&bytes[..scanned]))
}

/// Whether the bytes read as a sequence of Protocol Buffers fields.
fn is_protobuf(bytes: &[u8]) -> bool {
    let mut at = 0;
    let varint = |at: &mut usize| -> Option<u64> {
        let mut value = 0u64;
        for index in 0..=10 {
            let byte = *bytes.get(*at)?;
            *at += 1;
            value |= u64::from(byte & 0x7f).checked_shl(7 * index).unwrap_or(0);
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    };
    let mut fields = 0;
    loop {
        let Some(tag) = varint(&mut at) else {
            return fields > 0;
        };
        let skip = match tag & 7 {
            0 => varint(&mut at).map(|_| 0),
            1 => Some(8),
            2 => varint(&mut at).and_then(|n| usize::try_from(n).ok()),
            5 => Some(4),
            _ => return false,
        };
        match skip.and_then(|n| at.checked_add(n)) {
            Some(next) if next <= bytes.len() => at = next,
            _ => return fields > 0,
        }
        fields += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(files: &[(&str, &str)]) -> Tree {
        files
            .iter()
            .map(|(path, text)| ((*path).to_owned(), File::text(*text)))
            .collect()
    }

    #[test]
    fn a_path_cannot_leave_the_workspace() {
        assert_eq!(inside("./a/../b//c").unwrap(), "b/c");
        assert_eq!(inside(".").unwrap(), "");
        for path in ["../a", "a/../../b", "/etc/passwd", "a\0b"] {
            assert!(inside(path).is_err(), "{path}");
        }
        assert!(holds_git("a/.GIT/config") && !holds_git(".github/x"));
    }

    #[test]
    fn a_commit_leaves_out_what_git_would() {
        let files = tree(&[
            (".gitignore", "*.log\n/build\n!keep.log\nsecret/\n"),
            ("a.log", ""),
            ("keep.log", ""),
            ("build/out", ""),
            ("sub/build/out", ""),
            ("sub/.gitignore", "!b.log\nlocal\n"),
            ("sub/b.log", ""),
            ("sub/local", ""),
            ("secret/keep.log", ""),
            (".git/config", ""),
        ]);
        let kept: Vec<String> = committed(&files).into_keys().collect();
        assert_eq!(
            kept,
            [
                ".gitignore",
                "keep.log",
                "sub/.gitignore",
                "sub/b.log",
                "sub/build/out"
            ]
        );
    }

    #[test]
    fn directories_exist_through_their_files() {
        let files = tree(&[("a/b/c.txt", ""), ("ab", "")]);
        assert!(is_directory(&files, "a/b") && !is_directory(&files, "ab") && exists(&files, "ab"));
        assert_eq!(
            under(&files, "a").into_keys().collect::<Vec<_>>(),
            ["b/c.txt"]
        );
    }

    #[test]
    fn binary_files_are_told_from_text() {
        assert!(!is_binary("héllo wörld ✓ 🚀".as_bytes()) && !is_binary(b""));
        assert!(is_binary(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR") && is_binary(b"%PDF-1.7 text"));
        assert!(is_binary(&[0x80; 64]) && !is_binary(b"\xef\xbb\xbf\0"));
    }
}
