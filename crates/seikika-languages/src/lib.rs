//! Resolve a file to its language, the units that own it and the profile that checks it
//! (D01M9CRSW2S96VQCG91H9CDSGZN, docs/design/file-resolution.md).
//!
//! This is the box's own answer to "what is this file, what owns it and what checks it", from the
//! portal's `languages` section and the checkout alone: no connector runs, so one path resolves in
//! milliseconds. [`Resolver::resolve`] answers for one path, including one that does not exist
//! yet; [`records`] describes the whole checkout as the `language` and `unit` records that feed the
//! reserved `Language` and `Unit` kinds.
//!
//! - Classification follows GitHub Linguist through the `seikika-linguist` crate: `.gitattributes`
//!   overrides, modeline, filename, shebang, extension and heuristics, then the portal's `prefer`
//!   and Linguist's popular languages for what stays ambiguous ([`classify`]).
//! - Units come from ecosystem manifests: Cargo, npm, Python, Go, Bazel, Helm and Terraform, plus
//!   the portal's own manifests and globs ([`units`]).
//! - The profile adds tools by role and run mode, standards, review checklists and an agent skill
//!   ([`profile`]).

mod adapter;
mod attributes;
pub mod classify;
pub mod profile;
mod records;
pub mod resolve;
pub mod units;

pub use records::{ProgrammingLanguage, programming_languages, records, share as detectable_share};
pub use resolve::{Resolution, Resolver, Status};

use std::io::Read;
use std::path::{Path, PathBuf};

/// How much of a file classification reads: enough for modelines, shebangs and heuristics.
const HEAD: u64 = 512 * 1024;

/// The start of a file, or `None` when it can't be read or is a symbolic link: Linguist skips
/// links, and following one could read a file outside the checkout.
pub(crate) fn read_head(path: &Path) -> Option<Vec<u8>> {
    if std::fs::symlink_metadata(path)
        .ok()?
        .file_type()
        .is_symlink()
    {
        return None;
    }
    let mut buf = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(HEAD)
        .read_to_end(&mut buf)
        .ok()?;
    Some(buf)
}

/// The checkout a portal resolves: its `languages.root`, relative to the portal's directory, or
/// the git work tree that holds the portal. Outside git it is the directory holding a `.seikika`
/// portal, or else the portal's own directory.
pub fn checkout_root(portal_dir: &Path, root: Option<&str>) -> PathBuf {
    if let Some(root) = root {
        return portal_dir.join(root);
    }
    git_root(portal_dir).unwrap_or_else(|| outside_git(portal_dir))
}

fn git_root(dir: &Path) -> Option<PathBuf> {
    std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
}

/// The checkout outside git: the directory a `.seikika` portal sits in (the usual layout), else
/// the portal's own directory.
fn outside_git(portal_dir: &Path) -> PathBuf {
    match portal_dir.file_name() {
        Some(name) if name == ".seikika" => portal_dir
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .to_path_buf(),
        _ => portal_dir.to_path_buf(),
    }
}

/// The files of a checkout, checkout-relative and sorted: tracked and unignored untracked ones in
/// git, every file outside it.
pub fn files(root: &Path) -> Vec<String> {
    seikika_connect::files::walk(root)
}

/// Every language name the compiled-in Linguist knows, sorted.
pub fn linguist_names() -> Vec<&'static str> {
    adapter::all()
}

#[cfg(test)]
mod tests {
    /// The names `seikika validate` checks against are the names this crate classifies with.
    /// `SEIKIKA_WRITE=1` rewrites the committed list from the compiled-in Linguist.
    #[test]
    fn names_match_seikika_linguist() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../seikika-model/languages/linguist-names.txt"
        );
        let compiled = super::linguist_names();
        // `adapter::all` and `adapter::find` rely on Linguist keeping its table sorted by name.
        assert!(
            compiled.is_sorted(),
            "Linguist's LANGUAGES is no longer sorted by name"
        );
        if std::env::var_os("SEIKIKA_WRITE").is_some() {
            let text = std::fs::read_to_string(path).unwrap();
            let header: String = text
                .lines()
                .take_while(|l| l.starts_with('#'))
                .map(|l| format!("{l}\n"))
                .collect();
            let body: String = compiled.iter().map(|n| format!("{n}\n")).collect();
            std::fs::write(path, header + &body).unwrap();
        }
        let committed: Vec<&str> = seikika_model::languages::linguist_names().collect();
        assert_eq!(
            committed, compiled,
            "crates/seikika-model/languages/linguist-names.txt has drifted from seikika-linguist; \
             rewrite it with SEIKIKA_WRITE=1 cargo test -p seikika-languages names_match_seikika_linguist"
        );
    }
}
