//! Jurisdiction and source pins for a hearing about a governing requirement.
use super::{Binding, Error, required};
use serde::{Deserialize, Serialize};

/// Which issuer can revise the governing requirement. Principals receive authority from the charter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StewardRole {
    Maintainer,
    Operator,
    PackageAuthor,
}

/// The binding's standard/revision identify the governing requirement. Its scope and
/// this second pin identify the assessed definition or adoption decision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MetaStandard {
    pub steward_role: StewardRole,
    pub subject_revision: String,
}

fn immutable(pin: &str) -> bool {
    let hex = pin.strip_prefix("sha256:").unwrap_or(pin);
    let length_ok = hex.len() == 64 || (pin == hex && hex.len() == 40);
    length_ok
        && hex
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

impl Binding {
    /// Immutable version of the affected definition or adoption decision, for meta hearings.
    pub fn subject_revision(&self) -> Option<&str> {
        self.meta_standard
            .as_ref()
            .map(|target| target.subject_revision.as_str())
    }

    /// The same validation is used for trusted charters and imported observation shapes.
    pub fn validate_target(&self) -> Result<(), Error> {
        if let Some(meta) = &self.meta_standard {
            if !immutable(&self.revision) || !immutable(&meta.subject_revision) {
                return Err(Error::Invalid("meta-standard hearings require immutable governing and subject revisions (full Git hash or SHA-256)".into()));
            }
            if !self.scorecard.is_empty() || !self.rule.is_empty() || self.rule_digest.is_some() {
                return Err(Error::Invalid(
                    "bind an executable hold through a separate local rule assignment".into(),
                ));
            }
        } else {
            required("scorecard", &self.scorecard)?;
            required("rule", &self.rule)?;
        }
        Ok(())
    }
}
