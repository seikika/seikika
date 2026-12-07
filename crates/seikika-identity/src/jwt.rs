//! OIDC ID tokens: RS256 only, keys from the issuer's JWKS found by OpenID discovery (RFC 8725
//! §3.1: the algorithm is fixed here, never taken from the token). HTTPS only, except to this
//! machine, so tests can stand in for an issuer.

use aws_lc_rs::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};
use serde_json::{Map, Value};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How far clocks may disagree.
const LEEWAY: u64 = 60;
const LIMIT: usize = 1024 * 1024;

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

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
        .map(|h| h.rsplit_once(':').map_or(h, |(h, _)| h))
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

/// GET a URL with an optional bearer token; JSON, at most 1 MiB. Runs on its own thread, so it
/// works from inside or outside an async runtime.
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
                let resp = req
                    .send()
                    .await
                    .map_err(|e| format!("{url}: {}", chain(&e)))?;
                if !resp.status().is_success() {
                    return Err(format!("{url} answered {}", resp.status()));
                }
                let bytes = resp.bytes().await.map_err(|e| format!("{url}: {e}"))?;
                if bytes.len() > LIMIT {
                    return Err(format!("{url} answered more than {LIMIT} bytes"));
                }
                serde_json::from_slice(&bytes).map_err(|e| format!("{url}: {e}"))
            })
        })
        .join()
        .map_err(|_| "the HTTP thread panicked".to_owned())?
    })
}

/// Strict base64url without padding (RFC 7515 §2).
pub(crate) fn b64url(s: &str) -> Result<Vec<u8>, String> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        } as u32)
    };
    if s.len() % 4 == 1 {
        return Err("bad base64url length".into());
    }
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    for chunk in s.as_bytes().chunks(4) {
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= value(*c).ok_or("bad base64url character")? << (18 - 6 * i);
        }
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
        // Reject non-canonical encodings: the unused low bits must be zero.
        let unused = match chunk.len() {
            2 => n & 0xffff,
            3 => n & 0xff,
            _ => 0,
        };
        if unused != 0 {
            return Err("non-canonical base64url".into());
        }
    }
    Ok(out)
}

fn object(bytes: &[u8], what: &str) -> Result<Map<String, Value>, String> {
    match serde_json::from_slice(bytes) {
        Ok(Value::Object(m)) => Ok(m),
        _ => Err(format!("the token's {what} is not a JSON object")),
    }
}

/// The issuer's signing keys, found through its OpenID configuration. The `jwks_uri` must be on
/// the issuer's own host.
pub(crate) fn jwks(issuer: &str) -> Result<Vec<Value>, String> {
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
    let keys = get_json(uri, None)?;
    keys["keys"]
        .as_array()
        .cloned()
        .ok_or_else(|| "the JWKS has no keys".to_owned())
}

/// Verify an RS256 token from `issuer` for `audience`, now, against `keys`; return its claims.
pub(crate) fn verify(
    token: &str,
    issuer: &str,
    audience: &str,
    keys: &[Value],
    at: u64,
) -> Result<Map<String, Value>, String> {
    let parts: Vec<&str> = token.split('.').collect();
    let [h, p, s] = parts.as_slice() else {
        return Err("the token is not a compact JWS".into());
    };
    let header = object(&b64url(h)?, "header")?;
    if header.get("alg").and_then(Value::as_str) != Some("RS256") {
        return Err("the token is not RS256".into());
    }
    if header.contains_key("crit") {
        return Err("the token has critical header parameters".into());
    }
    let kid = header.get("kid").and_then(Value::as_str);
    let key = keys
        .iter()
        .find(|k| {
            k["kty"] == "RSA"
                && k.get("kid").and_then(Value::as_str) == kid
                && k.get("use").is_none_or(|u| u == "sig")
                && k.get("alg").is_none_or(|a| a == "RS256")
        })
        .ok_or("no key in the issuer's JWKS matches the token")?;
    let n = b64url(key["n"].as_str().ok_or("a JWKS key has no n")?)?;
    let e = b64url(key["e"].as_str().ok_or("a JWKS key has no e")?)?;
    let signature = b64url(s)?;
    RsaPublicKeyComponents { n: &n, e: &e }
        .verify(
            &RSA_PKCS1_2048_8192_SHA256,
            format!("{h}.{p}").as_bytes(),
            &signature,
        )
        .map_err(|_| "the token's signature does not verify")?;
    let claims = object(&b64url(p)?, "payload")?;
    if claims.get("iss").and_then(Value::as_str) != Some(issuer) {
        return Err(format!("the token was not issued by {issuer}"));
    }
    let aud_ok = match claims.get("aud") {
        Some(Value::String(a)) => a == audience,
        Some(Value::Array(a)) => a.len() == 1 && a[0] == audience,
        _ => false,
    };
    if !aud_ok {
        return Err(format!("the token's audience is not {audience}"));
    }
    let time = |name: &str| claims.get(name).and_then(Value::as_u64);
    let exp = time("exp").ok_or("the token has no exp")?;
    if exp + LEEWAY < at {
        return Err("the token has expired".into());
    }
    for name in ["nbf", "iat"] {
        if time(name).is_some_and(|t| t > at + LEEWAY) {
            return Err(format!("the token's {name} is in the future"));
        }
    }
    Ok(claims)
}
