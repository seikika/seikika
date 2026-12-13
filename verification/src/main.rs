//! Local measurements, verification, packaging and independent roster assessment.
mod files;
mod producer;

use clap::{Args, Parser, Subcommand};
use files::{read, snapshot};
use producer::Producer;
use seikika_core::{Clause, Context, Report, Status, Target, Trust, signatures, unique, verify};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::ExitCode,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Parser)]
#[command(
    version,
    about = "Check one portable clause against local or shared evidence"
)]
struct Cli {
    #[command(subcommand)]
    action: Action,
}

#[derive(Args)]
struct Identity {
    #[arg(long, default_value = ".")]
    /// Subject identity expected in the receipt.
    name: String,
    /// Pin the suite, selection or operational scope.
    #[arg(long)]
    scope: Option<String>,
    /// Bind evidence to an independently issued run challenge.
    #[arg(long)]
    challenge: Option<String>,
    /// Bind to the exact bytes of a reviewed tool and configuration profile.
    #[arg(long="profile",value_parser=profile)]
    profile_sha256: Option<String>,
}

fn profile(path: &str) -> std::result::Result<String, String> {
    let bytes = read(Path::new(path)).map_err(|e| e.to_string())?;
    if bytes.is_empty() {
        return Err("empty measurement profile".into());
    }
    Ok(seikika_core::sha256(&bytes))
}
impl Identity {
    fn context(&self) -> Context {
        Context {
            scope: self.scope.clone(),
            challenge: self.challenge.clone(),
            profile_sha256: self.profile_sha256.clone(),
        }
    }
}

#[derive(Subcommand)]
enum Action {
    /// Produce a receipt without loading a clause or issuing a verdict.
    Measure {
        #[command(flatten)]
        producer: Producer,
        #[arg(long)]
        /// New receipt file outside the measured tree.
        save: PathBuf,
    },
    /// Measure, then immediately verify the receipt against one local clause.
    Run {
        /// OpenClauseSpec YAML file to evaluate.
        clause: PathBuf,
        #[command(flatten)]
        producer: Producer,
        #[arg(long)]
        /// New receipt file outside the measured tree.
        save: Option<PathBuf>,
        #[arg(long)]
        /// Print the complete decision as JSON.
        json: bool,
    },
    /// Check a trusted local statement, or require a signature with --key.
    Verify {
        /// OpenClauseSpec YAML file to evaluate.
        clause: PathBuf,
        /// File or directory to hash independently.
        subject: PathBuf,
        /// Local statement or signed envelope.
        receipt: PathBuf,
        #[command(flatten)]
        identity: Identity,
        #[arg(long)]
        /// Require this hexadecimal Ed25519 public key.
        key: Option<String>,
        #[arg(long)]
        /// Print the complete decision as JSON.
        json: bool,
    },
    /// Check signed evidence for every entry in an independent roster.
    Assess {
        /// OpenClauseSpec YAML file to evaluate.
        clause: PathBuf,
        /// Operator inventory of expected subjects and public keys.
        roster: PathBuf,
        /// Require this independently approved SHA-256 of the exact clause bytes.
        #[arg(long)]
        edition: Option<String>,
        /// Require this independently approved SHA-256 before resolving any roster paths.
        #[arg(long)]
        roster_sha256: Option<String>,
        #[arg(long)]
        /// Print the complete decision as JSON.
        json: bool,
    },
    /// Create a definitions-only bundle and print its SHA-256.
    Pack {
        #[arg(required = true)]
        /// One or more YAML definitions.
        clauses: Vec<PathBuf>,
        #[arg(long)]
        /// New bundle file to write.
        out: PathBuf,
    },
    /// Verify the trusted digest and extract into a new directory.
    Install {
        /// Definitions-only bundle to install.
        bundle: PathBuf,
        #[arg(long)]
        /// Expected lowercase bundle digest from a trusted source.
        sha256: String,
        #[arg(long)]
        /// New directory for validated definitions.
        into: PathBuf,
    },
    /// Write an Ed25519 private key and print the public key.
    Keygen {
        /// New private key file.
        path: PathBuf,
    },
}

fn report(report: Report<'_>, json: bool) -> Result<u8> {
    let status = report.status;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?)
    } else {
        println!("{status:?}  {}  {}", report.clause.id, report.clause.must);
        for r in report.rows {
            let facts = r
                .facts
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?
                .unwrap_or_default();
            println!(
                "  {:?}  {}  {}  {}",
                r.decision.status,
                r.name,
                facts,
                r.decision.reasons.join(", ")
            );
        }
        if status == Status::Fail {
            println!("Fix: {}", report.clause.fix)
        }
    }
    Ok(match status {
        Status::Pass => 0,
        Status::Fail => 1,
        _ => 2,
    })
}

#[derive(Deserialize)]
#[serde(transparent)]
struct Roster(#[serde(deserialize_with = "unique")] BTreeMap<String, Entry>);
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    exempt: Option<Exemption>,
    path: Option<PathBuf>,
    sha256: Option<String>,
    receipt: Option<PathBuf>,
    key: Option<String>,
    scope: Option<String>,
    challenge: Option<String>,
    profile_sha256: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Exemption {
    owner: String,
    scope: String,
    edition: String,
    reason: String,
}

// Do not allow Serde's positional struct shorthand, null options or implicit scalar conversion.
fn parse_roster(bytes: &[u8]) -> Result<Roster> {
    use serde_norway::Value;
    let value: Value = serde_norway::from_slice(bytes)?;
    for (name, entry) in value.as_mapping().ok_or("expected a roster mapping")? {
        name.as_str().ok_or("expected subject name")?;
        for (key, v) in entry.as_mapping().ok_or("expected a named entry")? {
            match key.as_str() {
                Some("exempt") => {
                    if !v.as_mapping().is_some_and(|fields| {
                        fields.iter().all(|(k, v)| k.is_string() && v.is_string())
                    }) {
                        return Err("expected named exemption fields".into());
                    }
                }
                Some(_) if v.is_string() => (),
                _ => return Err("expected a named string field".into()),
            }
        }
    }
    Ok(serde_norway::from_value(value)?)
}

fn pinned(path: &Path, expected: Option<&str>) -> Result<Vec<u8>> {
    let bytes = read(path)?;
    if expected.is_some_and(|digest| digest != seikika_core::sha256(&bytes)) {
        return Err(format!("{}: approved digest mismatch", path.display()).into());
    }
    Ok(bytes)
}

fn assess<'a>(clause: &'a Clause, roster: &Path, digest: Option<&str>) -> Result<Report<'a>> {
    let base = roster.parent().ok_or("no roster directory")?;
    let entries = parse_roster(&pinned(roster, digest)?)?;
    let mut targets = BTreeMap::new();
    for (name, e) in entries.0 {
        let target = if let Some(exempt) = e.exempt {
            if e.path.is_some()
                || e.sha256.is_some()
                || e.receipt.is_some()
                || e.key.is_some()
                || e.scope.is_some()
                || e.challenge.is_some()
                || e.profile_sha256.is_some()
            {
                return Err("exemption cannot replace supplied evidence".into());
            }
            Target::Exempt {
                edition: exempt.edition,
                owner: exempt.owner,
                scope: exempt.scope,
                reason: exempt.reason,
            }
        } else {
            let key = e.key.ok_or("pinned key required")?;
            let path = base.join(e.receipt.ok_or("receipt path required")?);
            let sha256 = match (e.path, e.sha256) {
                (Some(p), None) => snapshot(&name, &base.join(p))
                    .map(|sub| sub.digest.sha256)
                    .map_err(|err| err.to_string()),
                (None, Some(digest)) => Ok(digest),
                _ => return Err(format!("{name}: provide path or sha256").into()),
            };
            Target::Signed {
                sha256,
                key,
                context: Context {
                    scope: e.scope,
                    challenge: e.challenge,
                    profile_sha256: e.profile_sha256,
                },
                receipt: read(&path).map_err(|err| err.to_string()),
            }
        };
        targets.insert(name, target);
    }
    Ok(Report::assess(clause, targets)?)
}

fn load(path: &Path) -> Result<Clause> {
    Ok(Clause::parse(&read(path)?)?)
}
fn execute() -> Result<u8> {
    match Cli::parse().action {
        Action::Pack { clauses, out } => println!("{}", files::pack(clauses, &out)?),
        Action::Install {
            bundle,
            sha256,
            into,
        } => files::install(&bundle, &sha256, &into)?,
        Action::Keygen { path } => {
            let (bytes, key) = signatures::keygen()?;
            files::create(&path, &bytes)?;
            println!("{key}");
        }
        Action::Measure { producer, save } => {
            let capture = producer.capture(Some(&save))?;
            files::create(&save, &capture.bytes)?;
        }
        Action::Run {
            clause,
            producer,
            save,
            json,
        } => {
            let clause = load(&clause)?;
            let outcome = (|| -> Result<Report<'_>> {
                let capture = producer.capture(save.as_deref())?;
                let result = verify(&clause, &capture.subject, capture.trust(), &capture.bytes);
                if let Some(path) = save
                    && result.rows[0].facts.is_some()
                {
                    files::create(&path, &capture.bytes)?
                }
                Ok(result)
            })();
            return report(
                outcome.unwrap_or_else(|err| {
                    Report::unavailable(
                        &clause,
                        producer.identity.name.clone(),
                        producer.identity.context(),
                        err,
                    )
                }),
                json,
            );
        }
        Action::Verify {
            clause,
            subject,
            receipt,
            identity,
            key,
            json,
        } => {
            let clause = load(&clause)?;
            let outcome = (|| -> Result<Report<'_>> {
                let mut expected = snapshot(&identity.name, &subject)?;
                expected.annotations = identity.context();
                let trust = key.as_deref().map_or(Trust::Local, Trust::Ed25519);
                Ok(verify(&clause, &expected, trust, &read(&receipt)?))
            })();
            return report(
                outcome.unwrap_or_else(|err| {
                    Report::unavailable(&clause, identity.name.clone(), identity.context(), err)
                }),
                json,
            );
        }
        Action::Assess {
            clause,
            roster,
            edition,
            roster_sha256,
            json,
        } => {
            let clause = Clause::parse(&pinned(&clause, edition.as_deref())?)?;
            return report(assess(&clause, &roster, roster_sha256.as_deref())?, json);
        }
    }
    Ok(0)
}
fn main() -> ExitCode {
    match execute() {
        Ok(n) => ExitCode::from(n),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(3)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_roster_cannot_erase_context_or_supply_positional_fields() {
        assert!(parse_roster(b"app: {path: src, receipt: r, key: k}").is_ok());
        for input in [
            "app: {scope: null}",
            "app: [null, src, null, r, k]",
            "app: {exempt: [team, unit, pin, docs]}",
            "app: {challenge: 1}",
            "app: {key: first, key: second}",
            "app: {key: first}\napp: {key: second}",
        ] {
            assert!(parse_roster(input.as_bytes()).is_err(), "{input}");
        }
    }
}
