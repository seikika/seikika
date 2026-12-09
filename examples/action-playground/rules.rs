//! Scalar WebAssembly boundary. No imports, host permissions, allocator or customer credentials.
#[path = "../../crates/seikika-exec/src/decision.rs"]
mod decision;

#[unsafe(no_mangle)]
pub extern "C" fn token_valid(issued: u32, now: u32) -> bool {
    decision::token_time(issued.into(), now.into()) == decision::TokenTime::Valid
}

#[unsafe(no_mangle)]
pub extern "C" fn approval_current(approved: u32, current: u32) -> bool {
    decision::approval_matches(("v1", &[approved], &["Bob"]), ("v1", &[current], &["Bob"]))
}

#[unsafe(no_mangle)]
pub extern "C" fn can_check_change(on_base: bool) -> bool {
    decision::change_evidence(on_base, true) == decision::ChangeEvidence::CheckPostcondition
}

#[unsafe(no_mangle)]
pub extern "C" fn observed(held_before: bool, holds_now: bool) -> u32 {
    match decision::observation(held_before, holds_now) {
        decision::Observation::Waiting => 0,
        decision::Observation::HeldBefore => 1,
        decision::Observation::Verified => 2,
    }
}
