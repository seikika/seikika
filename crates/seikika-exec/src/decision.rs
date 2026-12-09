//! Side-effect-free decisions shared by action runners and the documentation playground.

/// Confirmation tokens tolerate a small forward clock skew and last ten minutes.
pub const TOKEN_TTL_SECS: u64 = 600;

/// Whether the confirmation token can be used at the supplied wall-clock time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenTime {
    Valid,
    Future,
    Expired,
}

/// Accept timestamps up to sixty seconds ahead of the clock and up to ten minutes old.
pub fn token_time(issued: u64, now: u64) -> TokenTime {
    if issued > now.saturating_add(60) {
        TokenTime::Future
    } else if now.saturating_sub(issued) > TOKEN_TTL_SECS {
        TokenTime::Expired
    } else {
        TokenTime::Valid
    }
}

/// Compare the fields the caller bound to the approval (including approvers on a served run).
pub fn approval_matches<E: PartialEq, A: PartialEq>(
    approved: (&str, &[E], &[A]),
    prepared: (&str, &[E], &[A]),
) -> bool {
    let (version, effects, reviewers) = approved;
    let (current_version, current_effects, current_reviewers) = prepared;
    version == current_version && effects == current_effects && reviewers == current_reviewers
}

/// The next verification step for a proposed repository change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeEvidence {
    AwaitMerge,
    Merged,
    CheckPostcondition,
}

/// Require evidence that the proposed commit merged before checking an optional postcondition.
pub fn change_evidence(merged: bool, expects: bool) -> ChangeEvidence {
    match (merged, expects) {
        (false, _) => ChangeEvidence::AwaitMerge,
        (true, false) => ChangeEvidence::Merged,
        (true, true) => ChangeEvidence::CheckPostcondition,
    }
}

/// What a target observation establishes about the requested effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observation {
    Waiting,
    HeldBefore,
    Verified,
}

/// Compare the observed postcondition with the value recorded before dispatch.
pub fn observation(held_before: bool, holds_now: bool) -> Observation {
    match (held_before, holds_now) {
        (_, false) => Observation::Waiting,
        (true, true) => Observation::HeldBefore,
        (false, true) => Observation::Verified,
    }
}
