//! Tokens presented to a service, as workload identity federation does: a CI job asks its forge
//! for an OIDC ID token whose audience is the service, and sends it with each request instead of
//! a shared secret. The service trusts a list of issuers, each read by one forge's adapter, and
//! gets back the same [`Claim`] a report would carry. It keeps the token only for the request.
//!
//! An issuer such as `https://token.actions.githubusercontent.com` signs tokens for every
//! repository on its forge, so a verified claim says who is asking, not that they may: the
//! service still decides which publishers it serves.

use crate::forge::{AUDIENCE, encode, github_claim, github_token, gitlab_claim, gitlab_token};
use crate::{Claim, Env, jwt};
use jsonwebtoken::jwk::Jwk;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The forge whose adapter reads an issuer's tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Forge {
    Github,
    Gitlab,
}

/// An issuer a service trusts.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Issuer {
    pub provider: Forge,
    /// The `iss` its tokens carry, exactly: `https://token.actions.githubusercontent.com`, or a
    /// GitLab instance's URL.
    pub issuer: String,
    /// The authority of the identities it vouches for: the forge's host, such as `github.com`.
    pub authority: String,
}

/// A token is longer than this only by mistake or malice.
const MAX_TOKEN: usize = 16 * 1024;
/// How long an issuer's keys are used before they are fetched again.
const KEYS_FOR: Duration = Duration::from_secs(15 * 60);
/// A token naming a key the cached set lacks refetches the set at most this often, so tokens
/// with made-up key ids cannot make the service hammer the issuer.
const REFETCH_AFTER: Duration = Duration::from_secs(60);

struct Keys {
    fetched: Instant,
    keys: Vec<Jwk>,
}

/// Verifies presented tokens against trusted issuers, with each issuer's keys cached.
pub struct Verifier {
    audience: String,
    issuers: Vec<Issuer>,
    keys: Mutex<HashMap<String, Keys>>,
}

#[derive(Deserialize)]
struct Unverified {
    iss: Option<String>,
}

impl Verifier {
    /// A verifier for tokens whose audience is `audience`, which should name this service alone
    /// (its URL, say), so a token minted for another service is refused here.
    pub fn new(audience: &str, issuers: Vec<Issuer>) -> Result<Self, String> {
        if audience.is_empty() {
            return Err("name the audience tokens must carry".into());
        }
        if audience == AUDIENCE {
            return Err(format!(
                "the audience {AUDIENCE} is what `seikika report` asks for; give this service \
                 its own, such as its URL, so a token minted for a report cannot be sent here"
            ));
        }
        if issuers.is_empty() {
            return Err("trust at least one issuer".into());
        }
        for i in &issuers {
            if jwt::host(&i.issuer).is_none() {
                return Err(format!("issuer {} is not a URL", i.issuer));
            }
            let lower = i.authority.to_ascii_lowercase();
            if i.authority.is_empty() || lower != i.authority || i.authority.contains('/') {
                return Err(format!(
                    "authority {:?} must be a lowercase host, such as github.com",
                    i.authority
                ));
            }
        }
        Ok(Verifier {
            audience: audience.to_owned(),
            issuers,
            keys: Mutex::new(HashMap::new()),
        })
    }

    /// The audience tokens must carry.
    pub fn audience(&self) -> &str {
        &self.audience
    }

    fn keys(&self, issuer: &str, kid_missing: bool) -> Result<Vec<Jwk>, String> {
        {
            let cache = self.keys.lock().map_err(|_| "the key cache is poisoned")?;
            if let Some(k) = cache.get(issuer) {
                let age = k.fetched.elapsed();
                if age < KEYS_FOR && (!kid_missing || age < REFETCH_AFTER) {
                    return Ok(k.keys.clone());
                }
            }
        }
        let keys = jwt::jwks(issuer)?;
        let mut cache = self.keys.lock().map_err(|_| "the key cache is poisoned")?;
        cache.insert(
            issuer.to_owned(),
            Keys {
                fetched: Instant::now(),
                keys: keys.clone(),
            },
        );
        Ok(keys)
    }

    /// The claim a presented token makes, once it verifies: signed by a trusted issuer's key,
    /// for this audience, and in date. Blocks while it fetches keys; call it off an async
    /// runtime's workers.
    pub fn verify(&self, token: &str) -> Result<Claim, String> {
        if token.len() > MAX_TOKEN {
            return Err(format!("the token is over {MAX_TOKEN} bytes"));
        }
        // Read `iss` unverified only to choose which trusted issuer's keys to verify with;
        // `jwt::verify` then requires that same `iss`.
        let said = jsonwebtoken::dangerous::insecure_decode_claims::<Unverified>(token)
            .map_err(|e| format!("the token is not a JWT: {e}"))?
            .iss
            .ok_or("the token names no issuer")?;
        let issuer = self
            .issuers
            .iter()
            .find(|i| i.issuer == said)
            .ok_or_else(|| format!("the issuer {said} is not trusted here"))?;
        let mut keys = self.keys(&issuer.issuer, false)?;
        let claims = match jwt::verify(token, &issuer.issuer, &self.audience, &keys) {
            // The issuer may have rotated its keys since they were cached.
            Err(e) if e.contains("no key in the issuer's JWKS") => {
                keys = self.keys(&issuer.issuer, true)?;
                jwt::verify(token, &issuer.issuer, &self.audience, &keys)?
            }
            other => other?,
        };
        match issuer.provider {
            Forge::Github => {
                let (id, attrs) = github_token(&claims)?;
                github_claim(&issuer.authority, &id, "github-oidc", attrs)
            }
            Forge::Gitlab => {
                let (id, source, attrs) = gitlab_token(&claims, &|_| None)?;
                gitlab_claim(&issuer.authority, &id, &source, "gitlab-oidc", attrs)
            }
        }
    }
}

/// An OIDC ID token for `audience` from the CI job this runs in, to present to a service:
/// GitHub Actions' token endpoint (the job needs `id-token: write`), or on GitLab CI the ID token
/// the job declares in the variable `gitlab_variable`. `None` outside both, or when the job has
/// no way to get one.
pub fn request_token(
    audience: &str,
    gitlab_variable: &str,
    env: Env<'_>,
) -> Result<Option<String>, String> {
    if env("GITHUB_ACTIONS").as_deref() == Some("true") {
        let (Some(url), Some(bearer)) = (
            env("ACTIONS_ID_TOKEN_REQUEST_URL"),
            env("ACTIONS_ID_TOKEN_REQUEST_TOKEN"),
        ) else {
            return Ok(None);
        };
        let sep = if url.contains('?') { '&' } else { '?' };
        let answer = jwt::get_json(
            &format!("{url}{sep}audience={}", encode(audience)),
            Some(&bearer),
        )?;
        return answer["value"]
            .as_str()
            .map(|t| Some(t.to_owned()))
            .ok_or_else(|| "GitHub's token endpoint answered without a value".into());
    }
    if env("GITLAB_CI").as_deref() == Some("true") {
        return Ok(env(gitlab_variable));
    }
    Ok(None)
}
