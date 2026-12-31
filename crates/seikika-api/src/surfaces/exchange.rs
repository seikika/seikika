//! JWT exchange at a configured surface mount. These tokens are accepted only by the proxy.

use super::problem;
use aws_lc_rs::hmac;
use axum::{
    Json,
    extract::Request,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use jsonwebtoken::{
    Algorithm, DecodingKey, EncodingKey, Header, Validation, get_current_timestamp,
};
use seikika_authz::authn::{Identity, Limits};
use seikika_model::manifest::SurfaceTokenExchange;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

const TOKEN_TYPE: &str = "seikika-surface+jwt";
const TTL: u64 = 300;
const MAX_CREDENTIAL_BODY: usize = 4 * 1024;
const CREDENTIAL_BODY_TIMEOUT: Duration = Duration::from_secs(10);

pub(super) struct Exchange {
    client_id: String,
    client_hash: hmac::Tag,
    proof_key: hmac::Key,
    encoded: EncodingKey,
    decoded: DecodingKey,
    audience: String,
    user: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Credentials {
    client_id: String,
    client_secret: String,
}

#[derive(Serialize, Deserialize)]
struct Claims {
    aud: String,
    sub: String,
    iat: u64,
    exp: u64,
}

impl Exchange {
    /// Resolve the enrolled machine secret and derive a signing key for this mount.
    pub fn from_config(
        portal: &str,
        mount: &str,
        config: &SurfaceTokenExchange,
    ) -> Result<Self, &'static str> {
        let resolved = crate::connectors::resolve_config(
            mount,
            &json!({
                "clientSecret": config.client_secret, "signingKey": config.signing_key,
            }),
        );
        let secret = required(&resolved, "clientSecret")?;
        let signing = required(&resolved, "signingKey")?;
        let proof_key = hmac::Key::new(hmac::HMAC_SHA256, signing.as_bytes());
        let client_hash = hmac::sign(&proof_key, secret.as_bytes());
        if hmac::verify(&proof_key, signing.as_bytes(), client_hash.as_ref()).is_ok() {
            return Err("surface token exchange requires distinct client and signing secrets");
        }
        let audience = format!("seikika:surface:{portal}/{mount}");
        // Either secret's rotation invalidates tokens. Bind an independent key to each mount.
        let material = json!([
            "seikika-surface-exchange-v1",
            audience,
            config.client_id,
            config.user,
            secret
        ]);
        let key = hmac::sign(&proof_key, material.to_string().as_bytes());
        Ok(Self {
            client_id: config.client_id.clone(),
            client_hash,
            proof_key,
            encoded: EncodingKey::from_secret(key.as_ref())
                .map_err(|_| "invalid surface signing key")?,
            decoded: DecodingKey::from_secret(key.as_ref())
                .map_err(|_| "invalid surface signing key")?,
            audience,
            user: config.user.clone(),
        })
    }

    /// Exchange valid machine credentials for a short-lived bearer token.
    pub async fn issue(&self, req: Request) -> Response {
        if !req
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("application/json"))
        {
            return exchange_error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "json_required");
        }
        // This route is public and needs only two short strings. Read it under a separate
        // budget from the larger bodies proxied to an authenticated surface.
        let body = match tokio::time::timeout(
            CREDENTIAL_BODY_TIMEOUT,
            axum::body::to_bytes(req.into_body(), MAX_CREDENTIAL_BODY),
        )
        .await
        {
            Ok(Ok(body)) => body,
            Ok(Err(_)) => {
                return exchange_error(StatusCode::PAYLOAD_TOO_LARGE, "request_too_large");
            }
            Err(_) => return exchange_error(StatusCode::REQUEST_TIMEOUT, "request_timeout"),
        };
        let Ok(fields) = serde_json::from_slice::<Credentials>(&body) else {
            return exchange_error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_credentials_body");
        };
        if fields.client_id != self.client_id
            || hmac::verify(
                &self.proof_key,
                fields.client_secret.as_bytes(),
                self.client_hash.as_ref(),
            )
            .is_err()
        {
            return exchange_error(StatusCode::UNAUTHORIZED, "invalid_credentials");
        }
        crate::audit::identified(&self.as_user(None));
        let now = get_current_timestamp();
        let mut header = Header::new(Algorithm::HS256);
        header.typ = Some(TOKEN_TYPE.into());
        let claims = Claims {
            aud: self.audience.clone(),
            sub: self.user.clone(),
            iat: now,
            exp: now + TTL,
        };
        let Ok(token) = jsonwebtoken::encode(&header, &claims, &self.encoded) else {
            return exchange_error(StatusCode::SERVICE_UNAVAILABLE, "credentials_unavailable");
        };
        (
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({"ok":true,"accessToken":token,"expiresIn":TTL,"tokenType":"Bearer"})),
        )
            .into_response()
    }

    /// Resolve a valid, unexpired token to the enrolled portal identity.
    pub fn identity(&self, token: &str) -> Option<Identity> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_audience(&[&self.audience]);
        validation.set_required_spec_claims(&["exp", "aud", "sub"]);
        validation.leeway = 0;
        let claims = jsonwebtoken::decode::<Claims>(token, &self.decoded, &validation)
            .ok()?
            .claims;
        let now = get_current_timestamp();
        if claims.sub != self.user
            || claims.iat > now
            || claims.exp <= now
            || claims.exp.saturating_sub(claims.iat) != TTL
        {
            return None;
        }
        Some(self.as_user(Some(claims.exp)))
    }

    fn as_user(&self, expires_at: Option<u64>) -> Identity {
        Identity {
            subject: self.user.clone(),
            method: "surface",
            limits: Limits {
                expires_at,
                ..Limits::default()
            },
            holder: None,
        }
    }
}

pub(super) fn surface_bearer(headers: &axum::http::HeaderMap) -> Option<&str> {
    let token = headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")?;
    let header = jsonwebtoken::decode_header(token).ok()?;
    (header.typ.as_deref() == Some(TOKEN_TYPE)).then_some(token)
}

fn required<'a>(value: &'a Value, key: &str) -> Result<&'a str, &'static str> {
    value[key]
        .as_str()
        .map(str::trim)
        .filter(|s| s.len() >= 32)
        .ok_or("surface token exchange needs two resolved secrets of at least 32 bytes")
}

pub(super) fn invalid() -> Response {
    problem(
        StatusCode::UNAUTHORIZED,
        "invalid-credentials",
        "invalid surface access token",
    )
}

fn exchange_error(status: StatusCode, code: &'static str) -> Response {
    (
        status,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"ok":false,"error":code,"message":"Surface token exchange refused"})),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_current_tokens_for_the_configured_subject_and_mount_resolve() {
        let proof_key = hmac::Key::new(hmac::HMAC_SHA256, b"test");
        let signing = hmac::sign(&proof_key, b"test-signing");
        let exchange = Exchange {
            client_id: "fixture".into(),
            client_hash: hmac::sign(&proof_key, b"test-client"),
            proof_key,
            encoded: EncodingKey::from_secret(signing.as_ref()).unwrap(),
            decoded: DecodingKey::from_secret(signing.as_ref()).unwrap(),
            audience: "seikika:surface:example/port".into(),
            user: "user:reader".into(),
        };
        let now = get_current_timestamp();
        let token = |audience: &str, user: &str, iat, exp| {
            let claims = Claims {
                aud: audience.into(),
                sub: user.into(),
                iat,
                exp,
            };
            jsonwebtoken::encode(&Header::new(Algorithm::HS256), &claims, &exchange.encoded)
                .unwrap()
        };
        let valid = token(&exchange.audience, &exchange.user, now, now + TTL);
        assert_eq!(exchange.identity(&valid).unwrap().subject, exchange.user);
        for invalid in [
            token(&exchange.audience, &exchange.user, now - TTL, now),
            token(&exchange.audience, &exchange.user, now, now + TTL + 1),
            token(&exchange.audience, "user:other", now, now + TTL),
            token(
                "seikika:surface:example/other",
                &exchange.user,
                now,
                now + TTL,
            ),
        ] {
            assert!(exchange.identity(&invalid).is_none());
        }
    }
}
