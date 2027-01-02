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

/// Encode one URL component using the RFC 3986 unreserved characters.
/// Pass each path segment separately to preserve slash separators.
pub fn encode_component(value: &str) -> String {
    encode(value, b"-._~")
}

/// Encode a repository name or path as one segment for Git hosts.
/// Existing connector IDs also escape tilde, so keep that spelling stable.
pub fn encode_git_segment(value: &str) -> String {
    encode(value, b"-._")
}

fn encode(value: &str, punctuation: &[u8]) -> String {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || punctuation.contains(&b) {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push(char::from(HEX[usize::from(b >> 4)]));
            out.push(char::from(HEX[usize::from(b & 15)]));
        }
    }
    out
}

#[test]
fn url_components_and_git_ids_differ_only_on_tilde() {
    let path = "A-._9/é +%";
    assert_eq!(encode_component(path), "A-._9%2F%C3%A9%20%2B%25");
    assert_eq!(encode_git_segment(path), encode_component(path));
    assert_eq!(encode_component("~"), "~");
    assert_eq!(encode_git_segment("~"), "%7E");
}
