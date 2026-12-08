//! Portal identity (docs/design/portal-identity.md): who published a portal's report.
//!
//! A [`PortalId`] names a publisher as `provider:authority/subject`. A [`Provider`] makes a
//! [`Claim`] where the report is built, and may verify evidence for one where it is read. A parent
//! pins the identity it expects for a source ([`Pin`]) and [`check`]s each publication against it.
//!
//! Providers: [`Github`] and [`Gitlab`] (one adapter per forge), [`Declared`] (an identity the
//! operator assigns, for portals no forge builds) and [`CommandProvider`] (any other scheme, in an
//! external program). Built-in providers make claims without evidence: a forge token is verified
//! when the claim is made and then dropped, never stored, because it is a bearer credential.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;

mod command;
mod forge;
mod jwt;
mod presented;

pub use command::CommandProvider;
pub use forge::{AUDIENCE, Github, Gitlab};
pub use presented::{Forge, Issuer, Refused, Timing, Verifier, request_token};

/// A publisher's identity: `provider:authority/subject`.
///
/// - `provider` names the scheme and the [`Provider`] that understands it (`github`, `gitlab`,
///   `declared` or a command provider's name).
/// - `authority` is who assigns subjects: a forge's host, or a domain the operator owns.
/// - `subject` is the stable id there, such as a repository's numeric id. Never a name that can be
///   reused after a rename or deletion, where the scheme has a better one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PortalId {
    pub provider: String,
    pub authority: String,
    pub subject: String,
}

fn provider_name(s: &str) -> bool {
    let mut chars = s.chars();
    s.len() <= 40
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn authority(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || ".-:".contains(c))
}

fn subject(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 200
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

impl PortalId {
    pub fn new(provider: &str, authority: &str, subject: &str) -> Result<Self, String> {
        format!("{provider}:{authority}/{subject}").parse()
    }
}

impl std::str::FromStr for PortalId {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let bad = || {
            format!(
                "{s:?} is not a portal identity: write provider:authority/subject, such as \
                 github:github.com/812345601"
            )
        };
        let (provider, rest) = s.split_once(':').ok_or_else(bad)?;
        let (auth, sub) = rest.split_once('/').ok_or_else(bad)?;
        if provider_name(provider) && authority(auth) && subject(sub) {
            Ok(PortalId {
                provider: provider.into(),
                authority: auth.into(),
                subject: sub.into(),
            })
        } else {
            Err(bad())
        }
    }
}

impl fmt::Display for PortalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}/{}", self.provider, self.authority, self.subject)
    }
}

/// What a publisher says about itself, carried as `publication.publisher` in its report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub id: PortalId,
    /// How the provider established it, such as `github-oidc` or `github-environment`.
    pub via: String,
    /// What else the provider knows: `repository`, `ref`, `workflow`, `event`, `run`, ...
    pub attributes: BTreeMap<String, String>,
}

/// The publisher block. Unknown members are ignored, and so are attributes that are not strings,
/// so an older parent reads a newer publisher's block (a tolerant reader). A claim writes strings
/// only.
#[derive(Serialize, Deserialize)]
struct ClaimJson<A> {
    id: String,
    via: String,
    #[serde(default = "BTreeMap::new")]
    attributes: BTreeMap<String, A>,
}

impl Claim {
    pub fn to_json(&self) -> Value {
        serde_json::to_value(ClaimJson {
            id: self.id.to_string(),
            via: self.via.clone(),
            attributes: self.attributes.clone(),
        })
        .unwrap_or_default()
    }

    pub fn from_json(v: &Value) -> Result<Self, String> {
        let raw: ClaimJson<Value> = serde_json::from_value(v.clone())
            .map_err(|e| format!("the publisher block is malformed: {e}"))?;
        Ok(Claim {
            id: raw.id.parse()?,
            via: raw.via,
            attributes: raw
                .attributes
                .into_iter()
                .filter_map(|(k, v)| match v {
                    Value::String(s) => Some((k, s)),
                    _ => None,
                })
                .collect(),
        })
    }
}

/// What a provider found when asked to verify evidence for a claim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evidence {
    /// The provider has no evidence to check for this publication.
    Absent,
    /// Evidence checked out; the text says what was verified.
    Verified(String),
}

/// The environment a claim is made in: a lookup for variables, so tests need not set the
/// process's own.
pub type Env<'a> = &'a (dyn Fn(&str) -> Option<String> + Sync);

/// The process environment.
pub fn process_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// A scheme of portal identity.
pub trait Provider: Send + Sync {
    /// The name used as [`PortalId::provider`].
    fn name(&self) -> &str;

    /// The identity of the portal `portal` published from this environment, or `None` when this
    /// provider's environment is absent (outside its CI, say). An error means the environment
    /// is there but contradicts itself or cannot be verified.
    fn claim(&self, portal: &str, env: Env<'_>) -> Result<Option<Claim>, String>;

    /// Verify evidence that `claim` published these bytes. Built-in providers carry none.
    fn verify(&self, _claim: &Claim, _publication: &[u8]) -> Result<Evidence, String> {
        Ok(Evidence::Absent)
    }
}

/// An identity the operator assigns: for a portal no forge builds, or one whose forge has no
/// adapter yet. The claim is only as good as the manifest that declares it.
#[derive(Debug, Clone)]
pub struct Declared {
    pub id: PortalId,
}

impl Provider for Declared {
    fn name(&self) -> &str {
        "declared"
    }

    fn claim(&self, _portal: &str, _env: Env<'_>) -> Result<Option<Claim>, String> {
        if self.id.provider != "declared" {
            return Err(format!(
                "a declared identity starts with declared:, not {}",
                self.id
            ));
        }
        Ok(Some(Claim {
            id: self.id.clone(),
            via: "declared".into(),
            attributes: BTreeMap::new(),
        }))
    }
}

/// What a parent expects of a source's publisher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub id: PortalId,
    /// How the claim may have been established, such as `github-oidc`; empty accepts any.
    pub via: Vec<String>,
    /// Attributes the claim must carry with exactly these values, such as `ref`.
    pub attributes: BTreeMap<String, String>,
    /// Refuse a publication whose provider has no evidence for it.
    pub evidence_required: bool,
}

/// A publication whose publisher matched its pin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub claim: Claim,
    /// What the provider verified, when it had evidence.
    pub verified: Option<String>,
}

/// Check a publication's `publication.publisher` block (`claimed`) against a pin, and ask the
/// pin's provider for evidence over the publication's bytes. `provider` is `None` when no provider
/// of the pin's scheme is known here, which refuses only when evidence is required.
pub fn check(
    pin: &Pin,
    claimed: Option<&Value>,
    publication: &[u8],
    provider: Option<&dyn Provider>,
) -> Result<Checked, String> {
    let claimed = claimed.filter(|v| !v.is_null()).ok_or_else(|| {
        format!(
            "the publication names no publisher; this source pins {}",
            pin.id
        )
    })?;
    let claim = Claim::from_json(claimed)?;
    if claim.id != pin.id {
        return Err(format!(
            "published by {}, not the pinned {}",
            claim.id, pin.id
        ));
    }
    if !pin.via.is_empty() && !pin.via.contains(&claim.via) {
        return Err(format!(
            "published via {}, and this source accepts only {}",
            claim.via,
            pin.via.join(" or ")
        ));
    }
    for (key, want) in &pin.attributes {
        match claim.attributes.get(key) {
            Some(got) if got == want => {}
            Some(got) => {
                return Err(format!("published with {key} {got}, not the pinned {want}"));
            }
            None => {
                return Err(format!(
                    "the publisher states no {key}; this source pins {want}"
                ));
            }
        }
    }
    let evidence = match provider {
        Some(p) => p
            .verify(&claim, publication)
            .map_err(|e| format!("{} refused the evidence: {e}", p.name()))?,
        None => Evidence::Absent,
    };
    let verified = match evidence {
        Evidence::Verified(what) => Some(what),
        Evidence::Absent if pin.evidence_required => {
            return Err(format!(
                "no evidence that {} published this, and this source requires it",
                pin.id
            ));
        }
        Evidence::Absent => None,
    };
    Ok(Checked { claim, verified })
}

#[cfg(test)]
mod tests;
