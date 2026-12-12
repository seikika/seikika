//! Tool-neutral measurements. There is deliberately no reference to a policy here.
use crate::{identifier, unique, valid_digest};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt};
/// Accepted in-toto statement version.
pub const STATEMENT: &str = "https://in-toto.io/Statement/v1";
#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged)]
/// An observed boolean or unsigned count.
pub enum Fact {
    /// A boolean, distinct from a count of zero or one.
    Bool(bool),
    /// An unsigned integral measurement.
    Count(u64),
}

impl fmt::Display for Fact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool(v) => v.fmt(f),
            Self::Count(v) => v.fmt(f),
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(transparent)]
/// Flat fact names mapped to their observations.
pub struct Facts(#[serde(deserialize_with = "unique")] pub BTreeMap<String, Fact>);

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
/// A scoped name and digest, both required to match.
pub struct Subject {
    /// Name assigned by the operator.
    pub name: String,
    /// Expected or observed content identity.
    pub digest: Digest,
    /// Independently expected selection and optional run challenge.
    #[serde(default, skip_serializing_if = "Context::is_empty")]
    pub annotations: Context,
}
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
/// Restricted in-toto digest set.
pub struct Digest {
    /// Lowercase hexadecimal SHA-256 digest.
    pub sha256: String,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
/// Single-subject subset of an in-toto v1 statement.
pub struct Statement {
    #[serde(rename = "_type")]
    /// The in-toto statement type.
    pub kind: String,
    /// The sole subject measured.
    pub subject: [Subject; 1],
    #[serde(rename = "predicateType")]
    /// Versioned contract implemented by the producer.
    pub predicate_type: String,
    /// Observed facts, independent of any particular threshold.
    pub predicate: Facts,
}

/// Optional in-toto subject annotations. Both values must match exactly.
#[derive(Debug, Default, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Context {
    /// Stable suite or operational selection agreed between producer and consumer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// Fresh opaque value supplied by the verifier to prevent cross-run reuse.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub challenge: Option<String>,
}
impl Context {
    fn is_empty(&self) -> bool {
        self.scope.is_none() && self.challenge.is_none()
    }
    pub(crate) fn valid(&self) -> bool {
        [&self.scope, &self.challenge]
            .into_iter()
            .flatten()
            .all(|s| !s.trim().is_empty())
    }
}
impl Subject {
    pub(crate) fn valid(&self) -> bool {
        valid_digest(&self.digest.sha256)
            && !self.name.trim().is_empty()
            && self.annotations.valid()
    }
}

/// A producer declares what was measured, never the threshold or verdict.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Measurement {
    /// Versioned meaning of the fields.
    #[serde(rename = "predicateType")]
    pub predicate_type: String,
    /// Only facts actually measured.
    pub predicate: Facts,
}
impl Measurement {
    /// Attach the independently captured subject. A subject is required even locally.
    pub fn bind(self, subject: Subject) -> Result<Statement, String> {
        if !subject.valid()
            || !identifier(&self.predicate_type)
            || self.predicate.0.keys().any(|k| k.trim().is_empty())
        {
            return Err("invalid subject, evidence identifier or fact name".into());
        }
        Ok(Statement {
            kind: STATEMENT.into(),
            subject: [subject],
            predicate_type: self.predicate_type,
            predicate: self.predicate,
        })
    }
}
