//! Read-only Distribution transport. Choose a body budget from the HTTP status before
//! reading any bytes, including responses from registry token services.
use super::{Credential, any_platform, bearer_challenge, form, loopback};
use oci_client::Reference;
use oci_client::manifest::{
    IMAGE_MANIFEST_LIST_MEDIA_TYPE, IMAGE_MANIFEST_MEDIA_TYPE, OCI_IMAGE_INDEX_MEDIA_TYPE,
    OCI_IMAGE_MEDIA_TYPE, OciDescriptor, OciImageManifest, OciManifest,
};
use oci_client::secrets::RegistryAuth;
use reqwest::{Client, RequestBuilder, Response, Url, header};
use sha2::{Digest, Sha256, Sha384, Sha512};
use std::time::Duration;

const ERROR_LIMIT: usize = 64 * 1024;
const TOKEN_LIMIT: usize = 1024 * 1024;
// The OCI Distribution specification requires support for manifests of at least 4 MiB.
const MANIFEST_LIMIT: usize = 16 * 1024 * 1024;
const MANIFEST_TYPES: [&str; 4] = [
    IMAGE_MANIFEST_MEDIA_TYPE,
    IMAGE_MANIFEST_LIST_MEDIA_TYPE,
    OCI_IMAGE_MEDIA_TYPE,
    OCI_IMAGE_INDEX_MEDIA_TYPE,
];

fn network_error(e: reqwest::Error) -> String {
    e.without_url().to_string()
}

async fn collect(mut response: Response, limit: usize, retain: bool) -> Result<Vec<u8>, String> {
    let over = || format!("response exceeds {limit} bytes");
    if response
        .content_length()
        .is_some_and(|size| size > limit as u64)
    {
        return Err(over());
    }
    let mut body: Vec<u8> = Vec::new();
    let mut remaining = limit;
    while let Some(chunk) = response.chunk().await.map_err(network_error)? {
        remaining = remaining.checked_sub(chunk.len()).ok_or_else(over)?;
        if retain {
            if chunk.len() > body.capacity() - body.len() {
                let capacity = (body.len() + chunk.len())
                    .max(body.capacity().saturating_mul(2))
                    .min(limit);
                body.reserve_exact(capacity - body.len());
            }
            body.extend_from_slice(&chunk);
        }
    }
    Ok(body)
}

async fn registry_error(response: Response) -> String {
    let status = response.status();
    // Raw registry diagnostics can contain secrets. Count them without retaining them.
    match tokio::time::timeout(
        Duration::from_secs(15),
        collect(response, ERROR_LIMIT, false),
    )
    .await
    {
        Ok(Ok(_)) => format!("registry returned HTTP {status}"),
        Ok(Err(e)) => format!("registry returned HTTP {status}: {e}"),
        Err(_) => format!("registry returned HTTP {status}: diagnostic read timed out"),
    }
}

async fn read_body(response: Response, limit: usize) -> Result<Vec<u8>, String> {
    if response.status().is_success() {
        collect(response, limit, true).await
    } else {
        Err(registry_error(response).await)
    }
}

fn trusted_transport(url: &Url) -> bool {
    url.scheme() == "https" || (url.scheme() == "http" && url.host_str().is_some_and(loopback))
}

// A registry may delegate a file transfer to a CDN. Challenges and token exchanges
// are origin-bound because their responses select where credentials will be used.
fn allowed_redirect(from: &Url, to: &Url, allow_cdn: bool) -> bool {
    trusted_transport(to)
        && (from.scheme() != "https" || to.scheme() == "https")
        && (from.origin() == to.origin() || (allow_cdn && to.scheme() == "https"))
}

fn client(allow_cdn: bool) -> Result<Client, String> {
    Client::builder()
        // Redirects may start at signed download URLs. Their queries are private.
        .referer(false)
        .redirect(reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() < 10
                && attempt
                    .previous()
                    .last()
                    .is_some_and(|from| allowed_redirect(from, attempt.url(), allow_cdn))
            {
                attempt.follow()
            } else {
                attempt.error("registry redirect outside allowed transport policy")
            }
        }))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(network_error)
}

fn authenticated(request: RequestBuilder, auth: &RegistryAuth) -> RequestBuilder {
    match auth {
        RegistryAuth::Basic(user, password) => request.basic_auth(user, Some(password)),
        RegistryAuth::Bearer(token) => request.bearer_auth(token),
        RegistryAuth::Anonymous => request,
    }
}

async fn exchange_token(
    http: &Client,
    image: &Reference,
    credential: Credential,
    challenge: &std::collections::HashMap<String, String>,
) -> Result<RegistryAuth, String> {
    let realm = challenge
        .get("realm")
        .ok_or("registry challenge has no token realm")?;
    let realm = Url::parse(realm).map_err(|_| "invalid registry token realm")?;
    if realm.scheme() != "https"
        && !(realm.scheme() == "http"
            && loopback(image.resolve_registry())
            && realm.host_str().is_some_and(loopback))
    {
        return Err("registry token realm requires HTTPS".into());
    }
    let scope = format!("repository:{}:pull", image.repository());
    let service = challenge.get("service").map(String::as_str);
    let refresh = matches!(credential, Credential::IdentityToken(_));
    let request = match credential {
        Credential::IdentityToken(refresh) => http
            .post(realm)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", &refresh),
                ("service", service.unwrap_or_default()),
                ("scope", &scope),
                ("client_id", "seikika"),
            ])),
        Credential::Auth(auth) => {
            let mut req = http.get(realm).query(&[("scope", &scope)]);
            if let Some(service) = service {
                req = req.query(&[("service", service)]);
            }
            authenticated(req, &auth)
        }
    };
    let response = request
        .timeout(Duration::from_secs(60))
        .send()
        .await
        .map_err(network_error)?;
    let status = response.status();
    let bytes = read_body(response, TOKEN_LIMIT).await.map_err(|e| {
        if refresh && matches!(status.as_u16(), 400 | 401 | 403) {
            format!("{e}: identity token refused, log in again")
        } else {
            e
        }
    })?;
    let json: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| "invalid registry token response")?;
    let token = ["token", "access_token"]
        .iter()
        .find_map(|key| json[*key].as_str().filter(|s| !s.is_empty()))
        .ok_or("registry returned no token")?;
    Ok(RegistryAuth::Bearer(token.into()))
}

pub(super) struct Registry {
    http: Client,
    repository: String,
    auth: RegistryAuth,
}

impl Registry {
    pub(super) async fn connect(image: &Reference, credential: Credential) -> Result<Self, String> {
        let host = image.resolve_registry();
        let scheme = if loopback(host) { "http" } else { "https" };
        let base = format!("{scheme}://{host}/v2/");
        let auth_http = client(false)?;
        let probe = auth_http.get(&base).send().await.map_err(network_error)?;
        if !probe.status().is_success() && probe.status() != reqwest::StatusCode::UNAUTHORIZED {
            return Err(registry_error(probe).await);
        }
        let headers = || {
            probe
                .headers()
                .get_all(header::WWW_AUTHENTICATE)
                .iter()
                .filter_map(|v| v.to_str().ok())
        };
        let challenge = headers().find_map(bearer_challenge);
        let basic = headers()
            .flat_map(http_auth::parser::ChallengeParser::new)
            .flatten()
            .any(|c| c.scheme.eq_ignore_ascii_case("basic"));
        drop(probe);
        let auth = match challenge {
            Some(challenge) => exchange_token(&auth_http, image, credential, &challenge).await?,
            None => match credential {
                Credential::Auth(auth) if basic => auth,
                Credential::Auth(_) => RegistryAuth::Anonymous,
                Credential::IdentityToken(_) => {
                    return Err("identity token requires a Bearer challenge".into());
                }
            },
        };
        Ok(Self {
            http: client(true)?,
            repository: format!("{base}{}", image.repository()),
            auth,
        })
    }

    async fn get(&self, path: &str) -> Result<Response, String> {
        authenticated(
            self.http
                .get(format!("{}/{path}", self.repository))
                .header(header::ACCEPT, MANIFEST_TYPES.join(", ")),
            &self.auth,
        )
        .send()
        .await
        .map_err(network_error)
    }

    async fn manifest(&self, image: &Reference) -> Result<(OciManifest, String), String> {
        let reference = image.digest().or(image.tag()).unwrap_or("latest");
        let response = self.get(&format!("manifests/{reference}")).await?;
        let (body, digest) = checked_body(response, MANIFEST_LIMIT, image.digest()).await?;
        let manifest: OciManifest =
            serde_json::from_slice(&body).map_err(|e| format!("invalid registry manifest: {e}"))?;
        let version = match &manifest {
            OciManifest::Image(v) => v.schema_version,
            OciManifest::ImageIndex(v) => v.schema_version,
        };
        if version != 2 || !MANIFEST_TYPES.contains(&manifest.content_type()) {
            return Err("unsupported registry manifest version or media type".into());
        }
        Ok((manifest, digest))
    }

    pub(super) async fn image_manifest(
        &self,
        image: &Reference,
    ) -> Result<(OciImageManifest, String), String> {
        match self.manifest(image).await? {
            (OciManifest::Image(manifest), digest) => Ok((manifest, digest)),
            (OciManifest::ImageIndex(index), _) => {
                let selected =
                    any_platform(&index.manifests).ok_or("no package manifest in image index")?;
                validate_digest_syntax(&selected)?;
                match self
                    .manifest(&image.clone_with_digest(selected.clone()))
                    .await?
                {
                    (OciManifest::Image(manifest), _) => Ok((manifest, selected)),
                    _ => Err("expected an image manifest in the selected index entry".into()),
                }
            }
        }
    }

    pub(super) async fn blob(&self, layer: &OciDescriptor) -> Result<Vec<u8>, String> {
        validate_digest_syntax(&layer.digest)?;
        let mut response = self.get(&format!("blobs/{}", layer.digest)).await?;
        for url in layer.urls.iter().flatten() {
            if response.status().is_success() {
                break;
            }
            let url = Url::parse(url).map_err(|_| "invalid alternate layer URL")?;
            if trusted_transport(&url)
                && (url.scheme() == "https" || self.repository.starts_with("http://"))
            {
                // Descriptor-supplied locations never receive the registry credentials.
                response = self.http.get(url).send().await.map_err(network_error)?;
            }
        }
        let expected = layer.size as usize;
        let (bytes, _) = checked_body(response, expected, Some(&layer.digest)).await?;
        if bytes.len() != expected {
            return Err("downloaded layer is shorter than its descriptor".into());
        }
        Ok(bytes)
    }
}

fn validate_digest_syntax(digest: &str) -> Result<(), String> {
    let (algo, value) = digest.split_once(':').ok_or("invalid OCI digest")?;
    if !matches!(
        (algo, value.len()),
        ("sha256", 64) | ("sha384", 96) | ("sha512", 128)
    ) || !value.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("unsupported or invalid OCI digest".into());
    }
    Ok(())
}

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn verify(body: &[u8], digest: &str) -> Result<(), String> {
    validate_digest_syntax(digest)?;
    let (algo, expected) = digest.split_once(':').expect("validated digest");
    let actual = match algo {
        "sha256" => hex(Sha256::digest(body)),
        "sha384" => hex(Sha384::digest(body)),
        _ => hex(Sha512::digest(body)),
    };
    if actual != expected {
        return Err("registry content digest mismatch".into());
    }
    Ok(())
}

async fn checked_body(
    response: Response,
    limit: usize,
    expected: Option<&str>,
) -> Result<(Vec<u8>, String), String> {
    if !response.status().is_success() {
        return Err(registry_error(response).await);
    }
    let header = response
        .headers()
        .get("docker-content-digest")
        .map(|h| h.to_str().map(str::to_owned))
        .transpose()
        .map_err(|_| "invalid content digest header")?
        .filter(|v| !v.is_empty());
    let bytes = collect(response, limit, true).await?;
    if let Some(expected) = expected {
        verify(&bytes, expected)?;
    }
    if let Some(digest) = header.as_deref().filter(|v| Some(*v) != expected) {
        verify(&bytes, digest)?;
    }
    let digest = header
        .or_else(|| expected.map(str::to_owned))
        .unwrap_or_else(|| format!("sha256:{}", hex(Sha256::digest(&bytes))));
    Ok((bytes, digest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_stay_on_the_challenge_origin_and_transfers_can_use_https_cdns() {
        let registry = Url::parse("https://registry.example/v2/").unwrap();
        let path = registry.join("/token").unwrap();
        let cdn = Url::parse("https://cdn.example/layer").unwrap();
        let plain = Url::parse("http://127.0.0.1/layer").unwrap();
        assert!(allowed_redirect(&registry, &path, false));
        assert!(!allowed_redirect(&registry, &cdn, false));
        assert!(allowed_redirect(&registry, &cdn, true));
        assert!(!allowed_redirect(&registry, &plain, true));
        assert!(allowed_redirect(&plain, &plain, false));
    }
}
