//! Seikika's offline engine. A producer can issue statements without loading any clause.
//! A consumer selects a clause, subject and trust policy independently.
//! No subprocess, filesystem, network, clock, signing key lookup or CLI dependencies.
//!
//! A consumer needs no CLI or tool installation to verify evidence.
//!
//! ```
//! use seikika_core::{Clause, Subject, Trust, Status, verify};
//! fn approved(policy: &[u8], expected: &Subject, pinned_key: &str, receipt: &[u8])
//!     -> Result<bool,String> {
//!     let clause = Clause::parse(policy)?;
//!     let report = verify(&clause, expected, Trust::Ed25519(pinned_key), receipt);
//!     Ok(report.status == Status::Pass)
//! }
//! ```
#![no_std]
extern crate alloc;
use alloc::{format, string::String};
pub mod measurement;
pub mod signatures;
pub mod standard;
pub mod verification;
mod yaml;

use alloc::collections::BTreeMap;
use core::{fmt, marker::PhantomData};
pub use measurement::{Context, Digest, Fact, Facts, Measurement, STATEMENT, Statement, Subject};
use ring::digest::{SHA256, digest};
use serde::{
    Deserialize,
    de::{self, MapAccess, Visitor},
};
pub use standard::{Clause, Metadata};
pub use verification::{Decision, Report, Row, Status, Target, Trust, rollup, verify};

/// Digest exact bytes as lowercase hexadecimal.
pub fn sha256(bytes: &[u8]) -> String {
    hex::encode(digest(&SHA256, bytes))
}
/// Check the canonical SHA-256 representation.
pub fn valid_digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Never silently overwrite an obligation, a fact or a roster entry.
pub fn unique<'de, D: de::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<BTreeMap<String, T>, D::Error> {
    struct Map<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Map<T> {
        type Value = BTreeMap<String, T>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("unique keys")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
            let mut out = BTreeMap::new();
            while let Some((k, v)) = m.next_entry::<String, T>()? {
                if out.insert(k.clone(), v).is_some() {
                    return Err(de::Error::custom(format!("duplicate key {k}")));
                }
            }
            Ok(out)
        }
    }
    d.deserialize_map(Map(PhantomData))
}

fn identifier(s: &str) -> bool {
    if let Some(id) = s.strip_prefix("urn:uuid:") {
        return id.len() == 36
            && id.bytes().enumerate().all(|(i, b)| match i {
                8 | 13 | 18 | 23 => b == b'-',
                _ => b.is_ascii_hexdigit() && !b.is_ascii_uppercase(),
            });
    }
    s.strip_prefix("https://").is_some_and(|v| {
        let (host, path) = v.split_once('/').unwrap_or_default();
        !host.is_empty()
            && host.split('.').all(|label| {
                !label.is_empty()
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            })
            && path.split('/').all(|part| {
                !matches!(part, "" | "." | "..")
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
            })
    })
}
