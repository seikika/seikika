//! OIDC ID tokens, verified with `jsonwebtoken`: RS256 only, keys from the issuer's JWKS found
//! by OpenID discovery (RFC 8725 §3.1: the algorithm is fixed here, never taken from the token).
//! Discovery and keys over HTTPS only, except to this machine, so tests can stand in for an
//! issuer.

use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::jwk::{AlgorithmParameters, Jwk, KeyAlgorithm, PublicKeyUse};
use jsonwebtoken::{Algorithm, DecodingKey, Validation};
use serde_json::{Map, Value};
use std::time::Duration;

/// How far clocks may disagree.
const LEEWAY: u64 = 60;
const LIMIT: usize = 1024 * 1024;

pub(crate) fn host(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    (!authority.is_empty() && !authority.contains('@')).then_some(authority)
}

fn loopback(url: &str) -> bool {
    url.strip_prefix("http://")
        .and_then(|_| host(url))
        // A port follows the last colon, unless that colon is inside an IPv6 literal.
        .map(|h| match h.rsplit_once(':') {
            Some((name, port)) if !port.contains(']') => name,
            _ => h,
        })
        .is_some_and(|h| matches!(h, "127.0.0.1" | "localhost" | "[::1]"))
}

/// An error with its causes, which name what failed: a certificate, a proxy, a refused
/// connection.
fn chain(e: &dyn std::error::Error) -> String {
    let mut out = e.to_string();
    let mut cause = e.source();
    while let Some(c) = cause {
        let text = c.to_string();
        if !out.contains(&text) {
            out = format!("{out}: {text}");
        }
        cause = c.source();
    }
    out
}

/// GET a URL with an optional bearer token; JSON, at most 1 MiB, read no further than that. Runs
/// on its own thread, so it works from inside or outside an async runtime.
pub(crate) fn get_json(url: &str, bearer: Option<&str>) -> Result<Value, String> {
    if !url.starts_with("https://") && !loopback(url) {
        return Err(format!("{url} is not HTTPS"));
    }
    let url = url.to_owned();
    let bearer = bearer.map(str::to_owned);
    std::thread::scope(|s| {
        s.spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            rt.block_on(async {
                let mut client = reqwest::Client::builder()
                    .timeout(Duration::from_secs(20))
                    .redirect(reqwest::redirect::Policy::none());
                if loopback(&url) {
                    client = client.no_proxy();
                }
                let client = client.build().map_err(|e| e.to_string())?;
                let mut req = client.get(&url).header("accept", "application/json");
                if let Some(token) = &bearer {
                    req = req.bearer_auth(token);
                }
                let mut resp = req
                    .send()
                    .await
                    .map_err(|e| format!("{url}: {}", chain(&e)))?;
                if !resp.status().is_success() {
                    return Err(format!("{url} answered {}", resp.status()));
                }
                let too_much = || format!("{url} answered more than {LIMIT} bytes");
                if resp.content_length().is_some_and(|n| n > LIMIT as u64) {
                    return Err(too_much());
                }
                let mut bytes = Vec::new();
                while let Some(chunk) = resp.chunk().await.map_err(|e| format!("{url}: {e}"))? {
                    bytes.extend_from_slice(&chunk);
                    if bytes.len() > LIMIT {
                        return Err(too_much());
                    }
                }
                serde_json::from_slice(&bytes).map_err(|e| format!("{url}: {e}"))
            })
        })
        .join()
        .map_err(|_| "the HTTP thread panicked".to_owned())?
    })
}

/// The issuer's signing keys, found through its OpenID configuration. The `jwks_uri` must be on
/// the issuer's own host. Keys this library cannot read (another key type, an unknown algorithm)
/// are skipped, not fatal: an issuer may publish keys for other uses.
pub(crate) fn jwks(issuer: &str) -> Result<Vec<Jwk>, String> {
    let config = get_json(
        &format!(
            "{}/.well-known/openid-configuration",
            issuer.trim_end_matches('/')
        ),
        None,
    )?;
    if config["issuer"].as_str() != Some(issuer) {
        return Err(format!(
            "{issuer}'s OpenID configuration names another issuer"
        ));
    }
    let uri = config["jwks_uri"]
        .as_str()
        .ok_or("the OpenID configuration has no jwks_uri")?;
    if host(uri) != host(issuer) {
        return Err(format!("the jwks_uri {uri} is not on {issuer}'s host"));
    }
    let set = get_json(uri, None)?;
    let keys = set["keys"].as_array().ok_or("the JWKS has no keys")?;
    Ok(keys
        .iter()
        .filter_map(|k| serde_json::from_value(k.clone()).ok())
        .collect())
}

/// Verify an RS256 token from `issuer` for `audience` against `keys`; return its claims.
pub(crate) fn verify(
    token: &str,
    issuer: &str,
    audience: &str,
    keys: &[Jwk],
) -> Result<Map<String, Value>, String> {
    let header = jsonwebtoken::decode_header(token)
        .map_err(|e| format!("the token is not RS256 (its header: {e})"))?;
    if header.alg != Algorithm::RS256 {
        return Err("the token is not RS256".into());
    }
    // RFC 7515 §4.1.11: a recipient must refuse critical parameters it does not understand,
    // and this one understands none.
    if header.crit.is_some() {
        return Err("the token has critical header parameters".into());
    }
    let kid = header.kid.ok_or("the token names no key (kid)")?;
    let key = keys
        .iter()
        .find(|k| {
            k.common.key_id.as_deref() == Some(kid.as_str())
                && matches!(k.algorithm, AlgorithmParameters::RSA(_))
                && k.common
                    .public_key_use
                    .as_ref()
                    .is_none_or(|u| *u == PublicKeyUse::Signature)
                && k.common
                    .key_algorithm
                    .is_none_or(|a| a == KeyAlgorithm::RS256)
        })
        .ok_or("no key in the issuer's JWKS matches the token")?;
    let key = DecodingKey::from_jwk(key).map_err(|e| format!("the issuer's key {kid}: {e}"))?;
    let mut rules = Validation::new(Algorithm::RS256);
    rules.leeway = LEEWAY;
    rules.validate_nbf = true;
    rules.set_issuer(&[issuer]);
    rules.set_audience(&[audience]);
    rules.set_required_spec_claims(&["exp", "iss", "aud"]);
    let data =
        jsonwebtoken::decode::<Map<String, Value>>(token, &key, &rules).map_err(|e| {
            match e.kind() {
                ErrorKind::InvalidSignature => "the token's signature does not verify".to_owned(),
                ErrorKind::ExpiredSignature => "the token has expired".to_owned(),
                ErrorKind::ImmatureSignature => "the token is not valid yet (nbf)".to_owned(),
                ErrorKind::InvalidIssuer => format!("the token was not issued by {issuer}"),
                ErrorKind::InvalidAudience => format!("the token's audience is not {audience}"),
                ErrorKind::MissingRequiredClaim(claim) => format!("the token has no {claim}"),
                _ => format!("the token does not verify: {e}"),
            }
        })?;
    Ok(data.claims)
}
