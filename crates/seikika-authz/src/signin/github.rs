//! Sign-in with a GitHub.com account.
//!
//! GitHub sends a person no ID token. The portal exchanges the code itself and asks GitHub's API
//! whose token it got, so TLS to GitHub vouches for the answer, and PKCE and the state tie it to
//! this browser. The person is GitHub's id for the account and never the username: a username can
//! be given up and then belong to someone else.
//!
//! GitHub gives an account two ids: a number, and the GraphQL node id that Backstage records. The
//! subject holds both, separated by a space, and a catalog `User` may hold either.

use super::{Protocol, SignIn, SignInConfig, SignInError};
use oauth2::{AuthType, TokenResponse};
use serde_json::Value;
use std::time::Duration;

/// What GitHub calls itself in the callback's `iss` (RFC 9207), and the base of its endpoints.
pub const ISSUER: &str = "https://github.com/login/oauth";
const API: &str = "https://api.github.com";
/// Begins the entry of a catalog `User`'s `externalIds` that holds the account's number.
pub const ID_PREFIX: &str = "github-id:";
/// Begins the entry that holds the account's GraphQL node id.
pub const NODE_ID_PREFIX: &str = "github-node-id:";

impl SignInConfig {
    /// Sign-in with GitHub.com accounts, through an OAuth app or a GitHub App. It asks for no
    /// new scope, as the portal only needs to read who the person is.
    pub fn github(
        client_id: String,
        client_secret: Option<String>,
        public_url: String,
        session_ttl: Duration,
    ) -> SignInConfig {
        SignInConfig {
            protocol: Protocol::GitHub { api: API.into() },
            issuer: ISSUER.into(),
            client_id,
            client_secret,
            public_url,
            scopes: Vec::new(),
            subject_claim: "id".into(),
            subject_external_id: None,
            session_ttl,
        }
    }
}

pub(super) fn authorization_endpoint(issuer: &str) -> String {
    format!("{issuer}/authorize")
}

/// Whether a token endpoint's answer is an error. GitHub sends its errors with status 200, where
/// RFC 6749 §5.2 has 400.
pub(super) fn is_error(answer: &[u8]) -> bool {
    serde_json::from_slice::<Value>(answer).is_ok_and(|v| v.get("error").is_some())
}

impl SignIn {
    pub(super) async fn github_subject(
        &self,
        api: &str,
        code: String,
        verifier: String,
    ) -> Result<String, SignInError> {
        let endpoint = format!("{}/access_token", self.config.issuer);
        let tokens = self
            .exchange(endpoint, AuthType::RequestBody, code, verifier)
            .await?;
        let account = self
            .fetch(&format!("{api}/user"), Some(tokens.access_token().secret()))
            .await?;
        if account.get("type").and_then(Value::as_str) != Some("User") {
            return Err(SignInError::Rejected(
                "the GitHub account is not a person's".into(),
            ));
        }
        let number = account
            .get("id")
            .and_then(Value::as_u64)
            .filter(|id| *id > 0)
            .ok_or_else(|| SignInError::Rejected("GitHub sent no account id".into()))?;
        let node = account
            .get("node_id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty() && !id.contains(char::is_whitespace))
            .map(|id| format!(" {NODE_ID_PREFIX}{id}"))
            .unwrap_or_default();
        Ok(format!("{ID_PREFIX}{number}{node}"))
    }
}
