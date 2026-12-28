//! Write and test connectors that supply records to a Seikika portal.
//!
//! Start with [`sdk::Source`] and choose [`sdk::run_stdio`] for an in-image connector or
//! [`sdk::run_remote`] for a long-running process that polls the portal. A webhook receiver can
//! send unsolicited batches with [`sdk::push`], and keep what it must remember at the portal with
//! [`portal::Portal`].
//!
//! See the [`sdk`] module for a complete connector and [`conformance`] for the checks run by
//! `seikika connector test`. Portal hosts use [`hub`] to queue commands and track completion.
//! The [connector protocol] defines the JSON exchanged over both transports.
//!
//! [connector protocol]: https://github.com/seikika/seikika/blob/main/crates/seikika-model/schema/connector-messages.schema.json

pub mod assessment;
pub mod calibration;
pub mod conformance;
#[cfg(feature = "facts")]
pub mod facts;
pub mod files;
pub mod finding;
#[cfg(feature = "github-app")]
pub mod github_app;
pub mod hub;
pub mod page_review;
pub mod portal;
pub mod sarif;
pub mod sdk;
pub mod stdio;

pub use hub::{Command, Hub, Request, Status};
pub use seikika_connect_core as core;

/// Environment assignment passed by a stdio host to select the wire major version.
/// A missing variable means v1 for compatibility with older hosts.
pub const STDIO_PROTOCOL: (&str, &str) = ("SEIKIKA_CONNECTOR_PROTOCOL", "v1");
