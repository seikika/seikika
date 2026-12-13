//! The whole checkout as connector records: one `language` record per language its files are
//! written in and one `unit` record per unit, which the reserved `Language` and `Unit` kinds map.

use crate::classify::{Classification, classify};
use crate::resolve::{Resolver, Status};
use crate::units::{self, Unit};
use crate::{adapter as lx, read_head};
use seikika_model::languages::{language_id, slug};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const STANDARD_GAP_SAMPLE_LIMIT: usize = 5;

#[derive(Default)]
struct LanguageTally {
    files: u64,
    bytes: u64,
    detectable_bytes: u64,
    generated: u64,
    vendored: u64,
    documentation: u64,
    excluded: u64,
    ungoverned: u64,
    /// Files an `exclude` entry matches, or generated or `.gitattributes`-vendored with no dialect
    /// naming them: no profile is expected to govern them.
    left_out: u64,
    standard_scope: u64,
    without_standards: u64,
    standard_gap_examples: Vec<String>,
    /// unit id → bytes
    units: BTreeMap<String, u64>,
}

impl LanguageTally {
    /// Counts one file of the language: its classes, its policy status and whether any standard
    /// applies to it.
    fn add(
        &mut self,
        path: &str,
        bytes: u64,
        class: &Classification,
        status: Status,
        unstandardized: bool,
    ) {
        self.files += 1;
        self.bytes += bytes;
        self.generated += u64::from(class.generated);
        self.vendored += u64::from(class.vendored);
        self.documentation += u64::from(class.documentation);
        self.excluded += u64::from(status == Status::Excluded);
        // An ambiguous file has no profile either: no policy says what checks it.
        self.ungoverned += u64::from(matches!(status, Status::Unprofiled | Status::Ambiguous));
        self.left_out += u64::from(matches!(status, Status::Excluded | Status::Ignored));
        if matches!(status, Status::Profiled | Status::Unprofiled) {
            self.standard_scope += 1;
            if unstandardized {
                self.without_standards += 1;
                if self.standard_gap_examples.len() < STANDARD_GAP_SAMPLE_LIMIT {
                    self.standard_gap_examples.push(path.to_owned());
                }
            }
        }
    }
}

#[derive(Default)]
struct UnitTally {
    files: u64,
    bytes: u64,
    /// language → (bytes, programming or markup)
    languages: BTreeMap<String, (u64, bool)>,
}

/// Records for every file in `files` (checkout-relative), with the resolver's units. Each record
/// is `(kind, external id, data)`.
pub fn records(r: &Resolver, files: &[String]) -> Vec<(&'static str, String, Value)> {
    let all = r.units().unwrap_or_default();
    let mut tallies = tally(r, files, all);
    let mut out = Vec::new();
    for (name, t) in &tallies.languages {
        out.push((
            "language",
            language_id(name),
            language_record(r, name, t, tallies.detectable_bytes),
        ));
    }
    for u in all {
        let t = tallies.units.remove(&u.id()).unwrap_or_default();
        out.push(("unit", u.id(), unit_record(r, u, all, &t)));
    }
    out
}

#[derive(Default)]
struct Tallies {
    languages: BTreeMap<String, LanguageTally>,
    units: BTreeMap<String, UnitTally>,
    detectable_bytes: u64,
}

fn tally(r: &Resolver, files: &[String], all: &[Unit]) -> Tallies {
    let cfg = &r.policy.cfg;
    let mut tallies = Tallies::default();
    for path in files {
        let full = r.root.join(path);
        // Links are skipped, as Linguist does: one could point outside the checkout, or count a
        // file twice.
        let Ok(meta) = std::fs::symlink_metadata(&full) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let bytes = meta.len();
        let head = read_head(&full);
        let class = classify(&r.policy, path, head.as_deref(), &r.attrs_for(path));
        let owners = units::owners(path, all);
        for u in &owners {
            let t = tallies.units.entry(u.id()).or_default();
            t.files += 1;
            t.bytes += bytes;
        }
        let Some(language) = class.language.clone() else {
            continue;
        };
        let res = r.answer(path, true, class.clone(), all);
        let t = tallies.languages.entry(language.clone()).or_default();
        t.add(path, bytes, &class, res.status, res.standards.is_empty());
        if class.detectable {
            t.detectable_bytes += bytes;
            tallies.detectable_bytes += bytes;
        }
        let counts = matches!(
            lx::kind(&language, cfg).as_deref(),
            Some("programming" | "markup")
        );
        for u in &owners {
            *t.units.entry(u.id()).or_default() += bytes;
            let entry = tallies
                .units
                .get_mut(&u.id())
                .expect("tallied above")
                .languages
                .entry(language.clone())
                .or_insert((0, counts));
            entry.0 += bytes;
        }
    }
    tallies
}

/// The file count and unrounded detectable bytes for a programming language.
pub struct ProgrammingLanguage {
    pub name: String,
    pub files: u64,
    pub detectable_bytes: u64,
}

/// Programming-language counts and the denominator for language shares, including detectable markup.
pub fn programming_languages(r: &Resolver, files: &[String]) -> (Vec<ProgrammingLanguage>, u64) {
    let tallies = tally(r, files, &[]);
    let languages = tallies
        .languages
        .into_iter()
        .filter(|(name, _)| lx::kind(name, &r.policy.cfg).as_deref() == Some("programming"))
        .map(|(name, tally)| ProgrammingLanguage {
            name,
            files: tally.files,
            detectable_bytes: tally.detectable_bytes,
        })
        .collect();
    (languages, tallies.detectable_bytes)
}

/// The share of `part` in `whole`, to a tenth of a percent, or to a hundredth below 0.1% so that
/// a language that counts never reads as none; 0.01 is the least. None when `part` is 0: the
/// language does not count toward the share.
pub fn share(part: u64, whole: u64) -> Option<f64> {
    if part == 0 || whole == 0 {
        return None;
    }
    // Bytes in a checkout stay far below 2^52, so the conversion is exact.
    #[allow(clippy::cast_precision_loss)]
    let percent = part as f64 * 100.0 / whole as f64;
    let tenths = (percent * 10.0).round() / 10.0;
    Some(if tenths > 0.0 {
        tenths
    } else {
        ((percent * 100.0).round() / 100.0).max(0.01)
    })
}

/// Whether a language has the profile it needs: `yes`; `missing` when some of its files have no
/// policy at all; or `not needed` when every file is left out (matched by an `exclude` entry, or
/// generated or `.gitattributes`-vendored with no dialect naming it).
fn coverage(profiled: bool, ungoverned: u64) -> &'static str {
    if profiled {
        "yes"
    } else if ungoverned > 0 {
        "missing"
    } else {
        "not needed"
    }
}

fn by_bytes(map: &BTreeMap<String, u64>) -> Vec<String> {
    let mut v: Vec<(&String, &u64)> = map.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    v.into_iter().map(|(k, _)| k.clone()).collect()
}

fn language_record(r: &Resolver, name: &str, t: &LanguageTally, detectable_total: u64) -> Value {
    let cfg = &r.policy.cfg;
    let info = lx::info(name, cfg);
    let profile = r.policy.profile(name);
    let mut tools = Vec::new();
    let mut standards = Vec::new();
    let mut checklists = Vec::new();
    if let Some(p) = profile {
        let dialects: Vec<(&str, &seikika_model::languages::Dialect)> =
            p.dialects.iter().map(|(n, d)| (n.as_str(), d)).collect();
        for c in crate::profile::checks(Some(p), &dialects, &[]) {
            let label = format!("{} ({}, {})", c.tool, c.role, c.mode);
            if !tools.contains(&label) {
                tools.push(label);
            }
        }
        for s in crate::profile::standards(Some(p), &dialects) {
            let via = if s.via == "unit" { "unit" } else { "language" };
            let label = format!("via {via}: {}", s.scorecard);
            if !standards.contains(&label) {
                standards.push(label);
            }
        }
        checklists = crate::profile::checklists(Some(p), &dialects);
    }
    json!({
        "name": name,
        "slug": slug(name),
        "type": info.as_ref().map(|i| i.kind.clone()),
        "color": info.as_ref().and_then(|i| i.color.clone()),
        "group": info.as_ref().and_then(|i| i.group.clone()),
        "registered": cfg.registry.get(name).is_some_and(|e| e.kind.is_some()),
        "files": t.files,
        "bytes": t.bytes,
        "share": share(t.detectable_bytes, detectable_total),
        "generatedFiles": t.generated,
        "vendoredFiles": t.vendored,
        "documentationFiles": t.documentation,
        "excludedFiles": t.excluded,
        "profiled": profile.is_some(),
        "ungovernedFiles": t.ungoverned,
        "leftOutFiles": t.left_out,
        "coverage": coverage(profile.is_some(), t.ungoverned),
        "standardScopeFiles": t.standard_scope,
        "filesWithoutStandards": t.without_standards,
        "standardGapExamples": t.standard_gap_examples,
        "dialects": profile.map(|p| p.dialects.keys().cloned().collect::<Vec<_>>()).unwrap_or_default(),
        "tools": tools,
        "standards": standards,
        "skill": profile.and_then(|p| p.skill.clone()),
        "checklists": checklists,
        "units": by_bytes(&t.units),
    })
}

fn unit_record(r: &Resolver, u: &Unit, all: &[Unit], t: &UnitTally) -> Value {
    let bytes: BTreeMap<String, u64> = t
        .languages
        .iter()
        .map(|(l, (b, _))| (language_id(l), *b))
        .collect();
    let primary = t
        .languages
        .iter()
        .filter(|(_, (_, counts))| *counts)
        .max_by(|a, b| a.1.0.cmp(&b.1.0).then(b.0.cmp(a.0)))
        .map(|(l, _)| language_id(l));
    json!({
        "ecosystem": u.ecosystem,
        "path": u.path,
        "manifest": u.manifest,
        "name": u.name,
        "workspaceRoot": u.workspace_root,
        "parent": units::parent_of(u, all).map(Unit::id),
        "subject": u.subject(&r.policy.cfg.units),
        "files": t.files,
        "bytes": t.bytes,
        "languages": by_bytes(&bytes),
        "primaryLanguage": primary,
    })
}

#[cfg(test)]
mod tests {
    use super::share;

    #[test]
    fn a_language_that_counts_never_reads_as_none() {
        assert_eq!(share(0, 1000), None, "no counted bytes: not counted");
        assert_eq!(share(5, 0), None);
        assert_eq!(share(542, 1000), Some(54.2));
        assert_eq!(share(3, 10_000), Some(0.03), "below 0.1%, to a hundredth");
        assert_eq!(share(1, 10_000_000), Some(0.01), "0.01 is the least");
        assert_eq!(share(1000, 1000), Some(100.0));
    }
}
