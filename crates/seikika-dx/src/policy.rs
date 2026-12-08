//! Who the proxy serves. A trusted issuer vouches for every repository on its forge, so a
//! verified token says who is asking; this file says who may publish which portal, and who may
//! read. Nothing is allowed that it does not name.
//!
//! ```yaml
//! audience: https://dx-proxy.acme.example   # tokens must be minted for this service alone
//! issuers:
//!   - {provider: github, issuer: https://token.actions.githubusercontent.com, authority: github.com}
//! publishers:
//!   - id: github:github.com/812345601
//!     portals: [payments]
//!     attributes: {ref: refs/heads/main, workflow: .github/workflows/seikika.yml, event: push}
//! readers:
//!   - id: github:github.com/812345700
//!     attributes: {ref: refs/heads/main}
//! keep: 90
//! limits: {requestsPerMinute: 600}   # per caller; the default
//! ```

use seikika_identity::{Claim, Forge, Issuer, PortalId};
use serde::Deserialize;
use std::collections::BTreeMap;

/// One identity the proxy serves, and the attributes its token must carry, exactly.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    /// The identity, such as `github:github.com/812345601`.
    pub id: String,
    /// Portal names it may publish; `*` for any. Publishers only.
    #[serde(default)]
    pub portals: Vec<String>,
    #[serde(default)]
    /// Attributes its token must carry, with exactly these values.
    pub attributes: BTreeMap<String, String>,
}

/// The proxy's configuration file.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// The audience tokens must be minted for: this service alone.
    pub audience: String,
    /// The issuers whose tokens are verified; any other is refused.
    pub issuers: Vec<Issuer>,
    #[serde(default)]
    /// Who may publish, and which portals.
    pub publishers: Vec<Grant>,
    #[serde(default)]
    /// Who may read and audit.
    pub readers: Vec<Grant>,
    /// Keep only the newest N generations of each publisher's portal; 0 keeps all.
    #[serde(default)]
    pub keep: u32,
    /// How much each caller may ask of the service.
    #[serde(default)]
    pub limits: Limits,
}

/// Per-caller limits, counted by verified identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Limits {
    /// Requests one identity may make in a minute; more are answered 429.
    pub requests_per_minute: u32,
}

impl Default for Limits {
    fn default() -> Self {
        // An organization's portal reads every team in one run; this leaves room for hundreds.
        Limits {
            requests_per_minute: 600,
        }
    }
}

impl Policy {
    /// Parse and check a policy file.
    pub fn parse(text: &str) -> Result<Self, String> {
        let p: Policy = serde_norway::from_str(text).map_err(|e| e.to_string())?;
        if p.limits.requests_per_minute == 0 {
            return Err("limits.requestsPerMinute must be at least 1".into());
        }
        if p.publishers.is_empty() && p.readers.is_empty() {
            return Err("the policy names no publishers and no readers".into());
        }
        for (what, grants) in [("publisher", &p.publishers), ("reader", &p.readers)] {
            for g in grants {
                vouched(what, g, &p.issuers)?;
                portals(what, g)?;
            }
        }
        Ok(p)
    }

    /// May this verified claim publish `portal`? The reason when not.
    pub fn may_publish(&self, claim: &Claim, portal: &str) -> Result<(), String> {
        let grants: Vec<&Grant> = self
            .publishers
            .iter()
            .filter(|g| matches(g, claim))
            .collect();
        if grants.is_empty() {
            return Err(format!("{} may not publish here", claim.id));
        }
        let mut why = Vec::new();
        for g in grants {
            if !g.portals.iter().any(|p| p == "*" || p == portal) {
                why.push(format!(
                    "{} may publish {}, not {portal}",
                    claim.id,
                    g.portals.join(", ")
                ));
                continue;
            }
            match attributes(g, claim) {
                Ok(()) => return Ok(()),
                Err(e) => why.push(e),
            }
        }
        Err(why.join("; "))
    }

    /// Does the policy name this identity at all, as a publisher or a reader? Only those are
    /// counted against a limit, so the count is bounded by the policy.
    pub fn names(&self, claim: &Claim) -> bool {
        self.publishers
            .iter()
            .chain(&self.readers)
            .any(|g| matches(g, claim))
    }

    /// May this verified claim read?
    pub fn may_read(&self, claim: &Claim) -> Result<(), String> {
        let grants: Vec<&Grant> = self.readers.iter().filter(|g| matches(g, claim)).collect();
        if grants.is_empty() {
            return Err(format!("{} may not read here", claim.id));
        }
        let mut why = Vec::new();
        for g in grants {
            match attributes(g, claim) {
                Ok(()) => return Ok(()),
                Err(e) => why.push(e),
            }
        }
        Err(why.join("; "))
    }
}

/// A grant's identity, which must be one that an issuer in the policy vouches for: otherwise
/// no token could ever match it.
fn vouched(what: &str, g: &Grant, issuers: &[Issuer]) -> Result<(), String> {
    let id =
        g.id.parse::<PortalId>()
            .map_err(|e| format!("{what} {:?}: {e}", g.id))?;
    let provider = |f: Forge| match f {
        Forge::Github => "github",
        Forge::Gitlab => "gitlab",
    };
    if issuers
        .iter()
        .any(|i| id.provider == provider(i.provider) && id.authority == i.authority)
    {
        return Ok(());
    }
    Err(format!(
        "{what} {}: no issuer in the policy vouches for {}:{} identities, so no token could \
         ever match it",
        g.id, id.provider, id.authority
    ))
}

/// A publisher names the portals it may publish; a reader names none.
fn portals(what: &str, g: &Grant) -> Result<(), String> {
    if what == "publisher" && g.portals.is_empty() {
        return Err(format!(
            "publisher {} names no portals: list them, or `*` for any",
            g.id
        ));
    }
    if what == "reader" && !g.portals.is_empty() {
        return Err(format!("reader {}: portals are for publishers", g.id));
    }
    match g
        .portals
        .iter()
        .find(|p| *p != "*" && !crate::report::portal_name(p))
    {
        Some(portal) => Err(format!("{what} {}: {portal:?} is not a portal name", g.id)),
        None => Ok(()),
    }
}

fn matches(g: &Grant, claim: &Claim) -> bool {
    g.id.parse::<PortalId>().is_ok_and(|id| id == claim.id)
}

/// The same rule as a parent's pin: every named attribute present with this exact value.
fn attributes(g: &Grant, claim: &Claim) -> Result<(), String> {
    for (key, want) in &g.attributes {
        match claim.attributes.get(key) {
            Some(got) if got == want => {}
            Some(got) => return Err(format!("the token's {key} is {got}, not {want}")),
            None => return Err(format!("the token states no {key}; {want} is required")),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const POLICY: &str = "
audience: https://dx-proxy.acme.example
issuers:
  - {provider: github, issuer: https://token.actions.githubusercontent.com, authority: github.com}
publishers:
  - id: github:github.com/1
    portals: [payments]
    attributes: {ref: refs/heads/main, event: push}
  - id: github:github.com/2
    portals: ['*']
readers:
  - id: github:github.com/9
    attributes: {ref: refs/heads/main}
";

    fn claim(id: &str, attrs: &[(&str, &str)]) -> Claim {
        Claim {
            id: id.parse().unwrap(),
            via: "github-oidc".into(),
            attributes: attrs
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        }
    }

    #[test]
    fn publishers_are_held_to_their_portals_and_attributes() {
        let p = Policy::parse(POLICY).unwrap();
        let main = [("ref", "refs/heads/main"), ("event", "push")];
        assert_eq!(
            p.may_publish(&claim("github:github.com/1", &main), "payments"),
            Ok(())
        );
        let e = p
            .may_publish(&claim("github:github.com/1", &main), "platform")
            .unwrap_err();
        assert!(e.contains("not platform"), "{e}");
        let pr = [("ref", "refs/pull/7/merge"), ("event", "pull_request")];
        let e = p
            .may_publish(&claim("github:github.com/1", &pr), "payments")
            .unwrap_err();
        assert!(e.contains("event is pull_request, not push"), "{e}");
        // A fork's merge request run names its source and no ref: refused by a ref pin.
        let e = p
            .may_publish(
                &claim("github:github.com/1", &[("event", "push")]),
                "payments",
            )
            .unwrap_err();
        assert!(e.contains("states no ref"), "{e}");
        assert_eq!(
            p.may_publish(&claim("github:github.com/2", &[]), "anything"),
            Ok(())
        );
        let e = p
            .may_publish(&claim("github:github.com/3", &main), "payments")
            .unwrap_err();
        assert!(e.contains("may not publish"), "{e}");
        // Publishing is not reading.
        assert!(p.may_read(&claim("github:github.com/1", &main)).is_err());
        assert_eq!(
            p.may_read(&claim("github:github.com/9", &[("ref", "refs/heads/main")])),
            Ok(())
        );
    }

    #[test]
    fn only_identities_the_policy_names_are_named() {
        let p = Policy::parse(POLICY).unwrap();
        assert!(p.names(&claim("github:github.com/1", &[])));
        assert!(p.names(&claim("github:github.com/9", &[])));
        assert!(!p.names(&claim("github:github.com/3", &[])));
    }

    #[test]
    fn limits_default_to_room_for_an_organization() {
        let p = Policy::parse(POLICY).unwrap();
        assert_eq!(p.limits.requests_per_minute, 600);
        let p = Policy::parse(&format!("{POLICY}limits: {{requestsPerMinute: 5}}\n")).unwrap();
        assert_eq!(p.limits.requests_per_minute, 5);
    }

    #[test]
    fn a_policy_must_name_what_it_allows() {
        let head = "audience: a\nissuers: [{provider: github, issuer: 'https://i.example', \
                    authority: github.com}]\n";
        for (bad, why) in [
            ("", "no publishers and no readers"),
            (
                "publishers: [{id: 'github:github.com/1'}]\n",
                "names no portals",
            ),
            (
                "publishers: [{id: nope, portals: [x]}]\n",
                "publisher \"nope\"",
            ),
            (
                "readers: [{id: 'github:github.com/1', portals: [x]}]\n",
                "portals are for publishers",
            ),
            (
                "readers: [{id: 'github:github.com/1'}]\nextra: 1\n",
                "unknown field",
            ),
            (
                "readers: [{id: 'github:github.com/1'}]\nlimits: {requestsPerMinute: 0}\n",
                "at least 1",
            ),
            (
                "readers: [{id: 'gitlab:gitlab.example/1'}]\n",
                "no issuer in the policy vouches for gitlab:gitlab.example",
            ),
            (
                "publishers: [{id: 'github:github.example/1', portals: [x]}]\n",
                "no issuer in the policy vouches for github:github.example",
            ),
        ] {
            let e = Policy::parse(&format!("{head}{bad}")).unwrap_err();
            assert!(e.contains(why), "{bad}: {e}");
        }
        assert!(
            Policy::parse(&format!("{head}readers: [{{id: 'github:github.com/1'}}]\n")).is_ok()
        );
    }
}
