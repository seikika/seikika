//! Classification: a path, and its contents when it has any, to one language.
//!
//! Linguist's order, with the portal's policy where it applies. An explicit statement wins
//! (`.gitattributes` `linguist-language`, then a registry entry's `paths`), then a modeline, then
//! each of filename, shebang and extension narrows the candidates, the portal's registry first;
//! heuristics settle what content can. What stays ambiguous takes the portal's `prefer` for the
//! extension, then Linguist's popular languages, and is otherwise reported as ambiguous: there is
//! no Bayesian classifier, so nothing is guessed.

use crate::adapter as lx;
use crate::profile::Policy;
use seikika_model::languages::RegistryLanguage;
use serde::Serialize;
use std::collections::BTreeMap;

/// The answer for one path.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct Classification {
    /// The language, when one is settled.
    pub language: Option<String>,
    /// The candidates left when none is: Linguist could not tell them apart.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<String>,
    /// What decided: `gitattributes`, `registry`, `modeline`, `filename`, `shebang`,
    /// `extension`, `heuristics`, `prefer`, `popular`, or `none`.
    pub strategy: &'static str,
    pub generated: bool,
    pub vendored: bool,
    pub documentation: bool,
    pub binary: bool,
    /// Whether it counts toward language statistics, as `linguist-detectable` says; by default
    /// programming and markup files that are none of generated, vendored and documentation.
    pub detectable: bool,
}

/// What `.gitattributes` says about a path, each `None` when it says nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attributes {
    pub language: Option<String>,
    pub generated: Option<bool>,
    pub vendored: Option<bool>,
    pub documentation: Option<bool>,
    pub detectable: Option<bool>,
}

/// Classify `path`. `bytes` are the start of the file, for the binary check; `None` for a path
/// that doesn't exist yet or can't be read, which is classified as an empty file would be.
pub fn classify(
    policy: &Policy,
    path: &str,
    bytes: Option<&[u8]>,
    attrs: &Attributes,
) -> Classification {
    let binary = bytes.is_some_and(lx::is_binary);
    let content = bytes
        .filter(|_| !binary)
        .map(|b| String::from_utf8_lossy(b).into_owned());
    let content = content.as_deref();
    let (language, candidates, strategy) = language(policy, path, content, attrs, binary);
    let generated = attrs
        .generated
        .unwrap_or_else(|| lx::is_generated(path, content));
    let vendored = attrs.vendored.unwrap_or_else(|| lx::is_vendored(path));
    let documentation = attrs
        .documentation
        .unwrap_or_else(|| lx::is_documentation(path));
    let kind = language.as_deref().and_then(|l| lx::kind(l, &policy.cfg));
    let detectable = attrs.detectable.unwrap_or(
        matches!(kind.as_deref(), Some("programming" | "markup"))
            && !generated
            && !vendored
            && !documentation,
    );
    Classification {
        language,
        candidates,
        strategy,
        generated,
        vendored,
        documentation,
        binary,
        detectable,
    }
}

/// A settled language or the candidates left, and the strategy that decided.
type Answer = (Option<String>, Vec<String>, &'static str);

fn settled(language: impl Into<String>, strategy: &'static str) -> Answer {
    (Some(language.into()), Vec::new(), strategy)
}

/// What one path offers the strategies that read its name and contents.
struct Subject<'a> {
    registry: &'a BTreeMap<String, RegistryLanguage>,
    path: &'a str,
    /// The file name, the last segment of `path`.
    name: &'a str,
    content: Option<&'a str>,
}

/// A strategy that lists the candidate languages it finds for a subject.
type Narrow = fn(&Subject) -> Vec<String>;

/// Filename, shebang and extension, in Linguist's order. Each narrows the candidates the
/// earlier ones left; the portal's registry answers before Linguist at each step.
const NARROWING: [(&str, Narrow); 3] = [
    ("filename", by_filename),
    ("shebang", by_shebang),
    ("extension", by_extension),
];

fn language(
    policy: &Policy,
    path: &str,
    content: Option<&str>,
    attrs: &Attributes,
    binary: bool,
) -> Answer {
    if let Some(answer) = stated(policy, path, content, attrs, binary) {
        return answer;
    }
    let subject = Subject {
        registry: &policy.cfg.registry,
        path,
        name: path.rsplit('/').next().unwrap_or(path),
        content,
    };
    let mut candidates: Vec<String> = Vec::new();
    let mut last = "none";
    for (strategy, run) in NARROWING {
        let narrowed = narrow(&candidates, run(&subject));
        if narrowed != candidates {
            last = strategy;
        }
        candidates = narrowed;
        if candidates.len() == 1 {
            return settled(candidates.remove(0), last);
        }
    }
    if candidates.len() > 1 {
        return undecided(policy, &subject, candidates);
    }
    (None, Vec::new(), "none")
}

/// What decides before any candidate is weighed: `.gitattributes`, a registry entry's `paths`,
/// a binary file (no language), then a modeline naming one language.
fn stated(
    policy: &Policy,
    path: &str,
    content: Option<&str>,
    attrs: &Attributes,
    binary: bool,
) -> Option<Answer> {
    if let Some(l) = attrs
        .language
        .as_deref()
        .and_then(|l| lx::find(l, &policy.cfg))
    {
        return Some(settled(l, "gitattributes"));
    }
    if let Some(l) = policy.assigned(path) {
        return Some(settled(l, "registry"));
    }
    if binary {
        return Some((None, Vec::new(), "none"));
    }
    match lx::by_modeline(content?).as_slice() {
        [only] => Some(settled(only.clone(), "modeline")),
        _ => None,
    }
}

/// `candidates` narrowed by what a strategy `found`: the languages in both, or `found` when there
/// were none yet. A strategy that finds nothing, or nothing in common, leaves them as they were.
fn narrow(candidates: &[String], found: Vec<String>) -> Vec<String> {
    if candidates.is_empty() {
        return found;
    }
    let both: Vec<String> = candidates
        .iter()
        .filter(|c| found.contains(c))
        .cloned()
        .collect();
    if both.is_empty() {
        candidates.to_vec()
    } else {
        both
    }
}

/// The registry's languages that list this exact file name, else Linguist's.
fn by_filename(s: &Subject) -> Vec<String> {
    let own: Vec<String> = s
        .registry
        .iter()
        .filter(|(_, r)| r.filenames.iter().any(|f| f == s.name))
        .map(|(n, _)| n.clone())
        .collect();
    if own.is_empty() {
        lx::by_filename(s.path)
    } else {
        own
    }
}

/// The registry's languages run by the shebang's interpreter, else Linguist's.
fn by_shebang(s: &Subject) -> Vec<String> {
    let Some(text) = s.content else {
        return Vec::new();
    };
    let interpreter = lx::interpreter(text);
    let own: Vec<String> = s
        .registry
        .iter()
        .filter(|(_, r)| {
            interpreter
                .as_deref()
                .is_some_and(|i| r.interpreters.iter().any(|x| x == i))
        })
        .map(|(n, _)| n.clone())
        .collect();
    if own.is_empty() {
        lx::by_shebang(text)
    } else {
        own
    }
}

/// The registry language with the longest matching extension (ignoring case, as Linguist's own
/// compound extensions do), else Linguist's languages for the extension.
fn by_extension(s: &Subject) -> Vec<String> {
    let lower = s.name.to_ascii_lowercase();
    s.registry
        .iter()
        .flat_map(|(n, r)| r.extensions.iter().map(move |e| (e, n)))
        .filter(|(e, _)| lower.ends_with(&e.to_ascii_lowercase()) && lower.len() > e.len())
        .max_by_key(|(e, _)| e.len())
        .map(|(_, n)| vec![n.clone()])
        .unwrap_or_else(|| lx::by_extension(s.path))
}

/// More than one candidate is left: Linguist's heuristics on the contents, then the portal's
/// `prefer` for the longest extension it names (ignoring case), then the one popular candidate;
/// otherwise ambiguous. A path with no text yet (one that doesn't exist, or an empty file) takes
/// `prefer` first, then the heuristics on empty text: a new `.yml` settles on YAML, and the
/// portal's choice isn't lost to a rule's fallback or changed by saving the file empty.
fn undecided(policy: &Policy, s: &Subject, mut candidates: Vec<String>) -> Answer {
    if s.content.is_none_or(|t| t.trim().is_empty())
        && let Some(l) = preferred(policy, s, &candidates)
    {
        return settled(l, "prefer");
    }
    let by_content = lx::by_heuristics(s.path, s.content.unwrap_or_default());
    let narrowed: Vec<String> = candidates
        .iter()
        .filter(|c| by_content.contains(c))
        .cloned()
        .collect();
    if let [only] = narrowed.as_slice() {
        return settled(only.clone(), "heuristics");
    }
    if narrowed.len() > 1 {
        candidates = narrowed;
    }
    if let Some(l) = preferred(policy, s, &candidates) {
        return settled(l, "prefer");
    }
    let popular: Vec<&String> = candidates.iter().filter(|c| lx::is_popular(c)).collect();
    if let [only] = popular.as_slice() {
        return settled((*only).clone(), "popular");
    }
    candidates.sort();
    (None, candidates, "none")
}

/// The portal's `prefer` language for the longest extension that ends the file name and names one
/// of `candidates`, ignoring case like the registry's.
fn preferred(policy: &Policy, s: &Subject, candidates: &[String]) -> Option<String> {
    let lower = s.name.to_ascii_lowercase();
    policy
        .cfg
        .prefer
        .iter()
        .filter(|(ext, l)| {
            lower.ends_with(&ext.to_ascii_lowercase())
                && lower.len() > ext.len()
                && candidates.contains(l)
        })
        .max_by_key(|(ext, _)| ext.len())
        .map(|(_, l)| l.clone())
}
