//! What is wrong with a scenario before (and beside) evaluating it, as coded issues, and
//! `signals`: a flat, sorted list of everything a result complains about, which the internal
//! corpus of failing configurations pins (crates/seikika-org/tests/failing).
//!
//! An error stops evaluation: nothing downstream would mean anything. A warning is reported and
//! evaluation goes on, for mistakes that quietly change nothing or that the author may intend.

use crate::scenario::{INTERACTION_MODES, Package, Scenario, TEAM_TYPES};
use crate::{squads, tree_order};
use seikika_model::vocabulary::ignored;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// How much an issue matters.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Evaluation can't mean anything until it is fixed.
    Error,
    /// Reported; evaluation goes on.
    Warning,
}

/// One thing wrong with a scenario.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Issue {
    /// How much it matters.
    pub severity: Severity,
    /// A stable code, such as `team.cycle`.
    pub code: &'static str,
    /// What is wrong and what to do about it.
    pub message: String,
}

fn error(code: &'static str, message: String) -> Issue {
    Issue {
        severity: Severity::Error,
        code,
        message,
    }
}

fn warning(code: &'static str, message: String) -> Issue {
    Issue {
        severity: Severity::Warning,
        code,
        message,
    }
}

/// Every structural issue in `s`: teams, packages, portals, records and squads.
pub fn structure(s: &Scenario) -> Vec<Issue> {
    let mut out = Vec::new();
    if s.teams.is_empty() || s.portals.is_empty() {
        out.push(error(
            "scenario.empty",
            "a scenario needs at least one team and one portal".into(),
        ));
    }
    teams(s, &mut out);
    packages(s, &mut out);
    portals(s, &mut out);
    world(s, &mut out);
    squad(s, &mut out);
    terms(s, &mut out);
    out
}

fn teams(s: &Scenario, out: &mut Vec<Issue>) {
    let ids: BTreeSet<&str> = s.teams.iter().map(|t| t.id.as_str()).collect();
    let mut seen = BTreeSet::new();
    for t in &s.teams {
        if !seen.insert(t.id.as_str()) {
            out.push(error(
                "team.duplicate",
                format!("team {} is declared twice", t.id),
            ));
        }
        if !TEAM_TYPES.contains(&t.kind.as_str()) {
            out.push(warning(
                "team.type",
                format!("team {}: type {} is none of {TEAM_TYPES:?}; diagrams draw it as an unknown type", t.id, t.kind),
            ));
        }
        for other in t
            .parent
            .iter()
            .chain(t.interactions.iter().map(|i| &i.with))
        {
            if !ids.contains(other.as_str()) {
                out.push(error(
                    "team.unknown",
                    format!("team {}: unknown team {other}", t.id),
                ));
            }
        }
        for i in &t.interactions {
            if i.with == t.id {
                out.push(error(
                    "interaction.self",
                    format!("team {} interacts with itself", t.id),
                ));
            }
            if !INTERACTION_MODES.contains(&i.mode.as_str()) {
                out.push(warning(
                    "interaction.mode",
                    format!(
                        "team {}: interaction mode {} is none of {INTERACTION_MODES:?}",
                        t.id, i.mode
                    ),
                ));
            }
        }
    }
    let parent: BTreeMap<&str, &str> = s
        .teams
        .iter()
        .filter_map(|t| t.parent.as_deref().map(|p| (t.id.as_str(), p)))
        .collect();
    for id in ids {
        let mut at = id;
        let mut path = BTreeSet::new();
        while let Some(next) = parent.get(at) {
            if !path.insert(at) || *next == id {
                out.push(error(
                    "team.cycle",
                    format!("team {id} is its own ancestor"),
                ));
                break;
            }
            at = next;
        }
    }
}

fn semver(v: &str) -> bool {
    let core = v.split(['-', '+']).next().unwrap_or_default();
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn packages(s: &Scenario, out: &mut Vec<Issue>) {
    let teams: BTreeSet<&str> = s.teams.iter().map(|t| t.id.as_str()).collect();
    let mut seen: BTreeMap<(String, &str), &str> = BTreeMap::new();
    for (key, p) in &s.packages {
        if !teams.contains(p.owner.as_str()) {
            out.push(error(
                "package.owner-unknown",
                format!("package {key}: unknown owner team {}", p.owner),
            ));
        }
        if !p.manifest.is_object() {
            out.push(error(
                "package.manifest",
                format!("package {key}: manifest must be a map of manifest fragments"),
            ));
        }
        if !semver(&p.version) {
            out.push(warning(
                "package.version",
                format!(
                    "package {key}: version {} is not major.minor.patch",
                    p.version
                ),
            ));
        }
        let name = package_name(key, p);
        if let Some(other) = seen.insert((name.clone(), &p.version), key) {
            out.push(error(
                "package.duplicate",
                format!(
                    "packages {other} and {key} are both {name}@{}; a version is published once",
                    p.version
                ),
            ));
        }
    }
}

fn package_name(key: &str, p: &Package) -> String {
    p.name.clone().unwrap_or_else(|| key.to_owned())
}

fn portals(s: &Scenario, out: &mut Vec<Issue>) {
    let teams: BTreeSet<&str> = s.teams.iter().map(|t| t.id.as_str()).collect();
    for (key, p) in &s.portals {
        if !teams.contains(p.owner.as_str()) {
            out.push(error(
                "portal.owner-unknown",
                format!("portal {key}: unknown owner team {}", p.owner),
            ));
        }
        if let Some(parent) = p.parent.as_ref().filter(|x| !s.portals.contains_key(*x)) {
            out.push(error(
                "portal.parent-unknown",
                format!("portal {key}: unknown parent portal {parent}"),
            ));
        }
        if !p.manifest.is_null() && !p.manifest.is_object() {
            out.push(error(
                "portal.manifest",
                format!("portal {key}: manifest must be a map of manifest fragments, or left out"),
            ));
        }
        for i in p.include.iter().filter(|i| !s.packages.contains_key(*i)) {
            out.push(error(
                "portal.include-unknown",
                format!("portal {key}: unknown package {i}"),
            ));
        }
    }
    for key in s.packages.keys() {
        if !s.portals.values().any(|p| p.include.contains(key)) {
            out.push(warning(
                "package.unused",
                format!("package {key} is included by no portal"),
            ));
        }
    }
    let ordered = tree_order(s);
    for k in s.portals.keys().filter(|k| !ordered.contains(k)) {
        if s.portals[k]
            .parent
            .as_ref()
            .is_some_and(|p| s.portals.contains_key(p))
        {
            out.push(error(
                "portal.cycle",
                format!("portal {k}: its parents form a cycle"),
            ));
        }
    }
}

/// `<connector>/<record kind>`: one slash, both sides named.
pub fn record_key(key: &str) -> bool {
    key.split_once('/')
        .is_some_and(|(c, k)| !c.is_empty() && !k.is_empty() && !k.contains('/'))
}

fn world(s: &Scenario, out: &mut Vec<Issue>) {
    for (key, list) in &s.world {
        let mut seen = BTreeSet::new();
        for (i, record) in list.iter().enumerate() {
            let id = crate::external_id(record, i);
            if !seen.insert(id.clone()) {
                out.push(warning(
                    "world.duplicate",
                    format!("world {key} has {id} twice; the later record replaces the earlier"),
                ));
            }
        }
    }
    for key in s.world.keys().filter(|k| !record_key(k)) {
        out.push(error(
            "world.key",
            format!("world key {key} must be <connector>/<record kind>"),
        ));
    }
}

fn squad(s: &Scenario, out: &mut Vec<Issue>) {
    let Some(q) = &s.squads else { return };
    if !s.teams.iter().any(|t| t.id == q.template) {
        out.push(error(
            "squads.template",
            format!("squads.template {} is not a team", q.template),
        ));
    }
    if q.count == 0 || q.count > squads::MAX {
        out.push(error(
            "squads.count",
            format!("squads.count {} is outside 1..={}", q.count, squads::MAX),
        ));
    }
    if q.stack.len() < 2 {
        out.push(error(
            "squads.stack",
            "a full-stack squad owns at least two layers".into(),
        ));
    }
    if q.token.is_empty() || q.stack.iter().any(|id| !id.contains(&q.token)) {
        out.push(error(
            "squads.token",
            format!("every stack entity must contain the token {:?}", q.token),
        ));
    }
}

fn terms(s: &Scenario, out: &mut Vec<Issue>) {
    let teams: BTreeSet<&str> = s.teams.iter().map(|t| t.id.as_str()).collect();
    for (key, p) in &s.portals {
        let composes = s.portals.values().any(|c| c.parent.as_deref() == Some(key));
        for f in ignored(&p.terms, p.strict_terms, composes, p.parent.is_some()) {
            out.push(warning(f.code, format!("portal {key}: {}", f.message)));
        }
        for (word, decl) in &p.terms {
            let steward = decl
                .steward
                .as_deref()
                .map(|g| g.strip_prefix("group:").unwrap_or(g));
            if steward.is_some_and(|g| !teams.contains(g)) {
                out.push(warning(
                    "term.steward-unknown",
                    format!("portal {key}: steward of {word} is not a team in this organization"),
                ));
            }
        }
    }
}

/// Records in `world` that no portal's connectors read: a misspelt connector or record kind.
pub fn unread_world(s: &Scenario, declared: &BTreeSet<String>) -> Vec<Issue> {
    s.world
        .keys()
        .filter(|k| record_key(k) && !declared.contains(*k))
        .map(|k| {
            warning(
                "world.unread",
                format!("no portal's connectors read {k}; check the connector and record names"),
            )
        })
        .collect()
}

/// Everything a result complains about, as sorted strings: scenario issues, portal diagnostics,
/// derive diagnostics, federated-view findings and failed checks. The corpus of failing
/// configurations compares these sets exactly.
pub fn signals(result: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    for i in result["issues"].as_array().into_iter().flatten() {
        // A parse error names the field it stopped at, so each case fails for its own reason.
        let field = if i["code"] == "scenario.parse" {
            i["message"]
                .as_str()
                .unwrap_or_default()
                .split('`')
                .nth(1)
                .unwrap_or_default()
                .to_owned()
        } else {
            String::new()
        };
        out.insert(
            format!(
                "issue {} {} {field}",
                text(&i["severity"]),
                text(&i["code"])
            )
            .trim_end()
            .to_owned(),
        );
    }
    for (key, p) in result["portals"].as_object().into_iter().flatten() {
        for d in p["diagnostics"].as_array().into_iter().flatten() {
            out.insert(format!(
                "portal {key} {} {}",
                text(&d["code"]),
                text(&d["path"])
            ));
        }
        for d in p["deriveDiagnostics"].as_array().into_iter().flatten() {
            out.insert(format!("derive {key} {}", text(&d["code"])));
        }
    }
    for (key, v) in result["views"].as_object().into_iter().flatten() {
        for f in v["findings"].as_array().into_iter().flatten() {
            out.insert(format!(
                "view {key} {} {} {}",
                text(&f["severity"]),
                text(&f["code"]),
                text(&f["term"])
            ));
        }
    }
    for a in result["assertions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["passed"] != true)
    {
        out.insert(format!("check {}", text(&a["name"])));
    }
    out
}
