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
use std::sync::{Arc, Mutex};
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

/// How the verifier caches each issuer's keys, and how it behaves while an issuer is down.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// How long keys are used before they are fetched again.
    pub keys_for: Duration,
    /// A token naming a key the cached set lacks refetches the set at most this often, so
    /// tokens with made-up key ids cannot make the service hammer the issuer.
    pub refetch_after: Duration,
    /// After a failed fetch, wait this long before trying again; doubled on each further
    /// failure, up to `retry_at_most`.
    pub retry_after: Duration,
    /// The longest wait between attempts while an issuer stays down.
    pub retry_at_most: Duration,
    /// While the issuer cannot be reached, keep using the keys last fetched for this long after
    /// they were fetched. Past it, tokens from that issuer are refused as unavailable.
    pub stale_for: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            keys_for: Duration::from_secs(15 * 60),
            refetch_after: Duration::from_secs(60),
            retry_after: Duration::from_secs(10),
            retry_at_most: Duration::from_secs(5 * 60),
            stale_for: Duration::from_secs(6 * 60 * 60),
        }
    }
}

/// Why a presented token was not accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The token is not valid here: the caller's fault, as HTTP 401.
    Invalid(String),
    /// The issuer's keys could not be had, so the token could not be checked: not the caller's
    /// fault, and worth retrying after this long, as HTTP 503.
    Unavailable(String, Duration),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Invalid(m) | Refused::Unavailable(m, _) => f.write_str(m),
        }
    }
}

impl From<String> for Refused {
    fn from(m: String) -> Self {
        Refused::Invalid(m)
    }
}

impl From<&str> for Refused {
    fn from(m: &str) -> Self {
        Refused::Invalid(m.to_owned())
    }
}

/// What is known of one issuer's keys.
#[derive(Default)]
struct Known {
    /// The keys last fetched, and when.
    keys: Option<(Instant, Vec<Jwk>)>,
    /// The last failure: when, why, and how long to wait before the next attempt.
    failed: Option<(Instant, String, Duration)>,
}

/// Verifies presented tokens against trusted issuers, with each issuer's keys cached.
pub struct Verifier {
    audience: String,
    issuers: Vec<Issuer>,
    timing: Timing,
    known: Mutex<HashMap<String, Known>>,
    /// One lock per issuer, held while a thread fetches its keys; others use what is known
    /// rather than wait, and a slow issuer does not hold up another.
    fetching: Mutex<HashMap<String, Arc<Mutex<()>>>>,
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
            timing: Timing::default(),
            known: Mutex::new(HashMap::new()),
            fetching: Mutex::new(HashMap::new()),
        })
    }

    /// The same verifier with other cache and outage timings.
    #[must_use]
    pub fn with_timing(mut self, timing: Timing) -> Self {
        self.timing = timing;
        self
    }

    /// The audience tokens must carry.
    pub fn audience(&self) -> &str {
        &self.audience
    }

    /// The keys to verify `issuer`'s tokens with: cached while fresh, fetched by one thread at a
    /// time, and the last ones fetched while the issuer is down, for `stale_for`. With
    /// `kid_missing` the cached set is known to lack the token's key, so it is refetched (at most
    /// once per `refetch_after`) and never used stale.
    fn keys(&self, issuer: &str, kid_missing: bool) -> Result<Vec<Jwk>, Refused> {
        let t = self.timing;
        let fresh = |age: Duration| age < t.keys_for && (!kid_missing || age < t.refetch_after);
        let cached = self.cached(issuer)?;
        if let Some((at, keys)) = &cached
            && fresh(at.elapsed())
        {
            return Ok(keys.clone());
        }
        let stale = !kid_missing;
        if let Some(wait) = self.backing_off(issuer)? {
            let state = format!(
                "could not be fetched; retrying in {} s",
                wait.as_secs().max(1)
            );
            return self.fallback(issuer, &state, stale);
        }
        let asked = Instant::now();
        // One fetch at a time. While another thread fetches, use the keys known, if any; with
        // none known yet, wait for that fetch rather than refuse.
        let lock = Arc::clone(
            self.fetching
                .lock()
                .map_err(|_| "the key fetch locks are poisoned")?
                .entry(issuer.to_owned())
                .or_default(),
        );
        let _fetching = match lock.try_lock() {
            Ok(guard) => guard,
            Err(_) if cached.is_some() => return self.fallback(issuer, "are being fetched", stale),
            Err(_) => lock.lock().map_err(|_| "the key fetch lock is poisoned")?,
        };
        // Keys fetched while this thread waited are as good as its own fetch.
        if let Some((at, keys)) = self.cached(issuer)?
            && at > asked
        {
            return Ok(keys);
        }
        if self.backing_off(issuer)?.is_some() {
            return self.fallback(issuer, "could not be fetched", stale);
        }
        let fetched = jwt::jwks(issuer);
        let mut known = self.known.lock().map_err(|_| "the key cache is poisoned")?;
        let k = known.entry(issuer.to_owned()).or_default();
        match fetched {
            Ok(keys) => {
                k.keys = Some((Instant::now(), keys.clone()));
                k.failed = None;
                Ok(keys)
            }
            Err(e) => {
                let wait = k
                    .failed
                    .as_ref()
                    .map_or(t.retry_after, |(_, _, w)| (*w * 2).min(t.retry_at_most));
                k.failed = Some((Instant::now(), e, wait));
                drop(known);
                self.fallback(issuer, "could not be fetched", stale)
            }
        }
    }

    /// The keys last fetched for `issuer`, and when.
    fn cached(&self, issuer: &str) -> Result<Option<(Instant, Vec<Jwk>)>, Refused> {
        let known = self.known.lock().map_err(|_| "the key cache is poisoned")?;
        Ok(known.get(issuer).and_then(|k| k.keys.clone()))
    }

    /// How much longer to wait before fetching again after a failure, if at all.
    fn backing_off(&self, issuer: &str) -> Result<Option<Duration>, Refused> {
        let known = self.known.lock().map_err(|_| "the key cache is poisoned")?;
        Ok(known
            .get(issuer)
            .and_then(|k| k.failed.as_ref())
            .and_then(|(at, _, wait)| wait.checked_sub(at.elapsed())))
    }

    /// The last keys fetched, if `stale` allows them and they are within `stale_for`; otherwise
    /// unavailable, saying why and when to try again.
    fn fallback(&self, issuer: &str, state: &str, stale: bool) -> Result<Vec<Jwk>, Refused> {
        let known = self.known.lock().map_err(|_| "the key cache is poisoned")?;
        let k = known.get(issuer);
        if stale
            && let Some((at, keys)) = k.and_then(|k| k.keys.as_ref())
            && at.elapsed() < self.timing.stale_for
        {
            return Ok(keys.clone());
        }
        let (why, retry) = k.and_then(|k| k.failed.as_ref()).map_or(
            (String::new(), Duration::from_secs(1)),
            |(at, e, wait)| {
                (
                    format!(": {e}"),
                    wait.saturating_sub(at.elapsed())
                        .max(Duration::from_secs(1)),
                )
            },
        );
        Err(Refused::Unavailable(
            format!("the keys of {issuer} {state}{why}"),
            retry,
        ))
    }

    /// The claim a presented token makes, once it verifies: signed by a trusted issuer's key,
    /// for this audience, and in date. Blocks while it fetches keys; call it off an async
    /// runtime's workers.
    pub fn verify(&self, token: &str) -> Result<Claim, Refused> {
        if token.len() > MAX_TOKEN {
            return Err(format!("the token is over {MAX_TOKEN} bytes").into());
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
                Ok(github_claim(&issuer.authority, &id, "github-oidc", attrs)?)
            }
            Forge::Gitlab => {
                let (id, source, attrs) = gitlab_token(&claims, &|_| None)?;
                Ok(gitlab_claim(
                    &issuer.authority,
                    &id,
                    &source,
                    "gitlab-oidc",
                    attrs,
                )?)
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
