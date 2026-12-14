//! OpenClauseSpec definitions and comparisons, independent of the receipt format.
use crate::{Fact, Facts, identifier, sha256, unique};
use alloc::collections::BTreeMap;
use alloc::{format, string::String, string::ToString, vec, vec::Vec};
use serde::{Deserialize, Serialize};
#[derive(Debug, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Requirement {
    Equal(Fact),
    Min { min: u64 },
    Max { max: u64 },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    id: String,
    must: String,
    why: String,
    fix: String,
    evidence: String,
    #[serde(deserialize_with = "unique")]
    require: BTreeMap<String, Requirement>,
}

#[derive(Debug)]
/// A validated definition and the digest of its original YAML.
pub struct Clause {
    definition: Definition,
    edition: String,
}

/// A comparison says nothing about trust or applicability.
pub(crate) struct Comparison {
    pub violations: Vec<String>,
    pub gaps: Vec<String>,
}

impl Clause {
    /// Read one clause without fetching identifiers or resolving plugins.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let yaml = core::str::from_utf8(bytes).map_err(|e| e.to_string())?;
        let d: Definition =
            serde_json::from_value(crate::yaml::mapping(yaml)?).map_err(|e| e.to_string())?;
        if !identifier(&d.id)
            || !identifier(&d.evidence)
            || [&d.must, &d.why, &d.fix]
                .iter()
                .any(|s| s.trim_matches([' ', '\t', '\r', '\n']).is_empty())
            || d.require.is_empty()
            || d.require
                .keys()
                .any(|k| k.trim_matches([' ', '\t', '\r', '\n']).is_empty())
        {
            return Err("invalid identifier, blank text or empty requirement".into());
        }
        Ok(Self {
            definition: d,
            edition: sha256(bytes),
        })
    }
    /// The identity that travels with the rule across repositories.
    pub fn id(&self) -> &str {
        &self.definition.id
    }
    /// Identifier for the measurement contract required by the clause.
    pub fn evidence(&self) -> &str {
        &self.definition.evidence
    }
    /// Evaluate requirements after subject, trust and contract checks.
    pub(crate) fn compare(&self, facts: &Facts) -> Comparison {
        let mut violations = vec![];
        let mut gaps = vec![];
        for (name, rule) in &self.definition.require {
            let Some(value) = facts.0.get(name) else {
                gaps.push(format!("missing {name}"));
                continue;
            };
            let (ok, expected) = match (rule, value) {
                (Requirement::Equal(x), v)
                    if core::mem::discriminant(x) == core::mem::discriminant(v) =>
                {
                    (x == v, x.to_string())
                }
                (Requirement::Min { min }, Fact::Count(n)) => (n >= min, format!(">= {min}")),
                (Requirement::Max { max }, Fact::Count(n)) => (n <= max, format!("<= {max}")),
                _ => {
                    gaps.push(format!("wrong type for {name}"));
                    continue;
                }
            };
            if !ok {
                violations.push(format!("{name}: expected {expected}, observed {}", value))
            }
        }
        Comparison { violations, gaps }
    }
    /// Describe exactly which definition produced a decision.
    pub fn metadata(&self) -> Metadata<'_> {
        let d = &self.definition;
        Metadata {
            id: &d.id,
            sha256: &self.edition,
            must: &d.must,
            why: &d.why,
            fix: &d.fix,
            evidence: &d.evidence,
        }
    }
}

#[derive(Serialize)]
/// Source information for an auditable decision.
pub struct Metadata<'a> {
    /// Stable identifier.
    pub id: &'a str,
    /// Digest of the exact clause source bytes.
    pub sha256: &'a str,
    /// Obligation.
    pub must: &'a str,
    /// Rationale.
    pub why: &'a str,
    /// Remediation.
    pub fix: &'a str,
    /// Measurement contract.
    pub evidence: &'a str,
}
