//! Authentication: IAP-style and OIDC JWTs (RS256 and ES256) against a JWKS file, issuer and
//! audience checks, expiry, PATs and dev headers.

use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use seikika_authz::authn::{
    AuthConfig, AuthError, Authenticator, Grant, Holder, Limits, Mode, PatLookup, Scope,
    parse_static_pats, pat_hash, unix_seconds,
};
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;

fn fixture(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
        .display()
        .to_string()
}

fn config(mode: Mode) -> AuthConfig {
    AuthConfig {
        mode,
        jwks: Some(format!("file://{}", fixture("test-jwks.json"))),
        issuer: Some("https://cloud.google.com/iap".into()),
        audience: Some("/projects/1/global/backendServices/2".into()),
        subject_claim: "email".into(),
        subject_external_id: None,
        static_pats: HashMap::from([
            (pat_hash("tbx_alice"), "alice".to_owned()),
            (pat_hash("tbx_reader"), "reader".to_owned()),
            (pat_hash("tbx_lapsed"), "reader".to_owned()),
        ]),
        pat_limits: HashMap::from([
            (
                pat_hash("tbx_reader"),
                Limits {
                    scope: Some(Scope::ReportRead),
                    expires_at: Some(4_102_444_800),
                },
            ),
            (
                pat_hash("tbx_lapsed"),
                Limits {
                    scope: Some(Scope::ReportRead),
                    expires_at: Some(946_684_800),
                },
            ),
        ]),
        pat_errors: Vec::new(),
    }
}

fn token(alg: Algorithm, kid: &str, pem: &str, claims: serde_json::Value) -> String {
    let pem = std::fs::read(fixture(pem)).unwrap();
    let key = match alg {
        Algorithm::RS256 => EncodingKey::from_rsa_pem(&pem).unwrap(),
        _ => EncodingKey::from_ec_pem(&pem).unwrap(),
    };
    let mut h = Header::new(alg);
    h.kid = Some(kid.into());
    encode(&h, &claims, &key).unwrap()
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn headers<'a>(pairs: &'a [(&'a str, String)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| {
        pairs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.clone())
    }
}

#[tokio::test]
async fn iap_jwt_es256_is_verified() {
    let a = Authenticator::new(config(Mode::IapGoogle), None);
    let claims = json!({"email": "alice@acme.example", "iss": "https://cloud.google.com/iap",
                        "aud": "/projects/1/global/backendServices/2", "exp": now() + 300});
    let t = token(Algorithm::ES256, "test-ec", "test-ec.pem", claims.clone());
    let id = a
        .authenticate(headers(&[("x-goog-iap-jwt-assertion", t)]))
        .await
        .unwrap();
    assert_eq!(
        (id.subject.as_str(), id.method),
        ("alice@acme.example", "iap")
    );

    let mut wrong_aud = claims.clone();
    wrong_aud["aud"] = json!("other");
    let t = token(Algorithm::ES256, "test-ec", "test-ec.pem", wrong_aud);
    assert!(matches!(
        a.authenticate(headers(&[("x-goog-iap-jwt-assertion", t)]))
            .await,
        Err(AuthError::Invalid(_))
    ));

    let mut expired = claims;
    expired["exp"] = json!(now() - 3600);
    let t = token(Algorithm::ES256, "test-ec", "test-ec.pem", expired);
    assert!(matches!(
        a.authenticate(headers(&[("x-goog-iap-jwt-assertion", t)]))
            .await,
        Err(AuthError::Invalid(_))
    ));
}

#[tokio::test]
async fn oidc_bearer_rs256_and_rejections() {
    let a = Authenticator::new(config(Mode::Oidc), None);
    let claims = json!({"email": "bob@acme.example", "iss": "https://cloud.google.com/iap",
                        "aud": "/projects/1/global/backendServices/2", "exp": now() + 300});
    let t = token(Algorithm::RS256, "test-rsa", "test-rsa.pem", claims);
    let id = a
        .authenticate(headers(&[("authorization", format!("Bearer {t}"))]))
        .await
        .unwrap();
    assert_eq!(
        (id.subject.as_str(), id.method),
        ("bob@acme.example", "oidc")
    );
    // Tampered signature.
    let bad = format!("{}x", &t[..t.len() - 1]);
    assert!(matches!(
        a.authenticate(headers(&[("authorization", format!("Bearer {bad}"))]))
            .await,
        Err(AuthError::Invalid(_))
    ));
    // Dev header is ignored outside dev mode.
    assert_eq!(
        a.authenticate(headers(&[("x-seikika-user", "mallory".into())]))
            .await,
        Err(AuthError::Missing)
    );
}

#[tokio::test]
async fn pats_and_dev_headers() {
    let a = Authenticator::new(config(Mode::Dev), None);
    let id = a
        .authenticate(headers(&[("authorization", "Bearer tbx_alice".into())]))
        .await
        .unwrap();
    assert_eq!((id.subject.as_str(), id.method), ("alice", "pat"));
    assert!(matches!(
        a.authenticate(headers(&[("authorization", "Bearer tbx_nope".into())]))
            .await,
        Err(AuthError::Invalid(_))
    ));
    let id = a
        .authenticate(headers(&[("x-seikika-user", "erin".into())]))
        .await
        .unwrap();
    assert_eq!(id.method, "dev");
    assert_eq!(a.authenticate(headers(&[])).await, Err(AuthError::Missing));
}

#[tokio::test]
async fn token_mode_accepts_pats_and_ignores_the_dev_header() {
    let a = Authenticator::new(config(Mode::Token), None);
    let id = a
        .authenticate(headers(&[("authorization", "Bearer tbx_alice".into())]))
        .await
        .unwrap();
    assert_eq!((id.subject.as_str(), id.method), ("alice", "pat"));
    assert_eq!(
        a.authenticate(headers(&[("x-seikika-user", "mallory".into())]))
            .await,
        Err(AuthError::Missing)
    );
    assert!(matches!(
        a.authenticate(headers(&[(
            "authorization",
            "Bearer eyJhbGciOi.x.y".into()
        )]))
        .await,
        Err(AuthError::Invalid(_))
    ));
}

/// A token store that knows one token and can be out of reach.
struct Stored {
    reachable: bool,
}

#[async_trait::async_trait]
impl PatLookup for Stored {
    async fn grant_for(&self, hash: &str) -> Result<Option<Grant>, String> {
        if !self.reachable {
            return Err("pool timed out while waiting for an open connection".into());
        }
        Ok((hash == pat_hash("tbx_stored")).then(|| Grant {
            subject: "carol".into(),
            limits: Limits::default(),
            holder: None,
        }))
    }
    async fn without_holder(&self) -> Result<Vec<(String, String)>, String> {
        Ok(Vec::new())
    }
    async fn hold(&self, _: &str, _: &Holder) -> Result<(), String> {
        Ok(())
    }
}

#[tokio::test]
async fn a_token_store_out_of_reach_is_unavailable_not_a_refusal() {
    let bearer = |t: &str| [("authorization", format!("Bearer {t}"))];
    let (stored, unknown, fixed) = (
        bearer("tbx_stored"),
        bearer("tbx_unknown"),
        bearer("tbx_alice"),
    );
    let up = Authenticator::new(
        config(Mode::Token),
        Some(Box::new(Stored { reachable: true })),
    );
    assert_eq!(
        up.authenticate(headers(&stored)).await.unwrap().subject,
        "carol"
    );
    assert!(matches!(
        up.authenticate(headers(&unknown)).await,
        Err(AuthError::Invalid(_))
    ));
    // A parent that read 401 here would withdraw the child's publication; this must be a 503.
    let down = Authenticator::new(
        config(Mode::Token),
        Some(Box::new(Stored { reachable: false })),
    );
    assert!(matches!(
        down.authenticate(headers(&stored)).await,
        Err(AuthError::Unavailable(_))
    ));
    // A static token does not need the store.
    assert_eq!(
        down.authenticate(headers(&fixed)).await.unwrap().subject,
        "alice"
    );
}

#[tokio::test]
async fn jwt_requires_explicit_trust_boundaries_and_both_claims() {
    let claims = json!({"email":"bob@example.test","iss":"https://cloud.google.com/iap",
        "aud":"/projects/1/global/backendServices/2","exp":now()+300});
    for field in ["issuer", "audience", "iss", "aud"] {
        let mut cfg = config(Mode::Oidc);
        let mut payload = claims.clone();
        match field {
            "issuer" => cfg.issuer = None,
            "audience" => cfg.audience = None,
            claim => {
                payload.as_object_mut().unwrap().remove(claim);
            }
        }
        let signed = token(Algorithm::RS256, "test-rsa", "test-rsa.pem", payload);
        assert!(
            Authenticator::new(cfg, None)
                .verify_jwt(&signed)
                .await
                .is_err(),
            "{field}"
        );
    }
}

#[tokio::test]
async fn oidc_honors_the_issuers_email_verification_result() {
    let auth = Authenticator::new(config(Mode::Oidc), None);
    for (verified, accepted) in [
        (json!(false), false),
        (json!("true"), false),
        (json!(true), true),
    ] {
        let claims = json!({"email":"bob@example.test","email_verified":verified,"iss":"https://cloud.google.com/iap","aud":"/projects/1/global/backendServices/2","exp":now()+300});
        let jwt = token(Algorithm::RS256, "test-rsa", "test-rsa.pem", claims);
        assert_eq!(auth.verify_jwt(&jwt).await.is_ok(), accepted);
    }
}

#[tokio::test]
async fn a_scoped_token_carries_its_limits_and_an_expired_one_is_refused() {
    let a = Authenticator::new(config(Mode::Token), None);
    let id = a
        .authenticate(headers(&[("authorization", "Bearer tbx_reader".into())]))
        .await
        .unwrap();
    assert_eq!(id.limits.scope, Some(Scope::ReportRead));
    assert_eq!(id.limits.expires_at, Some(4_102_444_800));
    let alice = a
        .authenticate(headers(&[("authorization", "Bearer tbx_alice".into())]))
        .await
        .unwrap();
    assert_eq!(alice.limits, Limits::default());
    assert!(matches!(
        a.authenticate(headers(&[("authorization", "Bearer tbx_lapsed".into())]))
            .await,
        Err(AuthError::Expired(_))
    ));
}

#[test]
fn report_read_allows_reading_the_report_and_nothing_else() {
    let s = Scope::ReportRead;
    assert!(s.allows("GET", "/v1/views/report"));
    assert!(s.allows("HEAD", "/v1/views/report/children/{key}"));
    assert!(!s.allows("POST", "/v1/views/report"));
    assert!(!s.allows("GET", "/v1/entities/{id}"));
    assert!(!s.allows("POST", "/v1/native"));
    assert!(!s.allows("POST", "/mcp"));
}

#[test]
fn static_tokens_take_a_scope_and_an_expiry_and_a_bad_entry_is_named_not_shown() {
    let (pats, limits, errors) = parse_static_pats(
        "alice=tbx_a, reader=tbx_r;scope=report:read;expires=2027-01-01T00:00:00Z",
    );
    assert_eq!((pats.len(), errors.len()), (2, 0));
    assert_eq!(
        limits.get(&pat_hash("tbx_r")),
        Some(&Limits {
            scope: Some(Scope::ReportRead),
            expires_at: Some(1_798_761_600)
        })
    );
    for bad in [
        "r=tbx_r;scope=write",
        "r=tbx_r;expires=2027-02-30T00:00:00Z",
        "r=tbx_r;expires=tomorrow",
        "r=tbx_r;colour=blue",
        "tbx_r",
        "r=tb_r",
    ] {
        let (_, _, errors) = parse_static_pats(bad);
        let e = errors.first().unwrap();
        assert!(
            e.starts_with("SEIKIKA_PATS entry 1:") && !e.contains("tbx_r"),
            "{bad}: {e}"
        );
        let config = AuthConfig {
            pat_errors: errors.clone(),
            ..config(Mode::Token)
        };
        assert_eq!(
            config.validate().as_ref(),
            Err(e),
            "a bad entry stops the server"
        );
    }
}

#[test]
fn an_external_id_is_never_built_from_an_email() {
    let with = |claim: &str| {
        AuthConfig {
            subject_claim: claim.into(),
            subject_external_id: Some("idp".into()),
            ..config(Mode::Oidc)
        }
        .validate_beside(true)
    };
    assert!(with("email").unwrap_err().contains("SEIKIKA_SUBJECT_CLAIM"));
    let plain = config(Mode::Oidc).validate_beside(true);
    assert_eq!(with("oid"), plain);
}

#[test]
fn utc_instants_convert_to_unix_seconds() {
    assert_eq!(unix_seconds("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(unix_seconds("2000-02-29T12:00:00Z"), Some(951_825_600));
    assert_eq!(unix_seconds("2100-02-29T00:00:00Z"), None);
    assert_eq!(unix_seconds("2027-01-01T00:00:00+01:00"), None);
}

fn bearer(token: &str) -> impl Fn(&str) -> Option<String> + '_ {
    move |h: &str| (h == "authorization").then(|| format!("Bearer {token}"))
}

#[tokio::test]
async fn a_surface_credential_reads_as_the_caller_until_its_response_ends() {
    // Any mode: a surface credential is core's own, not the deployment's sign-in.
    for mode in [Mode::IapGoogle, Mode::Oidc, Mode::Token, Mode::Dev] {
        let a = Authenticator::new(config(mode.clone()), None);
        let d = a
            .delegate("user:ada@acme.example", std::time::Duration::from_secs(60))
            .unwrap();
        assert!(d.token().starts_with("tbs_") && d.token().len() == 68);
        let id = a.authenticate(bearer(d.token())).await.unwrap();
        assert_eq!(id.subject, "user:ada@acme.example", "{mode:?}");
        assert_eq!(id.method, "surface");
        assert_eq!(id.limits.scope, Some(Scope::Read));
        assert!(id.limits.expires_at.is_some());
        assert_eq!(a.delegations_live(), 1);

        let token = d.token().to_owned();
        drop(d);
        assert_eq!(a.delegations_live(), 0);
        assert!(matches!(
            a.authenticate(bearer(&token)).await,
            Err(AuthError::Invalid(_))
        ));
    }
}

#[tokio::test]
async fn a_surface_credential_cannot_be_guessed_or_reused_across_authenticators() {
    let a = Authenticator::new(config(Mode::Token), None);
    let b = Authenticator::new(config(Mode::Token), None);
    let d = a
        .delegate("user:ada", std::time::Duration::from_secs(60))
        .unwrap();
    let e = a
        .delegate("user:ada", std::time::Duration::from_secs(60))
        .unwrap();
    assert_ne!(d.token(), e.token());
    assert!(b.authenticate(bearer(d.token())).await.is_err());
    assert!(a.authenticate(bearer("tbs_00")).await.is_err());
}

#[test]
fn the_read_scope_reads_v1_asks_for_refreshes_and_uses_surfaces() {
    let read = Scope::parse("read").unwrap();
    assert_eq!(read.name(), "read");
    for (method, route, allowed) in [
        ("GET", "/v1/entities", true),
        ("HEAD", "/v1/entities/{id}", true),
        ("GET", "/v1/views/report", true),
        ("POST", "/v1/entities/{id}/refresh", true),
        ("GET", "/v1/connectors/{name}/commands", false),
        ("GET", "/v1/connectors/{name}/records", false),
        ("GET", "/v1/audit", false),
        ("POST", "/v1/ingest", false),
        ("PUT", "/v1/entities/{id}/native/{field}", false),
        ("POST", "/v1/actions/{name}/runs", false),
        ("POST", "/mcp", false),
        ("GET", "/x/{name}/{*path}", true),
        ("POST", "/x/{name}/{*path}", true),
        ("GET", "/e/{id}", false),
        ("GET", "", false),
    ] {
        assert_eq!(read.allows(method, route), allowed, "{method} {route}");
    }
}

#[test]
fn a_token_to_export_the_audit_log_opens_nothing_else() {
    let audit = Scope::parse("audit:read").unwrap();
    assert!(audit.allows("GET", "/v1/audit"));
    for (method, route) in [
        ("POST", "/v1/audit"),
        ("GET", "/v1/entities"),
        ("GET", "/v1/me"),
        ("POST", "/mcp"),
        ("GET", "/x/{name}/{*path}"),
    ] {
        assert!(!audit.allows(method, route), "{method} {route}");
    }
}

#[test]
fn shared_login_uses_https_or_a_local_file_for_keys() {
    let mut cfg = config(Mode::Oidc);
    for (url, accepted) in [
        ("http://issuer.test/keys", false),
        ("https://issuer.test/keys", true),
        ("file:///etc/portal/keys.json", true),
        ("file://relative", false),
    ] {
        cfg.jwks = Some(url.into());
        assert_eq!(cfg.validate().is_ok(), accepted);
    }
}

#[tokio::test]
async fn signing_key_outages_are_distinct_from_invalid_credentials() {
    let mut cfg = config(Mode::Oidc);
    cfg.jwks = Some("file:///missing-test-provider/keys.json".into());
    let auth = Authenticator::new(cfg, None);
    let signed = token(
        Algorithm::RS256,
        "test-rsa",
        "test-rsa.pem",
        json!({"exp":now()+300}),
    );
    assert!(matches!(
        auth.authenticate(headers(&[("authorization", format!("Bearer {signed}"))]))
            .await,
        Err(AuthError::Unavailable(_))
    ));
}

#[tokio::test]
async fn portal_honors_the_start_of_a_signed_validity_window() {
    let auth = Authenticator::new(config(Mode::Oidc), None);
    for (offset, accepted) in [(0, true), (600, false)] {
        let claims = json!({"email":"test@example.test","iss":"https://cloud.google.com/iap","aud":"/projects/1/global/backendServices/2","exp":now()+1200,"nbf":now()+offset});
        let signed = token(Algorithm::RS256, "test-rsa", "test-rsa.pem", claims);
        assert_eq!(auth.verify_jwt(&signed).await.is_ok(), accepted);
    }
}
