//! Facts that several connectors report the same way, so a gap is fixed once and every connector
//! that reports a fact reports the same shape (docs/design/workspace-debundling.md §3.2).
//!
//! Enable the `facts` feature to use this module. It reads files and parses Markdown; it never
//! uses the network. Its tests need the feature too: `cargo test -p seikika-connect` alone runs
//! none of them, so use `mise run test:rust:crate seikika-connect` (`--all-features`).
//!
//! - [`hygiene`]: credentials and hidden text in a file;
//! - [`markdown`]: relative links and whether they resolve;
//! - [`repo`]: README, LICENSE, CODEOWNERS and `.github` facts for one repository;
//! - [`history`]: each file's last commit date, from one `git log`;
//! - [`config`]: globs and named regexes from a connector's JSON config;
//! - [`tasks`]: the `mise.toml` task bodies a CI step's `mise run` stands for.

pub mod config;
pub mod history;
pub mod hygiene;
pub mod markdown;
pub mod measure;
pub mod repo;
pub mod tasks;
