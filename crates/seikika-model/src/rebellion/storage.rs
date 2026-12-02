//! One atomic, private JSON journal per case. A filesystem lock serializes
//! compare-and-append across CLI and server processes using this checkout.
use super::*;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// Name of the trusted charter file relative to the portal root.
pub const POLICY_FILE: &str = "rebellion-policy.json";
const JOURNAL: &str = "rebellion-cases";
const MAX_FILE: u64 = 16 * 1024 * 1024;

fn directory(path: &Path) -> Result<bool, Error> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => Ok(true),
        Ok(_) => Err(Error::Invalid(format!(
            "expected a real directory at {}",
            path.display()
        ))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn regular_file(path: &Path) -> Result<bool, Error> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(true),
        Ok(_) => Err(Error::Invalid(format!(
            "expected a regular file at {}",
            path.display()
        ))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, Error> {
    if !regular_file(path)? {
        return Err(Error::NotFound(path.display().to_string()));
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(Error::Invalid("rebellion file exceeds 16 MiB".into()));
    }
    serde_json::from_slice(&bytes).map_err(|e| Error::Invalid(format!("{}: {e}", path.display())))
}

/// Reads the operator-controlled charter, independently of the executable manifest.
pub fn policy(root: &Path) -> Result<Policy, Error> {
    let policy: Policy = read_json(&root.join(POLICY_FILE))?;
    policy.validate()?;
    Ok(policy)
}

fn case_path(root: &Path, id: &str) -> PathBuf {
    root.join(JOURNAL)
        .join(format!("{}.json", digest_hex(id.as_bytes())))
}

fn record(root: &Path, case_id: &str) -> Result<Record, Error> {
    if !directory(&root.join(JOURNAL))? {
        return Err(Error::NotFound(case_id.into()));
    }
    let record: Record = read_json(&case_path(root, case_id))?;
    if record
        .events
        .first()
        .is_none_or(|e| e.command.case_id != case_id)
    {
        return Err(Error::Invalid(
            "case identity disagrees with journal".into(),
        ));
    }
    Ok(record)
}

/// Read one redacted case by origin-local identifier.
pub fn get(root: &Path, case_id: &str, now: u64) -> Result<Case, Error> {
    record(root, case_id)?.project(&policy(root)?, now)
}

/// Local summaries in stable case order. Empty portals retain the legacy result.
pub fn list(root: &Path, now: u64) -> Result<Vec<Case>, Error> {
    let dir = root.join(JOURNAL);
    if !directory(&dir)? {
        return Ok(Vec::new());
    }
    let policy = policy(root)?;
    let mut cases = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let file = entry?.path();
        if file.extension().is_some_and(|ext| ext == "json") {
            let record: Record = read_json(&file)?;
            let case = record.project(&policy, now)?;
            if file != case_path(root, &case.case_id) {
                return Err(Error::Invalid(
                    "case identity disagrees with journal filename".into(),
                ));
            }
            cases.push(case);
        }
    }
    cases.sort_by(|a, b| a.case_id.cmp(&b.case_id));
    Ok(cases)
}

/// Stewards and appeal owners may see evidence for their current assignment.
/// Adopter delegates and participants receive reasoned dispositions for their case.
/// Private evidence remains visible only to its author and appointed reviewers.
pub fn history_for(root: &Path, actor: &str, case_id: &str) -> Result<Vec<Event>, Error> {
    let policy = policy(root)?;
    let record = record(root, case_id)?;
    record.project(&policy, 0)?;
    let assignment = policy.assignment(&record.assignment.id).filter(|a| {
        policy.adopter == record.adopter && a.binding.same_assignment(&record.assignment)
    });
    let reviewer = assignment
        .is_some_and(|a| a.permits(actor, Action::Acknowledge) || a.permits(actor, Action::Affirm));
    let participant = assignment.is_some_and(|a| {
        a.permits(actor, Action::Reject) || record.events.iter().any(|e| e.actor == actor)
    });
    let history: Vec<_> = record
        .events
        .into_iter()
        .filter_map(|mut event| {
            if reviewer || event.actor == actor {
                return Some(event);
            }
            if participant
                && matches!(
                    event.command.action,
                    Action::Uphold
                        | Action::Correct
                        | Action::Narrow
                        | Action::Replace
                        | Action::Retire
                        | Action::Affirm
                        | Action::Remand
                )
            {
                event.command.evidence = None;
                event.command.category = None;
                return Some(event);
            }
            None
        })
        .collect();
    if history.is_empty() {
        return Err(Error::Forbidden("case history is private".into()));
    }
    Ok(history)
}

fn private_options() -> OpenOptions {
    let mut opts = OpenOptions::new();
    opts.write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts
}

fn ensure_journal(dir: &Path) -> Result<(), Error> {
    if !directory(dir)? {
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        if let Err(e) = builder.create(dir)
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e.into());
        }
        directory(dir)?;
    }
    Ok(())
}

fn write_record(root: &Path, id: &str, record: &Record) -> Result<(), Error> {
    let dir = root.join(JOURNAL);
    let path = case_path(root, id);
    let tmp = dir.join(".pending");
    // Only the lock holder may create or recover this file.
    if regular_file(&tmp)? {
        fs::remove_file(&tmp)?;
    }
    let bytes = serde_json::to_vec_pretty(record).map_err(|e| Error::Invalid(e.to_string()))?;
    if bytes.len() as u64 + 1 > MAX_FILE {
        return Err(Error::Invalid("rebellion case exceeds 16 MiB".into()));
    }
    {
        // Closed at the end of this block, before the rename (which Windows requires).
        let mut file = private_options().create_new(true).open(&tmp)?;
        file.write_all(&bytes)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
    }
    fs::rename(tmp, path)?;
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    Ok(())
}

/// Atomically appends a checked transition or returns the result of an identical retry.
/// The actor is bound by the calling transport. A gate hold only becomes usable when the
/// evaluator also verifies the binding's digest against the effective scorecard.
pub fn apply(root: &Path, actor: &str, command: &Command, now: u64) -> Result<Case, Error> {
    append(root, actor, command, now, None)
}

/// Append only to the binding whose entity visibility and adopter the caller already checked.
/// A changed policy cannot redirect an in-flight request into another entity.
pub fn apply_bound(
    root: &Path,
    actor: &str,
    command: &Command,
    now: u64,
    adopter: &str,
    binding: &Binding,
) -> Result<Case, Error> {
    append(root, actor, command, now, Some((adopter, binding)))
}

fn authorized<'a>(policy: &'a Policy, actor: &str, cmd: &Command) -> Result<&'a Assignment, Error> {
    let assignment = policy
        .assignment(&cmd.assignment)
        .ok_or_else(|| Error::NotFound(cmd.assignment.clone()))?;
    if !assignment.permits(actor, cmd.action) {
        return Err(Error::Forbidden(
            "principal lacks assignment delegation".into(),
        ));
    }
    Ok(assignment)
}

fn lock_journal(root: &Path) -> Result<File, Error> {
    let dir = root.join(JOURNAL);
    ensure_journal(&dir)?;
    let path = dir.join(".lock");
    regular_file(&path)?;
    let lock = private_options().create(true).truncate(false).open(path)?;
    lock.lock()?;
    Ok(lock)
}

impl Record {
    fn open(
        charter: &Policy,
        assignment: &Assignment,
        cmd: &Command,
        now: u64,
    ) -> Result<Self, Error> {
        if cmd.previous.is_some() {
            return Err(Error::Conflict("unknown predecessor for new case".into()));
        }
        if assignment.binding.revision != cmd.revision
            || assignment.binding.subject_revision() != cmd.subject_revision.as_deref()
        {
            return Err(Error::Conflict("assignment revision changed".into()));
        }
        Ok(Self {
            adopter: charter.adopter.clone(),
            assignment: assignment.binding.clone(),
            acknowledge_by: assignment
                .acknowledge_within_seconds
                .map(|d| now.saturating_add(d)),
            decide_by: assignment
                .decide_within_seconds
                .map(|d| now.saturating_add(d)),
            events: vec![],
        })
    }

    /// Return the current projection for an identical retry. A new event must
    /// identify the original assignment and the latest observed predecessor.
    fn check_append(
        &self,
        charter: &Policy,
        assignment: &Assignment,
        actor: &str,
        cmd: &Command,
        now: u64,
    ) -> Result<Option<Case>, Error> {
        let current = self.project(charter, now)?;
        if self.adopter != charter.adopter
            || !assignment.binding.same_assignment(&self.assignment)
            || self.assignment.revision != cmd.revision
        {
            return Err(Error::Conflict(
                "case belongs to a different assignment or revision".into(),
            ));
        }
        if let Some(prior) = self
            .events
            .iter()
            .find(|e| e.command.event_id == cmd.event_id)
        {
            if prior.actor == actor && prior.command == *cmd {
                return Ok(Some(current));
            }
            return Err(Error::Conflict(
                "event ID reused with different contents or actor".into(),
            ));
        }
        if cmd.previous.as_ref() != Some(&current.head) {
            return Err(Error::Conflict(format!(
                "expected previous {}",
                current.head
            )));
        }
        if now < current.updated_at {
            return Err(Error::Conflict("event time precedes case head".into()));
        }
        // Check new rulings at admission so historical decisions remain readable and replayable.
        if matches!(cmd.action, Action::Affirm | Action::Remand)
            && self.events.iter().any(|event| {
                event.actor == actor
                    && matches!(
                        event.command.action,
                        Action::Challenge
                            | Action::Reject
                            | Action::Appeal
                            | Action::Uphold
                            | Action::Correct
                            | Action::Narrow
                            | Action::Replace
                            | Action::Retire
                    )
            })
        {
            return Err(Error::Forbidden(
                "appeals require an independent reviewer".into(),
            ));
        }
        if cmd.action == Action::Hold && assignment.binding != self.assignment {
            return Err(Error::Conflict(
                "cannot hold a superseded assignment revision".into(),
            ));
        }
        Ok(None)
    }
}

fn append(
    root: &Path,
    actor: &str,
    command: &Command,
    now: u64,
    expected: Option<(&str, &Binding)>,
) -> Result<Case, Error> {
    command.validate()?;
    required("actor", actor)?;
    // Reject unauthorized callers before creating files, then re-check under the write lock.
    authorized(&policy(root)?, actor, command)?;
    let _lock = lock_journal(root)?;
    let charter = policy(root)?;
    let assignment = authorized(&charter, actor, command)?;
    if expected.is_some_and(|(adopter, binding)| {
        adopter != charter.adopter || binding != &assignment.binding
    }) {
        return Err(Error::Conflict(
            "assignment changed after access check".into(),
        ));
    }
    let mut record = if regular_file(&case_path(root, &command.case_id))? {
        let record = record(root, &command.case_id)?;
        if let Some(current) = record.check_append(&charter, assignment, actor, command, now)? {
            return Ok(current);
        }
        record
    } else {
        Record::open(&charter, assignment, command, now)?
    };
    let policy_bytes = serde_json::to_vec(&charter).map_err(|e| Error::Invalid(e.to_string()))?;
    record.events.push(Event {
        actor: actor.into(),
        recorded_at: now,
        command: command.clone(),
        policy_digest: format!("sha256:{}", digest_hex(&policy_bytes)),
    });
    let case = record.project(&charter, now)?;
    write_record(root, &command.case_id, &record)?;
    Ok(case)
}
