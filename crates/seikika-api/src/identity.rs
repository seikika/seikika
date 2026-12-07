//! Portal identity from a manifest (docs/design/portal-identity.md): the provider that claims
//! this portal's identity for its reports, and the pin and verifier a parent checks a source with.

use seikika_identity::{
    CommandProvider, Declared, Github, Gitlab, Pin, PortalId, Provider, process_env,
};
use seikika_model::Manifest;
use seikika_model::manifest::{IdentityProvider, PublisherPin};
use serde_json::Value;
use std::path::Path;

/// A command provider. `seikika validate` refuses the server's own credentials in its `env`, and
/// they are not passed even when a manifest that was not validated names them.
fn command(name: &str, cfg: &IdentityProvider, root: &Path) -> CommandProvider {
    CommandProvider {
        name: name.to_owned(),
        command: cfg.command.clone(),
        env: cfg
            .env
            .iter()
            .filter(|var| !seikika_model::sources::servers_own(var))
            .cloned()
            .collect(),
        dir: root.to_owned(),
    }
}

fn commands(m: &Manifest) -> impl Iterator<Item = (&String, &IdentityProvider)> {
    m.federation.iter().flat_map(|f| &f.identity_providers)
}

/// The provider `portal.identity` names, or `None` when the manifest declares none.
pub fn provider(m: &Manifest, root: &Path) -> Result<Option<Box<dyn Provider>>, String> {
    let Some(cfg) = &m.portal.identity else {
        return Ok(None);
    };
    let p: Box<dyn Provider> = match cfg.provider.as_str() {
        "github" => Box::new(Github {
            audience: cfg.audience.clone(),
            issuer: cfg.issuer.clone(),
        }),
        "gitlab" => Box::new(Gitlab {
            audience: cfg.audience.clone(),
            token: cfg.token.clone(),
            issuer: cfg.issuer.clone(),
        }),
        "declared" => Box::new(Declared {
            id: cfg
                .id
                .as_deref()
                .ok_or("a declared identity needs id")?
                .parse()?,
        }),
        name => match commands(m).find(|(n, _)| *n == name) {
            Some((n, c)) => Box::new(command(n, c, root)),
            None => return Err(format!("unknown identity provider {name}")),
        },
    };
    Ok(Some(p))
}

/// The `publication.publisher` block for a report built here: `Ok(None)` when the manifest
/// declares no identity or its provider's environment is absent (a local run, say).
pub fn claim(m: &Manifest, root: &Path) -> Result<Option<Value>, String> {
    let Some(p) = provider(m, root)? else {
        return Ok(None);
    };
    Ok(p.claim(&m.portal.name, &process_env)?.map(|c| c.to_json()))
}

/// A source's pin, and the provider here that can verify evidence for it: the command provider
/// the pin names as its `verifier`, or else one of the pin's scheme in this manifest, if any.
pub fn pin(
    cfg: &PublisherPin,
    m: &Manifest,
    root: &Path,
) -> Result<(Pin, Option<CommandProvider>), String> {
    let id: PortalId = cfg.id.parse()?;
    let name = cfg.verifier_name();
    let verifier = commands(m)
        .find(|(n, _)| *n == name)
        .map(|(n, c)| command(n, c, root));
    if verifier.is_none()
        && let Some(v) = &cfg.verifier
    {
        return Err(format!(
            "this source's verifier {v} is not a provider in federation.identityProviders"
        ));
    }
    Ok((
        Pin {
            id,
            via: cfg.via.clone(),
            attributes: cfg.attributes.clone(),
            evidence_required: cfg.evidence.as_deref() == Some("required"),
        },
        verifier,
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_command_provider_is_never_handed_the_servers_own_credentials() {
        let cfg = super::IdentityProvider {
            command: vec!["acme-id".into()],
            env: [
                "ACME_KEY",
                "DATABASE_URL",
                "SEIKIKA_APPROVAL_KEY",
                "PGPASSWORD",
            ]
            .map(String::from)
            .into(),
        };
        let p = super::command("acme", &cfg, std::path::Path::new("."));
        assert_eq!(p.env, ["ACME_KEY"]);
    }
}
