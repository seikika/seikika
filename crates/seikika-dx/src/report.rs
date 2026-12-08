//! A Seikika `report.json` as DX stores it: the publication's key, from the report's own
//! `publication.publisher` block, and the rows DX queries, derived from its scores. No I/O.

use seikika_identity::{Claim, PortalId};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// The most a Seikika parent accepts from one child, and so the most this stores.
pub const MAX_REPORT: usize = 16 * 1024 * 1024;

/// Why a report cannot be stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invalid {
    /// The input is not a report (exit 2: a usage error).
    Malformed(String),
    /// A report, but not one this may store (exit 1), such as one naming no publisher.
    Refused(String),
}

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Invalid::Malformed(m) | Invalid::Refused(m) => f.write_str(m),
        }
    }
}

/// A portal name, as the tables' checks accept it.
pub fn portal_name(s: &str) -> bool {
    let mut chars = s.chars();
    s.len() <= 63
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c))
}

/// A `via`, as the table's check accepts it.
fn via_name(s: &str) -> bool {
    let mut chars = s.chars();
    s.len() <= 63
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A positive whole number that fits the tables' BIGINT columns.
fn number(attributes: &BTreeMap<String, String>, name: &str) -> Option<i64> {
    let v = attributes.get(name)?;
    (!v.is_empty() && v.len() <= 18 && !v.starts_with('0') && v.bytes().all(|b| b.is_ascii_digit()))
        .then(|| v.parse().ok())
        .flatten()
}

/// The SHA-256 of bytes, in lowercase hex.
pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A report's `publication.publisher`, or `None` when it names none.
pub fn publisher(report: &Value) -> Result<Option<Claim>, Invalid> {
    let block = &report["publication"]["publisher"];
    if block.is_null() {
        return Ok(None);
    }
    let claim = Claim::from_json(block)
        .map_err(|e| Invalid::Malformed(format!("publication.publisher: {e}")))?;
    if !via_name(&claim.via) {
        return Err(Invalid::Malformed(format!(
            "publication.publisher.via {:?} is malformed",
            claim.via
        )));
    }
    if claim.attributes.values().any(|v| v.len() > 1024) {
        return Err(Invalid::Malformed(
            "publication.publisher.attributes must map names to short strings".into(),
        ));
    }
    Ok(Some(claim))
}

/// One scorecard of a publication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScorecardRow {
    /// The scorecard's key in the report's `scores`.
    pub scorecard: String,
    /// Its title, when the report gives one.
    pub title: Option<String>,
    /// The levels in order, as a JSON array.
    pub levels: String,
    /// How many levels the scorecard has.
    pub level_count: i32,
}

/// One entity's level on one scorecard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelRow {
    /// The scorecard's key.
    pub scorecard: String,
    /// The entity's reference, such as `repository:acme/ledger`.
    pub entity: String,
    /// The part of the reference before the colon.
    pub entity_kind: String,
    /// The part after it, such as `acme/ledger`.
    pub entity_key: String,
    /// The level's name, or `none`.
    pub level: String,
    /// 0 for `none`, then 1, 2… in the scorecard's order.
    pub level_rank: i32,
}

/// One rule's outcome for one entity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutcomeRow {
    /// The scorecard's key.
    pub scorecard: String,
    /// The entity's reference.
    pub entity: String,
    /// The rule's name.
    pub rule: String,
    /// `pass`, `fail`, `unknown` or another outcome the report gives.
    pub outcome: String,
    /// The rule's evidence as JSON text, when it has any.
    pub evidence: Option<String>,
}

/// The rows DX queries, derived from a report's scores.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rows {
    /// One row per scorecard.
    pub scorecards: Vec<ScorecardRow>,
    /// One row per entity and scorecard.
    pub levels: Vec<LevelRow>,
    /// One row per rule and entity.
    pub outcomes: Vec<OutcomeRow>,
}

fn object(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// Sorted by key, as every reader of the rows expects.
fn sorted(v: &Value) -> Vec<(String, Value)> {
    let mut entries: Vec<_> = object(v).into_iter().collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
}

/// The scorecards, levels and rule outcomes of every scored entity in a report. `audit`
/// recomputes them from the stored bytes to find rows edited in the database.
pub fn rows(report: &Value) -> Rows {
    let mut out = Rows::default();
    let definitions = &report["scorecards"];
    for (scorecard, entities) in sorted(&report["scores"]) {
        let definition = &definitions[&scorecard];
        let order: Vec<String> = definition["levels"]
            .as_array()
            .map(|l| {
                l.iter()
                    .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        out.scorecards.push(ScorecardRow {
            scorecard: scorecard.clone(),
            title: definition["title"].as_str().map(str::to_owned),
            levels: Value::from(order.clone()).to_string(),
            level_count: order.len() as i32,
        });
        for (entity, score) in sorted(&entities) {
            let (kind, key) = match entity.split_once(':') {
                Some((k, key)) if !key.is_empty() => (k.to_owned(), key.to_owned()),
                Some((k, _)) => (k.to_owned(), entity.clone()),
                None => (entity.clone(), entity.clone()),
            };
            let level = score["level"]
                .as_str()
                .filter(|l| !l.is_empty())
                .unwrap_or("none")
                .to_owned();
            let rank = order.iter().position(|l| *l == level).map_or(0, |i| i + 1);
            out.levels.push(LevelRow {
                scorecard: scorecard.clone(),
                entity: entity.clone(),
                entity_kind: kind,
                entity_key: key,
                level,
                level_rank: rank as i32,
            });
            let evidence = &score["evidence"];
            for (rule, outcome) in sorted(&score["rules"]) {
                let said = &evidence[&rule];
                let present = match said {
                    Value::Null | Value::Bool(false) => false,
                    Value::String(s) => !s.is_empty(),
                    Value::Array(a) => !a.is_empty(),
                    Value::Object(o) => !o.is_empty(),
                    Value::Number(n) => n.as_f64() != Some(0.0),
                    Value::Bool(true) => true,
                };
                out.outcomes.push(OutcomeRow {
                    scorecard: scorecard.clone(),
                    entity: entity.clone(),
                    rule,
                    outcome: outcome
                        .as_str()
                        .map_or_else(|| outcome.to_string(), str::to_owned),
                    evidence: present.then(|| said.to_string()),
                });
            }
        }
    }
    out
}

/// A report ready to store: its bytes, its key and its rows.
#[derive(Debug, Clone)]
pub struct Publication {
    /// Who published it: the row key's first part.
    pub publisher: PortalId,
    /// The portal's name.
    pub portal: String,
    /// The CI run, so a re-run (a new attempt) replaces its earlier attempt. Without numeric
    /// runs, the first 63 bits of the report's SHA-256, so the same bytes publish once.
    pub generation: i64,
    /// The run's attempt, from 1.
    pub attempt: i32,
    /// How the identity was established, such as `github-oidc`.
    pub via: String,
    /// The run's number as the forge shows it.
    pub run_number: Option<i64>,
    /// The repository's name when it published.
    pub repository: Option<String>,
    /// The git ref it was built from.
    pub reference: Option<String>,
    /// The workflow file that built it.
    pub workflow: Option<String>,
    /// The event that started the run, such as `push`.
    pub event: Option<String>,
    /// The commit it was built from.
    pub commit_sha: Option<String>,
    /// The SHA-256 of `bytes`, in hex.
    pub sha256: String,
    /// The report, byte for byte.
    pub bytes: Vec<u8>,
    /// The rows DX queries, derived from the report.
    pub rows: Rows,
}

/// Parse report bytes: JSON, within the size limit, with scores.
pub fn parse(bytes: &[u8]) -> Result<Value, Invalid> {
    if bytes.len() > MAX_REPORT {
        return Err(Invalid::Malformed(format!(
            "the report is over {MAX_REPORT} bytes, more than a Seikika parent accepts"
        )));
    }
    let report: Value = serde_json::from_slice(bytes)
        .map_err(|e| Invalid::Malformed(format!("the report is not JSON: {e}")))?;
    if !report["scores"].is_object() {
        return Err(Invalid::Malformed(
            "the report is not a Seikika report (no scores)".into(),
        ));
    }
    Ok(report)
}

impl Publication {
    /// A publication of `bytes` as `claim` says: from the report's own publisher block in direct
    /// use, or from a verified token when a proxy serves it (`claim` then decides every column,
    /// and the report must agree with it).
    pub fn new(bytes: Vec<u8>, report: &Value, claim: &Claim) -> Result<Self, Invalid> {
        let portal = report["publication"]["portal"]
            .as_str()
            .filter(|p| portal_name(p))
            .ok_or_else(|| {
                Invalid::Malformed("the report names no valid publication.portal".into())
            })?
            .to_owned();
        if !via_name(&claim.via) {
            return Err(Invalid::Malformed(format!(
                "via {:?} is malformed",
                claim.via
            )));
        }
        let sha256 = sha256(&bytes);
        let a = &claim.attributes;
        let generation = number(a, "run").unwrap_or_else(|| {
            let top = u64::from_str_radix(&sha256[..16], 16).unwrap_or(1);
            ((top >> 1) as i64).max(1)
        });
        let attempt = number(a, "attempt")
            .and_then(|n| i32::try_from(n).ok())
            .unwrap_or(1);
        let text = |k: &str| a.get(k).filter(|v| !v.is_empty()).cloned();
        Ok(Publication {
            publisher: claim.id.clone(),
            portal,
            generation,
            attempt,
            via: claim.via.clone(),
            run_number: number(a, "runNumber"),
            repository: text("repository"),
            reference: text("ref"),
            workflow: text("workflow"),
            event: text("event"),
            commit_sha: text("sha"),
            sha256,
            rows: rows(report),
            bytes,
        })
    }
}

/// Check that a report a token-holder sends agrees with the token: it names the same publisher,
/// and every attribute both state is the same. The token wins where the report is silent.
pub fn agrees(report_claim: Option<&Claim>, token: &Claim) -> Result<(), Invalid> {
    let said = report_claim.ok_or_else(|| {
        Invalid::Refused(
            "the report names no publisher: set `portal.identity` in the portal's seikika.yaml \
             and build it again"
                .into(),
        )
    })?;
    if said.id != token.id {
        return Err(Invalid::Refused(format!(
            "the report names {}, but the token is {}'s",
            said.id, token.id
        )));
    }
    for (key, value) in &token.attributes {
        if let Some(other) = said.attributes.get(key)
            && other != value
        {
            return Err(Invalid::Refused(format!(
                "the report says {key} {other}, but the token says {value}"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
