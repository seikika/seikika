//! Pull a Seikika package from an OCI registry (D89, amended): `oci://REGISTRY/REPO:TAG`, and
//! `github:` packages through `SEIKIKA_PACKAGE_MIRROR`.
//!
//! Seikika keeps no registry settings of its own. Credentials come from the files the machine's
//! container tools already wrote: Docker's `config.json` (`$DOCKER_CONFIG`, else `~/.docker`),
//! including `credHelpers` and `credsStore` (`docker-credential-gcloud`, `-ecr-login`, …), then
//! Podman's `auth.json`. `oci-client` answers the registry's challenge: the token exchange most
//! hosted registries use, or Basic. An `identitytoken` (what `az acr login` leaves, through
//! `docker login`) is an OAuth2 refresh token: Seikika exchanges it at the registry's token realm
//! for a pull-scoped access token, as Docker does. With no credentials, the pull is anonymous.
//!
//! A package is one layer: a layer of media type [`PACKAGE_LAYER`] (an artifact pushed with
//! `oras push`, with `artifactType: application/vnd.seikika.package.v0` by convention), or the
//! only layer of an ordinary image (`FROM scratch`, `COPY . /`), so any tool a CI already uses
//! to push images can publish one. The package is the layer's root, or its only top-level
//! directory (`oras push REF DIR/` keeps the directory's name). Only regular files
//! and directories are unpacked; links, devices and paths that leave the package are refused.
//! The layer's root must hold `seikika-package.yaml`. `seikika.lock` then pins the content hash,
//! as it does for git, so a moved tag or a dishonest mirror is caught.

use flate2::read::GzDecoder;
use oci_client::client::{ClientConfig, ClientProtocol};
use oci_client::manifest::{ImageIndexEntry, OciDescriptor};
use oci_client::secrets::RegistryAuth;
use oci_client::{Client, Reference};
use seikika_model::package::{OciRef, OciSpec};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// The Seikika package layer: a tar.gz of the package directory.
pub const PACKAGE_LAYER: &str = "application/vnd.seikika.package.layer.v0.tar+gzip";
/// Ordinary image layers, accepted when an image has exactly one.
const IMAGE_LAYERS: [&str; 4] = [
    "application/vnd.oci.image.layer.v1.tar",
    "application/vnd.oci.image.layer.v1.tar+gzip",
    "application/vnd.docker.image.rootfs.diff.tar",
    "application/vnd.docker.image.rootfs.diff.tar.gzip",
];
/// Largest layer we download, and largest package we unpack: standards are text.
const MAX_LAYER: i64 = 64 << 20;
const MAX_UNPACKED: u64 = 256 << 20;

/// What was pulled: the manifest's digest.
pub struct Pulled {
    pub digest: String,
}

/// `SEIKIKA_PACKAGE_MIRROR=oci://HOST[/PREFIX]`: where `github:OWNER/REPO[/SUBDIR]@VERSION` is
/// pulled from instead of git, as `HOST/PREFIX/owner/repo[/subdir]:VERSION`.
pub fn mirror_spec(mirror: &str, git: &seikika_model::package::GitSpec) -> Result<OciSpec, String> {
    let base = mirror.trim_end_matches('/');
    let mut path = format!("{}/{}", git.owner, git.repo).to_ascii_lowercase();
    if let Some(sub) = &git.subdir {
        path = format!("{path}/{}", sub.to_ascii_lowercase());
    }
    let spec = format!("{base}/{path}:{}", git.version);
    match seikika_model::package::parse_oci(&spec) {
        Some(Ok(o)) => Ok(o),
        Some(Err(e)) => Err(format!("SEIKIKA_PACKAGE_MIRROR: {e}")),
        None => Err(format!(
            "SEIKIKA_PACKAGE_MIRROR must be oci://HOST[/PREFIX], not {mirror:?}"
        )),
    }
}

fn reference(spec: &OciSpec) -> Reference {
    match &spec.reference {
        OciRef::Tag(t) => {
            Reference::with_tag(spec.registry.clone(), spec.repository.clone(), t.clone())
        }
        OciRef::Digest(d) => {
            Reference::with_digest(spec.registry.clone(), spec.repository.clone(), d.clone())
        }
    }
}

/// Loopback registries speak plain HTTP, as Docker allows; everything else is HTTPS.
fn loopback(registry: &str) -> bool {
    let host = registry
        .strip_prefix('[')
        .and_then(|r| r.split_once(']').map(|(h, _)| h))
        .unwrap_or_else(|| registry.rsplit_once(':').map_or(registry, |(h, _)| h));
    host == "localhost"
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// A package is platform-independent: from an image index take the first manifest that isn't an
/// attestation (`unknown/unknown`, which `docker buildx` adds).
fn any_platform(entries: &[ImageIndexEntry]) -> Option<String> {
    entries
        .iter()
        .find(|e| {
            e.platform
                .as_ref()
                .is_none_or(|p| p.os.to_string() != "unknown")
        })
        .map(|e| e.digest.clone())
}

fn docker_config_file() -> PathBuf {
    std::env::var_os("DOCKER_CONFIG")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".docker")))
        .unwrap_or_default()
        .join("config.json")
}

/// What the machine's container tools stored for a registry.
#[derive(Debug, PartialEq)]
pub enum Credential {
    /// Basic credentials, or none (anonymous).
    Auth(RegistryAuth),
    /// A Docker `identitytoken`: an OAuth2 refresh token for the registry's token service.
    IdentityToken(String),
}

/// The registry's credentials from Docker's config (then Podman's), or anonymous.
pub fn credentials(registry: &str) -> Result<Credential, String> {
    use docker_credential::{CredentialRetrievalError as E, DockerCredential as C};
    let from = |r: Result<C, E>, file: &str| -> Result<Option<Credential>, String> {
        match r {
            Ok(C::UsernamePassword(u, p)) => Ok(Some(Credential::Auth(RegistryAuth::Basic(u, p)))),
            Ok(C::IdentityToken(t)) => Ok(Some(Credential::IdentityToken(t))),
            Err(E::NoCredentialConfigured | E::ConfigNotFound) => Ok(None),
            Err(E::ConfigReadError) => Ok(None),
            // A store such as `desktop` with no entry for this registry: anonymous, as Docker.
            Err(E::HelperFailure { stdout, stderr, .. })
                if format!("{stdout}{stderr}").contains("credentials not found") =>
            {
                Ok(None)
            }
            Err(E::HelperFailure { helper, stderr, .. }) => {
                Err(format!("{helper} get {registry} failed: {}", stderr.trim()))
            }
            Err(E::HelperCommunicationError) => Err(format!(
                "{file} names a credential helper for {registry} that isn't on PATH \
                 (docker-credential-<name>); install it or remove it from {file}"
            )),
            Err(e) => Err(format!("{file}: {e}")),
        }
    };
    let docker = docker_config_file();
    if docker.is_file()
        && std::fs::read_to_string(&docker)
            .is_ok_and(|t| serde_json::from_str::<serde_json::Value>(&t).is_err())
    {
        return Err(format!("{} is not valid JSON", docker.display()));
    }
    if let Some(auth) = from(
        docker_credential::get_credential(registry),
        "Docker's config.json",
    )? {
        return Ok(auth);
    }
    if let Some(auth) = from(
        docker_credential::get_podman_credential(registry),
        "Podman's auth.json",
    )? {
        return Ok(auth);
    }
    Ok(Credential::Auth(RegistryAuth::Anonymous))
}

/// `key="value"` pairs of a `Bearer` challenge, or `None` for another scheme.
fn bearer_challenge(header: &str) -> Option<std::collections::HashMap<String, String>> {
    let (scheme, params) = header.trim().split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let mut out = std::collections::HashMap::new();
    let mut rest = params.trim();
    while let Some((key, after)) = rest.split_once('=') {
        let key = key
            .trim()
            .trim_start_matches(',')
            .trim()
            .to_ascii_lowercase();
        let (value, tail) = match after.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"')?,
            None => after.split_once(',').unwrap_or((after, "")),
        };
        out.insert(key, value.to_string());
        rest = tail.trim_start_matches(',').trim();
    }
    Some(out)
}

/// `application/x-www-form-urlencoded`: unreserved bytes kept, the rest percent-encoded.
fn form(pairs: &[(&str, &str)]) -> String {
    let enc = |s: &str| {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect::<String>()
    };
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// Exchange a Docker identity token (an OAuth2 refresh token) for an access token that may pull
/// `spec`'s repository: the registry's `/v2/` challenge names the token realm and service, and
/// the realm answers the `refresh_token` grant (Distribution's OAuth2 token spec; ACR's
/// `/oauth2/token`). The token goes only to an HTTPS realm, or a loopback one.
async fn exchange_identity_token(spec: &OciSpec, refresh: &str) -> Result<RegistryAuth, String> {
    let scheme = if loopback(&spec.registry) {
        "http"
    } else {
        "https"
    };
    let http = reqwest::Client::new();
    let probe = http
        .get(format!("{scheme}://{}/v2/", spec.registry))
        .send()
        .await
        .map_err(|e| format!("identity token: {e}"))?;
    let header = probe
        .headers()
        .get(reqwest::header::WWW_AUTHENTICATE)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let challenge = bearer_challenge(&header).ok_or_else(|| {
        format!(
            "the credentials stored for {} are an identity token, but the registry answers \
             without a Bearer challenge ({header:?}) to exchange it at; log in with a username \
             and password or access token instead",
            spec.registry
        )
    })?;
    let realm = challenge
        .get("realm")
        .ok_or("identity token: the registry's challenge names no token realm")?;
    let realm_url =
        reqwest::Url::parse(realm).map_err(|e| format!("identity token: realm {realm}: {e}"))?;
    let safe = realm_url.scheme() == "https"
        || (realm_url.scheme() == "http" && realm_url.host_str().is_some_and(loopback));
    if !safe {
        return Err(format!(
            "identity token: the registry's token realm {realm} is not HTTPS; refusing to send it"
        ));
    }
    let scope = format!("repository:{}:pull", spec.repository);
    let body = form(&[
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh),
        (
            "service",
            challenge.get("service").map_or("", String::as_str),
        ),
        ("scope", &scope),
        ("client_id", "seikika"),
    ]);
    let resp = http
        .post(realm_url)
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(body)
        .send()
        .await
        .map_err(|e| format!("identity token: {e}"))?;
    let status = resp.status();
    let json: serde_json::Value = resp.json().await.unwrap_or_default();
    match json["access_token"].as_str() {
        Some(token) if status.is_success() => Ok(RegistryAuth::Bearer(token.into())),
        _ => Err(format!(
            "the identity token stored for {} was refused by {realm} (HTTP {status}); it may have \
             expired: log in again (for ACR, `az acr login --name …`)",
            spec.registry
        )),
    }
}

/// The one layer that holds the package.
fn package_layer(layers: &[OciDescriptor]) -> Result<&OciDescriptor, String> {
    let ours: Vec<_> = layers
        .iter()
        .filter(|l| l.media_type == PACKAGE_LAYER)
        .collect();
    match (ours.as_slice(), layers) {
        ([one], _) => Ok(one),
        ([], [one]) if IMAGE_LAYERS.contains(&one.media_type.as_str()) => Ok(one),
        ([], [one]) => Err(format!(
            "its only layer is {}, not a tar or tar.gz layer",
            one.media_type
        )),
        ([], []) => Err("it has no layers".into()),
        ([], many) => Err(format!(
            "it has {} layers; a package image needs exactly one (use a single COPY onto FROM scratch, or push the {PACKAGE_LAYER} layer)",
            many.len()
        )),
        (many, _) => Err(format!("it has {} {PACKAGE_LAYER} layers", many.len())),
    }
}

/// Unpack a tar or tar.gz layer into `into`: regular files and directories only, every path
/// inside `into`. Returns the number of files.
pub fn unpack(layer: &[u8], into: &Path) -> Result<usize, String> {
    let reader: Box<dyn Read> = if layer.starts_with(&[0x1f, 0x8b]) {
        Box::new(GzDecoder::new(layer))
    } else {
        Box::new(layer)
    };
    let mut archive = tar::Archive::new(reader.take(MAX_UNPACKED + 1));
    let (mut files, mut bytes) = (0usize, 0u64);
    for entry in archive
        .entries()
        .map_err(|e| format!("not a tar layer: {e}"))?
    {
        let mut entry = entry.map_err(|e| format!("bad tar entry: {e}"))?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        let shown = path.display().to_string();
        let mut rel = PathBuf::new();
        for c in path.components() {
            match c {
                Component::Normal(p) => rel.push(p),
                Component::CurDir => {}
                _ => return Err(format!("{shown}: a path outside the package")),
            }
        }
        if rel
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with(".wh."))
        {
            return Err(format!(
                "{shown}: an image whiteout; build the package in one layer"
            ));
        }
        use tar::EntryType as T;
        match entry.header().entry_type() {
            T::Directory => {
                std::fs::create_dir_all(into.join(&rel)).map_err(|e| e.to_string())?;
            }
            T::Regular | T::Continuous => {
                bytes += entry.header().size().unwrap_or(0);
                if bytes > MAX_UNPACKED {
                    return Err(format!("unpacks to more than {MAX_UNPACKED} bytes"));
                }
                let dest = into.join(&rel);
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut out = std::fs::File::create(&dest).map_err(|e| format!("{shown}: {e}"))?;
                std::io::copy(&mut entry, &mut out).map_err(|e| format!("{shown}: {e}"))?;
                files += 1;
            }
            T::XGlobalHeader | T::XHeader | T::GNULongName | T::GNULongLink => {}
            other => {
                return Err(format!(
                    "{shown}: a {other:?} entry; a package holds only files"
                ));
            }
        }
    }
    Ok(files)
}

/// Where the package starts in an unpacked layer: its root, or its only top-level directory
/// (`oras push REF DIR/` keeps the directory's name).
pub fn package_root(unpacked: &Path) -> Result<PathBuf, String> {
    if unpacked.join("seikika-package.yaml").is_file() {
        return Ok(unpacked.to_path_buf());
    }
    let entries: Vec<PathBuf> = std::fs::read_dir(unpacked)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    match entries.as_slice() {
        [only] if only.join("seikika-package.yaml").is_file() => Ok(only.clone()),
        _ => Err(
            "the layer has no seikika-package.yaml at its root or in its only top-level directory"
                .into(),
        ),
    }
}

/// Pull `spec` and unpack it at `into`, which must not exist yet. The package lands in a
/// sibling directory first and is renamed into place, so a failed pull leaves no cache entry.
pub async fn pull(spec: &OciSpec, into: &Path) -> Result<Pulled, String> {
    let shown = display(spec);
    let auth = match credentials(&spec.registry).map_err(|e| format!("{shown}: {e}"))? {
        Credential::Auth(auth) => auth,
        Credential::IdentityToken(t) => exchange_identity_token(spec, &t)
            .await
            .map_err(|e| format!("{shown}: {e}"))?,
    };
    let anonymous = matches!(auth, RegistryAuth::Anonymous);
    let hint = |e: &dyn std::fmt::Display| login_hint(&shown, &spec.registry, anonymous, e);
    let client = client_for(spec);
    let image = reference(spec);
    let (manifest, digest) = client
        .pull_image_manifest(&image, &auth)
        .await
        .map_err(|e| hint(&e))?;
    let layer = package_layer(&manifest.layers)
        .map_err(|e| format!("{shown} is not a Seikika package: {e}"))?;
    if !(0..=MAX_LAYER).contains(&layer.size) {
        return Err(format!(
            "{shown}: its layer is {} bytes, outside the allowed range 0..={MAX_LAYER}",
            layer.size
        ));
    }
    // A fixed slice bounds the receiver even when the registry misstates the size.
    let mut blob = vec![0; layer.size as usize];
    let mut target = std::io::Cursor::new(blob.as_mut_slice());
    client
        .pull_blob(&image, layer, &mut target)
        .await
        .map_err(|e| hint(&e))?;
    if target.position() != layer.size as u64 {
        return Err(format!(
            "{shown}: downloaded layer is shorter than its descriptor"
        ));
    }
    place(&blob, into).map_err(|e| format!("{shown}: {e}"))?;
    Ok(Pulled { digest })
}

/// The spec as a person wrote it, for messages.
fn display(spec: &OciSpec) -> String {
    let reference = match &spec.reference {
        OciRef::Tag(t) => format!(":{t}"),
        OciRef::Digest(d) => format!("@{d}"),
    };
    format!("oci://{}/{}{reference}", spec.registry, spec.repository)
}

/// HTTPS, except plain HTTP for a loopback registry; any platform of an index will do.
fn client_for(spec: &OciSpec) -> Client {
    Client::new(ClientConfig {
        protocol: if loopback(&spec.registry) {
            ClientProtocol::HttpsExcept(vec![spec.registry.clone()])
        } else {
            ClientProtocol::Https
        },
        connect_timeout: Some(std::time::Duration::from_secs(15)),
        read_timeout: Some(std::time::Duration::from_secs(60)),
        platform_resolver: Some(Box::new(any_platform)),
        ..Default::default()
    })
}

/// A registry error, with how to log in when it was refused.
fn login_hint(shown: &str, registry: &str, anonymous: bool, e: &dyn std::fmt::Display) -> String {
    let text = e.to_string();
    let lower = text.to_ascii_lowercase();
    let denied = ["401", "403", "authoriz", "denied", "authentication"]
        .iter()
        .any(|w| lower.contains(w));
    if !denied {
        return format!("{shown}: {text}");
    }
    format!(
        "{shown}: {text}{}. Seikika uses the credentials your container tools stored: run `docker login {registry}`, or your provider's login (`gcloud auth configure-docker {registry}`, `aws ecr get-login-password | docker login --username AWS --password-stdin {registry}`, `az acr login --name …`)",
        if anonymous {
            " (no credentials found)"
        } else {
            ""
        },
    )
}

/// Unpack the layer next to `into` and move the package root into place, so a failed pull
/// leaves no partial package in the cache.
fn place(blob: &[u8], into: &Path) -> Result<(), String> {
    let parent = into.parent().ok_or("no cache directory")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let partial = parent.join(format!(
        ".{}.partial-{}",
        into.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&partial);
    std::fs::create_dir_all(&partial).map_err(|e| e.to_string())?;
    let placed = unpack(blob, &partial)
        .and_then(|_| package_root(&partial))
        .and_then(|root| {
            std::fs::rename(&root, into).map_err(|e| format!("{}: {e}", into.display()))
        });
    let _ = std::fs::remove_dir_all(&partial);
    placed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(entries: &[(&str, tar::EntryType, &[u8])]) -> Vec<u8> {
        let mut b = tar::Builder::new(Vec::new());
        for (path, kind, body) in entries {
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(*kind);
            h.set_size(body.len() as u64);
            h.set_mode(0o644);
            if *kind == tar::EntryType::Symlink {
                h.set_link_name("/etc/passwd").unwrap();
            }
            // set_path refuses `..`; write the raw name to build a hostile archive.
            let name = h.as_old_mut().name.as_mut();
            name[..path.len()].copy_from_slice(path.as_bytes());
            h.set_cksum();
            b.append(&h, *body).unwrap();
        }
        b.into_inner().unwrap()
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("seikika-oci-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn unpacks_files_from_tar_and_tar_gz() {
        use tar::EntryType as T;
        let raw = layer(&[
            ("./", T::Directory, b""),
            ("./seikika-package.yaml", T::Regular, b"name: x\n"),
            ("fragments/a.yaml", T::Regular, b"kinds: []\n"),
        ]);
        let d = dir("plain");
        assert_eq!(unpack(&raw, &d), Ok(2));
        assert_eq!(
            std::fs::read_to_string(d.join("fragments/a.yaml")).unwrap(),
            "kinds: []\n"
        );
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut gz, &raw).unwrap();
        let d = dir("gz");
        assert_eq!(unpack(&gz.finish().unwrap(), &d), Ok(2));
    }

    #[test]
    fn refuses_links_traversal_whiteouts_and_layers_without_a_package() {
        use tar::EntryType as T;
        let ok: (&str, T, &[u8]) = ("seikika-package.yaml", T::Regular, b"name: x\n");
        for (bad, why) in [
            (
                layer(&[ok, ("../escape", T::Regular, b"x")]),
                "outside the package",
            ),
            (layer(&[ok, ("fragments", T::Symlink, b"")]), "Symlink"),
            (layer(&[ok, ("a/.wh.b", T::Regular, b"")]), "whiteout"),
        ] {
            let err = unpack(&bad, &dir("bad")).unwrap_err();
            assert!(err.contains(why), "{err}");
        }
    }

    #[test]
    fn the_package_is_the_layer_root_or_its_only_directory() {
        use tar::EntryType as T;
        let d = dir("root");
        unpack(&layer(&[("seikika-package.yaml", T::Regular, b"x")]), &d).unwrap();
        assert_eq!(package_root(&d).unwrap(), d);
        let d = dir("nested");
        unpack(&layer(&[("ci/seikika-package.yaml", T::Regular, b"x")]), &d).unwrap();
        assert_eq!(package_root(&d).unwrap(), d.join("ci"));
        let d = dir("none");
        unpack(
            &layer(&[("a/x", T::Regular, b"x"), ("b/y", T::Regular, b"y")]),
            &d,
        )
        .unwrap();
        assert!(
            package_root(&d)
                .unwrap_err()
                .contains("no seikika-package.yaml")
        );
    }

    #[test]
    fn picks_the_package_layer_or_an_only_image_layer() {
        let d = |m: &str| OciDescriptor {
            media_type: m.into(),
            ..Default::default()
        };
        let ours = [d("application/vnd.oci.empty.v1+json"), d(PACKAGE_LAYER)];
        assert_eq!(package_layer(&ours).unwrap().media_type, PACKAGE_LAYER);
        let image = [d(IMAGE_LAYERS[1])];
        assert_eq!(package_layer(&image).unwrap().media_type, IMAGE_LAYERS[1]);
        let two = [d(IMAGE_LAYERS[1]), d(IMAGE_LAYERS[1])];
        assert!(package_layer(&two).unwrap_err().contains("exactly one"));
        assert!(
            package_layer(&[d("application/x-foo")])
                .unwrap_err()
                .contains("not a tar")
        );
    }

    #[test]
    fn loopback_registries_use_http() {
        for (r, want) in [
            ("localhost:5000", true),
            ("127.0.0.1:5000", true),
            ("[::1]:5000", true),
            ("localhost", true),
            ("europe-docker.pkg.dev", false),
            ("10.0.0.1:5000", false),
        ] {
            assert_eq!(loopback(r), want, "{r}");
        }
    }

    #[test]
    fn bearer_challenges_and_token_forms() {
        let c = bearer_challenge(
            r#"Bearer realm="https://reg.azurecr.io/oauth2/token",service="reg.azurecr.io",scope="repository:a/b:pull,push""#,
        )
        .unwrap();
        assert_eq!(c["realm"], "https://reg.azurecr.io/oauth2/token");
        assert_eq!(c["service"], "reg.azurecr.io");
        assert_eq!(c["scope"], "repository:a/b:pull,push");
        assert!(bearer_challenge(r#"Basic realm="https://x/""#).is_none());
        assert_eq!(
            form(&[("scope", "repository:a/b:pull"), ("t", "x+y/=")]),
            "scope=repository%3Aa%2Fb%3Apull&t=x%2By%2F%3D"
        );
    }

    #[test]
    fn mirror_names_follow_the_git_path() {
        let g = seikika_model::package::parse_git("github:Acme/Standards/ci@v1.2.0").unwrap();
        let o = mirror_spec("oci://registry.internal/seikika/", &g).unwrap();
        assert_eq!(o.registry, "registry.internal");
        assert_eq!(o.repository, "seikika/acme/standards/ci");
        assert_eq!(o.reference, OciRef::Tag("1.2.0".into()));
        assert!(mirror_spec("https://registry.internal", &g).is_err());
        let branch = seikika_model::package::parse_git("github:acme/s@feature/x").unwrap();
        assert!(mirror_spec("oci://registry.internal", &branch).is_err());
    }
}
