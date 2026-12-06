//! Local, attributed decisions about the application of a versioned standard.

use clap::{Args, Subcommand};
use seikika_model::rebellion::{self, Action, Case, Command};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Args)]
pub(crate) struct Options {
    /// Directory containing rebellion-policy.json, even if its manifest cannot be loaded.
    #[arg(long, global = true, default_value = ".seikika")]
    portal: PathBuf,
    #[command(subcommand)]
    operation: Operation,
}

#[derive(Subcommand)]
enum Operation {
    /// Show the local account used to authorize and attribute decisions.
    Identity,
    /// List the portal's assignment bindings and the principals delegated to act on each.
    Assignments,
    /// List current case summaries, including the case’s recorded gate decision and review state.
    List,
    /// Inspect a case and the events this account is permitted to read.
    Show {
        /// Case ID returned by file or reject.
        case: String,
        /// Prepare a local, redacted hearing draft for the meta-standard steward.
        #[arg(long)]
        handoff: bool,
        /// An explicitly shareable explanation to include in the hearing draft.
        #[arg(long, requires = "handoff")]
        public_summary: Option<String>,
    },
    /// Compute the digest of the loaded rule to pin when delegating authority to hold a gate.
    Digest {
        /// Name of the scorecard that contains the rule.
        scorecard: String,
        /// Rule name in that scorecard.
        rule: String,
    },
    /// Raise a challenge for the adopter to consider.
    File(Declaration),
    /// Declare rejection on behalf of the assigned adopter. The gate is decided separately.
    Reject(Declaration),
    /// Append an attributed decision, appeal, or gate change to an existing case.
    Respond {
        /// Case ID returned by file or reject.
        case: String,
        /// Lifecycle action to take.
        #[arg(value_parser = ["reject","hold","restore","acknowledge","uphold","correct","narrow","replace","retire","appeal","affirm","remand","withdraw","verify"])]
        action: String,
        /// Expected latest event ID from show or list.
        #[arg(long)]
        previous: String,
        /// Unix timestamp for the hold's expiry. Its fallback is to restore enforcement.
        #[arg(long)]
        until: Option<u64>,
        #[command(flatten)]
        statement: Statement,
    },
}

#[derive(Args)]
struct Declaration {
    /// Assignment ID from the portal policy.
    assignment: String,
    /// Exact scope being challenged. When omitted, use the scope bound to the assignment.
    #[arg(long)]
    scope: Option<String>,
    /// Revision observed by the filer. When omitted, use the current assignment revision.
    #[arg(long)]
    revision: Option<String>,
    /// Pin the observed definition or adoption decision when challenging a meta-standard.
    #[arg(long)]
    subject_revision: Option<String>,
    /// Stable ID for this case. The default is derived from the declaration.
    #[arg(long)]
    case_id: Option<String>,
    #[command(flatten)]
    statement: Statement,
}

#[derive(Args)]
struct Statement {
    /// Specific defect, affected outcome, or rationale for the decision.
    #[arg(long)]
    reason: String,
    /// Classification, such as incorrect-test, wrong-scope, disproportionate-burden or other.
    #[arg(long)]
    category: Option<String>,
    /// Reference to evidence appropriate for the case reviewer.
    #[arg(long)]
    evidence: Option<String>,
    /// Idempotency key. Defaults to a digest of the actor and event contents.
    #[arg(long)]
    event_id: Option<String>,
}

#[cfg(unix)]
fn principal() -> Result<String, String> {
    Ok(format!("unix:{}", rustix::process::geteuid().as_raw()))
}

#[cfg(windows)]
fn principal() -> Result<String, String> {
    let account = whoami::account().map_err(|error| error.to_string())?;
    if !account.contains('@') {
        return Err("a domain-qualified Windows principal is required for local decisions; use the authenticated portal for other accounts".into());
    }
    Ok(format!("windows:{}", account.to_lowercase()))
}

fn key(prefix: &str, data: &Value) -> String {
    let digest = Sha256::digest(data.to_string().as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{prefix}-{hex}")
}

fn case_by_id(root: &Path, id: &str, now: u64) -> Result<Case, String> {
    rebellion::list(root, now)
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|case| case.case_id == id)
        .ok_or_else(|| format!("unknown case {id}"))
}

fn describe_digest(root: &Path, card: &str, rule: &str) -> Result<Value, String> {
    let source = seikika_model::load::load(root).map_err(|error| error.to_string())?;
    let manifest: seikika_model::Manifest =
        serde_json::from_value(source.document).map_err(|error| error.to_string())?;
    let scorecard = manifest
        .scorecards
        .iter()
        .find(|scorecard| scorecard.name == card)
        .ok_or_else(|| format!("unknown scorecard {card}"))?;
    let bound_rule = scorecard
        .rules
        .iter()
        .find(|candidate| candidate.name == rule)
        .ok_or_else(|| format!("unknown rule {card}/{rule}"))?;
    Ok(
        json!({"scorecard":card,"rule":rule,"ruleDigest":rebellion::rule_digest(scorecard, bound_rule)}),
    )
}

fn declaration(
    root: &Path,
    actor: &str,
    input: Declaration,
    action: Action,
) -> Result<Command, String> {
    let policy = rebellion::policy(root).map_err(|error| error.to_string())?;
    let assigned = policy
        .assignment(&input.assignment)
        .map(|entry| &entry.binding)
        .filter(|binding| {
            input
                .revision
                .as_ref()
                .is_none_or(|revision| *revision == binding.revision)
        })
        .ok_or_else(|| {
            format!(
                "unknown assignment {} at requested revision; inspect rebellion assignments",
                input.assignment
            )
        })?;
    if input
        .scope
        .as_ref()
        .is_some_and(|scope| *scope != assigned.scope)
    {
        return Err(format!(
            "assignment {} applies to scope {}",
            assigned.id, assigned.scope
        ));
    }
    if let Some(pin) = input.subject_revision.as_deref()
        && Some(pin) != assigned.subject_revision()
    {
        return Err("assessed subject revision changed; reread the assignment".into());
    }
    let case_id = input.case_id.unwrap_or_else(|| {
        let mut identity = json!([
            policy.adopter,
            assigned.id,
            assigned.revision,
            assigned.scope,
            actor,
            action,
            input.statement.reason
        ]);
        if assigned.meta_standard.is_some() {
            identity = json!([identity, assigned]);
        }
        key("case", &identity)
    });
    let mut cmd = event(
        case_id,
        assigned.id.clone(),
        assigned.revision.clone(),
        action,
        input.statement,
    );
    cmd.subject_revision = assigned.subject_revision().map(str::to_owned);
    Ok(cmd)
}

fn event(
    case_id: String,
    assignment: String,
    revision: String,
    action: Action,
    statement: Statement,
) -> Command {
    Command {
        case_id,
        subject_revision: None,
        assignment,
        revision,
        action,
        reason: statement.reason,
        evidence: statement.evidence,
        category: statement.category,
        previous: None,
        until: None,
        event_id: statement.event_id.unwrap_or_default(),
    }
}

fn hearing_draft(
    root: &Path,
    actor: &str,
    case: &Case,
    public_summary: Option<String>,
) -> Result<Value, String> {
    let policy = rebellion::policy(root).map_err(|e| e.to_string())?;
    let assignment = policy
        .assignment(&case.assignment.id)
        .filter(|a| policy.adopter == case.adopter && a.binding == case.assignment)
        .ok_or("cannot route a superseded binding using the current charter")?;
    if !Action::ALL
        .iter()
        .any(|action| assignment.permits(actor, *action))
    {
        return Err("current assignment delegation required for a hearing draft".into());
    }
    let target = case
        .assignment
        .meta_standard
        .as_ref()
        .ok_or("handoff requires a meta-standard assignment")?;
    Ok(
        json!({"format":"seikika-hearing-draft/v1","destination":assignment.hearing_route,
        "draft":{"stewardRole":target.steward_role,"issuer":case.assignment.issuer,"requirement":case.assignment.standard,
        "requirementRevision":case.assignment.revision,"subject":case.assignment.scope,"subjectRevision":target.subject_revision,
        "summary":public_summary,"stance":case.stance,"requestedDisposition":"Review the counterexample and control, and record a reasoned disposition."}}),
    )
}

fn execute(options: Options) -> Result<Value, String> {
    let root = options.portal.as_path();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_secs();
    let actor = principal()?;
    let mut command = match options.operation {
        Operation::Identity => return Ok(json!({"principal":actor})),
        Operation::Assignments => {
            return rebellion::policy(root)
                .map(|policy| json!(policy))
                .map_err(|error| error.to_string());
        }
        Operation::List => {
            return rebellion::list(root, now)
                .map(|cases| json!(cases))
                .map_err(|error| error.to_string());
        }
        Operation::Digest { scorecard, rule } => return describe_digest(root, &scorecard, &rule),
        Operation::Show {
            case,
            handoff,
            public_summary,
        } => {
            let summary = case_by_id(root, &case, now)?;
            let events =
                rebellion::history_for(root, &actor, &case).map_err(|error| error.to_string())?;
            if handoff {
                return hearing_draft(root, &actor, &summary, public_summary);
            }
            return Ok(json!({"case":summary,"events":events}));
        }
        Operation::File(input) => declaration(root, &actor, input, Action::Challenge)?,
        Operation::Reject(input) => declaration(root, &actor, input, Action::Reject)?,
        Operation::Respond {
            case,
            action,
            previous,
            until,
            statement,
        } => {
            let summary = case_by_id(root, &case, now)?;
            let action =
                serde_json::from_value(json!(action)).map_err(|error| error.to_string())?;
            let subject_revision = summary.assignment.subject_revision().map(str::to_owned);
            let mut command = event(
                case,
                summary.assignment.id,
                summary.assignment.revision,
                action,
                statement,
            );
            command.subject_revision = subject_revision;
            command.previous = Some(previous);
            command.until = until;
            command
        }
    };
    if command.event_id.is_empty() {
        command.event_id = key("event", &json!([actor, command]));
    }
    rebellion::apply(root, &actor, &command, now)
        .map(|summary| json!(summary))
        .map_err(|error| error.to_string())
}

pub(crate) fn run(options: Options) -> ExitCode {
    match execute(options) {
        Ok(value) => {
            println!("{value:#}");
            ExitCode::SUCCESS
        }
        Err(error) => crate::fail(error),
    }
}
