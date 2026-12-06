//! The corpus of failing configurations covers every diagnostic the federation features can
//! report: each code in the engine's source appears in at least one case's `expect`. Adding a
//! diagnostic without a failing case that provokes it fails here.
//!
//! The corpus is internal. This also checks that the published site and the example write-ups
//! never mention it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// Code prefixes the federation features own.
const PREFIXES: &[&str] = &[
    "extension.",
    "term.",
    "terms.",
    "namespace.",
    "entity.",
    "alias.",
    "team.",
    "interaction.",
    "package.",
    "portal.",
    "scenario.",
    "squads.",
    "world.",
    "map.",
    "cel.field",
    "include.",
];

/// String literals in `source` that look like one of the owned codes.
fn codes(source: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = source;
    while let Some(start) = rest.find('"') {
        rest = &rest[start + 1..];
        let Some(end) = rest.find('"') else { break };
        let lit = &rest[..end];
        rest = &rest[end + 1..];
        let code = !lit.is_empty()
            && lit.matches('.').count() <= 1
            && lit
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'-' || b == b'.')
            && PREFIXES.iter().any(|p| lit.starts_with(p))
            && lit.rsplit('.').next().is_some_and(|tail| !tail.is_empty());
        if code {
            out.insert(lit.to_owned());
        }
    }
    out
}

/// Whether `text` contains `code` as a whole word: `term.alias` is not `term.alias-shadow`.
fn mentions(text: &str, code: &str) -> bool {
    text.match_indices(code).any(|(at, _)| {
        text[at + code.len()..]
            .chars()
            .next()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '.'))
    })
}

fn expects() -> String {
    let mut all = String::new();
    for dir in [
        "crates/seikika-model/tests/failing",
        "crates/seikika-org/tests/failing",
    ] {
        for entry in std::fs::read_dir(repo().join(dir)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "yaml") {
                all.push_str(&std::fs::read_to_string(path).unwrap());
            }
        }
    }
    all
}

#[test]
fn every_diagnostic_has_a_failing_case() {
    let mut found = BTreeSet::new();
    for file in [
        "crates/seikika-model/src/extend.rs",
        "crates/seikika-model/src/vocabulary.rs",
        "crates/seikika-model/src/validate.rs",
        "crates/seikika-derive/src/lib.rs",
        "crates/seikika-org/src/issues.rs",
        "crates/seikika-org/src/lib.rs",
    ] {
        found.extend(codes(&read(file)));
    }
    // Codes that belong to older features, not the federation ones this corpus is for.
    found.retain(|c| !["include.conflict.", "map.error."].contains(&c.as_str()));
    assert!(found.len() >= 45, "found only {}: {found:?}", found.len());
    let cases = expects();
    let missing: Vec<&String> = found.iter().filter(|c| !mentions(&cases, c)).collect();
    assert!(missing.is_empty(), "no failing case provokes: {missing:#?}");
}

#[test]
fn the_corpus_is_not_published() {
    for dir in [
        "npm/site/src",
        "npm/site/scripts",
        "examples/enterprise-federation",
        "docs/design",
    ] {
        let mut stack = vec![repo().join(dir)];
        while let Some(path) = stack.pop() {
            if path.is_dir() {
                stack.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
            } else if let Ok(text) = std::fs::read_to_string(&path) {
                assert!(
                    !text.contains("tests/failing"),
                    "{} points at the internal corpus",
                    path.display()
                );
            }
        }
    }
}
