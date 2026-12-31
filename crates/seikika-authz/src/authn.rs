//! Authentication (docs/v1-spec.md §9; authorization.md §4.9). In order:
//!
//! 1. **Identity-aware proxy JWT** (`iap-google`: `x-goog-iap-jwt-assertion`;
//!    `cloudflare-access`: `cf-access-jwt-assertion`), signature, issuer and audience checked.
//! 2. **Bearer token**: a personal access token (`tbx_…`), or (mode `oidc`) a JWT from the
//!    configured issuer.
//! 3. **Session cookie** (mode `oidc` with [browser sign-in](crate::signin)): the session a person
//!    opened by signing in at the provider. A request that also carries a bearer token is the
//!    token's.
//! 4. **Dev mode** only: the `x-seikika-user` header is trusted.
//!
//! A **surface credential** (`tbs_…`) is none of these: core mints one for each request it hands
//! to a surface and forgets it when the response ends ([`Authenticator::delegate`],
//! D01M96X8TGAM7WXTFXRARRX1PCQ). It reads `/v1` as the caller who made that request.
//!
//! **Token mode** accepts only personal access tokens: what a server that binds a non-loopback
//! address runs when no mode is configured.
//!
//! The result is a subject (an email or a login); mapping it to a `user:` entity happens in the
//! API layer, where the catalog is.

use crate::signin::SignIn;
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{DecodingKey, Validation, decode, decode_header};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Selects which credentials the server accepts and validates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    Dev,
    Token,
    IapGoogle,
    CloudflareAccess,
    Oidc,
    /// Browser sign-in with GitHub.com accounts; tools use personal access tokens.
    GitHub,
}

impl Mode {
    /// Parse a configured mode name; reject unknown names.
    pub fn parse(s: &str) -> Result<Mode, String> {
        match s {
            "dev" => Ok(Mode::Dev),
            "token" => Ok(Mode::Token),
            "iap-google" => Ok(Mode::IapGoogle),
            "cloudflare-access" => Ok(Mode::CloudflareAccess),
            "oidc" => Ok(Mode::Oidc),
            "github" => Ok(Mode::GitHub),
            other => Err(format!(
                "unknown auth mode {other} (dev, token, iap-google, cloudflare-access, oidc, github)"
            )),
        }
    }
}

/// Authentication mode, JWT validation settings, and static personal-access-token hashes.
#[derive(Debug, Clone)]
pub struct AuthConfig {
    pub mode: Mode,
    /// Where the signing keys are: `https://…`, `http://…` or `file://…` (JWKS JSON).
    pub jwks: Option<String>,
    pub issuer: Option<String>,
    pub audience: Option<String>,
    /// The claim that names the user (default `email`).
    pub subject_claim: String,
    /// The start of the external id that the claim's value ends, such as `idp` for `idp:0a21f0f2`.
    /// Then the person is the catalog `User` that lists it in `externalIds`, whatever their login
    /// or email is now.
    pub subject_external_id: Option<String>,
    /// Personal access tokens known without a database (`SEIKIKA_PATS=alice=tbx_…`), as
    /// sha256(token) hex → subject.
    pub static_pats: HashMap<String, String>,
    /// What a static token may do and until when, by hash (`alice=tbx_…;scope=report:read;
    /// expires=2027-01-01T00:00:00Z`); a token not listed is unlimited.
    pub pat_limits: HashMap<String, Limits>,
    /// Entries of `SEIKIKA_PATS` that could not be read; `validate` refuses to start with any.
    pub pat_errors: Vec<String>,
}

/// What a token may do: one scope (or everything the subject may do) until an instant (or for
/// ever). Limits narrow a token; the subject's authorization still decides what it sees.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Limits {
    /// The one kind of request the token may make; `None` is everything its subject may do.
    pub scope: Option<Scope>,
    /// Unix seconds after which the token is refused.
    pub expires_at: Option<u64>,
}

/// A token scope: the requests a narrowed token may make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Read the portal's report (`GET /v1/views/report` and one child of it), and nothing else:
    /// what a parent portal's reader token needs.
    ReportRead,
    /// Read anything under `/v1` the subject may read, and ask for an entity's refresh; no other
    /// write. On a surface any method is allowed, because the surface acts with a
    /// credential of this same scope. That credential itself reaches no surface.
    Read,
    /// Read the audit log (`GET /v1/audit`), and nothing else: what a job that copies it to
    /// another system needs. `read` leaves it out, so no surface can read it.
    AuditRead,
}

impl Scope {
    /// The scopes as an operator writes them.
    pub const NAMES: &str = "report:read, audit:read or read";

    /// The scope with this written name.
    pub fn parse(s: &str) -> Option<Scope> {
        let all = [Scope::ReportRead, Scope::Read, Scope::AuditRead];
        all.into_iter().find(|scope| scope.name() == s)
    }

    /// The scope's written name.
    pub fn name(self) -> &'static str {
        match self {
            Scope::ReportRead => "report:read",
            Scope::Read => "read",
            Scope::AuditRead => "audit:read",
        }
    }

    /// Whether a request (its method and matched route) is within the scope.
    pub fn allows(self, method: &str, route: &str) -> bool {
        match self {
            Scope::ReportRead => {
                matches!(method, "GET" | "HEAD")
                    && matches!(
                        route,
                        "/v1/views/report" | "/v1/views/report/children/{key}"
                    )
            }
            Scope::AuditRead => matches!(method, "GET" | "HEAD") && route == "/v1/audit",
            Scope::Read if route.starts_with("/x/") => true,
            // Each tool call is checked again, as the `/v1` request that it makes, so a tool that
            // writes is refused.
            Scope::Read if (method, route) == ("POST", "/mcp") => true,
            Scope::Read => match method {
                "GET" | "HEAD" => {
                    route.starts_with("/v1/")
                        && !matches!(
                            route,
                            "/v1/connectors/{name}/commands"
                                | "/v1/connectors/{name}/records"
                                | "/v1/audit"
                        )
                }
                "POST" => matches!(route, "/v1/entities/{id}/refresh" | "/v1/graphql"),
                _ => false,
            },
        }
    }
}

/// Unix seconds of a UTC instant written `YYYY-MM-DDTHH:MM:SSZ` (RFC 3339, no offset or
/// fraction), or `None`.
pub fn unix_seconds(at: &str) -> Option<u64> {
    let separators = [
        (4, b'-'),
        (7, b'-'),
        (10, b'T'),
        (13, b':'),
        (16, b':'),
        (19, b'Z'),
    ];
    let b = at.as_bytes();
    if b.len() != 20 || separators.iter().any(|&(i, c)| b[i] != c) {
        return None;
    }
    let n = |r: std::ops::Range<usize>| at.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (hh, mm, ss) = (n(11..13)?, n(14..16)?, n(17..19)?);
    if !valid_date(y, m, d) || hh > 23 || mm > 59 || ss > 59 {
        return None;
    }
    u64::try_from(days_from_civil(y, m, d) * 86_400 + hh * 3600 + mm * 60 + ss).ok()
}

/// Whether day `d` of month `m` exists in year `y` (Gregorian).
fn valid_date(y: i64, m: i64, d: i64) -> bool {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days_in = match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return false,
    };
    (1..=days_in).contains(&d)
}

/// Days from 1970-01-01 to a valid civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The static tokens in a `SEIKIKA_PATS` value: subjects and limits by token hash, and the
/// entries that could not be read (named by position, never by their text, which holds a token).
#[allow(clippy::type_complexity)]
pub fn parse_static_pats(
    value: &str,
) -> (
    HashMap<String, String>,
    HashMap<String, Limits>,
    Vec<String>,
) {
    let (mut static_pats, mut pat_limits, mut pat_errors) =
        (HashMap::new(), HashMap::new(), Vec::new());
    for (i, entry) in value
        .split(',')
        .filter(|e| !e.trim().is_empty())
        .enumerate()
    {
        match static_pat(entry) {
            Ok((hash, user, limits)) => {
                if limits != Limits::default() {
                    pat_limits.insert(hash.clone(), limits);
                }
                static_pats.insert(hash, user);
            }
            Err(e) => pat_errors.push(format!("SEIKIKA_PATS entry {}: {e}", i + 1)),
        }
    }
    (static_pats, pat_limits, pat_errors)
}

/// One `SEIKIKA_PATS` entry: `subject=token`, then `;scope=…` and `;expires=<RFC 3339>`.
fn static_pat(entry: &str) -> Result<(String, String, Limits), String> {
    let mut parts = entry.split(';');
    let (user, token) = parts
        .next()
        .and_then(|p| p.split_once('='))
        .ok_or("write subject=token")?;
    if !token.trim().starts_with(PAT_PREFIX) {
        return Err(format!(
            "a token starts with {PAT_PREFIX}, and any other is refused as a bearer token"
        ));
    }
    let mut limits = Limits::default();
    for attribute in parts {
        match attribute.trim().split_once('=') {
            Some(("scope", s)) => {
                limits.scope = Some(
                    Scope::parse(s.trim())
                        .ok_or(format!("unknown scope {s:?} ({})", Scope::NAMES))?,
                )
            }
            Some(("expires", at)) => {
                limits.expires_at = Some(
                    unix_seconds(at.trim())
                        .ok_or("expires must be a UTC instant like 2027-01-01T00:00:00Z")?,
                )
            }
            _ => return Err(format!("unknown attribute {attribute:?} (scope, expires)")),
        }
    }
    Ok((pat_hash(token.trim()), user.trim().to_owned(), limits))
}

impl AuthConfig {
    /// Check the trust configuration before accepting shared JWT credentials.
    pub fn validate(&self) -> Result<(), String> {
        self.validate_beside(false)
    }

    /// [`Self::validate`], for a server that may also have browser sign-in. That finds its keys
    /// through the issuer and has an audience of its own, so without `SEIKIKA_AUDIENCE` and
    /// `SEIKIKA_JWKS_URL` the server accepts no bearer JWT instead of refusing to start.
    pub fn validate_beside(&self, browser_sign_in: bool) -> Result<(), String> {
        if let Some(e) = self.pat_errors.first() {
            return Err(e.clone());
        }
        if self.subject_external_id.is_some() && self.subject_claim == "email" {
            return Err(
                "SEIKIKA_SUBJECT_EXTERNAL_ID needs SEIKIKA_SUBJECT_CLAIM to name the claim with \
                 the person's permanent id, such as `oid` for Entra ID or `sub` for Okta"
                    .into(),
            );
        }
        if browser_sign_in && self.audience.is_none() && self.jwks.is_none() {
            return Ok(());
        }
        if matches!(
            self.mode,
            Mode::Oidc | Mode::IapGoogle | Mode::CloudflareAccess
        ) {
            for (setting, value) in [
                ("SEIKIKA_ISSUER", self.issuer.as_deref()),
                ("SEIKIKA_AUDIENCE", self.audience.as_deref()),
                ("SEIKIKA_JWKS_URL", self.jwks.as_deref()),
            ] {
                if value.is_none_or(|s| s.trim().is_empty()) {
                    return Err(format!("{setting} is required for {:?}", self.mode));
                }
            }
            let url = self.jwks.as_deref().unwrap_or_default();
            if !url
                .strip_prefix("file://")
                .is_some_and(|p| std::path::Path::new(p).is_absolute())
                && !reqwest::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.has_host())
            {
                return Err("SEIKIKA_JWKS_URL requires HTTPS or an absolute local file".into());
            }
        }
        Ok(())
    }

    /// Defaults per mode, overridable with SEIKIKA_JWKS_URL, SEIKIKA_ISSUER, SEIKIKA_AUDIENCE,
    /// SEIKIKA_SUBJECT_CLAIM, SEIKIKA_SUBJECT_EXTERNAL_ID and SEIKIKA_PATS.
    pub fn from_env(mode: Mode) -> AuthConfig {
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let (jwks, issuer) = match mode {
            Mode::IapGoogle => (
                Some("https://www.gstatic.com/iap/verify/public_key-jwk".to_owned()),
                Some("https://cloud.google.com/iap".to_owned()),
            ),
            Mode::CloudflareAccess => {
                let team = env("SEIKIKA_CF_TEAM_DOMAIN");
                (
                    team.as_ref().map(|t| format!("{t}/cdn-cgi/access/certs")),
                    team,
                )
            }
            _ => (None, None),
        };
        let (static_pats, pat_limits, pat_errors) =
            parse_static_pats(&env("SEIKIKA_PATS").unwrap_or_default());
        AuthConfig {
            mode,
            jwks: env("SEIKIKA_JWKS_URL").or(jwks),
            issuer: env("SEIKIKA_ISSUER").or(issuer),
            audience: env("SEIKIKA_AUDIENCE"),
            subject_claim: env("SEIKIKA_SUBJECT_CLAIM").unwrap_or_else(|| "email".into()),
            subject_external_id: env("SEIKIKA_SUBJECT_EXTERNAL_ID"),
            static_pats,
            pat_limits,
            pat_errors,
        }
    }
}

/// The subject a claim names: its value, or the external id it is part of.
pub(crate) fn external_id(prefix: Option<&str>, claim: &str) -> String {
    prefix.map_or_else(|| claim.to_owned(), |prefix| format!("{prefix}:{claim}"))
}

/// Who is calling, before catalog mapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// An email, a login or an external id.
    pub subject: String,
    /// `iap`, `oidc`, `session`, `pat`, `surface` or `dev`.
    pub method: &'static str,
    /// What the credential may do and until when (a personal access token's scope and expiry).
    pub limits: Limits,
    /// The person a stored token belongs to, who decides instead of the subject.
    pub holder: Option<Holder>,
}

/// A person as the catalog knew them when a token became theirs. A login or an email can go to
/// somebody else, and an external id does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    /// Their `user:` id.
    pub user: String,
    /// Their external ids. Without any, only `user` tells them apart.
    pub ids: Vec<String>,
}

/// What a stored token gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    pub subject: String,
    pub limits: Limits,
    pub holder: Option<Holder>,
}

/// An authentication attempt lacked credentials or supplied invalid credentials.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthError {
    /// No credentials were presented.
    Missing,
    /// Credentials were presented and rejected.
    Invalid(String),
    /// A token was presented after its expiry.
    Expired(String),
    /// The credentials could not be checked (the token store is out of reach): try again,
    /// rather than treat the caller as refused.
    Unavailable(String),
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthError::Missing => write!(f, "no credentials"),
            AuthError::Invalid(m) => write!(f, "invalid credentials: {m}"),
            AuthError::Expired(m) => write!(f, "expired credentials: {m}"),
            AuthError::Unavailable(m) => write!(f, "credentials could not be checked: {m}"),
        }
    }
}

/// sha256 hex of a personal access token (only hashes are stored).
pub fn pat_hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// How a personal access token starts, which tells it from a JWT.
const PAT_PREFIX: &str = "tbx_";

/// What names a stored token to an operator: the start of its hash, which is no use as a token.
pub fn token_id(hash: &str) -> &str {
    hash.get(..12).unwrap_or(hash)
}

/// The [`token_id`] of a personal access token. None for any other bearer token.
pub fn pat_id(token: &str) -> Option<String> {
    let hash = token.starts_with(PAT_PREFIX).then(|| pat_hash(token))?;
    Some(token_id(&hash).to_owned())
}

/// A new personal access token: `tbx_` + 48 hex digits from the OS random source.
pub fn new_pat() -> std::io::Result<String> {
    use std::io::Read;
    let mut bytes = [0u8; 24];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(format!(
        "{PAT_PREFIX}{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

/// The value of the first cookie called `name` in a `Cookie` header.
pub fn cookie(header: &str, name: &str) -> Option<String> {
    header
        .split(';')
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, v)| *k == name && !v.is_empty())
        .map(|(_, v)| v.to_owned())
}

/// The stored personal access tokens; implemented over Postgres by the server.
#[async_trait::async_trait]
pub trait PatLookup: Send + Sync {
    /// What an unrevoked token hash gives (an expired token included, so it can be refused as
    /// expired), `None` for an unknown or revoked one, or an error when the lookup could not be
    /// made (the database is out of reach).
    async fn grant_for(&self, hash: &str) -> Result<Option<Grant>, String>;

    /// The hash and subject of each live token whose holder is not known by an external id yet.
    async fn without_holder(&self) -> Result<Vec<(String, String)>, String>;

    /// Records who a token belongs to. Whoever holds it already stays its holder.
    async fn hold(&self, hash: &str, holder: &Holder) -> Result<(), String>;
}

/// Authenticates requests using the configured mode, cached signing keys, and optional PAT lookup.
pub struct Authenticator {
    pub config: AuthConfig,
    http: reqwest::Client,
    keys: tokio::sync::Mutex<Option<CachedKeys>>,
    pats: Option<Box<dyn PatLookup>>,
    delegated: Delegated,
    sign_in: Option<SignIn>,
}

struct CachedKeys {
    refreshed: Instant,
    keys: Option<Arc<JwkSet>>,
}

/// Live surface credentials: sha256 of the token → the `user:` id it reads as and when it ends.
type Delegated = Arc<Mutex<HashMap<String, (String, u64)>>>;

/// A surface credential for one request ([`Authenticator::delegate`]). Dropping it revokes the
/// token, so a credential lives no longer than the response it was minted for.
#[derive(Debug)]
pub struct Delegation {
    token: String,
    hash: String,
    delegated: Delegated,
}

impl Delegation {
    /// The bearer token: `tbs_` and 64 hex digits.
    pub fn token(&self) -> &str {
        &self.token
    }
}

impl Drop for Delegation {
    fn drop(&mut self) {
        if let Ok(mut live) = self.delegated.lock() {
            live.remove(&self.hash);
        }
    }
}

/// Whether the provider says that the email in `claims` is not verified. One that says nothing is
/// trusted, because several providers never say, and the log tells the operator once.
pub(crate) fn unverified(claims: &Value) -> bool {
    static SILENT: std::sync::Once = std::sync::Once::new();
    match claims.get("email_verified") {
        Some(verified) => verified != &Value::Bool(true),
        None => {
            SILENT.call_once(|| {
                tracing::warn!(
                    "the identity provider does not say whether it verified an email \
                     (`email_verified`): make sure that nobody can choose their own there, or set \
                     another subject claim"
                );
            });
            false
        }
    }
}

impl Authenticator {
    /// Create an authenticator; `pats` adds a persistent lookup alongside configured static PATs.
    pub fn new(config: AuthConfig, pats: Option<Box<dyn PatLookup>>) -> Self {
        Authenticator {
            config,
            http: reqwest::Client::builder()
                .https_only(true)
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(15))
                .build()
                .expect("build signing-key HTTP client"),
            keys: Default::default(),
            pats,
            delegated: Arc::default(),
            sign_in: None,
        }
    }

    /// Accept the sessions of browser sign-in too.
    pub fn with_sign_in(mut self, sign_in: Option<SignIn>) -> Self {
        self.sign_in = sign_in;
        self
    }

    /// Browser sign-in, when the operator configured it.
    pub fn sign_in(&self) -> Option<&SignIn> {
        self.sign_in.as_ref()
    }

    /// Whether a request needs a token of its own: no proxy adds one and no browser can sign in.
    pub fn only_tokens(&self) -> bool {
        self.config.mode == Mode::Token && self.sign_in.is_none()
    }

    /// Whether requests say who they are without a proof, as on an author's own machine.
    pub fn is_dev(&self) -> bool {
        self.config.mode == Mode::Dev
    }

    /// The session a request's cookie names, live or not.
    pub fn session_token(&self, header: impl Fn(&str) -> Option<String>) -> Option<String> {
        cookie(&header("cookie")?, self.sign_in()?.session_cookie())
    }

    /// Who a session cookie signs in. One that ended is no credential, so the caller is asked to
    /// sign in rather than told that a token is wrong.
    async fn session(&self, token: &str) -> Result<Identity, AuthError> {
        let sign_in = self.sign_in().ok_or(AuthError::Missing)?;
        let subject = sign_in
            .session_subject(token)
            .await
            .map_err(AuthError::Unavailable)?
            .ok_or(AuthError::Missing)?;
        Ok(Identity {
            subject,
            method: "session",
            limits: Limits::default(),
            holder: None,
        })
    }

    /// Mint a credential that reads `/v1` as `user` (a `user:` id core has already resolved) with
    /// [`Scope::Read`], for at most `ttl`. It is revoked when the returned [`Delegation`] drops.
    pub fn delegate(&self, user: &str, ttl: Duration) -> std::io::Result<Delegation> {
        use std::io::Read;
        let mut bytes = [0u8; 32];
        std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
        let token = format!(
            "tbs_{}",
            bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
        );
        let hash = pat_hash(&token);
        let now = jsonwebtoken::get_current_timestamp();
        let mut live = self
            .delegated
            .lock()
            .map_err(|_| std::io::Error::other("surface credentials are unavailable"))?;
        // A response that was never dropped (a leaked future) still ends at its expiry.
        live.retain(|_, (_, until)| *until > now);
        live.insert(hash.clone(), (user.to_owned(), now + ttl.as_secs().max(1)));
        Ok(Delegation {
            token,
            hash,
            delegated: self.delegated.clone(),
        })
    }

    /// How many surface credentials are live: what a test reads to see that one was revoked.
    pub fn delegations_live(&self) -> usize {
        self.delegated.lock().map_or(0, |live| live.len())
    }

    fn surface_credential(&self, token: &str) -> Result<Identity, AuthError> {
        let now = jsonwebtoken::get_current_timestamp();
        let found = self
            .delegated
            .lock()
            .map_err(|_| AuthError::Unavailable("surface credentials are unavailable".into()))?
            .get(&pat_hash(token))
            .cloned();
        match found {
            Some((user, until)) if until > now => Ok(Identity {
                subject: user,
                method: "surface",
                limits: Limits {
                    scope: Some(Scope::Read),
                    expires_at: Some(until),
                },
                holder: None,
            }),
            Some(_) => Err(AuthError::Expired(
                "the surface credential has expired".into(),
            )),
            None => Err(AuthError::Invalid(
                "unknown or ended surface credential".into(),
            )),
        }
    }

    async fn load_keys(&self) -> Option<JwkSet> {
        use tokio::io::AsyncReadExt as _;
        const MAX_BYTES: usize = 1 << 20;
        let url = self.config.jwks.as_deref()?;
        let mut bytes = Vec::new();
        if let Some(path) = url.strip_prefix("file://") {
            let file = tokio::fs::File::open(path).await.ok()?;
            file.take(MAX_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .await
                .ok()?;
            if bytes.len() > MAX_BYTES {
                return None;
            }
        } else {
            let mut response = self.http.get(url).send().await.ok()?;
            if !response.status().is_success() {
                return None;
            }
            while let Some(chunk) = response.chunk().await.ok()? {
                if chunk.len() > MAX_BYTES - bytes.len() {
                    return None;
                }
                bytes.extend_from_slice(&chunk);
            }
        }
        serde_json::from_slice(&bytes).ok()
    }

    async fn jwks(&self) -> Result<Arc<JwkSet>, AuthError> {
        // Serialize refreshes, including a short backoff after provider failure.
        let mut cache = self.keys.lock().await;
        let unavailable = || AuthError::Unavailable("signing keys unavailable".into());
        if let Some(entry) = &*cache {
            let ttl = if entry.keys.is_some() { 600 } else { 5 };
            if entry.refreshed.elapsed() < Duration::from_secs(ttl) {
                return entry.keys.clone().ok_or_else(unavailable);
            }
        }
        let keys = tokio::time::timeout(Duration::from_secs(15), self.load_keys())
            .await
            .ok()
            .flatten()
            .map(Arc::new);
        *cache = Some(CachedKeys {
            refreshed: Instant::now(),
            keys: keys.clone(),
        });
        keys.ok_or_else(unavailable)
    }

    /// Verify a JWT against the configured keys, issuer and audience; return the subject claim.
    pub async fn verify_jwt(&self, token: &str) -> Result<String, String> {
        self.jwt_subject(token)
            .await
            .map_err(|error| error.to_string())
    }

    async fn jwt_subject(&self, token: &str) -> Result<String, AuthError> {
        let header =
            decode_header(token).map_err(|_| AuthError::Invalid("malformed JWT".into()))?;
        let set = self.jwks().await?;
        self.verify_claims(token, header, &set)
            .map_err(AuthError::Invalid)
    }

    fn verify_claims(
        &self,
        token: &str,
        header: jsonwebtoken::Header,
        set: &JwkSet,
    ) -> Result<String, String> {
        let jwk = match &header.kid {
            Some(kid) => set
                .find(kid)
                .ok_or_else(|| format!("unknown key id {kid}"))?,
            None => set.keys.first().ok_or("empty JWKS")?,
        };
        let key = DecodingKey::from_jwk(jwk).map_err(|e| format!("bad JWK: {e}"))?;
        let mut v = Validation::new(header.alg);
        v.validate_nbf = true;
        let issuer = self
            .config
            .issuer
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .ok_or("missing trusted issuer")?;
        let audience = self
            .config
            .audience
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .ok_or("missing expected audience")?;
        v.set_issuer(&[issuer]);
        v.set_audience(&[audience]);
        v.set_required_spec_claims(&["exp", "iss", "aud"]);
        let data = decode::<Value>(token, &key, &v).map_err(|e| format!("JWT rejected: {e}"))?;
        if self.config.mode == Mode::Oidc
            && self.config.subject_claim == "email"
            && unverified(&data.claims)
        {
            return Err("OIDC provider marked email unverified".into());
        }
        data.claims
            .get(&self.config.subject_claim)
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty() && v.trim() == *v)
            .map(|v| external_id(self.config.subject_external_id.as_deref(), v))
            .ok_or_else(|| format!("JWT has no `{}` claim", self.config.subject_claim))
    }

    /// Authenticate a request, given a case-insensitive header lookup.
    pub async fn authenticate(
        &self,
        header: impl Fn(&str) -> Option<String>,
    ) -> Result<Identity, AuthError> {
        let proxy_header = match self.config.mode {
            Mode::IapGoogle => Some("x-goog-iap-jwt-assertion"),
            Mode::CloudflareAccess => Some("cf-access-jwt-assertion"),
            _ => None,
        };
        if let Some(h) = proxy_header
            && let Some(token) = header(h)
        {
            return self.jwt_subject(&token).await.map(|subject| Identity {
                subject,
                method: "iap",
                limits: Limits::default(),
                holder: None,
            });
        }
        if let Some(bearer) =
            header("authorization").and_then(|v| v.strip_prefix("Bearer ").map(str::to_owned))
        {
            if bearer.starts_with(PAT_PREFIX) {
                return self.personal_access_token(&bearer).await;
            }
            if bearer.starts_with("tbs_") {
                return self.surface_credential(&bearer);
            }
            if self.config.mode == Mode::Oidc && self.config.jwks.is_some() {
                return self.jwt_subject(&bearer).await.map(|subject| Identity {
                    subject,
                    method: "oidc",
                    limits: Limits::default(),
                    holder: None,
                });
            }
            return Err(AuthError::Invalid(
                "bearer JWTs are accepted only in oidc mode, with signing keys configured".into(),
            ));
        }
        if let Some(token) = self.session_token(&header) {
            return self.session(&token).await;
        }
        if self.config.mode == Mode::Dev
            && let Some(u) = header("x-seikika-user")
        {
            return Ok(Identity {
                subject: u,
                method: "dev",
                limits: Limits::default(),
                holder: None,
            });
        }
        Err(AuthError::Missing)
    }

    /// Gives each stored token to the person who has its name now. `person` finds them, and `None`
    /// is a name that is nobody's, as a program's is.
    ///
    /// # Errors
    ///
    /// Returns why the tokens could not be read or changed.
    pub async fn hold_tokens(&self, person: impl Fn(&str) -> Option<Holder>) -> Result<(), String> {
        let Some(pats) = &self.pats else {
            return Ok(());
        };
        for (hash, subject) in pats.without_holder().await? {
            if let Some(holder) = person(&subject) {
                pats.hold(&hash, &holder).await?;
            }
        }
        Ok(())
    }

    /// The identity behind a personal access token: a static one from `SEIKIKA_PATS` first, then
    /// a stored one, refused once it has expired.
    async fn personal_access_token(&self, token: &str) -> Result<Identity, AuthError> {
        let hash = pat_hash(token);
        let grant = match self.config.static_pats.get(&hash) {
            Some(s) => Some(Grant {
                subject: s.clone(),
                limits: self
                    .config
                    .pat_limits
                    .get(&hash)
                    .copied()
                    .unwrap_or_default(),
                holder: None,
            }),
            None => match &self.pats {
                Some(p) => p.grant_for(&hash).await.map_err(AuthError::Unavailable)?,
                None => None,
            },
        };
        let Some(Grant {
            subject,
            limits,
            holder,
        }) = grant
        else {
            return Err(AuthError::Invalid(
                "unknown or revoked personal access token".into(),
            ));
        };
        if let Some(at) = limits.expires_at
            && at <= jsonwebtoken::get_current_timestamp()
        {
            return Err(AuthError::Expired(
                "the personal access token has expired".into(),
            ));
        }
        Ok(Identity {
            subject,
            method: "pat",
            limits,
            holder,
        })
    }
}

#[cfg(test)]
mod signing_key_cache_tests {
    use super::*;

    #[tokio::test]
    async fn refreshes_are_shared_and_a_failed_refresh_has_a_short_retry_window() {
        let mut config = AuthConfig::from_env(Mode::Oidc);
        config.jwks = Some(format!(
            "file://{}/tests/fixtures/test-jwks.json",
            env!("CARGO_MANIFEST_DIR")
        ));
        let mut auth = Authenticator::new(config, None);
        let (first, next) = tokio::join!(auth.jwks(), auth.jwks());
        assert!(Arc::ptr_eq(&first.unwrap(), &next.unwrap()));
        let valid = auth.config.jwks.take();
        auth.keys.lock().await.as_mut().unwrap().refreshed -= Duration::from_secs(601);
        assert!(matches!(auth.jwks().await, Err(AuthError::Unavailable(_))));
        auth.config.jwks = valid;
        assert!(matches!(auth.jwks().await, Err(AuthError::Unavailable(_))));
        auth.keys.lock().await.as_mut().unwrap().refreshed -= Duration::from_secs(6);
        assert!(auth.jwks().await.is_ok());
    }
}
