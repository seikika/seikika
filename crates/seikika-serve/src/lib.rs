//! Runs a portal: what `seikika serve`, `seikika push` and `seikika token create` do.
//!
//! Everything a running portal needs is linked here and nothing else is, so this crate's
//! dependencies are the answer to "what is in the server". The standards tooling (reports,
//! assessments, authoring, package installation) is in `seikika-cli`, which depends on this crate.

mod capabilities;
#[cfg(unix)]
pub mod detach;
pub mod manifest;
pub mod server;
