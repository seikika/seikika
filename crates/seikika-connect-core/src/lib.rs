//! The rules of Seikika's connector control channel, without I/O.
//!
//! Everything here is a pure function or a state machine driven by its caller's clock, so the
//! same code runs in `seikika serve` (driven by Tokio, through `seikika-connect`), in the browser
//! sandbox (driven by a Web Worker, through `seikika-connect-wasm`) and in a deterministic
//! simulation ([`sim`]). This crate is part of the box: it carries the protocol's rules, and the
//! connectors it checks stay ordinary programs that read stdin and write stdout.
//!
//! | Module | What it decides |
//! |---|---|
//! | [`hub`] | Queueing, coalescing, delivery, leases and redelivery, deadlines, completion |
//! | [`session`] | The registration handshake and ingest batching of one stdio session |
//! | [`check`] | Message validation with hints, and quarantine versus rejection of a batch |
//! | [`reconcile`] | Which records a full read deletes, and when deletes are held |
//! | [`backoff`] | Restart delays |
//! | [`conformance`] | The connector conformance kit as a state machine |
//! | [`sim`] | A seeded simulation of a portal, a connector and a faulty upstream |

pub mod backoff;
pub mod check;
pub mod conformance;
pub mod hub;
pub mod reconcile;
pub mod rng;
pub mod session;
pub mod sim;
pub mod time;

/// Framing limits shared by every stdio host.
pub mod stdio {
    /// Maximum encoded frame size in bytes, including an optional CR and excluding LF.
    pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
}
