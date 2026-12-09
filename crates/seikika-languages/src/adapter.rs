//! The one place this crate calls `seikika-linguist`, so a change in its API (or a move back to
//! upstream `linguist` once our topics are merged there) touches this file alone.

use linguist::definitions::LANGUAGES;
use seikika_model::languages::Languages;

fn names(found: linguist::Result<Vec<linguist::DetectedLanguage>>) -> Vec<String> {
    let mut out: Vec<String> = found
        .unwrap_or_default()
        .into_iter()
        .map(|l| l.name.to_owned())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The languages an Emacs or Vim modeline in `content` names.
pub fn by_modeline(content: &str) -> Vec<String> {
    names(linguist::detect_language_by_modeline(content))
}

/// The languages that list `path`'s exact file name (`Makefile`, `Dockerfile`).
pub fn by_filename(path: &str) -> Vec<String> {
    names(linguist::detect_language_by_filename(path))
}

/// The languages run by the interpreter `content`'s shebang names.
pub fn by_shebang(content: &str) -> Vec<String> {
    names(linguist::detect_language_by_shebang(content))
}

/// The interpreter a shebang names, as Linguist reads it (`python3.11` → `python`).
pub fn interpreter(content: &str) -> Option<String> {
    linguist::shebang_interpreter(content)
}

/// The languages that list `path`'s extension, the longest compound extension first. Linguist
/// matches extensions ignoring case (`X.PY` is Python). The crate up to 0.1.0 matches them as
/// written, so `.tmLanguage` is looked up as given, then the lowercased path when that finds none.
pub fn by_extension(path: &str) -> Vec<String> {
    either_case(path, |p| names(linguist::detect_language_by_extension(p)))
}

/// The languages Linguist's `heuristics.yml` picks for `path`'s extension from `content`,
/// matching the extension ignoring case as [`by_extension`] does.
pub fn by_heuristics(path: &str, content: &str) -> Vec<String> {
    either_case(path, |p| names(linguist::disambiguate(p, content)))
}

/// `lookup` on `path` as written, then on it lowercased when that finds nothing.
fn either_case(path: &str, lookup: impl Fn(&str) -> Vec<String>) -> Vec<String> {
    let found = lookup(path);
    let lower = path.to_lowercase();
    if found.is_empty() && lower != path {
        lookup(&lower)
    } else {
        found
    }
}

/// Whether `bytes`, the start of a file, are binary by git's rule: a NUL in the first 8000.
pub fn is_binary(bytes: &[u8]) -> bool {
    linguist::is_binary(bytes)
}

/// Linguist's `generated.rb`: lockfiles, minified files, generated protobuf and the like.
pub fn is_generated(path: &str, content: Option<&str>) -> bool {
    linguist::is_generated(path, content).unwrap_or(false)
}

/// Parsed `.gitattributes` files, in precedence order.
pub use linguist::GitAttributes;

/// What `attributes` say about `path` (checkout-relative). A path that isn't UTF-8 gets nothing.
pub fn attributes_for(attributes: &GitAttributes, path: &str) -> crate::classify::Attributes {
    let a = attributes.for_path(path).unwrap_or_default();
    crate::classify::Attributes {
        language: a.language,
        generated: a.generated,
        vendored: a.vendored,
        documentation: a.documentation,
        detectable: a.detectable,
    }
}

/// Linguist's `vendor.yml`: third-party paths such as `node_modules/` or `vendor/`.
pub fn is_vendored(path: &str) -> bool {
    linguist::is_vendored(path).unwrap_or(false)
}

/// Linguist's `documentation.yml`: paths such as `docs/` or `README`.
pub fn is_documentation(path: &str) -> bool {
    linguist::is_documentation(path).unwrap_or(false)
}

/// Whether Linguist's `popular.yml` lists the language, which settles some ties.
pub fn is_popular(name: &str) -> bool {
    linguist::is_popular(name)
}

/// Every language name Linguist knows.
pub fn all() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = LANGUAGES.keys().map(String::as_str).collect();
    out.sort_unstable();
    out
}

/// What Linguist knows about a language: its type, color and group.
pub struct Info {
    pub kind: String,
    pub color: Option<String>,
    pub group: Option<String>,
}

/// The portal's registry entry first, then Linguist's definition.
pub fn info(name: &str, cfg: &Languages) -> Option<Info> {
    let own = cfg.registry.get(name).and_then(|r| r.kind.clone());
    let def = LANGUAGES.get(name);
    Some(Info {
        kind: own.or_else(|| def.map(|d| kind_word(&d.language_type)))?,
        color: def.and_then(|d| d.color.clone()),
        group: def.and_then(|d| d.group.clone()),
    })
}

fn kind_word(t: &impl serde::Serialize) -> String {
    serde_json::to_value(t)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The language's type: programming, markup, data or prose.
pub fn kind(name: &str, cfg: &Languages) -> Option<String> {
    info(name, cfg).map(|i| i.kind)
}

/// A language named in `.gitattributes`: a registry name, or a Linguist name or alias, matched
/// without case as Linguist's `find_by_alias` does. A language's default alias is its name in
/// lower case with spaces as dashes (`linguist-language=cpp` is C++, `visual-basic-.net` is Visual
/// Basic .NET).
pub fn find(value: &str, cfg: &Languages) -> Option<String> {
    let wanted = value.trim().to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    if let Some(n) = cfg.registry.keys().find(|n| n.to_lowercase() == wanted) {
        return Some(n.clone());
    }
    let mut hits: Vec<&String> = LANGUAGES
        .iter()
        .filter(|(name, def)| {
            name.to_lowercase() == wanted
                || name.to_lowercase().replace(' ', "-") == wanted
                || def
                    .aliases
                    .iter()
                    .flatten()
                    .any(|a| a.to_lowercase() == wanted)
        })
        .map(|(name, _)| name)
        .collect();
    hits.sort();
    hits.first().map(|n| (*n).clone())
}
