//! Browser sign-in through an OpenID Connect provider or GitHub.com
//! (docs/design/browser-sign-in.md).
//!
//! The authorization-code flow with PKCE, a state and, for OpenID Connect, a nonce. The `oauth2`
//! crate builds the authorization request and exchanges the code; `jsonwebtoken` verifies the ID
//! token, and [`github`] asks for the account instead, as GitHub sends people no ID token. The
//! provider's tokens are dropped once the subject is known: what remains is Seikika's own session,
//! an opaque random cookie whose hash a [`SessionStore`] keeps, so signing out ends it on the
//! server. The HTTP layer owns the routes and the cookies' attributes.

use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use oauth2::basic::{
    BasicErrorResponse, BasicRevocationErrorResponse, BasicTokenIntrospectionResponse,
    BasicTokenType,
};
use oauth2::url::{Host, Url, form_urlencoded};
use oauth2::{
    AuthType, AuthUrl, AuthorizationCode, Client, ClientId, ClientSecret, CsrfToken,
    ExtraTokenFields, HttpRequest, HttpResponse, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl,
    Scope, StandardRevocableToken, StandardTokenResponse, TokenResponse, TokenUrl,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub mod github;

/// Where the provider sends the browser back: register `<public URL>/auth/callback` with it.
pub const CALLBACK_PATH: &str = "/auth/callback";
/// How long a person has to finish signing in at the provider.
pub const FLOW_TTL: Duration = Duration::from_secs(600);
/// How long a session lasts when the operator sets nothing.
pub const DEFAULT_SESSION_TTL: Duration = Duration::from_secs(12 * 3600);

const MAX_RESPONSE: usize = 1 << 20;
/// Percent-encoded in the flow cookie at three bytes for one, this stays under the 4096 bytes a
/// browser keeps.
const MAX_RETURN_TO: usize = 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const METADATA_TTL: Duration = Duration::from_secs(600);
const RETRY_AFTER_FAILURE: Duration = Duration::from_secs(5);
/// An ID token signed with a key this process has not seen refetches the keys at most this often.
const KEY_REFRESH_INTERVAL: Duration = Duration::from_secs(10);

/// How a provider says who signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Protocol {
    /// An ID token, from the provider that `issuer`'s discovery document describes.
    OpenIdConnect,
    /// GitHub's REST API at this base URL ([`SignInConfig::github`]).
    GitHub { api: String },
}

/// What an operator configures for browser sign-in.
#[derive(Clone)]
pub struct SignInConfig {
    pub protocol: Protocol,
    /// The provider's issuer, exactly as its discovery document and ID tokens write it.
    pub issuer: String,
    pub client_id: String,
    /// `None` for a public client, which PKCE alone protects.
    pub client_secret: Option<String>,
    /// The origin people reach the portal at.
    pub public_url: String,
    /// Scopes asked for besides `openid`.
    pub scopes: Vec<String>,
    /// The claim that names the user, as for bearer tokens (`email` by default).
    pub subject_claim: String,
    /// As in [`crate::authn::AuthConfig::subject_external_id`].
    pub subject_external_id: Option<String>,
    pub session_ttl: Duration,
}

/// Leaves the client secret out, so a logged configuration never shows it.
impl std::fmt::Debug for SignInConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignInConfig")
            .field("protocol", &self.protocol)
            .field("issuer", &self.issuer)
            .field("client_id", &self.client_id)
            .field("confidential", &self.client_secret.is_some())
            .field("public_url", &self.public_url)
            .field("scopes", &self.scopes)
            .field("subject_claim", &self.subject_claim)
            .field("subject_external_id", &self.subject_external_id)
            .field("session_ttl", &self.session_ttl)
            .finish()
    }
}

/// Keeps browser sessions by the hash of their cookie. An error means the store could not say,
/// which is never read as a session that ended or one that is live.
#[async_trait::async_trait]
pub trait SessionStore: Send + Sync {
    async fn create(&self, hash: &str, subject: &str, expires_at: u64) -> Result<(), String>;
    /// The subject of a session that is still live.
    async fn subject(&self, hash: &str) -> Result<Option<String>, String>;
    async fn delete(&self, hash: &str) -> Result<(), String>;
}

/// Sessions in this process: a restart signs everyone out, and replicas do not share them.
#[derive(Default)]
pub struct MemorySessions(Mutex<HashMap<String, (String, u64)>>);

#[async_trait::async_trait]
impl SessionStore for MemorySessions {
    async fn create(&self, hash: &str, subject: &str, expires_at: u64) -> Result<(), String> {
        let now = jsonwebtoken::get_current_timestamp();
        let mut live = self.0.lock().map_err(|e| e.to_string())?;
        live.retain(|_, (_, until)| *until > now);
        live.insert(hash.to_owned(), (subject.to_owned(), expires_at));
        Ok(())
    }

    async fn subject(&self, hash: &str) -> Result<Option<String>, String> {
        let now = jsonwebtoken::get_current_timestamp();
        let live = self.0.lock().map_err(|e| e.to_string())?;
        Ok(live
            .get(hash)
            .filter(|(_, until)| *until > now)
            .map(|(subject, _)| subject.clone()))
    }

    async fn delete(&self, hash: &str) -> Result<(), String> {
        self.0.lock().map_err(|e| e.to_string())?.remove(hash);
        Ok(())
    }
}

/// Why a sign-in did not finish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInError {
    /// This browser did not start the sign-in, or started it too long ago: begin again.
    Stale,
    /// The provider answered with an error, such as `access_denied`.
    Refused(String),
    /// The provider's answer failed a check, so nobody was signed in.
    Rejected(String),
    /// The provider or the session store is out of reach: try again.
    Unavailable(String),
}

impl std::fmt::Display for SignInError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SignInError::Stale => write!(f, "the sign-in was not started in this browser"),
            SignInError::Refused(m) => write!(f, "the provider refused the sign-in: {m}"),
            SignInError::Rejected(m) => write!(f, "the provider's answer was rejected: {m}"),
            SignInError::Unavailable(m) => write!(f, "sign-in is unavailable: {m}"),
        }
    }
}

/// A sign-in that has begun: where to send the browser, and what its flow cookie must hold.
#[derive(Debug)]
pub struct Started {
    pub location: String,
    pub flow: String,
}

/// What the provider sends back in the callback's query.
#[derive(Debug, Default, Deserialize)]
pub struct Callback {
    pub code: Option<String>,
    pub state: Option<String>,
    pub iss: Option<String>,
    pub error: Option<String>,
}

/// Who the provider says signed in, and where on this portal they were going (an absolute URL).
#[derive(Debug)]
pub struct Verified {
    pub subject: String,
    pub return_to: String,
}

/// A session's cookie value and the CSRF token that goes with it.
#[derive(Debug)]
pub struct Session {
    pub token: String,
    pub csrf: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Metadata {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    jwks_uri: String,
    userinfo_endpoint: Option<String>,
    token_endpoint_auth_methods_supported: Option<Vec<String>>,
}

struct Provider {
    metadata: Metadata,
    keys: JwkSet,
    fetched: Instant,
}

enum Cached {
    Ready(Arc<Provider>),
    Failed(Instant, String),
}

#[derive(Debug, Serialize, Deserialize)]
struct IdTokenField {
    id_token: Option<String>,
}

impl ExtraTokenFields for IdTokenField {}

type OidcTokenResponse = StandardTokenResponse<IdTokenField, BasicTokenType>;
type OidcClient = Client<
    BasicErrorResponse,
    OidcTokenResponse,
    BasicTokenIntrospectionResponse,
    StandardRevocableToken,
    BasicRevocationErrorResponse,
>;

#[derive(Debug)]
struct ExchangeFailed(String);

impl std::fmt::Display for ExchangeFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ExchangeFailed {}

/// Browser sign-in with one provider, and the sessions it leads to.
pub struct SignIn {
    config: SignInConfig,
    public: Url,
    http: reqwest::Client,
    provider: tokio::sync::Mutex<Option<Cached>>,
    sessions: Box<dyn SessionStore>,
}

/// Whether credentials may travel to `url`: HTTPS, or plain HTTP that never leaves the machine.
fn confidential(url: &Url, loopback: bool) -> bool {
    let local = match url.host() {
        Some(Host::Domain(name)) => name == "localhost",
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    };
    url.username().is_empty()
        && url.password().is_none()
        && match url.scheme() {
            "https" => url.has_host(),
            "http" => loopback && local,
            _ => false,
        }
}

/// 256 bits from `rand`'s cryptographic generator, which the operating system seeds, as base64url.
fn random_token() -> String {
    CsrfToken::new_random_len(32).into_secret()
}

fn hash(parts: &[&str]) -> String {
    crate::authn::pat_hash(&parts.join("\n"))
}

impl SignIn {
    /// Check the configuration. The provider is first contacted when someone signs in, so its
    /// outage does not keep the portal from starting.
    pub fn new(config: SignInConfig, sessions: Box<dyn SessionStore>) -> Result<SignIn, String> {
        let github = matches!(config.protocol, Protocol::GitHub { .. });
        let client_id = if github {
            "SEIKIKA_GITHUB_CLIENT_ID"
        } else {
            "SEIKIKA_OIDC_CLIENT_ID"
        };
        for (setting, value) in [
            ("SEIKIKA_ISSUER", &config.issuer),
            (client_id, &config.client_id),
            ("SEIKIKA_PUBLIC_URL", &config.public_url),
            ("SEIKIKA_SUBJECT_CLAIM", &config.subject_claim),
        ] {
            if value.trim().is_empty() {
                return Err(format!("{setting} is required for browser sign-in"));
            }
        }
        if github && config.client_secret.is_none() {
            return Err("SEIKIKA_GITHUB_CLIENT_SECRET is required for browser sign-in".into());
        }
        let secure = |setting: &str, value: &str| {
            Url::parse(value)
                .ok()
                .filter(|url| confidential(url, true))
                .ok_or(format!(
                    "{setting} must be an https:// URL (http:// only on a loopback host)"
                ))
        };
        secure("SEIKIKA_ISSUER", &config.issuer)?;
        let public = secure("SEIKIKA_PUBLIC_URL", &config.public_url)?;
        if public.path() != "/" || public.query().is_some() || public.fragment().is_some() {
            return Err("SEIKIKA_PUBLIC_URL must be an origin, without a path or query".into());
        }
        if config.session_ttl.is_zero() {
            return Err("SEIKIKA_SESSION_TTL must be longer than zero".into());
        }
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(REQUEST_TIMEOUT)
            // GitHub's API refuses a request without one.
            .user_agent("seikika")
            .build()
            .map_err(|e| format!("browser sign-in HTTP client: {e}"))?;
        Ok(SignIn {
            config,
            public,
            http,
            provider: Default::default(),
            sessions,
        })
    }

    /// Whether cookies can carry `Secure`: always, but on a plain-HTTP loopback portal.
    pub fn secure(&self) -> bool {
        self.public.scheme() == "https"
    }

    /// The portal's origin, as a browser writes it in an `Origin` header.
    pub fn origin(&self) -> String {
        self.public.origin().ascii_serialization()
    }

    /// How long a session lasts.
    pub fn session_ttl(&self) -> Duration {
        self.config.session_ttl
    }

    /// The name of the cookie that holds the session. `__Host-` makes a browser refuse one set by
    /// another host, or without `Secure`.
    pub fn session_cookie(&self) -> &'static str {
        if self.secure() {
            "__Host-seikika-session"
        } else {
            "seikika-session"
        }
    }

    /// Resolve where to go after signing in to an absolute URL on this portal. Anything else,
    /// another origin included, becomes the front page.
    fn destination(&self, return_to: &str) -> String {
        Some(return_to)
            .filter(|to| to.len() <= MAX_RETURN_TO && to.starts_with('/'))
            .and_then(|to| self.public.join(to).ok())
            .filter(|url| url.origin() == self.public.origin() && !url.path().starts_with("/auth/"))
            .unwrap_or_else(|| self.public.clone())
            .into()
    }

    /// Begin a sign-in that ends at `return_to`, a path on this portal.
    pub async fn begin(&self, return_to: &str) -> Result<Started, SignInError> {
        let openid = self.config.protocol == Protocol::OpenIdConnect;
        let endpoint = if openid {
            let provider = self.provider().await?;
            provider.metadata.authorization_endpoint.clone()
        } else {
            github::authorization_endpoint(&self.config.issuer)
        };
        let client = self.client()?.set_auth_uri(
            AuthUrl::new(endpoint).map_err(|e| SignInError::Unavailable(e.to_string()))?,
        );
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let nonce = random_token();
        let mut request = client
            .authorize_url(|| CsrfToken::new_random_len(32))
            .add_scopes(openid.then(|| Scope::new("openid".into())))
            .add_scopes(self.config.scopes.iter().cloned().map(Scope::new))
            .set_pkce_challenge(challenge);
        request = if openid {
            request.add_extra_param("nonce", &nonce)
        } else {
            // Nobody the catalog knows needs a new account to sign in.
            request.add_extra_param("allow_signup", "false")
        };
        let (location, state) = request.url();
        let flow = form_urlencoded::Serializer::new(String::new())
            .append_pair("state", state.secret())
            .append_pair("nonce", &nonce)
            .append_pair("verifier", verifier.secret())
            .append_pair("to", &self.destination(return_to))
            .finish();
        Ok(Started {
            location: location.into(),
            flow,
        })
    }

    /// Check the provider's answer against the flow this browser began, exchange the code, and
    /// verify who signed in. No session exists yet: [`Self::open`] makes one.
    pub async fn verify(&self, back: Callback, flow: &str) -> Result<Verified, SignInError> {
        let flow: HashMap<String, String> = form_urlencoded::parse(flow.as_bytes())
            .into_owned()
            .collect();
        let part = |name: &str| {
            flow.get(name)
                .filter(|v| !v.is_empty())
                .cloned()
                .ok_or(SignInError::Stale)
        };
        // The state is checked first: an answer this browser did not ask for says nothing, not
        // even that the provider refused.
        let (state, nonce, verifier) = (part("state")?, part("nonce")?, part("verifier")?);
        if back.state.is_none_or(|s| hash(&[&s]) != hash(&[&state])) {
            return Err(SignInError::Stale);
        }
        // RFC 9207: a provider that names itself must be the one asked.
        if back.iss.is_some_and(|iss| iss != self.config.issuer) {
            return Err(SignInError::Rejected("another issuer answered".into()));
        }
        if let Some(error) = back.error {
            let known: String = error
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                .take(64)
                .collect();
            return Err(SignInError::Refused(known));
        }
        let code = back
            .code
            .filter(|c| !c.is_empty())
            .ok_or_else(|| SignInError::Rejected("the answer has no code".into()))?;
        let subject = match &self.config.protocol {
            Protocol::OpenIdConnect => self.openid_subject(code, verifier, &nonce).await?,
            Protocol::GitHub { api } => self.github_subject(api, code, verifier).await?,
        };
        let to = part("to").unwrap_or_default();
        let return_to = to
            .strip_prefix(&self.origin())
            .map_or_else(|| self.public.to_string(), |path| self.destination(path));
        Ok(Verified { subject, return_to })
    }

    async fn openid_subject(
        &self,
        code: String,
        verifier: String,
        nonce: &str,
    ) -> Result<String, SignInError> {
        let provider = self.provider().await?;
        let methods = provider
            .metadata
            .token_endpoint_auth_methods_supported
            .as_deref();
        // OpenID Connect Discovery §3: `client_secret_basic` when the provider lists nothing.
        let basic = methods.is_none_or(|m| m.iter().any(|m| m == "client_secret_basic"));
        let auth = if basic {
            AuthType::BasicAuth
        } else {
            AuthType::RequestBody
        };
        let endpoint = provider.metadata.token_endpoint.clone();
        let tokens = self.exchange(endpoint, auth, code, verifier).await?;
        let id_token =
            tokens.extra_fields().id_token.as_deref().ok_or_else(|| {
                SignInError::Rejected("the token response has no ID token".into())
            })?;
        let claims = self.id_token_claims(provider, id_token, nonce).await?;
        self.subject(&claims, tokens.access_token().secret()).await
    }

    /// Open a session for a subject that [`Self::verify`] returned, under a new random token.
    pub async fn open(&self, subject: &str) -> Result<Session, SignInError> {
        let token = random_token();
        let until = jsonwebtoken::get_current_timestamp() + self.config.session_ttl.as_secs();
        self.sessions
            .create(&self.session_hash(&token), subject, until)
            .await
            .map_err(SignInError::Unavailable)?;
        let csrf = csrf_token(&token);
        Ok(Session { token, csrf })
    }

    /// The subject of a live session, given its cookie's value.
    pub async fn session_subject(&self, token: &str) -> Result<Option<String>, String> {
        self.sessions.subject(&self.session_hash(token)).await
    }

    /// End a session. Its cookie signs nobody in from now on, on any replica that shares the store.
    pub async fn close(&self, token: &str) -> Result<(), String> {
        self.sessions.delete(&self.session_hash(token)).await
    }

    /// Whether a request that changes something came from this portal's own pages: it carries the
    /// session's CSRF token, and the browser names no other origin.
    pub fn same_origin(&self, session: &str, csrf: Option<&str>, origin: Option<&str>) -> bool {
        csrf.is_some_and(|given| hash(&[given]) == hash(&[&csrf_token(session)]))
            && origin.is_none_or(|origin| origin == self.origin())
    }

    /// The stored key of a session. It covers what the session was verified against, so changing
    /// the issuer, the client or the subject claim ends every session made before.
    fn session_hash(&self, token: &str) -> String {
        let config = &self.config;
        let claim =
            crate::authn::external_id(config.subject_external_id.as_deref(), &config.subject_claim);
        hash(&["session", &config.issuer, &config.client_id, &claim, token])
    }

    fn client(&self) -> Result<OidcClient, SignInError> {
        let callback = format!("{}{CALLBACK_PATH}", self.origin());
        let client = OidcClient::new(ClientId::new(self.config.client_id.clone()))
            .set_redirect_uri(
                RedirectUrl::new(callback).map_err(|e| SignInError::Unavailable(e.to_string()))?,
            );
        Ok(match &self.config.client_secret {
            Some(secret) => client.set_client_secret(ClientSecret::new(secret.clone())),
            None => client,
        })
    }

    async fn exchange(
        &self,
        endpoint: String,
        auth: AuthType,
        code: String,
        verifier: String,
    ) -> Result<OidcTokenResponse, SignInError> {
        let client = self.client()?.set_auth_type(auth).set_token_uri(
            TokenUrl::new(endpoint).map_err(|e| SignInError::Unavailable(e.to_string()))?,
        );
        let http = self.http.clone();
        let github = matches!(self.config.protocol, Protocol::GitHub { .. });
        let send = move |request: HttpRequest| {
            let http = http.clone();
            async move {
                let mut answer = send(http, request).await?;
                if github && github::is_error(answer.body()) {
                    *answer.status_mut() = oauth2::http::StatusCode::BAD_REQUEST;
                }
                Ok::<_, ExchangeFailed>(answer)
            }
        };
        client
            .exchange_code(AuthorizationCode::new(code))
            .set_pkce_verifier(PkceCodeVerifier::new(verifier))
            .request_async(&send)
            .await
            .map_err(|e| match e {
                oauth2::RequestTokenError::Request(e) => SignInError::Unavailable(e.to_string()),
                oauth2::RequestTokenError::ServerResponse(e) => SignInError::Rejected(format!(
                    "the token endpoint answered {}",
                    e.error().as_ref()
                )),
                // The body may hold tokens: say only that it could not be read.
                _ => SignInError::Rejected("the token response could not be read".into()),
            })
    }

    /// Verify the ID token's signature, issuer, audience, expiry and nonce (OpenID Connect Core
    /// §3.1.3.7), and return its claims.
    async fn id_token_claims(
        &self,
        provider: Arc<Provider>,
        token: &str,
        nonce: &str,
    ) -> Result<Value, SignInError> {
        let rejected = |m: &str| SignInError::Rejected(format!("ID token: {m}"));
        let header = decode_header(token).map_err(|_| rejected("malformed"))?;
        // Never a shared-secret algorithm, and never one a key's family does not have.
        if !matches!(
            header.alg,
            Algorithm::RS256
                | Algorithm::RS384
                | Algorithm::RS512
                | Algorithm::PS256
                | Algorithm::PS384
                | Algorithm::PS512
                | Algorithm::ES256
                | Algorithm::ES384
                | Algorithm::EdDSA
        ) {
            return Err(rejected("an algorithm that is not accepted"));
        }
        let mut provider = provider;
        if signing_key(&provider.keys, header.kid.as_deref()).is_none() {
            provider = self.with_fresh_keys(provider).await?;
        }
        let key = signing_key(&provider.keys, header.kid.as_deref())
            .and_then(|jwk| DecodingKey::from_jwk(jwk).ok())
            .ok_or_else(|| rejected("no key of the provider's matches"))?;
        let mut checks = Validation::new(header.alg);
        checks.validate_nbf = true;
        checks.set_issuer(&[&self.config.issuer]);
        checks.set_audience(&[&self.config.client_id]);
        checks.set_required_spec_claims(&["exp", "iss", "aud"]);
        let claims = decode::<Value>(token, &key, &checks)
            .map_err(|e| rejected(&e.to_string()))?
            .claims;
        let several = claims["aud"].as_array().is_some_and(|aud| aud.len() > 1);
        let party = claims.get("azp").and_then(Value::as_str);
        if (several || party.is_some()) && party != Some(&self.config.client_id) {
            return Err(rejected("issued to another client"));
        }
        if claims.get("nonce").and_then(Value::as_str) != Some(nonce) {
            return Err(rejected("the nonce is not this sign-in's"));
        }
        Ok(claims)
    }

    /// The configured claim, from the ID token or, when it does not carry the claim, from the
    /// provider's userinfo endpoint (OpenID Connect Core §5.4).
    async fn subject(&self, id: &Value, access_token: &str) -> Result<String, SignInError> {
        let claim = self.config.subject_claim.as_str();
        let provider = self.provider().await?;
        let userinfo = match &provider.metadata.userinfo_endpoint {
            Some(endpoint) if id.get(claim).is_none() => {
                let info = self.fetch(endpoint, Some(access_token)).await?;
                // §5.3.2: an answer about someone else must not be used.
                if info.get("sub").and_then(Value::as_str).is_none() || info["sub"] != id["sub"] {
                    return Err(SignInError::Rejected(
                        "userinfo is about another subject".into(),
                    ));
                }
                Some(info)
            }
            _ => None,
        };
        let claims = userinfo.as_ref().unwrap_or(id);
        if claim == "email"
            && claims
                .get("email_verified")
                .is_some_and(|verified| verified != &Value::Bool(true))
        {
            return Err(SignInError::Rejected(
                "the provider marked the email unverified".into(),
            ));
        }
        claims
            .get(claim)
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty() && v.trim() == *v)
            .map(|v| crate::authn::external_id(self.config.subject_external_id.as_deref(), v))
            .ok_or_else(|| SignInError::Rejected(format!("the provider sent no `{claim}` claim")))
    }

    async fn provider(&self) -> Result<Arc<Provider>, SignInError> {
        let mut cache = self.provider.lock().await;
        match &*cache {
            Some(Cached::Ready(p)) if p.fetched.elapsed() < METADATA_TTL => return Ok(p.clone()),
            Some(Cached::Failed(at, e)) if at.elapsed() < RETRY_AFTER_FAILURE => {
                return Err(SignInError::Unavailable(e.clone()));
            }
            _ => {}
        }
        self.refresh(&mut cache).await
    }

    /// The provider with keys fetched again, for a token signed since the last fetch.
    async fn with_fresh_keys(&self, seen: Arc<Provider>) -> Result<Arc<Provider>, SignInError> {
        let mut cache = self.provider.lock().await;
        if let Some(Cached::Ready(p)) = &*cache
            && (!Arc::ptr_eq(p, &seen) || p.fetched.elapsed() < KEY_REFRESH_INTERVAL)
        {
            return Ok(p.clone());
        }
        self.refresh(&mut cache).await
    }

    async fn refresh(&self, cache: &mut Option<Cached>) -> Result<Arc<Provider>, SignInError> {
        match self.discover().await {
            Ok(provider) => {
                let provider = Arc::new(provider);
                *cache = Some(Cached::Ready(provider.clone()));
                Ok(provider)
            }
            Err(e) => {
                *cache = Some(Cached::Failed(Instant::now(), e.clone()));
                Err(SignInError::Unavailable(e))
            }
        }
    }

    /// Read the provider's discovery document and signing keys. The document must name the
    /// configured issuer, and every endpoint in it must be as confidential as the issuer.
    async fn discover(&self) -> Result<Provider, String> {
        let issuer = &self.config.issuer;
        let url = format!(
            "{}/.well-known/openid-configuration",
            issuer.trim_end_matches('/')
        );
        let document = self.fetch(&url, None).await.map_err(|e| e.to_string())?;
        let metadata: Metadata = serde_json::from_value(document)
            .map_err(|e| format!("the discovery document is incomplete: {e}"))?;
        if metadata.issuer != *issuer {
            return Err("the discovery document names another issuer than SEIKIKA_ISSUER".into());
        }
        let loopback = issuer.starts_with("http://");
        for endpoint in [
            Some(&metadata.authorization_endpoint),
            Some(&metadata.token_endpoint),
            Some(&metadata.jwks_uri),
            metadata.userinfo_endpoint.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if !Url::parse(endpoint).is_ok_and(|url| confidential(&url, loopback)) {
                return Err("the discovery document names an endpoint without HTTPS".into());
            }
        }
        let keys = self
            .fetch(&metadata.jwks_uri, None)
            .await
            .map_err(|e| e.to_string())?;
        Ok(Provider {
            keys: usable_keys(keys),
            metadata,
            fetched: Instant::now(),
        })
    }

    async fn fetch(&self, url: &str, bearer: Option<&str>) -> Result<Value, SignInError> {
        let unavailable = |what: String| SignInError::Unavailable(what);
        let mut request = self.http.get(url).header("accept", "application/json");
        if let Some(token) = bearer {
            request = request.bearer_auth(token);
        }
        let response = request.send().await.map_err(|e| unavailable(cause(e)))?;
        let status = response.status();
        if !status.is_success() {
            return Err(unavailable(format!("the provider answered {status}")));
        }
        let bytes = body(response).await.map_err(unavailable)?;
        serde_json::from_slice(&bytes)
            .map_err(|_| unavailable("the provider did not answer with JSON".into()))
    }
}

/// Why a request failed, down to what an operator can fix, such as a name that does not resolve
/// or a certificate from an unknown authority. `reqwest` itself says only "error sending request".
fn cause(e: reqwest::Error) -> String {
    let e = e.without_url();
    let mut root: &dyn std::error::Error = &e;
    while let Some(source) = root.source() {
        root = source;
    }
    let root = root.to_string();
    let said = e.to_string();
    if root == said {
        said
    } else {
        format!("{said}: {root}")
    }
}

/// Carry one of `oauth2`'s requests, without redirects and with a bounded answer.
async fn send(http: reqwest::Client, request: HttpRequest) -> Result<HttpResponse, ExchangeFailed> {
    let failed = |e: reqwest::Error| ExchangeFailed(cause(e));
    let request = reqwest::Request::try_from(request).map_err(failed)?;
    let mut response = http.execute(request).await.map_err(failed)?;
    let mut answer = oauth2::http::Response::new(Vec::new());
    *answer.status_mut() = response.status();
    *answer.headers_mut() = std::mem::take(response.headers_mut());
    *answer.body_mut() = body(response).await.map_err(ExchangeFailed)?;
    Ok(answer)
}

/// The CSRF token of a session: derived one way, so a page that reads it cannot get the session.
fn csrf_token(session: &str) -> String {
    hash(&["csrf", session])
}

/// The keys this build can read. A provider may publish others beside them, such as for
/// encryption or a newer curve, and one of those must not hide the rest.
fn usable_keys(document: Value) -> JwkSet {
    let keys = document
        .get("keys")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|key| key.get("use").and_then(Value::as_str) != Some("enc"))
        .filter_map(|key| serde_json::from_value(key.clone()).ok())
        .collect();
    JwkSet { keys }
}

/// The key a token names, or the provider's only key when the token names none.
fn signing_key<'a>(keys: &'a JwkSet, kid: Option<&str>) -> Option<&'a jsonwebtoken::jwk::Jwk> {
    match (kid, keys.keys.as_slice()) {
        (Some(kid), _) => keys.find(kid),
        (None, [only]) => Some(only),
        (None, _) => None,
    }
}

/// A response's body, up to a size no honest answer reaches.
async fn body(mut response: reqwest::Response) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(cause)? {
        if chunk.len() > MAX_RESPONSE - bytes.len() {
            return Err("the provider's answer is too large".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    fn config(issuer: &str) -> SignInConfig {
        SignInConfig {
            protocol: Protocol::OpenIdConnect,
            issuer: issuer.into(),
            client_id: "portal".into(),
            client_secret: Some("s3cret".into()),
            public_url: "https://portal.example".into(),
            scopes: Vec::new(),
            subject_claim: "email".into(),
            subject_external_id: None,
            session_ttl: DEFAULT_SESSION_TTL,
        }
    }

    fn sign_in(config: SignInConfig) -> Result<SignIn, String> {
        SignIn::new(config, Box::<MemorySessions>::default())
    }

    /// Serve a discovery document and whatever `keys` holds, counting how often keys are read.
    async fn provider(keys: Arc<Mutex<(Value, usize)>>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let issuer = format!("http://{}", listener.local_addr().unwrap());
        let base = issuer.clone();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut request = [0; 2048];
                let read = socket.read(&mut request).await.unwrap_or(0);
                let answer = if request[..read].starts_with(b"GET /jwks") {
                    let mut keys = keys.lock().unwrap();
                    keys.1 += 1;
                    keys.0.to_string()
                } else {
                    serde_json::json!({"issuer": base, "jwks_uri": format!("{base}/jwks"),
                        "authorization_endpoint": format!("{base}/a"),
                        "token_endpoint": format!("{base}/t")})
                    .to_string()
                };
                let head = format!(
                    "HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: {}\r\n\r\n",
                    answer.len()
                );
                let _ = socket.write_all((head + &answer).as_bytes()).await;
            }
        });
        issuer
    }

    fn token(issuer: &str, nonce: &str) -> String {
        let pem = include_bytes!("../tests/fixtures/test-rsa.pem");
        let mut header = jsonwebtoken::Header::new(Algorithm::RS256);
        header.kid = Some("test-rsa".into());
        let exp = jsonwebtoken::get_current_timestamp() + 60;
        let claims =
            serde_json::json!({"iss": issuer, "aud": "portal", "exp": exp, "nonce": nonce});
        let key = jsonwebtoken::EncodingKey::from_rsa_pem(pem).unwrap();
        jsonwebtoken::encode(&header, &claims, &key).unwrap()
    }

    #[tokio::test]
    async fn a_key_the_provider_rotated_in_is_fetched_once_and_not_on_demand() {
        let good: Value =
            serde_json::from_str(include_str!("../tests/fixtures/test-jwks.json")).unwrap();
        // An unreadable key beside the good ones must not hide them.
        let mut rotated = good.clone();
        let unknown = serde_json::json!({"kty": "FUTURE", "kid": "test-rsa-2"});
        rotated["keys"].as_array_mut().unwrap().insert(0, unknown);
        let keys = Arc::new(Mutex::new((serde_json::json!({"keys": []}), 0)));
        let issuer = provider(keys.clone()).await;
        let s = sign_in(config(&issuer)).unwrap();
        let nonce = random_token();
        let jwt = token(&issuer, &nonce);
        let fresh = s.provider().await.unwrap();
        // Tokens with made-up key ids cannot make the portal hammer the provider.
        for _ in 0..3 {
            assert!(
                s.id_token_claims(fresh.clone(), &jwt, &nonce)
                    .await
                    .is_err()
            );
        }
        assert_eq!(keys.lock().unwrap().1, 1);

        keys.lock().unwrap().0 = rotated;
        let old = Arc::new(Provider {
            metadata: fresh.metadata.clone(),
            keys: usable_keys(Value::Null),
            fetched: Instant::now().checked_sub(KEY_REFRESH_INTERVAL).unwrap(),
        });
        *s.provider.lock().await = Some(Cached::Ready(old.clone()));
        assert!(s.id_token_claims(old, &jwt, &nonce).await.is_ok());
        assert_eq!(keys.lock().unwrap().1, 2);
    }

    #[test]
    fn a_configuration_that_would_leak_or_never_work_is_refused() {
        assert!(sign_in(config("https://id.example/realms/acme")).is_ok());
        assert!(sign_in(config("http://127.0.0.1:9000")).is_ok());
        for issuer in [
            "",
            "http://id.example",
            "id.example",
            "https://user:pw@id.example",
        ] {
            assert!(sign_in(config(issuer)).is_err(), "{issuer}");
        }
        for public_url in [
            "",
            "http://portal.example",
            "https://portal.example/seikika",
            "https://portal.example/?a",
            "http://localhost.evil.example",
        ] {
            let config = SignInConfig {
                public_url: public_url.into(),
                ..config("https://id.example")
            };
            assert!(sign_in(config).is_err(), "{public_url}");
        }
        assert!(!format!("{:?}", config("https://id.example")).contains("s3cret"));
    }

    #[tokio::test]
    async fn a_session_ends_with_its_time_and_with_what_it_was_verified_against() {
        #[derive(Clone, Default)]
        struct Shared(Arc<MemorySessions>);
        #[async_trait::async_trait]
        impl SessionStore for Shared {
            async fn create(&self, hash: &str, subject: &str, until: u64) -> Result<(), String> {
                self.0.create(hash, subject, until).await
            }
            async fn subject(&self, hash: &str) -> Result<Option<String>, String> {
                self.0.subject(hash).await
            }
            async fn delete(&self, hash: &str) -> Result<(), String> {
                self.0.delete(hash).await
            }
        }
        let store = Shared::default();
        let with = |config| SignIn::new(config, Box::new(store.clone())).unwrap();
        let base = config("https://id.example");
        let session = with(base.clone()).open("ana").await.unwrap();
        let subject = with(base.clone()).session_subject(&session.token).await;
        assert_eq!(subject.unwrap().as_deref(), Some("ana"));
        // What is stored signs nobody in.
        let stored: Vec<String> = store.0.0.lock().unwrap().keys().cloned().collect();
        assert_ne!(stored[0], session.token);
        let replayed = with(base.clone()).session_subject(&stored[0]).await;
        assert_eq!(replayed.unwrap(), None);
        for changed in [
            config("https://other.example"),
            SignInConfig {
                client_id: "other".into(),
                ..base.clone()
            },
            SignInConfig {
                subject_claim: "sub".into(),
                ..base.clone()
            },
            SignInConfig {
                subject_external_id: Some("idp".into()),
                ..base.clone()
            },
        ] {
            let found = with(changed).session_subject(&session.token).await;
            assert_eq!(found.unwrap(), None);
        }
        store.create("past", "ana", 1).await.unwrap();
        assert_eq!(store.subject("past").await.unwrap(), None);
    }
}
