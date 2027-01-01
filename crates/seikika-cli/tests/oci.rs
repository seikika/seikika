//! OCI packages end to end through the binary (D89, amended): `seikika install` pulls an
//! `oci://` package from a registry that demands the token login most hosted registries use
//! (Basic credentials for a Bearer token), with credentials from Docker's config.json or a
//! credential helper, pins it in seikika.lock, and refuses a moved tag. Ordinary one-layer
//! images, images behind an index with a buildx attestation, and `oras push DIR/` layouts are
//! packages too. `SEIKIKA_PACKAGE_MIRROR` serves pinned `github:` packages and nothing else.
#![cfg(target_os = "linux")]

use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

const USER: &str = "ci";
const SECRET: &str = "s3cret";
const TOKEN: &str = "tok-7f3a";
/// The refresh token `docker login` saves as `identitytoken` (as with `az acr login`).
const REFRESH: &str = "rt-91c2";
const PACKAGE_LAYER: &str = "application/vnd.seikika.package.layer.v0.tar+gzip";
const IMAGE_LAYER: &str = "application/vnd.oci.image.layer.v1.tar+gzip";
const MANIFEST: &str = "application/vnd.oci.image.manifest.v1+json";
const INDEX: &str = "application/vnd.oci.image.index.v1+json";

type Store = Arc<Mutex<HashMap<String, (String, Vec<u8>)>>>;

/// A registry that answers `/v2/` and every read with a Bearer challenge, and `/token` with a
/// token only for Basic `ci:s3cret` (`GET`) or the refresh token [`REFRESH`] asking for a
/// repository pull scope (`POST`). `basic_seen` counts token requests that carried Basic.
struct Registry {
    host: String,
    store: Store,
    basic_seen: Arc<Mutex<usize>>,
    replies: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

fn sha(bytes: &[u8]) -> String {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sha256:{hex}")
}

fn b64(s: &str) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let b = s.as_bytes();
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

impl Registry {
    fn start() -> Registry {
        Registry::serve(false)
    }

    /// Like ECR: every request answers a `Basic` challenge and takes `ci:s3cret` directly.
    fn start_basic() -> Registry {
        Registry::serve(true)
    }

    fn serve(basic: bool) -> Registry {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let host = l.local_addr().unwrap().to_string();
        let store: Store = Arc::default();
        let basic_seen = Arc::new(Mutex::new(0));
        let replies: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::default();
        let overrides = replies.clone();
        let (st, seen, realm) = (store.clone(), basic_seen.clone(), host.clone());
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut req = Vec::new();
                let mut buf = [0u8; 1024];
                while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                }
                let mut req = String::from_utf8_lossy(&req).to_string();
                let length = req
                    .lines()
                    .find_map(|l| {
                        let (k, v) = l.split_once(':')?;
                        k.eq_ignore_ascii_case("content-length")
                            .then(|| v.trim().parse::<usize>().ok())?
                    })
                    .unwrap_or(0);
                let head = req.find("\r\n\r\n").map_or(req.len(), |i| i + 4);
                while req.len() < head + length {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => req.push_str(&String::from_utf8_lossy(&buf[..n])),
                    }
                }
                let form = req[head.min(req.len())..].to_owned();
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_owned();
                let route = path.split('?').next().unwrap_or(&path);
                if let Some(raw) = overrides.lock().unwrap().get(route) {
                    let _ = s.write_all(raw);
                    continue;
                }
                let auth = req
                    .lines()
                    .find_map(|l| {
                        let (k, v) = l.split_once(':')?;
                        k.eq_ignore_ascii_case("authorization")
                            .then(|| v.trim().to_owned())
                    })
                    .unwrap_or_default();
                let challenge = if basic {
                    format!(
                        "WWW-Authenticate: Basic realm=\"http://{realm}/\",service=\"fake-registry\"\r\n"
                    )
                } else {
                    format!(
                        "WWW-Authenticate: Basic realm=\"fallback\", Bearer realm=\"http://{realm}/token\",service=\"fake-registry\"\r\n"
                    )
                };
                let reply = |s: &mut std::net::TcpStream,
                             status: &str,
                             extra: &str,
                             body: &[u8]| {
                    let _ = write!(
                        s,
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = s.write_all(body);
                };
                if path.starts_with("/token") && req.starts_with("POST") {
                    let grant = form.split('&').collect::<Vec<_>>();
                    if grant.contains(&"grant_type=refresh_token")
                        && grant.contains(&format!("refresh_token={REFRESH}").as_str())
                        && grant.iter().any(|g| g.starts_with("scope=repository%3A"))
                        && grant.contains(&"service=fake-registry")
                    {
                        let body = format!("{{\"access_token\":\"{TOKEN}\"}}");
                        reply(
                            &mut s,
                            "200 OK",
                            "Content-Type: application/json\r\n",
                            body.as_bytes(),
                        );
                    } else {
                        reply(
                            &mut s,
                            "401 Unauthorized",
                            "",
                            br#"{"error":"invalid_grant"}"#,
                        );
                    }
                    continue;
                }
                if path.starts_with("/token") {
                    if auth == format!("Basic {}", b64(&format!("{USER}:{SECRET}"))) {
                        *seen.lock().unwrap() += 1;
                        let body = format!("{{\"token\":\"{TOKEN}\"}}");
                        reply(
                            &mut s,
                            "200 OK",
                            "Content-Type: application/json\r\n",
                            body.as_bytes(),
                        );
                    } else {
                        reply(&mut s, "401 Unauthorized", "", b"{}");
                    }
                    continue;
                }
                let expected = if basic {
                    format!("Basic {}", b64(&format!("{USER}:{SECRET}")))
                } else {
                    format!("Bearer {TOKEN}")
                };
                if auth != expected {
                    reply(
                        &mut s,
                        "401 Unauthorized",
                        &challenge,
                        br#"{"errors":[{"code":"UNAUTHORIZED"}]}"#,
                    );
                    continue;
                }
                if path == "/v2/" {
                    reply(&mut s, "200 OK", "", b"{}");
                    continue;
                }
                match st.lock().unwrap().get(&path) {
                    Some((ctype, body)) => {
                        let extra = format!(
                            "Content-Type: {ctype}\r\nDocker-Content-Digest: {}\r\n",
                            sha(body)
                        );
                        reply(&mut s, "200 OK", &extra, body);
                    }
                    None => reply(
                        &mut s,
                        "404 Not Found",
                        "Content-Type: application/json\r\n",
                        br#"{"errors":[{"code":"MANIFEST_UNKNOWN","message":"not found"}]}"#,
                    ),
                }
            }
        });
        Registry {
            host,
            store,
            basic_seen,
            replies,
        }
    }

    fn put(&self, path: String, ctype: &str, body: Vec<u8>) {
        self.store
            .lock()
            .unwrap()
            .insert(path, (ctype.into(), body));
    }

    fn blob(&self, repo: &str, body: Vec<u8>) -> String {
        let d = sha(&body);
        self.put(
            format!("/v2/{repo}/blobs/{d}"),
            "application/octet-stream",
            body,
        );
        d
    }

    /// A one-layer manifest at `repo:tag` (and at its digest); returns the manifest digest.
    fn manifest(&self, repo: &str, tag: &str, layer_type: &str, layer: Vec<u8>) -> String {
        let size = layer.len();
        let layer_digest = self.blob(repo, layer);
        let config = self.blob(repo, b"{}".to_vec());
        let body = serde_json::to_vec(&serde_json::json!({
            "schemaVersion": 2,
            "mediaType": MANIFEST,
            "artifactType": "application/vnd.seikika.package.v0",
            "config": {"mediaType": "application/vnd.oci.empty.v1+json", "digest": config, "size": 2},
            "layers": [{"mediaType": layer_type, "digest": layer_digest, "size": size}],
        }))
        .unwrap();
        let d = sha(&body);
        self.put(
            format!("/v2/{repo}/manifests/{tag}"),
            MANIFEST,
            body.clone(),
        );
        self.put(format!("/v2/{repo}/manifests/{d}"), MANIFEST, body);
        d
    }

    /// An index at `repo:tag` whose first entry is a buildx attestation (`unknown/unknown`).
    fn index(&self, repo: &str, tag: &str, image: &str) {
        let body = serde_json::to_vec(&serde_json::json!({
            "schemaVersion": 2,
            "mediaType": INDEX,
            "manifests": [
                {"mediaType": MANIFEST, "digest": sha(b"attestation"), "size": 11,
                 "platform": {"os": "unknown", "architecture": "unknown"}},
                {"mediaType": MANIFEST, "digest": image, "size": 1,
                 "platform": {"os": "linux", "architecture": "arm64"}},
            ],
        }))
        .unwrap();
        self.put(format!("/v2/{repo}/manifests/{tag}"), INDEX, body);
    }
}

/// A package directory with one fragment; `note` changes its content.
fn package(dir: &Path, note: &str) {
    std::fs::create_dir_all(dir.join("fragments")).unwrap();
    std::fs::write(
        dir.join("seikika-package.yaml"),
        "apiVersion: seikika.com/package/v0\nname: demo\nversion: \"1.0.0\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("fragments/empty.yaml"),
        format!("{{}}\n# {note}\n"),
    )
    .unwrap();
}

/// A tar.gz of `dir`'s files, under `prefix` (`""` for the root, `"demo/"` as `oras push` does).
fn layer(dir: &Path, prefix: &str) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let mut t = tar::Builder::new(gz);
    for f in ["seikika-package.yaml", "fragments/empty.yaml"] {
        t.append_path_with_name(dir.join(f), format!("{prefix}{f}"))
            .unwrap();
    }
    t.into_inner().unwrap().finish().unwrap()
}

fn portal(dir: &Path, spec: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(
        dir.join("seikika.yaml"),
        format!(
            "apiVersion: seikika.com/v1alpha1\nportal: {{name: demo, title: Demo, owner: group:maintainers, seikika: \"0.1\"}}\ninclude:\n  - package: '{spec}'\n"
        ),
    )
    .unwrap();
}

struct Env {
    base: PathBuf,
    vars: Vec<(String, String)>,
}

impl Env {
    /// A cache, an empty Podman runtime dir and Docker config `config` (None: no file).
    fn new(name: &str, config: Option<serde_json::Value>) -> Env {
        let base = std::env::temp_dir().join(format!("seikika-oci-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let docker = base.join("docker");
        std::fs::create_dir_all(&docker).unwrap();
        std::fs::create_dir_all(base.join("run")).unwrap();
        if let Some(c) = config {
            std::fs::write(docker.join("config.json"), c.to_string()).unwrap();
        }
        let path = format!(
            "{}:{}",
            base.join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        let vars = [
            (
                "SEIKIKA_CACHE_DIR",
                base.join("cache").display().to_string(),
            ),
            ("DOCKER_CONFIG", docker.display().to_string()),
            ("XDG_RUNTIME_DIR", base.join("run").display().to_string()),
            ("HOME", base.display().to_string()),
            ("SEIKIKA_GIT_URL", "file:///nonexistent".into()),
            ("PATH", path),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect();
        Env { base, vars }
    }

    fn with(mut self, k: &str, v: &str) -> Env {
        self.vars.push((k.into(), v.into()));
        self
    }

    fn seikika(&self, args: &[&str]) -> Output {
        let mut c = Command::new(env!("CARGO_BIN_EXE_seikika"));
        c.args(args).env_remove("SEIKIKA_PACKAGE_MIRROR");
        for (k, v) in &self.vars {
            c.env(k, v);
        }
        c.output().unwrap()
    }
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

fn auths(host: &str) -> serde_json::Value {
    serde_json::json!({"auths": {host: {"auth": b64(&format!("{USER}:{SECRET}"))}}})
}

#[test]
fn install_pulls_with_docker_credentials_pins_and_refuses_a_moved_tag() {
    let r = Registry::start();
    let env = Env::new("auths", Some(auths(&r.host)));
    let pkg = env.base.join("pkg");
    package(&pkg, "first");
    r.manifest(
        "acme/standards/demo",
        "1.0.0",
        PACKAGE_LAYER,
        layer(&pkg, ""),
    );
    let spec = format!("oci://{}/acme/standards/demo:1.0.0", r.host);
    let p = env.base.join("portal");
    portal(&p, &spec);
    let ps = p.to_str().unwrap();

    assert_eq!(
        env.seikika(&["install", ps, "--frozen"]).status.code(),
        Some(2)
    );
    let o = env.seikika(&["install", ps]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(
        *r.basic_seen.lock().unwrap() > 0,
        "the token endpoint got the stored credentials"
    );
    let lock: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(p.join("seikika.lock")).unwrap()).unwrap();
    let pinned = lock["packages"][&spec].as_str().unwrap().to_owned();
    assert_eq!(pinned, seikika_model::package::pin::pin(&pkg).unwrap());
    let cached = env
        .base
        .join("cache/packages/@oci")
        .join(r.host.replace(':', "_"))
        .join("acme/standards/demo/1.0.0");
    assert!(
        cached.join("fragments/empty.yaml").is_file(),
        "{}",
        cached.display()
    );
    let o = env.seikika(&["validate", ps]);
    assert!(o.status.success(), "{}", text(&o));
    let o = env.seikika(&["install", ps, "--frozen"]);
    assert!(o.status.success(), "{}", text(&o));

    // The tag moves to other content: a fresh cache refuses it against the pin.
    package(&pkg, "moved");
    r.manifest(
        "acme/standards/demo",
        "1.0.0",
        PACKAGE_LAYER,
        layer(&pkg, ""),
    );
    std::fs::remove_dir_all(env.base.join("cache")).unwrap();
    let o = env.seikika(&["install", ps]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(
        text(&o).contains("doesn't match seikika.lock"),
        "{}",
        text(&o)
    );
}

#[test]
fn a_layer_must_match_its_declared_size_before_install() {
    let registry = Registry::start();
    let env = Env::new("layer-size", Some(auths(&registry.host)));
    let repo = "acme/standards/demo";
    let pkg = env.base.join("package");
    package(&pkg, "test");
    let data = layer(&pkg, "");
    let size = data.len();
    registry.manifest(repo, "size", PACKAGE_LAYER, data);
    let manifest = format!("/v2/{repo}/manifests/size");
    let portal_path = env.base.join("portal");
    portal(
        &portal_path,
        &format!("oci://{}/{repo}:size", registry.host),
    );
    for declared in [size - 1, size + 1] {
        let original = registry.store.lock().unwrap()[&manifest].1.clone();
        let mut doc: serde_json::Value = serde_json::from_slice(&original).unwrap();
        doc["layers"][0]["size"] = serde_json::json!(declared);
        registry.put(
            manifest.clone(),
            MANIFEST,
            serde_json::to_vec(&doc).unwrap(),
        );
        let outcome = env.seikika(&["install", portal_path.to_str().unwrap()]);
        assert_eq!(outcome.status.code(), Some(2), "{}", text(&outcome));
        assert!(!portal_path.join("seikika.lock").exists());
    }
}

#[test]
fn registry_errors_are_bounded_before_install_and_a_retry_recovers() {
    let r = Registry::start();
    let env = Env::new("errors", Some(auths(&r.host)));
    let pkg = env.base.join("pkg");
    package(&pkg, "errors");
    let archive = layer(&pkg, "");
    let blob_route = format!("/v2/demo/blobs/{}", sha(&archive));
    r.manifest("demo", "1", PACKAGE_LAYER, archive);
    let portal_dir = env.base.join("portal");
    portal(&portal_dir, &format!("oci://{}/demo:1", r.host));
    let install = || env.seikika(&["install", portal_dir.to_str().unwrap()]);
    // Both replies end prematurely. A reader that waits for the full body will
    // see a transfer error instead of enforcing the local byte budget.
    let declared =
        b"HTTP/1.1 503 Unavailable\r\nContent-Length: 65537\r\nConnection: close\r\n\r\n".to_vec();
    let mut streamed =
        b"HTTP/1.1 503 Unavailable\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
            .to_vec();
    for n in [32768, 32768, 1] {
        write!(streamed, "{n:x}\r\n").unwrap();
        streamed.extend(std::iter::repeat_n(b'a', n));
        streamed.extend_from_slice(b"\r\n");
    }
    for route in ["/v2/", "/token", "/v2/demo/manifests/1", &blob_route] {
        for reply in [&declared, &streamed] {
            r.replies
                .lock()
                .unwrap()
                .insert(route.into(), reply.clone());
            let output = install();
            let message = text(&output);
            assert_eq!(output.status.code(), Some(2), "{route}: {message}");
            assert!(
                message.contains("503") && message.contains("exceeds 65536 bytes"),
                "{route}: {message}"
            );
            assert!(!portal_dir.join("seikika.lock").exists());
            assert!(
                !env.base
                    .join("cache/packages/@oci")
                    .join(r.host.replace(':', "_"))
                    .join("demo/1")
                    .exists()
            );
            r.replies.lock().unwrap().remove(route);
        }
    }
    let ok = install();
    assert!(ok.status.success(), "{}", text(&ok));
    assert!(portal_dir.join("seikika.lock").is_file());
}

#[test]
fn a_tagged_pull_checks_the_content_digest_and_the_layer_descriptor() {
    let r = Registry::start_basic();
    let env = Env::new("digest-check", Some(auths(&r.host)));
    let pkg = env.base.join("pkg");
    package(&pkg, "digest");
    let archive = layer(&pkg, "");
    let layer_path = format!("/v2/demo/blobs/{}", sha(&archive));
    r.manifest("demo", "1", PACKAGE_LAYER, archive.clone());
    let portal_dir = env.base.join("portal");
    portal(&portal_dir, &format!("oci://{}/demo:1", r.host));
    let install = || env.seikika(&["install", portal_dir.to_str().unwrap()]);
    let manifest_path = "/v2/demo/manifests/1";
    let manifest = r.store.lock().unwrap()[manifest_path].1.clone();
    let mut wrong_content = archive;
    wrong_content[0] ^= 1;
    for (route, body, header_digest) in [
        (manifest_path, manifest, sha(b"other manifest")),
        (
            layer_path.as_str(),
            wrong_content.clone(),
            sha(&wrong_content),
        ),
    ] {
        let mut reply = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nDocker-Content-Digest: {header_digest}\r\nConnection: close\r\n\r\n",body.len()).into_bytes();
        reply.extend(body);
        r.replies.lock().unwrap().insert(route.into(), reply);
        let output = install();
        assert_eq!(output.status.code(), Some(2));
        assert!(
            text(&output).contains("digest mismatch"),
            "{}",
            text(&output)
        );
        assert!(!portal_dir.join("seikika.lock").exists());
        r.replies.lock().unwrap().remove(route);
    }
    assert!(install().status.success());
}

#[test]
fn a_credential_helper_logs_in_like_gcloud_or_ecr_login() {
    let r = Registry::start();
    let env = Env::new(
        "helper",
        Some(serde_json::json!({"credHelpers": {r.host.clone(): "fake"}})),
    );
    let bin = env.base.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let helper = bin.join("docker-credential-fake");
    std::fs::write(
        &helper,
        format!("#!/bin/sh\nread server\necho \"$server\" > \"$0.asked\"\necho '{{\"ServerURL\":\"'$server'\",\"Username\":\"{USER}\",\"Secret\":\"{SECRET}\"}}'\n"),
    )
    .unwrap();
    Command::new("chmod")
        .arg("755")
        .arg(&helper)
        .status()
        .unwrap();
    let pkg = env.base.join("pkg");
    package(&pkg, "helper");
    r.manifest("demo", "1.0.0", PACKAGE_LAYER, layer(&pkg, ""));
    let p = env.base.join("portal");
    portal(&p, &format!("oci://{}/demo:1.0.0", r.host));
    let o = env.seikika(&["install", p.to_str().unwrap()]);
    assert!(o.status.success(), "{}", text(&o));
    let asked = std::fs::read_to_string(bin.join("docker-credential-fake.asked")).unwrap();
    assert_eq!(asked.trim(), r.host);
}

#[test]
fn a_basic_challenge_registry_takes_the_stored_login_like_ecr() {
    let r = Registry::start_basic();
    let env = Env::new("basic", Some(auths(&r.host)));
    let pkg = env.base.join("pkg");
    package(&pkg, "basic");
    r.manifest("standards/demo", "1.0.0", PACKAGE_LAYER, layer(&pkg, ""));
    let p = env.base.join("portal");
    portal(&p, &format!("oci://{}/standards/demo:1.0.0", r.host));
    let o = env.seikika(&["install", p.to_str().unwrap()]);
    assert!(o.status.success(), "{}", text(&o));
}

#[test]
fn an_identity_token_is_exchanged_like_docker_does_for_acr() {
    let r = Registry::start();
    let config = |token: &str| serde_json::json!({"auths": {r.host.clone(): {"auth": "", "identitytoken": token}}});
    let env = Env::new("idtoken", Some(config(REFRESH)));
    let pkg = env.base.join("pkg");
    package(&pkg, "idtoken");
    r.manifest("demo", "1.0.0", PACKAGE_LAYER, layer(&pkg, ""));
    let p = env.base.join("portal");
    portal(&p, &format!("oci://{}/demo:1.0.0", r.host));
    let o = env.seikika(&["install", p.to_str().unwrap()]);
    assert!(o.status.success(), "{}", text(&o));

    // An expired or revoked token says to log in again, not just 401.
    let env = Env::new("idtoken-revoked", Some(config("rt-revoked")));
    let p = env.base.join("portal");
    portal(&p, &format!("oci://{}/demo:1.0.0", r.host));
    let o = env.seikika(&["install", p.to_str().unwrap()]);
    let t = text(&o);
    assert!(!o.status.success() && t.contains("log in again"), "{t}");
}

#[test]
fn without_credentials_the_error_says_how_to_log_in() {
    let r = Registry::start();
    let env = Env::new("anon", None);
    let pkg = env.base.join("pkg");
    package(&pkg, "anon");
    r.manifest("demo", "1.0.0", PACKAGE_LAYER, layer(&pkg, ""));
    let p = env.base.join("portal");
    portal(&p, &format!("oci://{}/demo:1.0.0", r.host));
    let o = env.seikika(&["install", p.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2));
    let t = text(&o);
    assert!(
        t.contains("no credentials found") && t.contains(&format!("docker login {}", r.host)),
        "{t}"
    );
    assert!(
        !env.base
            .join("cache/packages/@oci")
            .join(r.host.replace(':', "_"))
            .join("demo/1.0.0")
            .exists()
    );
}

#[test]
fn plain_images_index_attestations_and_oras_directories_are_packages() {
    let r = Registry::start();
    let env = Env::new("images", Some(auths(&r.host)));
    let pkg = env.base.join("pkg");
    package(&pkg, "image");
    // docker buildx: an index with an attestation first, then a one-layer FROM scratch image.
    let image = r.manifest("img", "inner", IMAGE_LAYER, layer(&pkg, ""));
    r.index("img", "1.0.0", &image);
    // oras push REF demo/: the files sit under the directory's name.
    r.manifest("oras", "1.0.0", IMAGE_LAYER, layer(&pkg, "demo/"));
    // Pinned by digest.
    let digest = r.manifest("bydigest", "1.0.0", PACKAGE_LAYER, layer(&pkg, ""));
    for spec in [
        format!("oci://{}/img:1.0.0", r.host),
        format!("oci://{}/oras:1.0.0", r.host),
        format!("oci://{}/bydigest@{digest}", r.host),
    ] {
        let p = env.base.join(format!("portal-{}", spec.len()));
        portal(&p, &spec);
        let o = env.seikika(&["install", p.to_str().unwrap()]);
        assert!(o.status.success(), "{spec}: {}", text(&o));
        let lock = std::fs::read_to_string(p.join("seikika.lock")).unwrap();
        assert!(
            lock.contains(&seikika_model::package::pin::pin(&pkg).unwrap()),
            "{spec}: {lock}"
        );
    }
    // Two layers are not a package.
    let two = serde_json::to_vec(&serde_json::json!({
        "schemaVersion": 2, "mediaType": MANIFEST,
        "config": {"mediaType": "application/vnd.oci.empty.v1+json", "digest": r.blob("two", b"{}".to_vec()), "size": 2},
        "layers": [
            {"mediaType": IMAGE_LAYER, "digest": r.blob("two", layer(&pkg, "")), "size": 1},
            {"mediaType": IMAGE_LAYER, "digest": r.blob("two", layer(&pkg, "x/")), "size": 1},
        ],
    })).unwrap();
    r.put("/v2/two/manifests/1.0.0".into(), MANIFEST, two);
    let p = env.base.join("portal-two");
    portal(&p, &format!("oci://{}/two:1.0.0", r.host));
    let o = env.seikika(&["install", p.to_str().unwrap()]);
    assert!(text(&o).contains("exactly one"), "{}", text(&o));
}

#[test]
fn a_malformed_oci_spec_is_reported_by_validate_and_install() {
    let env = Env::new("malformed", None);
    let p = env.base.join("portal");
    portal(&p, "oci://registry.example/acme/demo");
    for cmd in ["validate", "install"] {
        let o = env.seikika(&[cmd, p.to_str().unwrap()]);
        assert!(!o.status.success());
        assert!(text(&o).contains("no tag or digest"), "{cmd}: {}", text(&o));
    }
}

#[test]
fn the_mirror_serves_pinned_github_packages_and_is_untrusted() {
    let r = Registry::start();
    let env = Env::new("mirror", Some(auths(&r.host)));
    let pkg = env.base.join("pkg");
    package(&pkg, "mirrored");
    let spec = "github:Acme/Standards/demo@v1.0.0";
    r.manifest(
        "seikika/acme/standards/demo",
        "1.0.0",
        PACKAGE_LAYER,
        layer(&pkg, ""),
    );
    let env = env.with(
        "SEIKIKA_PACKAGE_MIRROR",
        &format!("oci://{}/seikika", r.host),
    );
    let p = env.base.join("portal");
    portal(&p, spec);
    let ps = p.to_str().unwrap();

    // Not pinned: the mirror may not introduce it.
    let o = env.seikika(&["install", ps]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o).contains("serves only pinned packages"),
        "{}",
        text(&o)
    );

    // Pinned (as committed with the portal): fetched from the mirror, never from git.
    let lock = serde_json::json!({"format": "seikika-lock/v1", "connectors": {},
        "packages": {spec: seikika_model::package::pin::pin(&pkg).unwrap()}});
    std::fs::write(p.join("seikika.lock"), lock.to_string()).unwrap();
    let o = env.seikika(&["install", ps, "--frozen"]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("(mirror sha256:"), "{}", text(&o));
    let o = env.seikika(&["validate", ps]);
    assert!(o.status.success(), "{}", text(&o));

    // A mirror cannot renew an old pin: only the origin knows which package it meant.
    let old = seikika_model::package::content_hash(&pkg);
    let mut old_lock = lock.clone();
    old_lock["packages"][spec] = old.as_str().into();
    std::fs::write(p.join("seikika.lock"), old_lock.to_string()).unwrap();
    let o = env.seikika(&["install", ps]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains("a mirror cannot renew it"),
        "{}",
        text(&o)
    );
    let kept = std::fs::read_to_string(p.join("seikika.lock")).unwrap();
    assert!(kept.contains(&format!("\"{old}\"")), "{kept}");
    std::fs::write(p.join("seikika.lock"), lock.to_string()).unwrap();

    // A mirror serving other content under the same name is refused.
    package(&pkg, "swapped");
    r.manifest(
        "seikika/acme/standards/demo",
        "1.0.0",
        PACKAGE_LAYER,
        layer(&pkg, ""),
    );
    std::fs::remove_dir_all(env.base.join("cache")).unwrap();
    let o = env.seikika(&["install", ps]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        text(&o).contains("doesn't match seikika.lock"),
        "{}",
        text(&o)
    );
}
