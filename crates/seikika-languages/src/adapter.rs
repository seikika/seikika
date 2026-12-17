//! The one place this crate calls `seikika-linguist`, so a change in its API (or a move back to
//! upstream `linguist` once our topics are merged there) touches this file alone.

use linguist::LanguageType;
use linguist::definitions::{LANGUAGES, language};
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

/// The languages that list `path`'s extension, the longest compound extension first, ignoring
/// case as Linguist does (`X.PY` is Python, `Syntax.tmLanguage` is XML Property List).
pub fn by_extension(path: &str) -> Vec<String> {
    names(linguist::detect_language_by_extension(path))
}

/// The languages Linguist's `heuristics.yml` picks for `path`'s extension from `content`,
/// matching the extension ignoring case as [`by_extension`] does.
pub fn by_heuristics(path: &str, content: &str) -> Vec<String> {
    names(linguist::disambiguate(path, content))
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
    // Linguist keeps `LANGUAGES` sorted by name, as `str` orders it.
    LANGUAGES.iter().map(|l| l.name).collect()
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
    let def = language(name);
    Some(Info {
        kind: own.or_else(|| def.map(|d| kind_word(d.language_type).to_owned()))?,
        color: def.and_then(|d| d.color).map(str::to_owned),
        group: def.and_then(|d| d.group).map(str::to_owned),
    })
}

/// The word `languages.yml` uses for a language's type.
fn kind_word(t: LanguageType) -> &'static str {
    match t {
        LanguageType::Data => "data",
        LanguageType::Programming => "programming",
        LanguageType::Markup => "markup",
        LanguageType::Prose => "prose",
    }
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
    // `LANGUAGES` is sorted by name, so the first hit is the one a sorted search would pick.
    LANGUAGES
        .iter()
        .find(|def| {
            let name = def.name.to_lowercase();
            name == wanted
                || name.replace(' ', "-") == wanted
                || def
                    .aliases
                    .unwrap_or_default()
                    .iter()
                    .any(|a| a.to_lowercase() == wanted)
        })
        .map(|def| def.name.to_owned())
}
