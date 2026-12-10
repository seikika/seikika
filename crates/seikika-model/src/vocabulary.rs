//! Vocabulary across federated portals (D01M8W1HS7H5R80QYAAWY2MXASE,
//! docs/design/enterprise-federation.md §2).
//!
//! In one portal a kind name is unique, and `validate` rejects a second declaration. Across
//! portals the same word is common: a web monorepo's `Component` (a UI component) and the service
//! catalog's `Component` (a deployable) are different things, while every team's `Service` is
//! usually the same thing. Only the owners can say which, so a parent declares it:
//!
//! ```yaml
//! federation:
//!   terms:
//!     Service: {meaning: shared, steward: "group:catalog", aliases: {startup: Workload}}
//!     Component: {meaning: distinct}
//!   strictTerms: true   # an undeclared collision is an error, not a warning
//! ```
//!
//! A shared term merges in the parent's view, so this module checks that the merge is safe: no
//! base field with two types, no extension namespace with two owners. A distinct term stays
//! apart, labelled by source. An undeclared word that two owners use is a collision. It stays
//! apart until someone decides. One owner using a word in several portals (one package included
//! twice) is inherited: shared without a declaration.

use crate::manifest::{Kind, Manifest};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A parent's declaration about one word (`federation.terms.<Kind>`).
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TermDecl {
    /// `shared` (one concept; merged in this portal's view) or `distinct` (homonyms; kept apart).
    pub meaning: String,
    /// Who owns the shared concept's meaning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steward: Option<String>,
    /// Sources that call this concept by another kind name: source path → local kind name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub aliases: BTreeMap<String, String>,
    /// Why, for readers of the vocabulary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// One portal taking part: its source path below the declaring portal (`""` for itself).
pub struct Participant<'a> {
    /// Source path below the declaring portal, `a/b` for a grandchild.
    pub source: String,
    /// The participant's typed manifest, with extensions folded.
    pub manifest: &'a Manifest,
}

/// An extension namespace on one use of a term.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct NamespaceUse {
    /// Who owns the namespace in this use.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Field (without the namespace) → type.
    pub fields: BTreeMap<String, String>,
}

/// One portal's kind behind a term.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Use {
    /// Source path of the portal (`""` for the declaring portal).
    pub source: String,
    /// The kind's name in that portal (differs from the term when aliased).
    pub kind: String,
    /// The kind's owner in that portal.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Base field → type.
    pub fields: BTreeMap<String, String>,
    /// Extension namespaces on the kind in that portal.
    pub namespaces: BTreeMap<String, NamespaceUse>,
}

/// A word and what the federation makes of it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Term {
    /// The word: the kind name, or the declared term an alias maps to.
    pub name: String,
    /// `unique`, `shared`, `inherited`, `distinct` or `collision`.
    pub meaning: String,
    /// Who owns the shared concept, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steward: Option<String>,
    /// Each portal's kind behind the word.
    pub uses: Vec<Use>,
}

impl Term {
    /// Whether the parent's view merges the uses into one kind.
    pub fn merged(&self) -> bool {
        matches!(self.meaning.as_str(), "shared" | "inherited" | "unique")
    }
}

/// How bad a finding is: errors fail `validate --tree`.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Fails `validate --tree`.
    Error,
    /// Someone should decide.
    Warning,
    /// Worth knowing; nothing to fix.
    Info,
}

/// Something the declaring portal's operators should know or decide.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Finding {
    /// How bad it is.
    pub severity: Severity,
    /// `term.*` or `namespace.*`.
    pub code: &'static str,
    /// The word, or words for `term.near`.
    pub term: String,
    /// The source paths involved.
    pub sources: Vec<String>,
    /// What to decide or fix, naming the owners.
    pub message: String,
}

/// The analysis for one declaring portal and the portals below it.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct Vocabulary {
    /// Every word in the view, by name.
    pub terms: Vec<Term>,
    /// What operators should decide or fix, errors first.
    pub findings: Vec<Finding>,
}

impl Vocabulary {
    /// The term a source's kind belongs to.
    pub fn term_of(&self, source: &str, kind: &str) -> Option<&Term> {
        self.terms
            .iter()
            .find(|t| t.uses.iter().any(|u| u.source == source && u.kind == kind))
    }

    /// The findings that fail `validate --tree`.
    pub fn errors(&self) -> impl Iterator<Item = &Finding> {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
    }
}

fn who(o: &Option<String>) -> String {
    o.clone().unwrap_or_else(|| "an unnamed owner".into())
}

fn label(source: &str) -> String {
    if source.is_empty() {
        "this portal".into()
    } else {
        source.to_owned()
    }
}

fn type_of(f: &crate::manifest::Field) -> String {
    match (f.ty.as_str(), &f.values, &f.to, &f.items) {
        ("ref", _, Some(to), _) => format!("ref<{to}>"),
        ("list", _, _, Some(items)) => format!("list<{items}>"),
        (ty, _, _, _) => ty.to_owned(),
    }
}

fn use_of(source: &str, kind: &Kind) -> Use {
    let mut fields = BTreeMap::new();
    let mut namespaces: BTreeMap<String, NamespaceUse> = BTreeMap::new();
    for (name, f) in &kind.fields {
        match (&f.namespace, name.split_once(crate::extend::SEPARATOR)) {
            (Some(ns), Some((_, rest))) => {
                let entry = namespaces
                    .entry(ns.clone())
                    .or_insert_with(|| NamespaceUse {
                        owner: f.owner.clone(),
                        fields: BTreeMap::new(),
                    });
                entry.fields.insert(rest.to_owned(), type_of(f));
            }
            _ => {
                fields.insert(name.clone(), type_of(f));
            }
        }
    }
    Use {
        source: source.to_owned(),
        kind: kind.name.clone(),
        owner: kind.owner.clone(),
        fields,
        namespaces,
    }
}

/// Fold a name for spotting near-collisions: case, separators and a plural `s`.
pub fn fold_name(name: &str) -> String {
    let lower: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase();
    lower
        .strip_suffix("ies")
        .map(|s| format!("{s}y"))
        .or_else(|| lower.strip_suffix('s').map(str::to_owned))
        .unwrap_or(lower)
}

/// The terms a portal decides with: its own, plus each descendant's, so a decision made lower in
/// the tree travels up, and what is wrong with them. A descendant's aliases are re-rooted at its
/// path. The declaring portal's own decision always wins, and a disagreement with it is a
/// warning (`term.overrides`): that is how a parent resolves what a team decided. Two portals
/// below it that disagree about a word (`term.conflict`), name two stewards for it
/// (`term.steward-conflict`) or alias one source's kind to two kinds (`term.alias-conflict`) are
/// errors, because no declaration says which one holds; the nearer one is used meanwhile.
pub fn inherit(
    own: &BTreeMap<String, TermDecl>,
    below: &[(String, &BTreeMap<String, TermDecl>)],
) -> (BTreeMap<String, TermDecl>, Vec<Finding>) {
    let mut out = own.clone();
    let mut origin: BTreeMap<String, String> =
        own.keys().map(|t| (t.clone(), String::new())).collect();
    let mut findings = Vec::new();
    let mut ordered: Vec<&(String, &BTreeMap<String, TermDecl>)> = below.iter().collect();
    ordered.sort_by_key(|(path, _)| (path.matches('/').count(), path.clone()));
    for (path, terms) in ordered {
        for (term, decl) in *terms {
            let d = reroot(decl, path);
            let Some(have) = out.get_mut(term) else {
                out.insert(term.clone(), d);
                origin.insert(term.clone(), path.clone());
                continue;
            };
            let sides = Sides {
                term,
                from: &origin[term],
                path,
            };
            findings.extend(sides.compare(have, d));
        }
    }
    (out, findings)
}

/// A descendant's declaration with its aliases' sources named from the declaring portal.
fn reroot(decl: &TermDecl, path: &str) -> TermDecl {
    let mut d = decl.clone();
    d.aliases = d
        .aliases
        .into_iter()
        .map(|(source, kind)| {
            let source = if source.is_empty() {
                path.to_owned()
            } else {
                format!("{path}/{source}")
            };
            (source, kind)
        })
        .collect();
    d
}

/// Two declarations of one word: the one already held (from `from`, `""` for the declaring
/// portal) and one from `path`.
struct Sides<'a> {
    term: &'a str,
    from: &'a str,
    path: &'a str,
}

impl Sides<'_> {
    fn finding(&self, severity: Severity, code: &'static str, message: String) -> Finding {
        Finding {
            severity,
            code,
            term: self.term.to_owned(),
            sources: vec![self.from.to_owned(), self.path.to_owned()],
            message,
        }
    }

    /// Findings from comparing `have` with `d`, and `d`'s aliases added to `have` where they agree.
    fn compare(&self, have: &mut TermDecl, d: TermDecl) -> Vec<Finding> {
        let (term, b) = (self.term, self.path);
        let a = label(self.from);
        let own = self.from.is_empty();
        if have.meaning != d.meaning {
            return vec![if own {
                self.finding(
                    Severity::Warning,
                    "term.overrides",
                    format!(
                        "{b} declares {term} {} but this portal declares it {}; this portal's \
                     declaration applies, and {b}'s is ignored here",
                        d.meaning, have.meaning
                    ),
                )
            } else {
                self.finding(Severity::Error, "term.conflict", format!(
                    "{a} declares {term} {} and {b} declares it {}. Both are below this portal, \
                     so nothing says which holds; declare {term} here, or have one of them \
                     follow the other", have.meaning, d.meaning))
            }];
        }
        let mut out = Vec::new();
        if let (Some(x), Some(y)) = (&have.steward, &d.steward)
            && x != y
        {
            let (severity, code) = if own {
                (Severity::Warning, "term.overrides")
            } else {
                (Severity::Error, "term.steward-conflict")
            };
            out.push(self.finding(
                severity,
                code,
                format!(
                    "{a} names {x} as steward of {term} and {b} names {y}; a word has one steward"
                ),
            ));
        }
        for (source, kind) in d.aliases {
            match have.aliases.get(&source) {
                Some(other) if *other != kind => out.push(self.finding(
                    Severity::Error,
                    "term.alias-conflict",
                    format!(
                        "{a} aliases {source}'s {other} to {term} and {b} aliases its {kind}; a \
                         source has one kind for a word"
                    ),
                )),
                Some(_) => {}
                None => {
                    have.aliases.insert(source, kind);
                }
            }
        }
        out
    }
}

/// Declarations that apply to nothing. A portal with no children and no parent composes nothing
/// and feeds nothing, so its `terms` and `strictTerms` are unused. A portal with a parent still
/// passes its `terms` up, but `strictTerms` only governs the view it composes.
pub fn ignored(
    terms: &BTreeMap<String, TermDecl>,
    strict: bool,
    composes: bool,
    has_parent: bool,
) -> Vec<Finding> {
    let unused = !composes && !has_parent && !terms.is_empty();
    if !unused && !(strict && !composes) {
        return Vec::new();
    }
    let why = if unused {
        "this portal declares terms but composes no child portals and has no parent to pass them to"
    } else {
        "strictTerms governs the view a portal composes, and this portal composes no child portals"
    };
    vec![Finding {
        severity: Severity::Warning,
        code: "terms.ignored",
        term: terms.keys().cloned().collect::<Vec<_>>().join(", "),
        sources: vec![String::new()],
        message: format!("{why}, so it applies to nothing; declare it where the catalogs meet"),
    }]
}

/// The vocabulary a portal sees: its inherited terms analysed over `participants`, with the
/// findings of inheriting them, and `terms.ignored` when it composes nothing.
pub fn compose(
    participants: &[Participant<'_>],
    own: &BTreeMap<String, TermDecl>,
    below: &[(String, &BTreeMap<String, TermDecl>)],
    strict: bool,
    has_parent: bool,
) -> Vocabulary {
    let (terms, mut notes) = inherit(own, below);
    notes.extend(ignored(own, strict, participants.len() > 1, has_parent));
    let mut v = analyse(participants, &terms, strict);
    v.findings.extend(notes);
    v.findings
        .sort_by(|a, b| (a.severity, &a.term, a.code).cmp(&(b.severity, &b.term, b.code)));
    v
}

fn joined(items: impl Iterator<Item = String>) -> String {
    items.collect::<Vec<_>>().join(", ")
}

/// (source, local kind) → term, from declared aliases. Aliases naming no kind are errors.
fn aliases<'t>(
    participants: &[Participant<'_>],
    terms: &'t BTreeMap<String, TermDecl>,
    findings: &mut Vec<Finding>,
) -> BTreeMap<(&'t str, &'t str), &'t str> {
    let mut renamed = BTreeMap::new();
    for (term, decl) in terms {
        let problem = |code: &'static str, sources: Vec<String>, message: String| Finding {
            severity: Severity::Error,
            code,
            term: term.clone(),
            sources,
            message,
        };
        if !matches!(decl.meaning.as_str(), "shared" | "distinct") {
            findings.push(problem(
                "term.meaning",
                vec![],
                format!("term {term}: meaning must be shared or distinct"),
            ));
        }
        if decl.meaning == "distinct" && !decl.aliases.is_empty() {
            findings.push(problem(
                "term.alias-distinct",
                decl.aliases.keys().cloned().collect(),
                format!(
                    "term {term} is distinct but has aliases: an alias merges a source's kind into \
                     the word, which distinct forbids. Declare it shared, or drop the aliases"
                ),
            ));
        }
        for (source, kind) in &decl.aliases {
            let has_kind = |name: &str| {
                participants
                    .iter()
                    .any(|p| &p.source == source && p.manifest.kinds.iter().any(|k| k.name == name))
            };
            if !has_kind(kind) {
                findings.push(problem(
                    "term.alias",
                    vec![source.clone()],
                    format!(
                        "term {term}: alias {source}: {kind} names no kind {kind} in a source {source}"
                    ),
                ));
            } else if kind != term && has_kind(term) {
                findings.push(problem(
                    "term.alias-shadow",
                    vec![source.clone()],
                    format!(
                        "{source} already has its own kind {term}, so aliasing its {kind} to \
                         {term} would merge two kinds of one source into one word"
                    ),
                ));
            } else {
                // The first word to claim a kind keeps it; a second claim is the ambiguity.
                let other = *renamed
                    .entry((source.as_str(), kind.as_str()))
                    .or_insert(term.as_str());
                if other != term {
                    findings.push(problem(
                        "term.alias-ambiguous",
                        vec![source.clone()],
                        format!(
                            "{source}'s {kind} is aliased to both {other} and {term}; a kind \
                             belongs to one word"
                        ),
                    ));
                }
            }
        }
    }
    renamed
}

/// Every kind of every participant, grouped by the term it belongs to.
fn group(
    participants: &[Participant<'_>],
    renamed: &BTreeMap<(&str, &str), &str>,
) -> BTreeMap<String, Vec<Use>> {
    let mut by_term: BTreeMap<String, Vec<Use>> = BTreeMap::new();
    for p in participants {
        for k in &p.manifest.kinds {
            let term = renamed
                .get(&(p.source.as_str(), k.name.as_str()))
                .map_or_else(|| k.name.clone(), |t| (*t).to_owned());
            by_term.entry(term).or_default().push(use_of(&p.source, k));
        }
    }
    by_term
}

/// What a word means in this view, from its declaration and its uses.
fn meaning_of(decl: Option<&TermDecl>, uses: &[Use]) -> &'static str {
    let owners: BTreeSet<&Option<String>> = uses.iter().map(|u| &u.owner).collect();
    match decl.map(|d| d.meaning.as_str()) {
        Some("distinct") => "distinct",
        Some(_) => "shared",
        None if uses.len() == 1 => "unique",
        // One owner, or one unowned definition repeated (a package included twice).
        None if owners.len() == 1
            && (owners.iter().all(|o| o.is_some())
                || uses.iter().all(|u| u.fields == uses[0].fields)) =>
        {
            "inherited"
        }
        None => "collision",
    }
}

fn collision(name: &str, uses: &[Use], strict: bool) -> Finding {
    let owners: BTreeSet<&Option<String>> = uses.iter().map(|u| &u.owner).collect();
    Finding {
        severity: if strict {
            Severity::Error
        } else {
            Severity::Warning
        },
        code: "term.collision",
        term: name.into(),
        sources: uses.iter().map(|u| u.source.clone()).collect(),
        message: format!(
            "{name} is declared by {} with different owners or definitions ({}). They stay \
             separate kinds in this view. Declare terms.{name}.meaning: shared if they are one \
             concept, or distinct if the word means different things here",
            joined(uses.iter().map(|u| label(&u.source))),
            joined(owners.iter().map(|o| who(o))),
        ),
    }
}

/// Analyse the vocabulary of `participants` under the declaring portal's `terms`.
pub fn analyse(
    participants: &[Participant<'_>],
    terms: &BTreeMap<String, TermDecl>,
    strict: bool,
) -> Vocabulary {
    let mut findings = Vec::new();
    let renamed = aliases(participants, terms, &mut findings);
    let mut out = Vec::new();
    for (name, uses) in group(participants, &renamed) {
        let decl = terms.get(&name);
        let meaning = meaning_of(decl, &uses);
        match meaning {
            "collision" => findings.push(collision(&name, &uses, strict)),
            "shared" | "inherited" => check_merge(&name, &uses, decl, &mut findings),
            _ => {}
        }
        out.push(Term {
            name,
            meaning: meaning.to_owned(),
            steward: decl.and_then(|d| d.steward.clone()),
            uses,
        });
    }
    for term in terms.keys().filter(|t| !out.iter().any(|o| &o.name == *t)) {
        findings.push(Finding {
            severity: Severity::Warning,
            code: "term.unused",
            term: term.clone(),
            sources: vec![],
            message: format!("term {term} is declared but no portal in this view uses it"),
        });
    }
    near_names(&out, terms, &mut findings);
    findings.sort_by(|a, b| (a.severity, &a.term, a.code).cmp(&(b.severity, &b.term, b.code)));
    Vocabulary {
        terms: out,
        findings,
    }
}

/// Different words that fold to one spelling, unless each spelling is already decided.
fn near_names(out: &[Term], terms: &BTreeMap<String, TermDecl>, findings: &mut Vec<Finding>) {
    let mut folded: BTreeMap<String, Vec<&Term>> = BTreeMap::new();
    for t in out {
        folded.entry(fold_name(&t.name)).or_default().push(t);
    }
    for group in folded.values().filter(|g| g.len() > 1) {
        let names: Vec<&str> = group.iter().map(|t| t.name.as_str()).collect();
        if names.iter().all(|n| terms.contains_key(*n)) {
            continue;
        }
        findings.push(Finding {
            severity: Severity::Warning,
            code: "term.near",
            term: names.join(", "),
            sources: group
                .iter()
                .flat_map(|t| t.uses.iter().map(|u| u.source.clone()))
                .collect(),
            message: format!(
                "{} differ only in case, separators or plural. If they are one concept, alias one \
                 to the other under terms; if not, declare each distinct",
                names.join(" and ")
            ),
        });
    }
}

/// A merged term must merge safely: one type per base field, one owner per namespace.
fn check_merge(name: &str, uses: &[Use], decl: Option<&TermDecl>, findings: &mut Vec<Finding>) {
    check_base_fields(name, uses, findings);
    if let Some(steward) = decl.and_then(|d| d.steward.as_ref()) {
        check_steward(name, steward, uses, findings);
    }
    let mut namespaces: BTreeMap<&str, Vec<(&NamespaceUse, &Use)>> = BTreeMap::new();
    for u in uses {
        for (ns, n) in &u.namespaces {
            namespaces.entry(ns).or_default().push((n, u));
        }
    }
    for (ns, seen) in namespaces {
        let owners: BTreeSet<&Option<String>> = seen.iter().map(|(n, _)| &n.owner).collect();
        if owners.len() == 1 {
            check_versions(name, ns, &seen, findings);
            continue;
        }
        findings.push(Finding {
            severity: Severity::Error,
            code: "namespace.clash",
            term: name.into(),
            sources: seen.iter().map(|(_, u)| u.source.clone()).collect(),
            message: format!(
                "{name}.{ns} has more than one owner in a merged term: {}. In the merged view one \
                 would overwrite the other's values; rename one namespace",
                joined(seen.iter().map(|(n, u)| format!(
                    "{} in {}",
                    who(&n.owner),
                    label(&u.source)
                )))
            ),
        });
    }
}

fn check_base_fields(name: &str, uses: &[Use], findings: &mut Vec<Finding>) {
    let mut base: BTreeMap<&str, Vec<(&str, &Use)>> = BTreeMap::new();
    for u in uses {
        for (f, ty) in &u.fields {
            base.entry(f).or_default().push((ty, u));
        }
    }
    for (field, seen) in &base {
        let types: BTreeSet<&str> = seen.iter().map(|(t, _)| *t).collect();
        if types.len() < 2 {
            continue;
        }
        findings.push(Finding {
            severity: Severity::Error,
            code: "term.incompatible",
            term: name.into(),
            sources: seen.iter().map(|(_, u)| u.source.clone()).collect(),
            message: format!(
                "{name}.{field} has different types in a merged term: {}. Rename one, or move it \
                 into an extension namespace its owner controls",
                joined(seen.iter().map(|(t, u)| format!(
                    "{t} in {} ({})",
                    label(&u.source),
                    who(&u.owner)
                )))
            ),
        });
    }
}

fn check_steward(name: &str, steward: &str, uses: &[Use], findings: &mut Vec<Finding>) {
    let others: Vec<&Use> = uses
        .iter()
        .filter(|u| u.owner.as_deref().is_some_and(|o| o != steward))
        .collect();
    if others.is_empty() {
        return;
    }
    findings.push(Finding {
        severity: Severity::Info,
        code: "term.steward",
        term: name.into(),
        sources: others.iter().map(|u| u.source.clone()).collect(),
        message: format!(
            "{name} is stewarded by {steward}; {} still own their own definition. Their base \
             fields merge into the steward's view; converge by moving them into namespaces",
            joined(
                others
                    .iter()
                    .map(|u| format!("{} ({})", label(&u.source), who(&u.owner)))
            )
        ),
    });
}

/// One owner's namespace across the versions in use: a changed type breaks readers, a missing
/// field is skew.
fn check_versions(
    name: &str,
    ns: &str,
    seen: &[(&NamespaceUse, &Use)],
    findings: &mut Vec<Finding>,
) {
    let mut by_field: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    for (n, u) in seen {
        for (f, ty) in &n.fields {
            by_field.entry(f).or_default().push((ty, &u.source));
        }
    }
    for (field, have) in by_field {
        let types: BTreeSet<&str> = have.iter().map(|(t, _)| *t).collect();
        if types.len() > 1 {
            findings.push(Finding {
                severity: Severity::Error,
                code: "namespace.breaking",
                term: name.into(),
                sources: have.iter().map(|(_, s)| (*s).to_owned()).collect(),
                message: format!(
                    "{name}.{ns}.{field} changed type between versions in use: {}. Add a new \
                     field instead of changing a published one",
                    joined(have.iter().map(|(t, s)| format!("{t} in {}", label(s))))
                ),
            });
            continue;
        }
        if have.len() == seen.len() {
            continue;
        }
        let missing: Vec<String> = seen
            .iter()
            .map(|(_, u)| u.source.clone())
            .filter(|s| !have.iter().any(|(_, h)| h == s))
            .collect();
        findings.push(Finding {
            severity: Severity::Info,
            code: "namespace.skew",
            term: name.into(),
            sources: missing.clone(),
            message: format!(
                "{name}.{ns}.{field} is in {} of {} sources; {} run an earlier version of {}'s \
                 extension. The merged view shows it where present",
                have.len(),
                seen.len(),
                joined(missing.iter().map(|s| label(s))),
                who(&seen[0].0.owner)
            ),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn portal(kinds: Value, extensions: Value) -> Manifest {
        serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "p", "owner": "group:x", "seikika": "0.5"},
            "kinds": kinds, "kindExtensions": extensions
        }))
        .unwrap()
    }

    fn kind(name: &str, owner: &str, fields: Value) -> Value {
        json!({"name": name, "owner": owner, "identityFrom": ["native"], "fields": fields,
               "sources": {"default": ["native"]}})
    }

    fn decl(meaning: &str) -> TermDecl {
        TermDecl {
            meaning: meaning.into(),
            ..TermDecl::default()
        }
    }

    #[test]
    fn undeclared_homonyms_collide_and_declarations_resolve_them() {
        let web = portal(
            json!([kind(
                "Component",
                "group:web",
                json!({"props": {"type": "integer"}})
            )]),
            json!([]),
        );
        let cat = portal(
            json!([kind(
                "Component",
                "group:catalog",
                json!({"tier": {"type": "string"}})
            )]),
            json!([]),
        );
        let ps = [
            Participant {
                source: "web".into(),
                manifest: &web,
            },
            Participant {
                source: "catalog".into(),
                manifest: &cat,
            },
        ];
        let v = analyse(&ps, &BTreeMap::new(), false);
        assert_eq!(v.terms[0].meaning, "collision");
        assert_eq!(v.findings[0].code, "term.collision");
        assert_eq!(v.findings[0].severity, Severity::Warning);
        assert_eq!(
            analyse(&ps, &BTreeMap::new(), true).findings[0].severity,
            Severity::Error
        );

        let terms = BTreeMap::from([("Component".to_string(), decl("distinct"))]);
        let v = analyse(&ps, &terms, true);
        assert_eq!(v.terms[0].meaning, "distinct");
        assert!(v.findings.is_empty(), "{:#?}", v.findings);
    }

    #[test]
    fn one_owner_in_many_portals_is_inherited() {
        let a = portal(
            json!([kind("Service", "group:catalog", json!({}))]),
            json!([]),
        );
        let ps = [
            Participant {
                source: "a".into(),
                manifest: &a,
            },
            Participant {
                source: "b".into(),
                manifest: &a,
            },
        ];
        let v = analyse(&ps, &BTreeMap::new(), true);
        assert_eq!(v.terms[0].meaning, "inherited");
        assert!(v.findings.is_empty());
    }

    #[test]
    fn shared_terms_must_merge_safely() {
        let a = portal(
            json!([kind(
                "Service",
                "group:catalog",
                json!({"tier": {"type": "string"}})
            )]),
            json!([{"kind": "Service", "namespace": "ci", "owner": "group:ci",
                    "fields": {"coverage": {"type": "number"}, "signed": {"type": "boolean"}}}]),
        );
        let b = portal(
            json!([kind(
                "Workload",
                "group:startup",
                json!({"tier": {"type": "integer"}})
            )]),
            json!([{"kind": "Workload", "namespace": "ci", "owner": "group:startup-build",
                    "fields": {"coverage": {"type": "number"}}}]),
        );
        let c = portal(
            json!([kind("Service", "group:catalog", json!({}))]),
            json!([{"kind": "Service", "namespace": "ci", "owner": "group:ci",
                    "fields": {"coverage": {"type": "number"}}}]),
        );
        let ps = [
            Participant {
                source: "a".into(),
                manifest: &a,
            },
            Participant {
                source: "startup".into(),
                manifest: &b,
            },
            Participant {
                source: "c".into(),
                manifest: &c,
            },
        ];
        let mut d = decl("shared");
        d.steward = Some("group:catalog".into());
        d.aliases.insert("startup".into(), "Workload".into());
        let v = analyse(&ps, &BTreeMap::from([("Service".to_string(), d)]), false);
        assert_eq!(v.terms.len(), 1);
        let codes: Vec<_> = v.findings.iter().map(|f| f.code).collect();
        assert_eq!(
            codes,
            ["namespace.clash", "term.incompatible", "term.steward"]
        );

        // Without the startup, the two catalog portals only skew.
        let v = analyse(
            &[ps[0].clone_ref(), ps[2].clone_ref()],
            &BTreeMap::new(),
            true,
        );
        let codes: Vec<_> = v.findings.iter().map(|f| f.code).collect();
        assert_eq!(codes, ["namespace.skew"]);
        assert_eq!(v.findings[0].sources, ["c"]);
    }

    #[test]
    fn composition_re_roots_child_aliases_and_reports_bad_declarations() {
        let fields = json!({
            "custodian": {"type": "ref", "to": "Group"},
            "labels": {"type": "list", "items": "string"}
        });
        let root = portal(
            json!([kind("Service", "group:catalog", fields.clone())]),
            json!([]),
        );
        let child = portal(json!([kind("Workload", "group:apps", fields)]), json!([]));
        let participants = [
            Participant {
                source: String::new(),
                manifest: &root,
            },
            Participant {
                source: "apps".into(),
                manifest: &child,
            },
        ];
        let service = TermDecl {
            meaning: "shared".into(),
            steward: Some("group:catalog".into()),
            ..TermDecl::default()
        };
        let own = BTreeMap::from([
            ("Service".into(), service),
            ("Unused".into(), decl("unknown")),
        ]);
        let child_terms = BTreeMap::from([
            (
                "Service".into(),
                TermDecl {
                    meaning: "shared".into(),
                    steward: Some("group:apps".into()),
                    aliases: BTreeMap::from([(String::new(), "Workload".into())]),
                    ..TermDecl::default()
                },
            ),
            (
                "Lost".into(),
                TermDecl {
                    meaning: "shared".into(),
                    aliases: BTreeMap::from([(String::new(), "Deleted".into())]),
                    ..TermDecl::default()
                },
            ),
        ]);

        let view = compose(
            &participants,
            &own,
            &[("apps".into(), &child_terms)],
            true,
            false,
        );
        let merged = view.term_of("apps", "Workload").unwrap();
        assert_eq!(merged.name, "Service");
        assert!(merged.merged());
        assert_eq!(merged.steward.as_deref(), Some("group:catalog"));
        assert_eq!(merged.uses[0].fields["custodian"], "ref<Group>");
        assert_eq!(merged.uses[0].fields["labels"], "list<string>");
        assert_eq!(
            view.errors()
                .map(|finding| finding.code)
                .collect::<Vec<_>>(),
            ["term.alias", "term.meaning"]
        );
        assert!(view.findings.iter().any(|finding| {
            finding.code == "term.overrides" && finding.sources == ["", "apps"]
        }));
    }

    #[test]
    fn a_published_extension_field_cannot_change_type_under_one_owner() {
        let with_coverage = |ty: &str| {
            portal(
                json!([kind("Service", "group:catalog", json!({}))]),
                json!([{"kind": "Service", "namespace": "ci", "owner": "group:ci",
                        "fields": {"coverage": {"type": ty}}}]),
            )
        };
        let old = with_coverage("number");
        let new = with_coverage("string");
        let view = analyse(
            &[
                Participant {
                    source: "old".into(),
                    manifest: &old,
                },
                Participant {
                    source: "new".into(),
                    manifest: &new,
                },
            ],
            &BTreeMap::new(),
            true,
        );
        let [finding] = view.findings.as_slice() else {
            panic!("expected one incompatible field: {:?}", view.findings);
        };
        assert_eq!(finding.code, "namespace.breaking");
        assert_eq!(finding.severity, Severity::Error);
        assert_eq!(finding.sources, ["old", "new"]);
        assert!(finding.message.contains("Service.ci.coverage"));
    }

    #[test]
    fn one_unowned_definition_in_many_portals_is_inherited() {
        let a = portal(
            json!([{"name": "SizedFile", "identityFrom": ["native"],
            "fields": {"lines": {"type": "integer"}}, "sources": {"default": ["native"]}}]),
            json!([]),
        );
        let ps = [
            Participant {
                source: "web".into(),
                manifest: &a,
            },
            Participant {
                source: "api".into(),
                manifest: &a,
            },
        ];
        assert_eq!(
            analyse(&ps, &BTreeMap::new(), true).terms[0].meaning,
            "inherited"
        );
    }

    #[test]
    fn near_names_are_flagged() {
        let a = portal(json!([kind("Component", "group:a", json!({}))]), json!([]));
        let b = portal(json!([kind("Components", "group:b", json!({}))]), json!([]));
        let ps = [
            Participant {
                source: "a".into(),
                manifest: &a,
            },
            Participant {
                source: "b".into(),
                manifest: &b,
            },
        ];
        let v = analyse(&ps, &BTreeMap::new(), false);
        assert_eq!(v.findings[0].code, "term.near");
        assert_eq!(fold_name("Policies"), "policy");
        let decided = BTreeMap::from([
            ("Component".into(), decl("distinct")),
            ("Components".into(), decl("distinct")),
        ]);
        assert!(analyse(&ps, &decided, true).findings.is_empty());
    }

    #[test]
    fn decisions_travel_up_and_the_nearer_portal_wins() {
        let own = BTreeMap::from([("Component".to_string(), decl("distinct"))]);
        let mut ledger = decl("shared");
        ledger.aliases.insert("treasury".into(), "Book".into());
        let org = BTreeMap::from([
            ("Ledger".to_string(), ledger),
            ("Component".to_string(), decl("shared")),
        ]);
        let (t, notes) = inherit(&own, &[("finance".into(), &org)]);
        assert_eq!(t["Component"].meaning, "distinct");
        assert_eq!(t["Ledger"].aliases["finance/treasury"], "Book");
        // The parent's own decision overrides finance's, and says so.
        assert_eq!(notes.len(), 1);
        assert_eq!(
            (notes[0].code, notes[0].severity),
            ("term.overrides", Severity::Warning)
        );
    }

    fn codes(notes: &[Finding]) -> Vec<&'static str> {
        notes.iter().map(|f| f.code).collect()
    }

    #[test]
    fn two_portals_below_that_disagree_are_a_conflict_naming_both() {
        let web = BTreeMap::from([("Component".to_string(), decl("distinct"))]);
        let mobile = BTreeMap::from([("Component".to_string(), decl("shared"))]);
        let (_, notes) = inherit(
            &BTreeMap::new(),
            &[("web".into(), &web), ("mobile".into(), &mobile)],
        );
        assert_eq!(codes(&notes), ["term.conflict"]);
        assert_eq!(notes[0].severity, Severity::Error);
        assert!(notes[0].message.contains("mobile") && notes[0].message.contains("web"));
        // The same decision twice is no conflict.
        let (_, notes) = inherit(
            &BTreeMap::new(),
            &[("web".into(), &web), ("mobile".into(), &web)],
        );
        assert!(notes.is_empty());
    }

    #[test]
    fn stewards_and_aliases_that_disagree_are_errors() {
        let mut a = decl("shared");
        a.steward = Some("group:cto".into());
        a.aliases.insert("kumo".into(), "Workload".into());
        let mut b = decl("shared");
        b.steward = Some("group:platform".into());
        // The kumo portal aliases itself (`""`), which is the same source x aliases as `kumo`.
        b.aliases.insert(String::new(), "Asset".into());
        let (ta, tb) = (
            BTreeMap::from([("Service".to_string(), a)]),
            BTreeMap::from([("Service".to_string(), b)]),
        );
        let (_, notes) = inherit(
            &BTreeMap::new(),
            &[("x".into(), &ta), ("x/kumo".into(), &tb)],
        );
        assert_eq!(
            codes(&notes),
            ["term.steward-conflict", "term.alias-conflict"]
        );
    }

    #[test]
    fn alias_mistakes_are_errors() {
        let startup = portal(
            json!([
                kind("Workload", "group:s", json!({})),
                kind("Service", "group:s", json!({}))
            ]),
            json!([]),
        );
        let ps = [Participant {
            source: "startup".into(),
            manifest: &startup,
        }];
        let mut shadow = decl("shared");
        shadow.aliases.insert("startup".into(), "Workload".into());
        let v = analyse(
            &ps,
            &BTreeMap::from([("Service".to_string(), shadow.clone())]),
            false,
        );
        assert_eq!(codes(&v.findings), ["term.alias-shadow"]);
        let mut distinct = decl("distinct");
        distinct.aliases.insert("startup".into(), "Workload".into());
        let v = analyse(
            &ps,
            &BTreeMap::from([("Asset".to_string(), distinct)]),
            false,
        );
        assert!(codes(&v.findings).contains(&"term.alias-distinct"));
        let mut asset = decl("shared");
        asset.aliases.insert("startup".into(), "Workload".into());
        let mut other = decl("shared");
        other.aliases.insert("startup".into(), "Workload".into());
        let alone = portal(json!([kind("Workload", "group:s", json!({}))]), json!([]));
        let ps = [Participant {
            source: "startup".into(),
            manifest: &alone,
        }];
        let v = analyse(
            &ps,
            &BTreeMap::from([("Asset".to_string(), asset), ("Service".to_string(), other)]),
            false,
        );
        // One of the two words is left with nothing, which is also reported.
        assert_eq!(codes(&v.findings), ["term.alias-ambiguous", "term.unused"]);
    }

    #[test]
    fn terms_on_a_portal_that_composes_nothing_are_ignored_and_say_so() {
        let terms = BTreeMap::from([("Service".to_string(), decl("shared"))]);
        // No children and no parent: terms apply to nothing.
        assert_eq!(
            codes(&ignored(&terms, false, false, false)),
            ["terms.ignored"]
        );
        // strictTerms governs only a view the portal composes, even with a parent.
        assert_eq!(
            codes(&ignored(&BTreeMap::new(), true, false, true)),
            ["terms.ignored"]
        );
        // A child's terms travel up to its parent, so they are not ignored.
        assert!(ignored(&terms, false, false, true).is_empty());
        assert!(ignored(&terms, true, true, false).is_empty());
        assert!(ignored(&BTreeMap::new(), false, false, false).is_empty());
    }

    impl Participant<'_> {
        fn clone_ref(&self) -> Participant<'_> {
            Participant {
                source: self.source.clone(),
                manifest: self.manifest,
            }
        }
    }
}
