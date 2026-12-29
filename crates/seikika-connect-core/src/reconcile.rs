//! Deciding which records a finished full read removes, with the safety valves that keep an
//! empty or broken page from wiping a catalog.

use serde::Serialize;
use std::collections::BTreeSet;

/// Share of a kind's records one resync may delete before the deletes are held (Ocean's lesson 6,
/// [ocean.md](https://github.com/seikika/seikika/blob/main/docs/ocean.md)).
pub const DELETION_THRESHOLD: f64 = 0.9;

/// What a finished snapshot does to the records it did not mention.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "plan", rename_all = "snake_case")]
pub enum Plan {
    /// Every stored record was seen.
    Nothing,
    /// Delete these external ids.
    Delete {
        /// External ids to delete, in order.
        ids: Vec<String>,
    },
    /// Keep every record and say why.
    Hold {
        /// Records the snapshot did not mention.
        missing: usize,
        /// Records stored before the snapshot.
        existing: usize,
        /// Why the deletes were held.
        reason: String,
    },
}

/// Plans deletes for one (connector, kind) after `snapshot_complete`.
///
/// `existing` lists the stored external ids, `seen` the ids the snapshot reported (records,
/// deletes and `not_found`, plus ids written by other commands while it ran), and `tainted` says a
/// message of the snapshot was quarantined without a usable id, so absence proves nothing.
///
/// # Examples
///
/// ```
/// use seikika_connect_core::reconcile::{plan, Plan};
/// use std::collections::BTreeSet;
///
/// let stored = ["a:1", "a:2", "a:3"];
/// let seen: BTreeSet<String> = ["a:1".into(), "a:2".into()].into();
/// assert_eq!(plan(&stored, &seen, false), Plan::Delete { ids: vec!["a:3".into()] });
/// assert!(matches!(plan(&stored, &BTreeSet::new(), false), Plan::Hold { .. }));
/// assert!(matches!(plan(&stored, &seen, true), Plan::Hold { .. }));
/// ```
pub fn plan<S: AsRef<str>>(existing: &[S], seen: &BTreeSet<String>, tainted: bool) -> Plan {
    plan_accepting(existing, seen, tainted, None)
}

/// [`plan`] when an operator accepted that the snapshot removes up to `accepted` records, whatever
/// share of the kind that is. More than they accepted is held again. A `tainted` snapshot is held in
/// any case.
///
/// # Examples
///
/// ```
/// use seikika_connect_core::reconcile::{plan_accepting, Plan};
/// use std::collections::BTreeSet;
///
/// let (stored, seen) = (["a:1", "a:2"], BTreeSet::new());
/// assert!(matches!(plan_accepting(&stored, &seen, false, Some(2)), Plan::Delete { .. }));
/// assert!(matches!(plan_accepting(&stored, &seen, false, Some(1)), Plan::Hold { .. }));
/// assert!(matches!(plan_accepting(&stored, &seen, true, Some(2)), Plan::Hold { .. }));
/// ```
pub fn plan_accepting<S: AsRef<str>>(
    existing: &[S],
    seen: &BTreeSet<String>,
    tainted: bool,
    accepted: Option<usize>,
) -> Plan {
    let missing: Vec<String> = existing
        .iter()
        .map(AsRef::as_ref)
        .filter(|id| !seen.contains(*id))
        .map(str::to_owned)
        .collect();
    if missing.is_empty() {
        return Plan::Nothing;
    }
    if tainted {
        return Plan::Hold {
            missing: missing.len(),
            existing: existing.len(),
            reason: "a quarantined message left the snapshot incomplete".into(),
        };
    }
    if accepted.is_some_and(|accepted| missing.len() <= accepted) {
        return Plan::Delete { ids: missing };
    }
    if existing.len() > 1 && missing.len() as f64 / existing.len() as f64 >= DELETION_THRESHOLD {
        return Plan::Hold {
            missing: missing.len(),
            existing: existing.len(),
            reason: format!(
                "a resync may not remove {:.0}% or more of a kind's records",
                DELETION_THRESHOLD * 100.0
            ),
        };
    }
    Plan::Delete { ids: missing }
}
