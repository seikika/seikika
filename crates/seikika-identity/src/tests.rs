use super::*;
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::{KeyPair, KeySize, PublicKeyComponents};
use aws_lc_rs::signature::{KeyPair as _, RSA_PKCS1_SHA256};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jsonwebtoken::get_current_timestamp as now;
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

struct Key {
    pair: KeyPair,
    kid: String,
}

impl Key {
    fn new(kid: &str) -> Self {
        Key {
            pair: KeyPair::generate(KeySize::Rsa2048).unwrap(),
            kid: kid.into(),
        }
    }

    fn jwk(&self) -> Value {
        let c = PublicKeyComponents::<Vec<u8>>::from(self.pair.public_key());
        json!({"kty": "RSA", "kid": self.kid, "use": "sig", "alg": "RS256", "n": b64(&c.n), "e": b64(&c.e)})
    }

    fn sign(&self, header: &Value, claims: &Value) -> String {
        let input = format!(
            "{}.{}",
            b64(header.to_string().as_bytes()),
            b64(claims.to_string().as_bytes())
        );
        let mut sig = vec![0; self.pair.public_modulus_len()];
        self.pair
            .sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                input.as_bytes(),
                &mut sig,
            )
            .unwrap();
        format!("{input}.{}", b64(&sig))
    }

    fn token(&self, claims: &Value) -> String {
        self.sign(
            &json!({"alg": "RS256", "typ": "JWT", "kid": self.kid}),
            claims,
        )
    }
}

/// A stand-in issuer on loopback: discovery, keys, and the Actions token endpoint, which answers
/// with whatever token was last [`Issuer::set`].
struct Issuer {
    url: String,
    token: Arc<Mutex<String>>,
    /// The JWKS it serves, which a test may rotate.
    keys: Arc<Mutex<Vec<Value>>>,
    /// While set, every request is answered with 503.
    down: Arc<std::sync::atomic::AtomicBool>,
    /// Fetches of its keys so far: requests for its OpenID configuration, the first step.
    fetches: Arc<std::sync::atomic::AtomicUsize>,
}

impl Issuer {
    fn start(keys: Vec<Value>) -> Self {
        use std::sync::atomic::Ordering::SeqCst;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let issuer = url.clone();
        let token = Arc::new(Mutex::new(String::new()));
        let served = token.clone();
        let keys = Arc::new(Mutex::new(keys));
        let down = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let fetches = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (set, off, count) = (keys.clone(), down.clone(), fetches.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap_or_default();
                let path = line.split(' ').nth(1).unwrap_or("/").to_owned();
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                }
                let mut s = stream;
                if path.starts_with("/.well-known/openid-configuration") {
                    count.fetch_add(1, SeqCst);
                }
                if off.load(SeqCst) {
                    let _ = write!(
                        s,
                        "HTTP/1.1 503 Service Unavailable\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                    );
                    continue;
                }
                let body = if path.starts_with("/.well-known/openid-configuration") {
                    json!({"issuer": issuer, "jwks_uri": format!("{issuer}/keys")})
                } else if path.starts_with("/keys") {
                    json!({"keys": *set.lock().unwrap()})
                } else {
                    json!({"value": *served.lock().unwrap()})
                };
                let body = body.to_string();
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Issuer {
            url,
            token,
            keys,
            down,
            fetches,
        }
    }

    fn set(&self, token: String) {
        *self.token.lock().unwrap() = token;
    }
}

fn github_claims(issuer: &str, aud: &str) -> Value {
    let now = now();
    json!({
        "iss": issuer, "aud": aud, "iat": now, "nbf": now, "exp": now + 300,
        "repository": "acme/payments", "repository_id": "812345601",
        "ref": "refs/heads/main", "event_name": "push", "run_id": "42", "run_attempt": "1",
        "run_number": "17",
        "workflow_ref": "acme/payments/.github/workflows/seikika.yml@refs/heads/main",
    })
}

type Vars = BTreeMap<String, String>;

fn vars(pairs: &[(&str, &str)]) -> Vars {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn actions(issuer: &Issuer, extra: &[(&str, &str)]) -> Vars {
    let mut v = vars(&[
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_SERVER_URL", "https://github.com"),
        ("ACTIONS_ID_TOKEN_REQUEST_TOKEN", "request-token"),
    ]);
    v.insert(
        "ACTIONS_ID_TOKEN_REQUEST_URL".into(),
        format!("{}/token?api-version=2.0", issuer.url),
    );
    v.extend(vars(extra));
    v
}

fn claim_with(p: &dyn Provider, v: &Vars) -> Result<Option<Claim>, String> {
    let env = |name: &str| v.get(name).cloned();
    p.claim("payments", &env)
}

fn github(issuer: &Issuer) -> Github {
    Github {
        audience: None,
        issuer: Some(issuer.url.clone()),
    }
}

#[test]
fn portal_ids_round_trip_and_reject_names_with_paths() {
    let id: PortalId = "github:github.com/812345601".parse().unwrap();
    assert_eq!(id.subject, "812345601");
    assert_eq!(id.to_string(), "github:github.com/812345601");
    for bad in [
        "github.com/812345601",
        "GitHub:github.com/1",
        "github:github.com/acme/payments",
        "github:/1",
        "declared:acme.example/",
    ] {
        assert!(bad.parse::<PortalId>().is_err(), "{bad}");
    }
}

#[test]
fn github_claims_from_a_verified_token_and_keeps_none_of_it() {
    let key = Key::new("k1");
    let issuer = Issuer::start(vec![key.jwk()]);
    issuer.set(key.token(&github_claims(&issuer.url, "seikika")));
    let claim = claim_with(
        &github(&issuer),
        &actions(&issuer, &[("GITHUB_REPOSITORY_ID", "812345601")]),
    )
    .unwrap()
    .unwrap();
    assert_eq!(claim.id.to_string(), "github:github.com/812345601");
    assert_eq!(claim.via, "github-oidc");
    assert_eq!(
        claim.attributes["workflow"],
        ".github/workflows/seikika.yml"
    );
    assert_eq!(claim.attributes["ref"], "refs/heads/main");
    assert_eq!(claim.attributes["runNumber"], "17");
    let carried = claim.to_json().to_string();
    assert!(!carried.contains("eyJ"), "no token in {carried}");
}

#[test]
fn github_refuses_forged_or_misdirected_tokens() {
    let key = Key::new("k1");
    let other = Key::new("k1");
    let issuer = Issuer::start(vec![key.jwk()]);
    let good = github_claims(&issuer.url, "seikika");
    let mut expired = good.clone();
    expired["exp"] = json!(now() - 3600);
    let mut elsewhere = good.clone();
    elsewhere["iss"] = json!("https://token.actions.githubusercontent.com");
    let cases = [
        ("another key", other.token(&good), "signature"),
        (
            "another audience",
            key.token(&github_claims(&issuer.url, "sts.amazonaws.com")),
            "audience",
        ),
        ("expired", key.token(&expired), "expired"),
        ("another issuer", key.token(&elsewhere), "not issued by"),
        (
            "alg none",
            format!(
                "{}.{}.",
                b64(br#"{"alg":"none","kid":"k1"}"#),
                b64(good.to_string().as_bytes())
            ),
            "not RS256",
        ),
        (
            "HS256",
            key.sign(&json!({"alg": "HS256", "kid": "k1"}), &good),
            "not RS256",
        ),
        ("unknown kid", Key::new("k9").token(&good), "no key"),
        (
            "no kid",
            key.sign(&json!({"alg": "RS256", "typ": "JWT"}), &good),
            "names no key",
        ),
        (
            "a critical header",
            key.sign(
                &json!({"alg": "RS256", "kid": "k1", "crit": ["exp"], "exp": 1}),
                &good,
            ),
            "critical",
        ),
    ];
    for (what, token, expect) in cases {
        issuer.set(token);
        let err = claim_with(&github(&issuer), &actions(&issuer, &[])).unwrap_err();
        assert!(err.contains(expect), "{what}: {err}");
    }
    issuer.set(key.token(&good));
    let err = claim_with(
        &github(&issuer),
        &actions(&issuer, &[("GITHUB_REPOSITORY_ID", "1")]),
    )
    .unwrap_err();
    assert!(err.contains("contradicts"), "{err}");
}

#[test]
fn github_falls_back_to_the_environment_and_says_so() {
    let v = vars(&[
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_SERVER_URL", "https://ghe.example.com"),
        ("GITHUB_REPOSITORY_ID", "77"),
        ("GITHUB_REPOSITORY", "acme/payments"),
        ("GITHUB_REF", "refs/heads/main"),
        (
            "GITHUB_WORKFLOW_REF",
            "acme/payments/.github/workflows/seikika.yml@refs/heads/main",
        ),
    ]);
    let claim = claim_with(&Github::default(), &v).unwrap().unwrap();
    assert_eq!(claim.id.to_string(), "github:ghe.example.com/77");
    assert_eq!(claim.via, "github-environment");
    assert_eq!(claim_with(&Github::default(), &vars(&[])).unwrap(), None);
    let no_id = vars(&[("GITHUB_ACTIONS", "true")]);
    assert!(
        claim_with(&Github::default(), &no_id)
            .unwrap_err()
            .contains("id-token: write")
    );
}

#[test]
fn gitlab_claims_the_project_id_from_its_id_token_or_environment() {
    let key = Key::new("g1");
    let issuer = Issuer::start(vec![key.jwk()]);
    let now = now();
    let token = key.token(&json!({
        "iss": issuer.url, "aud": "seikika", "iat": now, "exp": now + 300,
        "project_id": "4321", "project_path": "acme/payments", "ref": "main", "ref_type": "branch",
        "pipeline_source": "push", "pipeline_id": "9",
        "ci_config_ref_uri": "gitlab.example.com/acme/payments//.gitlab-ci.yml@refs/heads/main",
    }));
    let mut v = vars(&[
        ("GITLAB_CI", "true"),
        ("CI_SERVER_URL", "https://gitlab.example.com"),
    ]);
    v.insert("SEIKIKA_ID_TOKEN".into(), token);
    let gl = Gitlab {
        issuer: Some(issuer.url.clone()),
        ..Gitlab::default()
    };
    let claim = claim_with(&gl, &v).unwrap().unwrap();
    assert_eq!(claim.id.to_string(), "gitlab:gitlab.example.com/4321");
    assert_eq!(claim.via, "gitlab-oidc");
    assert_eq!(claim.attributes["ref"], "refs/heads/main");
    assert_eq!(claim.attributes["workflow"], ".gitlab-ci.yml");
    v.remove("SEIKIKA_ID_TOKEN");
    v.extend(vars(&[("CI_PROJECT_ID", "4321"), ("CI_COMMIT_TAG", "v1")]));
    let claim = claim_with(&gl, &v).unwrap().unwrap();
    assert_eq!(claim.via, "gitlab-environment");
    assert_eq!(claim.attributes["ref"], "refs/tags/v1");
}

/// Claims shaped as GitLab CE 19.6.2 issued them (research log 2026-12-07), for a pipeline of
/// project 1 run for a merge request whose source is `source` on branch `branch`.
fn gitlab_19_claims(issuer: &str, source: &str, branch: &str) -> Value {
    let now = now();
    let (path, protected) = if source == "1" {
        ("acme/payments", "true")
    } else {
        ("contributor/payments", "false")
    };
    json!({
        "iss": issuer, "aud": "seikika", "iat": now, "nbf": now - 5, "exp": now + 3600,
        "jti": "915a221d-10f8-4fab-b4c3-76e1c3a374c3",
        "sub": format!("project_path:{path}:ref_type:branch:ref:{branch}"),
        "project_id": source, "project_path": path,
        "source_project_id": source, "source_project_path": path,
        "job_project_id": "1", "job_project_path": "acme/payments",
        "namespace_id": "2", "namespace_path": "acme", "user_id": "1", "user_login": "root",
        "user_email": "someone@example.com", "user_access_level": "owner",
        "pipeline_id": "12", "pipeline_source": "merge_request_event", "job_id": "37",
        "ref": branch, "ref_type": "branch", "ref_path": format!("refs/heads/{branch}"),
        "ref_protected": protected, "runner_id": 1, "runner_environment": "self-hosted",
        "sha": "bcff781c54e9776dc470e06e0646dafab0c3137f",
        "ci_config_ref_uri": format!("gitlab.test:8929/acme/payments//.gitlab-ci.yml@refs/heads/{branch}"),
        "project_visibility": "private",
    })
}

fn gitlab_job(issuer: &Issuer, token: Option<String>, extra: &[(&str, &str)]) -> (Gitlab, Vars) {
    let mut v = vars(&[
        ("GITLAB_CI", "true"),
        ("CI_SERVER_URL", "https://gitlab.test:8929"),
        ("CI_PROJECT_ID", "1"),
    ]);
    v.extend(vars(extra));
    if let Some(t) = token {
        v.insert("SEIKIKA_ID_TOKEN".into(), t);
    }
    let gl = Gitlab {
        issuer: Some(issuer.url.clone()),
        ..Gitlab::default()
    };
    (gl, v)
}

#[test]
fn gitlab_19_claims_keep_the_job_project_and_none_of_the_user() {
    let key = Key::new("g1");
    let issuer = Issuer::start(vec![key.jwk()]);
    let token = key.token(&gitlab_19_claims(&issuer.url, "1", "main"));
    let (gl, v) = gitlab_job(&issuer, Some(token), &[]);
    let claim = claim_with(&gl, &v).unwrap().unwrap();
    assert_eq!(claim.id.to_string(), "gitlab:gitlab.test:8929/1");
    let json = claim.to_json().to_string();
    for absent in ["someone@example.com", "root", "owner", "self-hosted"] {
        assert!(!json.contains(absent), "{absent} in {json}");
    }
    let keys: Vec<&str> = claim.attributes.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        [
            "event",
            "protected",
            "ref",
            "repository",
            "run",
            "sha",
            "workflow"
        ]
    );
    assert_eq!(claim.attributes["protected"], "true");
    assert_eq!(claim.attributes["ref"], "refs/heads/main");
}

/// A maintainer runs a fork's merge request in the project's own pipeline. The token's
/// `project_id` is the fork; the job and its secrets are the project's; the code, the pipeline
/// definition and the ref are the fork's, even when the fork's branch is called main.
#[test]
fn gitlab_a_fork_merge_request_run_here_names_its_source_and_no_ref() {
    let key = Key::new("g1");
    let issuer = Issuer::start(vec![key.jwk()]);
    let token = key.token(&gitlab_19_claims(&issuer.url, "3", "main"));
    let (gl, v) = gitlab_job(&issuer, Some(token), &[]);
    let claim = claim_with(&gl, &v).unwrap().unwrap();
    assert_eq!(claim.id.to_string(), "gitlab:gitlab.test:8929/1");
    assert_eq!(claim.attributes["source"], "gitlab:gitlab.test:8929/3");
    for absent in ["ref", "workflow", "protected"] {
        assert!(!claim.attributes.contains_key(absent), "{absent}");
    }
    let mut pinned = pin("gitlab:gitlab.test:8929/1");
    pinned
        .attributes
        .insert("ref".into(), "refs/heads/main".into());
    let refused = check(&pinned, Some(&claim.to_json()), b"{}", None).unwrap_err();
    assert!(refused.contains("states no ref"), "{refused}");

    // The same pipeline without an ID token, from the job's variables.
    let (gl, v) = gitlab_job(
        &issuer,
        None,
        &[
            ("CI_MERGE_REQUEST_SOURCE_PROJECT_ID", "3"),
            ("CI_MERGE_REQUEST_SOURCE_BRANCH_NAME", "main"),
            ("CI_COMMIT_REF_PROTECTED", "false"),
            ("CI_CONFIG_PATH", ".gitlab-ci.yml"),
        ],
    );
    let claim = claim_with(&gl, &v).unwrap().unwrap();
    assert_eq!(claim.via, "gitlab-environment");
    assert_eq!(claim.attributes["source"], "gitlab:gitlab.test:8929/3");
    assert!(!claim.attributes.contains_key("ref"));

    // A merge request from a branch of the project itself keeps its ref.
    let (gl, v) = gitlab_job(
        &issuer,
        None,
        &[
            ("CI_MERGE_REQUEST_SOURCE_PROJECT_ID", "1"),
            ("CI_MERGE_REQUEST_SOURCE_BRANCH_NAME", "feature"),
        ],
    );
    let claim = claim_with(&gl, &v).unwrap().unwrap();
    assert_eq!(claim.attributes["ref"], "refs/heads/feature");
    assert!(!claim.attributes.contains_key("source"));
}

/// GitLab before 18.4 states no `job_project_id`; its `project_id` is the merge request's
/// source, so a token naming another project than the job's cannot say whose pipeline ran.
#[test]
fn gitlab_without_job_project_id_refuses_another_projects_token() {
    let key = Key::new("g1");
    let issuer = Issuer::start(vec![key.jwk()]);
    let mut claims = gitlab_19_claims(&issuer.url, "3", "feature");
    for old in [
        "job_project_id",
        "job_project_path",
        "source_project_id",
        "source_project_path",
    ] {
        claims.as_object_mut().unwrap().remove(old);
    }
    let (gl, v) = gitlab_job(&issuer, Some(key.token(&claims)), &[]);
    let refused = claim_with(&gl, &v).unwrap_err();
    assert!(refused.contains("job_project_id"), "{refused}");
    // In the fork's own pipeline it is the job's project, and the claim stands.
    let (gl, v) = gitlab_job(&issuer, Some(key.token(&claims)), &[("CI_PROJECT_ID", "3")]);
    let claim = claim_with(&gl, &v).unwrap().unwrap();
    assert_eq!(claim.id.to_string(), "gitlab:gitlab.test:8929/3");
    assert_eq!(claim.attributes["ref"], "refs/heads/feature");
}

fn pin(id: &str) -> Pin {
    Pin {
        id: id.parse().unwrap(),
        via: vec![],
        attributes: BTreeMap::new(),
        evidence_required: false,
    }
}

fn claimed(id: &str) -> Value {
    json!({"id": id, "via": "github-environment", "attributes": {"ref": "refs/heads/main"}})
}

#[test]
fn a_pin_refuses_another_publisher_a_missing_one_and_other_attributes() {
    let p = pin("github:github.com/812345601");
    let ok = check(
        &p,
        Some(&claimed("github:github.com/812345601")),
        b"{}",
        None,
    )
    .unwrap();
    assert_eq!(ok.verified, None);
    let other = check(
        &p,
        Some(&claimed("github:github.com/912345601")),
        b"{}",
        None,
    )
    .unwrap_err();
    assert!(other.contains("not the pinned"), "{other}");
    assert!(
        check(&p, None, b"{}", None)
            .unwrap_err()
            .contains("names no publisher")
    );
    let mut on_main = p.clone();
    on_main
        .attributes
        .insert("ref".into(), "refs/heads/release".into());
    let err = check(
        &on_main,
        Some(&claimed("github:github.com/812345601")),
        b"{}",
        None,
    )
    .unwrap_err();
    assert!(
        err.contains("refs/heads/main, not the pinned refs/heads/release"),
        "{err}"
    );
    let mut strict = p.clone();
    strict.evidence_required = true;
    let err = check(
        &strict,
        Some(&claimed("github:github.com/812345601")),
        b"{}",
        None,
    )
    .unwrap_err();
    assert!(err.contains("requires it"), "{err}");
}

#[test]
fn a_declared_identity_is_for_portals_no_forge_builds() {
    let d = Declared {
        id: "declared:portals.acme.example/payments".parse().unwrap(),
    };
    let claim = claim_with(&d, &vars(&[])).unwrap().unwrap();
    assert_eq!(claim.via, "declared");
    let wrong = Declared {
        id: "github:github.com/1".parse().unwrap(),
    };
    assert!(claim_with(&wrong, &vars(&[])).is_err());
}

// A concurrent fork can inherit a writable script descriptor until exec, making
// the provider fail with ETXTBSY (#494). Only the child opens the script for writing.
#[cfg(unix)]
fn write_provider(path: &std::path::Path, body: &str) {
    let status = std::process::Command::new("sh")
        .args(["-c", r#"printf '%s' "$2" > "$1" && chmod 755 "$1""#, "sh"])
        .arg(path)
        .arg(body)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "cannot create provider at {}",
        path.display()
    );
}

#[cfg(unix)]
#[test]
fn a_command_provider_claims_under_its_own_name_and_verifies_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("acme-id");
    write_provider(
        &script,
        r#"#!/bin/sh
case "$1" in
claim)
  [ -n "$ACME_BUILD" ] || exit 3
  printf '{"id":"%s:builds.acme.example/%s","via":"acme-build","attributes":{"build":"%s"}}' "${ACME_SCHEME:-acme}" "$SEIKIKA_PORTAL" "$ACME_BUILD" ;;
verify)
  body=$(cat)
  case "$body" in
  *signed-by-acme*) echo "acme signature over the report" ;;
  *unsigned*) exit 3 ;;
  *) echo "signature mismatch" >&2; exit 1 ;;
  esac ;;
esac
"#,
    );
    let provider = CommandProvider {
        name: "acme".into(),
        command: vec![script.display().to_string()],
        env: vec!["ACME_BUILD".into(), "ACME_SCHEME".into()],
        dir: dir.path().to_owned(),
    };
    let path = std::env::var("PATH").unwrap_or_default();
    assert_eq!(
        claim_with(&provider, &vars(&[("PATH", &path)])).unwrap(),
        None
    );
    let claim = claim_with(
        &provider,
        &vars(&[("PATH", &path), ("ACME_BUILD", "7"), ("SECRET", "x")]),
    )
    .unwrap()
    .unwrap();
    assert_eq!(claim.id.to_string(), "acme:builds.acme.example/payments");
    let impostor = claim_with(
        &provider,
        &vars(&[
            ("PATH", &path),
            ("ACME_BUILD", "7"),
            ("ACME_SCHEME", "github"),
        ]),
    );
    assert!(impostor.unwrap_err().contains("outside its own scheme"));
    let p = Pin {
        evidence_required: true,
        ..pin("acme:builds.acme.example/payments")
    };
    let json = claim.to_json();
    let ok = check(&p, Some(&json), b"signed-by-acme", Some(&provider)).unwrap();
    assert_eq!(
        ok.verified.as_deref(),
        Some("acme signature over the report")
    );
    let refused = check(&p, Some(&json), b"tampered", Some(&provider)).unwrap_err();
    assert!(refused.contains("signature mismatch"), "{refused}");
    let absent = check(&p, Some(&json), b"unsigned", Some(&provider)).unwrap_err();
    assert!(absent.contains("requires it"), "{absent}");
}

#[test]
fn a_publisher_block_with_members_this_version_does_not_know_still_reads() {
    let newer = json!({"id": "github:github.com/1", "via": "github-oidc", "attributes": {}, "evidence": {"kind": "future"}});
    assert_eq!(
        Claim::from_json(&newer).unwrap().id.to_string(),
        "github:github.com/1"
    );
}

/// A newer publisher may add an attribute that is not a string; an older parent skips it rather
/// than refusing the whole publication, and still checks the attributes it pins.
#[test]
fn a_publisher_attribute_that_is_not_a_string_is_skipped() {
    let newer = json!({"id": "github:github.com/1", "via": "github-oidc",
        "attributes": {"ref": "refs/heads/main", "run": 7, "labels": ["a"], "protected": true}});
    let claim = Claim::from_json(&newer).unwrap();
    assert_eq!(
        claim.attributes,
        BTreeMap::from([("ref".to_owned(), "refs/heads/main".to_owned())])
    );
    let mut p = pin("github:github.com/1");
    p.attributes.insert("ref".into(), "refs/heads/main".into());
    assert!(check(&p, Some(&newer), b"{}", None).is_ok());
    p.attributes.insert("run".into(), "7".into());
    let err = check(&p, Some(&newer), b"{}", None).unwrap_err();
    assert!(err.contains("states no run"), "{err}");
}

/// A pin may name how the claim was established: a claim a forge's OIDC token backs, not one
/// read from the CI's variables.
#[test]
fn a_pin_on_via_refuses_a_claim_established_another_way() {
    let mut p = pin("github:github.com/812345601");
    p.via = vec!["github-oidc".into()];
    let err = check(
        &p,
        Some(&claimed("github:github.com/812345601")),
        b"{}",
        None,
    )
    .unwrap_err();
    assert_eq!(
        err,
        "published via github-environment, and this source accepts only github-oidc"
    );
    p.via.push("github-environment".into());
    assert!(
        check(
            &p,
            Some(&claimed("github:github.com/812345601")),
            b"{}",
            None
        )
        .is_ok()
    );
}

/// A provider that leaves a process holding its output open is not waited on past its own exit.
#[cfg(unix)]
#[test]
fn a_command_provider_is_not_waited_on_for_what_it_left_running() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("acme-id");
    write_provider(
        &script,
        "#!/bin/sh\ncat >/dev/null\nsleep 30 &\necho \"acme signature\"\n",
    );
    let provider = CommandProvider {
        name: "acme".into(),
        command: vec![script.display().to_string()],
        env: vec![],
        dir: dir.path().to_owned(),
    };
    let claim = Claim::from_json(&claimed("acme:builds.acme.example/payments")).unwrap();
    let start = std::time::Instant::now();
    assert_eq!(
        provider.verify(&claim, b"report").unwrap(),
        Evidence::Verified("acme signature".into())
    );
    assert!(start.elapsed() < std::time::Duration::from_secs(10));
}

/// An issuer's answer is read no further than the limit, rather than until it ends.
#[test]
fn an_answer_without_end_is_cut_off_at_the_limit() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                }
                let mut s = stream;
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\n\r\n"
                );
                let chunk = vec![b' '; 64 * 1024];
                while s.write_all(&chunk).is_ok() {}
            });
        }
    });
    let err = jwt::jwks(&url).unwrap_err();
    assert!(err.contains("more than"), "{err}");
    // An IPv6 loopback issuer without a port is this machine's, not refused as plain HTTP.
    let err = jwt::get_json("http://[::1]/", None).unwrap_err();
    assert!(!err.contains("not HTTPS"), "{err}");
}

// --- Presented tokens: a service verifying CI jobs' tokens (presented.rs) ---------------------

const PROXY: &str = "https://dx-proxy.acme.example";

fn verifier(issuer: &Issuer, timing: Timing) -> Verifier {
    Verifier::new(
        PROXY,
        vec![crate::Issuer {
            provider: Forge::Github,
            issuer: issuer.url.clone(),
            authority: "github.com".into(),
        }],
    )
    .unwrap()
    .with_timing(timing)
}

fn fetches(issuer: &Issuer) -> usize {
    issuer.fetches.load(std::sync::atomic::Ordering::SeqCst)
}

fn quick() -> Timing {
    Timing {
        keys_for: Duration::from_secs(600),
        refetch_after: Duration::from_millis(200),
        retry_after: Duration::from_millis(200),
        retry_at_most: Duration::from_millis(400),
        stale_for: Duration::from_secs(600),
    }
}

#[test]
fn a_presented_token_must_be_for_this_service_from_a_trusted_issuer() {
    let key = Key::new("k1");
    let issuer = Issuer::start(vec![key.jwk()]);
    let v = verifier(&issuer, Timing::default());
    let claim = v
        .verify(&key.token(&github_claims(&issuer.url, PROXY)))
        .unwrap();
    assert_eq!(claim.id.to_string(), "github:github.com/812345601");
    assert_eq!(claim.via, "github-oidc");
    assert_eq!(claim.attributes["ref"], "refs/heads/main");
    for (what, token) in [
        (
            "seikika report's audience",
            key.token(&github_claims(&issuer.url, AUDIENCE)),
        ),
        (
            "an untrusted issuer",
            key.token(&github_claims("https://evil.example", PROXY)),
        ),
        ("an expired token", {
            let mut c = github_claims(&issuer.url, PROXY);
            c["exp"] = json!(now() - 600);
            c["nbf"] = json!(now() - 900);
            key.token(&c)
        }),
        (
            "another key",
            Key::new("k1").token(&github_claims(&issuer.url, PROXY)),
        ),
        ("not a JWT", "not.a.jwt".into()),
        ("too long", "x".repeat(17 * 1024)),
    ] {
        assert!(
            matches!(v.verify(&token), Err(Refused::Invalid(_))),
            "{what} was not refused as invalid"
        );
    }
    assert!(Verifier::new(AUDIENCE, vec![]).is_err());
}

#[test]
fn made_up_key_ids_refetch_the_keys_at_most_once_per_interval() {
    let key = Key::new("k1");
    // Keys are made first: making one can take longer than a short interval.
    let (made_up, rotated) = (Key::new("unused"), Key::new("k2"));
    let issuer = Issuer::start(vec![key.jwk()]);
    let interval = Duration::from_secs(2);
    let v = verifier(
        &issuer,
        Timing {
            refetch_after: interval,
            ..quick()
        },
    );
    v.verify(&key.token(&github_claims(&issuer.url, PROXY)))
        .unwrap();
    assert_eq!(fetches(&issuer), 1);
    for n in 0..20 {
        let header = json!({"alg": "RS256", "typ": "JWT", "kid": format!("made-up-{n}")});
        let e = v
            .verify(&made_up.sign(&header, &github_claims(&issuer.url, PROXY)))
            .unwrap_err();
        assert!(matches!(e, Refused::Invalid(_)), "{e}");
    }
    assert_eq!(fetches(&issuer), 1, "made-up key ids made it fetch again");
    // A rotated key is picked up once the interval has passed.
    issuer.keys.lock().unwrap().push(rotated.jwk());
    std::thread::sleep(interval + Duration::from_millis(50));
    v.verify(&rotated.token(&github_claims(&issuer.url, PROXY)))
        .unwrap();
    assert_eq!(fetches(&issuer), 2);
}

#[test]
fn while_the_issuer_is_down_known_keys_keep_working_and_retries_back_off() {
    use std::sync::atomic::Ordering::SeqCst;
    let (key, other) = (Key::new("k1"), Key::new("k2"));
    let issuer = Issuer::start(vec![key.jwk()]);
    let v = verifier(
        &issuer,
        Timing {
            keys_for: Duration::from_millis(50),
            stale_for: Duration::from_millis(1500),
            ..quick()
        },
    );
    let good = key.token(&github_claims(&issuer.url, PROXY));
    v.verify(&good).unwrap();
    issuer.down.store(true, SeqCst);
    std::thread::sleep(Duration::from_millis(80));
    // Expired from the cache, the issuer down: the keys last fetched still verify.
    for _ in 0..10 {
        v.verify(&good).unwrap();
    }
    assert_eq!(fetches(&issuer), 2, "one failed attempt, then it backs off");
    // A key the stale set lacks is unavailable, not invalid: the issuer may have rotated.
    let rotated = other.token(&github_claims(&issuer.url, PROXY));
    assert!(matches!(v.verify(&rotated), Err(Refused::Unavailable(..))));
    // Past stale_for, tokens are refused as unavailable, with a time to retry.
    std::thread::sleep(Duration::from_millis(1500));
    match v.verify(&good) {
        Err(Refused::Unavailable(m, retry)) => {
            assert!(m.contains("could not be fetched"), "{m}");
            assert!(retry >= Duration::from_secs(1));
        }
        other => panic!("{other:?}"),
    }
    let attempts = fetches(&issuer);
    assert!(
        attempts <= 2 + 1500 / 200 + 1,
        "{attempts} attempts in 1.5 s"
    );
    // Back up: the next attempt after the backoff fetches and verifies again.
    issuer.down.store(false, SeqCst);
    std::thread::sleep(Duration::from_millis(450));
    v.verify(&good).unwrap();
}

#[test]
fn an_issuer_never_reached_is_unavailable_not_invalid() {
    let key = Key::new("k1");
    let issuer = Issuer::start(vec![key.jwk()]);
    issuer.down.store(true, std::sync::atomic::Ordering::SeqCst);
    let v = verifier(&issuer, quick());
    let e = v
        .verify(&key.token(&github_claims(&issuer.url, PROXY)))
        .unwrap_err();
    assert!(matches!(e, Refused::Unavailable(..)), "{e}");
    let before = fetches(&issuer);
    for _ in 0..10 {
        let _ = v.verify(&key.token(&github_claims(&issuer.url, PROXY)));
    }
    assert_eq!(fetches(&issuer), before, "it retried within the backoff");
}

#[test]
fn concurrent_first_requests_wait_for_one_fetch() {
    let key = Key::new("k1");
    let issuer = Issuer::start(vec![key.jwk()]);
    let v = Arc::new(verifier(&issuer, quick()));
    let token = key.token(&github_claims(&issuer.url, PROXY));
    let threads: Vec<_> = (0..16)
        .map(|_| {
            let (v, token) = (v.clone(), token.clone());
            std::thread::spawn(move || v.verify(&token))
        })
        .collect();
    for t in threads {
        t.join().unwrap().unwrap();
    }
    assert_eq!(fetches(&issuer), 1);
}
