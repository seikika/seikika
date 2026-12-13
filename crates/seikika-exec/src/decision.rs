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
    UnknownBaseline,
    Verified,
}

/// Compare the observed postcondition with the value recorded before dispatch.
pub fn observation(held_before: Option<bool>, holds_now: bool) -> Observation {
    match (held_before, holds_now) {
        (_, false) => Observation::Waiting,
        (None, true) => Observation::UnknownBaseline,
        (Some(true), true) => Observation::HeldBefore,
        (Some(false), true) => Observation::Verified,
    }
}

/// Why a token does not confirm this preview.
#[derive(Debug, PartialEq, Eq)]
pub enum TokenError {
    Malformed,
    Expired,
    Stale,
}

impl std::fmt::Display for TokenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            TokenError::Malformed => "confirm token is malformed: pass the token a preview returned",
            TokenError::Expired => "confirm token expired (tokens last 10 minutes): preview again",
            TokenError::Stale => {
                "preview_stale: the inputs, effects or facts changed since that preview. If you already requested this change, check the earlier run and the receiver's records first. Review a fresh preview if the change is still needed."
            }
        })
    }
}

/// Validate token time before checking its binding to the current request and effects.
pub fn confirm(issued: u64, now: u64, matches: impl FnOnce() -> bool) -> Result<(), TokenError> {
    match token_time(issued, now) {
        TokenTime::Future => Err(TokenError::Malformed),
        TokenTime::Expired => Err(TokenError::Expired),
        TokenTime::Valid if !matches() => Err(TokenError::Stale),
        TokenTime::Valid => Ok(()),
    }
}
