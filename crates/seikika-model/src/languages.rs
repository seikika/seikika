//! The manifest's `languages` section (D01M9CRSW2S96VQCG91H9CDSGZN, docs/design/file-resolution.md):
//! the operator's policy for resolving a file to its language, the units that own it and what
//! checks it. These are the types only; `seikika-languages` applies them to a checkout.
//!
//! Path lists are globs relative to the checkout root: `*` stays within one path segment and `**`
//! crosses segments, as everywhere else in a manifest.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The `languages` section. Its presence also tells the core to feed the reserved `Language` and
/// `Unit` kinds from the checkout.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Languages {
    /// The checkout, relative to the portal's directory. Default: the git work tree that holds
    /// the portal, or the portal's directory outside git.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    /// Languages Linguist doesn't know, or paths the portal assigns to a language itself.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub registry: BTreeMap<String, RegistryLanguage>,
    /// Extension (with its dot) → language: the tie-break for a file Linguist leaves ambiguous.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub prefer: BTreeMap<String, String>,
    /// Files no profile governs, each entry with its reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<Exclusion>,
    /// Tools that run on every file their own `skip` list leaves, whatever its language.
    #[serde(default, rename = "everyFile", skip_serializing_if = "Vec::is_empty")]
    pub every_file: Vec<ToolUse>,
    /// How units are found and how the portal's kinds attach to them.
    #[serde(default, skip_serializing_if = "Units::is_empty")]
    pub units: Units,
    /// Linguist language name → its profile.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub profiles: BTreeMap<String, Profile>,
}

/// A language the portal declares, or rebinds paths to.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RegistryLanguage {
    /// `programming`, `markup`, `data` or `prose`. Required for a language Linguist doesn't know.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Extensions with their dot, such as `.ndjson`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<String>,
    /// Exact file names, such as `BUILD.bazel`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filenames: Vec<String>,
    /// Programs a shebang names, such as `dotslash`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interpreters: Vec<String>,
    /// Globs that take this language whatever Linguist says, as `.gitattributes`
    /// `linguist-language` would.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<String>,
    /// Where the policy comes from, for readers: a file, a doc or a decision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// Files that need no profile.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Exclusion {
    pub paths: Vec<String>,
    /// Globs the entry leaves in, such as a vendored tree's own build files.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub except: Vec<String>,
    /// Why no profile governs these files.
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// One tool a profile, dialect or `everyFile` names. The tool keeps its own config and command.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ToolUse {
    pub tool: String,
    /// What it does for the file: one of [`ROLES`].
    pub role: String,
    /// What it runs on: one of [`MODES`].
    pub mode: String,
    /// The command a person or agent runs, if it is worth spelling out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Globs (whole path or any one segment) the tool doesn't run on. `everyFile` only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skip: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// The roles a tool can play for a file.
pub const ROLES: [&str; 11] = [
    "formatter",
    "linter",
    "types",
    "tests",
    "coverage",
    "security",
    "metrics",
    "build",
    "docs",
    "spelling",
    "review",
];

/// Run modes: the file alone, the enclosing unit, or the whole checkout. Preflight measures
/// `file` tools now and takes the others from the last full run.
pub const MODES: [&str; 3] = ["file", "unit", "repository"];

/// Unit discovery and attachment.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Units {
    /// The built-in adapters to run; default all of [`ECOSYSTEMS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ecosystems: Option<Vec<String>>,
    /// The portal's own ecosystems: name → the manifest file that makes a directory a unit, as a
    /// file name (`seikika-package.yaml`) or a path suffix (`.seikika/seikika.yaml`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub manifests: BTreeMap<String, String>,
    /// Directories that are units without a manifest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub globs: Vec<UnitGlobs>,
    /// Manifests under these globs make no unit, such as test fixtures.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<String>,
    /// Ecosystem → the portal entity a unit of it is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attach: BTreeMap<String, Attach>,
}

/// The portal entity a unit is: its kind, and its id with `{name}`, `{path}`, `{manifest}` and
/// `{ecosystem}` filled from the unit, such as `crate:{name}`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Attach {
    pub kind: String,
    pub id: String,
}

impl Units {
    /// Whether the section sets nothing, so serializing skips `units`.
    pub fn is_empty(&self) -> bool {
        *self == Units::default()
    }
}

/// The ecosystems Seikika finds units for from their manifests.
pub const ECOSYSTEMS: [&str; 7] = ["cargo", "npm", "python", "go", "bazel", "helm", "terraform"];

/// Ecosystem names the core uses itself.
pub const REPOSITORY: &str = "repository";

/// Directories that are units of `ecosystem`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct UnitGlobs {
    pub ecosystem: String,
    pub paths: Vec<String>,
}

/// What checks files in one language.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<ToolUse>,
    #[serde(default, skip_serializing_if = "Standards::is_empty")]
    pub standards: Standards,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<Review>,
    /// The agent skill to load before editing such a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
    /// For readers: why the profile is as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Name → a part of the language picked out by path. A file takes every dialect that
    /// matches it, after the language's own entries.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dialects: BTreeMap<String, Dialect>,
}

/// A part of a language, picked out by path: a GitHub workflow among YAML files.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Dialect {
    pub paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<ToolUse>,
    #[serde(default, skip_serializing_if = "Standards::is_empty")]
    pub standards: Standards,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<Review>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// Scorecards that apply to a file, by the subject they rate.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Standards {
    /// Scorecards over the language itself, or over subjects the language's files feed.
    #[serde(default, rename = "viaLanguage", skip_serializing_if = "Vec::is_empty")]
    pub via_language: Vec<String>,
    /// Scorecards over the unit's subject, such as a crate's.
    #[serde(default, rename = "viaUnit", skip_serializing_if = "Vec::is_empty")]
    pub via_unit: Vec<String>,
}

impl Standards {
    /// Whether no scorecard is named, so serializing skips `standards`.
    pub fn is_empty(&self) -> bool {
        self.via_language.is_empty() && self.via_unit.is_empty()
    }
}

/// The review checklists that apply, as paths relative to the checkout.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub checklists: Vec<String>,
}

/// The id slug of a language name (D01M9CRSW2S96VQCG91H9CDSGZN): lowercase, `++` as `pp`, `#` as
/// `sharp`, and every other run of characters outside `a-z0-9` as one `-`, trimmed.
///
/// ```
/// use seikika_model::languages::slug;
/// assert_eq!(slug("C++"), "cpp");
/// assert_eq!(slug("C#"), "csharp");
/// assert_eq!(slug("Jupyter Notebook"), "jupyter-notebook");
/// assert_eq!(slug("Objective-C++"), "objective-cpp");
/// ```
pub fn slug(name: &str) -> String {
    let lowered = name
        .to_lowercase()
        .replace("++", "pp")
        .replace('#', "sharp");
    let mut out = String::with_capacity(lowered.len());
    for c in lowered.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

const LINGUIST_NAMES: &str = include_str!("../languages/linguist-names.txt");

/// The language names Linguist knows, as `seikika-linguist` compiles them in, sorted.
pub fn linguist_names() -> impl Iterator<Item = &'static str> {
    LINGUIST_NAMES
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
}

/// Whether `name` is a Linguist language name (case-sensitive, as Linguist's are).
pub fn is_linguist(name: &str) -> bool {
    linguist_names().any(|n| n == name)
}

/// The Linguist language whose id slug is `slug`, if any.
pub fn linguist_slug_owner(slug_: &str) -> Option<&'static str> {
    linguist_names().find(|n| slug(n) == slug_)
}

/// The placeholders an attach template may use.
pub const PLACEHOLDERS: [&str; 4] = ["name", "path", "manifest", "ecosystem"];

/// Fill `template`'s `{placeholder}`s from `value`. An unknown placeholder or an unclosed brace is
/// an error; a placeholder `value` has no answer for (a unit without a name) yields `Ok(None)`.
pub fn fill(
    template: &str,
    value: impl Fn(&str) -> Option<String>,
) -> Result<Option<String>, String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let close = after
            .find('}')
            .ok_or_else(|| format!("unclosed {{ in {template}"))?;
        let key = &after[..close];
        if !PLACEHOLDERS.contains(&key) {
            return Err(format!(
                "unknown placeholder {{{key}}} in {template}; use {{name}}, {{path}}, {{manifest}} or {{ecosystem}}"
            ));
        }
        match value(key) {
            Some(v) => out.push_str(&v),
            None => return Ok(None),
        }
        rest = &after[close + 1..];
    }
    if rest.contains('}') {
        return Err(format!("unopened }} in {template}"));
    }
    out.push_str(rest);
    Ok(Some(out))
}

/// A language entity's id.
pub fn language_id(name: &str) -> String {
    format!("language:{}", slug(name))
}

/// A unit entity's id: `unit:<ecosystem>/<path>`, `.` for the checkout root.
pub fn unit_id(ecosystem: &str, path: &str) -> String {
    format!("unit:{ecosystem}/{path}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_stable_and_lowercase() {
        for (name, want) in [
            ("Rust", "rust"),
            ("Shell", "shell"),
            ("F*", "f"),
            ("Ren'Py", "ren-py"),
            ("  Vim Script ", "vim-script"),
            ("1C Enterprise", "1c-enterprise"),
        ] {
            assert_eq!(slug(name), want, "{name}");
        }
        assert_eq!(language_id("C++"), "language:cpp");
        assert_eq!(unit_id("cargo", "crates/a"), "unit:cargo/crates/a");
    }

    #[test]
    fn linguist_names_are_known_and_slugs_unique() {
        assert!(is_linguist("Rust") && is_linguist("C++") && !is_linguist("rust"));
        let mut seen = std::collections::BTreeMap::new();
        for n in linguist_names() {
            assert!(!slug(n).is_empty(), "{n}");
            let other = seen.insert(slug(n), n);
            assert!(
                other.is_none(),
                "{other:?} and {n} share the slug {}",
                slug(n)
            );
        }
        assert_eq!(linguist_slug_owner("cpp"), Some("C++"));
    }

    #[test]
    fn templates_fill_or_explain() {
        let unit = |k: &str| match k {
            "name" => Some("seikika-cli".to_owned()),
            "path" => Some("crates/seikika-cli".to_owned()),
            _ => None,
        };
        assert_eq!(
            fill("crate:{name}", unit).unwrap().as_deref(),
            Some("crate:seikika-cli")
        );
        assert_eq!(
            fill("repo:acme/app", unit).unwrap().as_deref(),
            Some("repo:acme/app")
        );
        assert_eq!(fill("x:{manifest}", unit).unwrap(), None);
        assert!(
            fill("x:{nme}", unit)
                .unwrap_err()
                .contains("unknown placeholder")
        );
        assert!(fill("x:{name", unit).unwrap_err().contains("unclosed"));
        assert!(fill("x:name}", unit).unwrap_err().contains("unopened"));
    }

    #[test]
    fn the_section_round_trips_and_refuses_unknown_keys() {
        let yaml = r#"
root: ..
registry: {NDJSON: {type: data, extensions: [.ndjson]}}
prefer: {.rs: Rust}
exclude: [{paths: [docs/audits/**], reason: recorded audit data}]
everyFile: [{tool: codespell, role: spelling, mode: file, skip: [fixtures]}]
units: {attach: {cargo: {kind: Crate, id: "crate:{name}"}}, manifests: {plugin: plugin.json}}
profiles:
  Rust:
    tools: [{tool: rustfmt, role: formatter, mode: file}]
    standards: {viaUnit: [maintainer-crate]}
    review: {checklists: [.opencodereview/rules/rust.md]}
    skill: edit-seikika-rust
    dialects: {tests: {paths: ["**/tests/**"]}}
"#;
        let l: Languages = serde_norway::from_str(yaml).unwrap();
        assert_eq!(l.profiles["Rust"].dialects["tests"].paths, ["**/tests/**"]);
        assert_eq!(l.units.attach["cargo"].id, "crate:{name}");
        let back: Languages = serde_json::from_value(serde_json::to_value(&l).unwrap()).unwrap();
        assert_eq!(back, l);
        assert!(serde_norway::from_str::<Languages>("profile: {}").is_err());
    }
}
