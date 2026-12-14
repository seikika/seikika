//! Trust and policy decisions against independently supplied inputs.
use crate::{
    Clause, Context, Digest, Facts, Metadata, Statement, Subject, measurement::Object, sha256,
    signatures, valid_digest,
};
use alloc::collections::BTreeMap;
use alloc::{format, string::String, string::ToString, vec, vec::Vec};
use serde::Serialize;
#[derive(Debug, Serialize, PartialEq, Eq, Copy, Clone)]
#[serde(rename_all = "snake_case")]
/// Outcome for one subject or an entire roster.
pub enum Status {
    /// All requirements supported.
    Pass,
    /// At least one known contradiction.
    Fail,
    /// Insufficient trustworthy evidence.
    Unknown,
    /// Explicit operator exemption.
    NotApplicable,
}
#[derive(Debug, Serialize)]
/// Verdict together with every observed mismatch or gap.
pub struct Decision {
    /// Combined verdict.
    pub status: Status,
    /// Explanations in stable order.
    pub reasons: Vec<String>,
}
impl Decision {
    /// Represent an unavailable or untrusted observation.
    pub fn unknown(reason: impl ToString) -> Self {
        Self {
            status: Status::Unknown,
            reasons: vec![reason.to_string()],
        }
    }
}
/// Failures dominate gaps. Empty and wholly exempt sets never pass.
pub fn rollup(results: impl IntoIterator<Item = Status>) -> Status {
    let mut overall = Status::NotApplicable;
    for status in results {
        match status {
            Status::Fail => return Status::Fail,
            Status::Unknown => overall = Status::Unknown,
            Status::Pass if overall == Status::NotApplicable => overall = Status::Pass,
            _ => {}
        }
    }
    if overall == Status::NotApplicable {
        Status::Unknown
    } else {
        overall
    }
}

/// Unsigned statements are explicitly trusted by a local caller only.
#[derive(Clone, Copy)]
pub enum Trust<'a> {
    Local,
    Ed25519(&'a str),
}

/// Independently resolved inventory. Keep acquisition failures in the denominator.
pub enum Target {
    Signed {
        sha256: Result<String, String>,
        context: Context,
        key: String,
        receipt: Result<Vec<u8>, String>,
    },
    /// An operator's exception applies to one subject, scope and reviewed edition.
    Exempt {
        edition: String,
        owner: String,
        scope: String,
        reason: String,
    },
}

/// Distinguish a policy result from missing, rejected or exempt evidence.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Evaluated,
    MissingFacts,
    Unavailable,
    InvalidSignature,
    InvalidStatement,
    SubjectMismatch,
    ScopeMismatch,
    ChallengeMismatch,
    ProfileMismatch,
    ContractMismatch,
    Exemption,
    OutdatedExemption,
}

/// One auditable decision for an expected subject.
#[derive(Serialize)]
pub struct Row {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_sha256: Option<String>,
    #[serde(flatten)]
    pub context: Context,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receipt_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required_key: Option<String>,
    /// Operator responsible for a current or outdated exemption.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Exact clause edition for which the exemption was reviewed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exemption_edition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub facts: Option<Facts>,
    pub basis: Basis,
    #[serde(flatten)]
    pub decision: Decision,
}

impl Row {
    fn missing(name: String, context: Context, reason: impl ToString) -> Self {
        Self {
            name,
            context,
            expected_sha256: None,
            receipt_sha256: None,
            required_key: None,
            owner: None,
            exemption_edition: None,
            facts: None,
            basis: Basis::Unavailable,
            decision: Decision::unknown(reason),
        }
    }

    fn exemption(
        clause: &Clause,
        name: String,
        edition: String,
        owner: String,
        scope: String,
        reason: String,
    ) -> Result<Self, String> {
        if !valid_digest(&edition)
            || [&owner, &scope, &reason]
                .iter()
                .any(|v| v.trim().is_empty())
        {
            return Err(format!(
                "{name}: invalid exemption edition, owner, scope or reason"
            ));
        }
        let context = Context {
            scope: Some(scope),
            challenge: None,
            profile_sha256: None,
        };
        let mut row = Row::missing(
            name,
            context,
            "exemption requires review for this clause edition",
        );
        if edition == clause.metadata().sha256 {
            row.basis = Basis::Exemption;
            row.decision = Decision {
                status: Status::NotApplicable,
                reasons: vec![reason],
            };
        } else {
            row.basis = Basis::OutdatedExemption;
            row.decision
                .reasons
                .push(format!("prior exemption for {edition}: {reason}"));
        }
        row.owner = Some(owner);
        row.exemption_edition = Some(edition);
        Ok(row)
    }

    fn reject(mut self, basis: Basis, reason: impl ToString) -> Self {
        self.basis = basis;
        self.decision = Decision::unknown(reason);
        self
    }
}

fn evaluate(
    clause: &Clause,
    expected: &Subject,
    trust: Trust<'_>,
    evidence: Result<&[u8], String>,
) -> Row {
    let mut row = Row::missing(
        expected.name.clone(),
        expected.annotations.clone(),
        "no evidence",
    );
    row.expected_sha256 = Some(expected.digest.sha256.clone());
    if let Trust::Ed25519(key) = trust {
        row.required_key = Some(key.into())
    }
    let bytes = match evidence {
        Ok(b) => b,
        Err(e) => return row.reject(Basis::Unavailable, e),
    };
    row.receipt_sha256 = Some(sha256(bytes));
    let payload;
    let raw = match trust {
        Trust::Local => bytes,
        Trust::Ed25519(key) => {
            payload = match signatures::open(key, bytes) {
                Ok(p) => p,
                Err(e) => return row.reject(Basis::InvalidSignature, e),
            };
            &payload
        }
    };
    let Object(statement) = match serde_json::from_slice(raw) {
        Ok(st) => st,
        Err(e) => return row.reject(Basis::InvalidStatement, e),
    };
    compare_statement(row, clause, expected, statement)
}

// Trust has already been established. Reject a different context before exposing any facts.
fn compare_statement(
    mut row: Row,
    clause: &Clause,
    expected: &Subject,
    statement: Statement,
) -> Row {
    let observed = &statement.subject[0];
    if !expected.valid() || !statement.valid() {
        return row.reject(
            Basis::InvalidStatement,
            "invalid expected subject or statement",
        );
    }
    if observed.name != expected.name || observed.digest != expected.digest {
        return row.reject(Basis::SubjectMismatch, "subject name or digest mismatch");
    }
    if observed.annotations.scope != expected.annotations.scope {
        return row.reject(Basis::ScopeMismatch, "measurement scope mismatch");
    }
    if observed.annotations.profile_sha256 != expected.annotations.profile_sha256 {
        return row.reject(Basis::ProfileMismatch, "measurement profile mismatch");
    }
    if observed.annotations.challenge != expected.annotations.challenge {
        return row.reject(Basis::ChallengeMismatch, "run challenge mismatch");
    }
    if statement.predicate_type != clause.evidence() {
        return row.reject(Basis::ContractMismatch, "predicate type mismatch");
    }
    let comparison = clause.compare(&statement.predicate);
    let status = if !comparison.violations.is_empty() {
        Status::Fail
    } else if !comparison.gaps.is_empty() {
        Status::Unknown
    } else {
        Status::Pass
    };
    let mut reasons = comparison.violations;
    reasons.extend(comparison.gaps);
    row.decision = Decision { status, reasons };
    row.basis = if row.decision.status == Status::Unknown {
        Basis::MissingFacts
    } else {
        Basis::Evaluated
    };
    row.facts = Some(statement.predicate);
    row
}

/// The same report is produced by local and federated verification.
#[derive(Serialize)]
pub struct Report<'a> {
    /// Version of the assessment output, independent of the clause syntax.
    pub format: &'static str,
    /// OpenClauseSpec profile used to decide each obligation.
    pub profile: &'static str,
    /// Version of this verifying library.
    pub verifier: &'static str,
    pub clause: Metadata<'a>,
    pub status: Status,
    pub rows: Vec<Row>,
}

/// Verify exact bytes. No ambient trust, policy lookup, or fallback to unsigned input.
pub fn verify<'a>(
    clause: &'a Clause,
    expected: &Subject,
    trust: Trust<'_>,
    bytes: &[u8],
) -> Report<'a> {
    Report::new(clause, vec![evaluate(clause, expected, trust, Ok(bytes))])
}

impl<'a> Report<'a> {
    fn new(clause: &'a Clause, rows: Vec<Row>) -> Self {
        Self {
            format: "seikika/assessment/v1",
            profile: "0.3.0-draft.1",
            verifier: concat!("seikika-core/", env!("CARGO_PKG_VERSION")),
            clause: clause.metadata(),
            status: rollup(rows.iter().map(|r| r.decision.status)),
            rows,
        }
    }
    /// A measurement or read failure is never evidence of a violation.
    pub fn unavailable(
        clause: &'a Clause,
        name: String,
        context: Context,
        reason: impl ToString,
    ) -> Self {
        Self::new(clause, vec![Row::missing(name, context, reason)])
    }
    /// Check every member exactly once, in name order. Shared evidence always needs a key.
    pub fn assess(clause: &'a Clause, targets: BTreeMap<String, Target>) -> Result<Self, String> {
        if targets.is_empty() {
            return Err("empty roster".into());
        }
        let mut rows = Vec::with_capacity(targets.len());
        for (name, target) in targets {
            if name.trim().is_empty() {
                return Err("blank roster name".into());
            }
            rows.push(match target {
                Target::Exempt {
                    edition,
                    owner,
                    scope,
                    reason,
                } => Row::exemption(clause, name, edition, owner, scope, reason)?,
                Target::Signed {
                    sha256,
                    context,
                    key,
                    receipt,
                } => {
                    if !valid_digest(&key) || !context.valid() {
                        return Err(format!("{name}: invalid key or context"));
                    }
                    match sha256 {
                        Ok(hash) if valid_digest(&hash) => {
                            let expected = Subject {
                                name,
                                digest: Digest { sha256: hash },
                                annotations: context,
                            };
                            evaluate(
                                clause,
                                &expected,
                                Trust::Ed25519(&key),
                                receipt.as_deref().map_err(Clone::clone),
                            )
                        }
                        Ok(_) => return Err(format!("{name}: invalid subject digest")),
                        Err(reason) => {
                            let mut row = Row::missing(name, context, reason);
                            row.required_key = Some(key);
                            match receipt {
                                Ok(bytes) => row.receipt_sha256 = Some(crate::sha256(&bytes)),
                                Err(reason) => row.decision.reasons.push(reason),
                            }
                            row
                        }
                    }
                }
            })
        }
        Ok(Self::new(clause, rows))
    }
}
