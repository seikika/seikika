//! `doc-conventions` records: this repository's design-doc conventions for one Markdown file —
//! a status banner, a Sources section, and decision citations that name no file in
//! `docs/decisions/` (docs/design/decision-citations.md). They were fields of the workspace
//! connector's `doc` record until docs/design/workspace-debundling.md moved them here; a portal
//! merges them into its `Doc` kind by path.

use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

/// The `doc-conventions` record for the Markdown file at `rel`, or `None` if it can't be read.
pub fn record(root: &Path, rel: &str, known: &BTreeSet<String>) -> Option<Value> {
    let text = std::fs::read_to_string(root.join(rel)).ok()?;
    Some(json!({
        "path": rel,
        "hasStatus": has_status_banner(&text),
        "hasSources": has_sources(&text),
        "missingDecisions": missing_decisions(&text, known, rel),
    }))
}

/// A `## Sources` (or numbered `## 5. Sources`) section that names something a reader can look
/// up: a link, a web address, a path in backticks, or an entry with a year, number or version.
/// The heading alone, or `TODO` under it, names nothing.
fn has_sources(text: &str) -> bool {
    let depth = |line: &str| {
        let hashes = line.chars().take_while(|c| *c == '#').count();
        (hashes > 0 && line[hashes..].starts_with(' ')).then_some(hashes)
    };
    let mut section: Option<usize> = None;
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        match depth(line).filter(|_| !fenced) {
            Some(level) if section.is_some_and(|open| level > open) => {}
            Some(level) => section = is_sources_heading(line).then_some(level),
            None if section.is_some() && names_a_source(line) => return true,
            None => {}
        }
    }
    false
}

fn is_sources_heading(line: &str) -> bool {
    line.trim_start_matches('#')
        .trim()
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.')
        .trim()
        .starts_with("Sources")
}

fn names_a_source(line: &str) -> bool {
    let letters = line.chars().filter(|c| c.is_alphabetic()).count();
    letters > 2
        && (line.contains("](")
            || line.contains("://")
            || line.matches('`').count() > 1
            || line.chars().any(|c| c.is_ascii_digit()))
}

/// `D84` stays `D84`. A ULID citation is canonicalised to uppercase.
fn canon_decision(id: &str) -> String {
    let rest = id.get(1..).unwrap_or("");
    if rest.chars().all(|c| c.is_ascii_digit()) {
        format!("D{rest}")
    } else {
        format!("D{}", rest.to_ascii_uppercase())
    }
}

/// `id` and `legacy` from a decision file's frontmatter.
fn decision_file_ids(text: &str) -> Vec<String> {
    let Some(rest) = text.strip_prefix("---\n") else {
        return Vec::new();
    };
    let Some(end) = rest.find("\n---") else {
        return Vec::new();
    };
    rest[..end]
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once(':')?;
            let key = key.trim();
            if key != "id" && key != "legacy" {
                return None;
            }
            let value = value.trim().trim_matches('"');
            (!value.is_empty()).then(|| canon_decision(value))
        })
        .collect()
}

/// Decision ids declared by `docs/decisions/*.md` (`id`, and `legacy` for a backfilled row).
pub fn known_decisions(root: &Path) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let Ok(dir) = std::fs::read_dir(root.join("docs/decisions")) else {
        return ids;
    };
    for entry in dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&path) {
            ids.extend(decision_file_ids(&text));
        }
    }
    ids
}

/// Citations that are not a decision file. The log directory is the index, so it is not checked.
/// A citation is a legacy `D` plus one to four digits, or `D` plus a 26-character ULID.
fn missing_decisions(text: &str, known: &BTreeSet<String>, rel: &str) -> Vec<String> {
    if rel == "docs/decisions.md" || rel.starts_with("docs/decisions/") {
        return Vec::new();
    }
    let re = Regex::new(r"(?i)\b(D\d{1,4}|D[0-9A-HJKMNP-TV-Z]{26})\b").unwrap();
    let mut missing: Vec<String> = re
        .captures_iter(text)
        .filter_map(|c| c.get(1).map(|m| canon_decision(m.as_str())))
        .filter(|id| !known.contains(id))
        .collect();
    missing.sort();
    missing.dedup();
    missing
}

fn has_status_banner(text: &str) -> bool {
    text.lines().take(15).any(|line| {
        let line = line.trim_start_matches(['>', ' ', '*', '_']);
        ["Status", "Implemented", "Layer"].into_iter().any(|label| {
            line.strip_prefix(label)
                .filter(|rest| rest.starts_with([':', ' ', '*', '_']))
                .is_some_and(|rest| {
                    rest.trim_matches([':', ' ', '*', '_'])
                        .chars()
                        .any(char::is_alphanumeric)
                })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{decision_file_ids, known_decisions, missing_decisions};

    #[test]
    fn a_sources_section_has_to_name_a_source() {
        for text in [
            "# Design\n",
            "## Sources\n",
            "## Sources\n\nTODO\n",
            "## Sources\n\n- None yet\n\n## Next\n\n[a link](elsewhere.md)\n",
            "```md\n## Sources\n- [an example](a.md)\n```\n",
        ] {
            assert!(!super::has_sources(text), "{text:?}");
        }
        for text in [
            "## Sources\n\n- [The specification](https://example.com/spec)\n",
            "## 7. Sources\n\n### Primary\n\n- RFC 7519, section 4.1\n",
            "### Sources (read in full)\n- `ossf/scorecard`, its README\n",
        ] {
            assert!(super::has_sources(text), "{text:?}");
        }
    }

    #[test]
    fn a_status_banner_needs_a_status_value() {
        for text in ["*Status:*", "**Status:** ...", "Statusful words"] {
            assert!(!super::has_status_banner(text));
        }
        for text in [
            "> **Status:** ready",
            "**Layer 3 of the SDLC**",
            "Implemented in M4",
        ] {
            assert!(super::has_status_banner(text));
        }
    }

    #[test]
    fn a_file_declares_its_id_and_its_legacy_number() {
        let text = "---\nid: D01ARYZ6S410000000000000000\nlegacy: D84\ndecided: 2026-11-20T14:12:04Z\n---\n\n# D84\n";
        assert_eq!(
            decision_file_ids(text),
            vec!["D01ARYZ6S410000000000000000".to_string(), "D84".to_string()]
        );
    }

    #[test]
    fn a_legacy_citation_and_a_ulid_citation_both_resolve() {
        let root = std::env::temp_dir().join(format!("seikika-decisions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("docs/decisions");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("D01ARYZ6S410000000000000000.md"),
            "---\nid: D01ARYZ6S410000000000000000\nlegacy: D84\n---\n",
        )
        .unwrap();
        std::fs::write(dir.join("README.md"), "# Decisions\n").unwrap();
        let known = known_decisions(&root);
        assert!(known.contains("D84"));
        assert!(known.contains("D01ARYZ6S410000000000000000"));
        assert!(
            missing_decisions(
                "see D84 and d01aryz6s410000000000000000",
                &known,
                "docs/plan.md"
            )
            .is_empty()
        );
        assert_eq!(
            missing_decisions("cites D999", &known, "docs/plan.md"),
            vec!["D999".to_string()]
        );
        assert!(missing_decisions("cites D999", &known, "docs/decisions/README.md").is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
