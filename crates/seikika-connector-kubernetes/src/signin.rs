//! Signs in to a cloud's managed clusters with the identity the portal runs as.
//!
//! Each read asks for a new token that lasts an hour or less, so there is no key to store or to
//! rotate. Every setting is given in the connector's config: the portal does not pass its own
//! environment to connectors.

use crate::model;
use aws_lc_rs::{digest, hmac};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use reqwest::{Client, RequestBuilder, Url};
use seikika_connect::hub::rfc3339;
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Microsoft's application for every AKS cluster with Entra ID sign-in, in every Azure cloud.
const AKS_SERVER: &str = "6dae42f8-4368-4678-94ff-3960e28e3630";
/// Where Google's machines, GKE pods and Cloud Run get their own account's tokens.
const GOOGLE_METADATA: &str = "http://metadata.google.internal";
/// What gke-gcloud-auth-plugin asks for. Without the second, a token can name its account by number,
/// and a role bound to the account's email does not match.
const GOOGLE_SCOPES: &str =
    "https://www.googleapis.com/auth/cloud-platform,https://www.googleapis.com/auth/userinfo.email";
/// The addresses that hand AWS credentials to a container: ECS, and EKS Pod Identity.
const AWS_CONTAINER: [&str; 3] = ["169.254.170.2", "169.254.170.23", "[fd00:ec2::23]"];
/// Longest answer read from an identity service, in characters, when it refuses.
const MAX_SAID: usize = 300;

/// `signIn`: exactly one cloud.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SignIn {
    Eks(Eks),
    Gke(Gke),
    Aks(Aks),
}

/// An IAM role, through IAM roles for service accounts (`roleArn` and `tokenFile`) or through
/// what EKS Pod Identity and ECS offer a container (`credentialsUrl`).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Eks {
    cluster_name: String,
    region: String,
    role_arn: Option<String>,
    token_file: Option<PathBuf>,
    sts_url: Option<String>,
    credentials_url: Option<String>,
    credentials_token_file: Option<PathBuf>,
}

/// The Google service account of the machine, pod or service the portal runs on.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Gke {
    metadata_url: Option<String>,
}

/// An Entra application or managed identity that trusts the pod's service account.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Aks {
    tenant_id: String,
    client_id: String,
    token_file: PathBuf,
    authority_url: Option<String>,
}

/// AWS credentials that expire.
struct Credentials {
    key: String,
    secret: String,
    session: String,
}

/// A checked `signIn`, ready to get tokens.
pub struct Identity {
    /// For https addresses, through the environment's proxy if it has one.
    http: Client,
    /// For addresses on this machine or link, which a proxy cannot reach.
    near: Client,
    sign_in: SignIn,
}

fn client(proxy: bool) -> Result<Client, String> {
    let builder = Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none());
    let builder = if proxy { builder } else { builder.no_proxy() };
    builder
        .build()
        .map_err(|_| "could not initialize the HTTP client".into())
}

/// An identity service's address: https, or plain http on this machine or to a host in `near`.
fn address(setting: &str, raw: &str, near: &[&str]) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| format!("{setting} is not a valid URL"))?;
    let host = url.host_str().unwrap_or_default();
    let local = matches!(host, "localhost" | "127.0.0.1" | "[::1]") || near.contains(&host);
    match url.scheme() {
        "https" => Ok(url),
        "http" if local => Ok(url),
        _ => Err(format!("{setting} must use https")),
    }
}

/// Letters, digits and `also`, so that a setting cannot change the address it is put in.
fn plain(setting: &str, value: &str, also: &[u8]) -> Result<(), String> {
    let ok = |b: u8| b.is_ascii_alphanumeric() || also.contains(&b);
    if value.is_empty() || value.len() > 200 || !value.bytes().all(ok) {
        return Err(format!("{setting} is not valid"));
    }
    Ok(())
}

impl Eks {
    /// `credentialsUrl`. ECS gives a path on its own address, and Pod Identity a whole URL.
    fn credentials_address(url: &str) -> Result<Url, String> {
        if url.starts_with('/') {
            let whole = format!("http://{}{url}", AWS_CONTAINER[0]);
            return address("eks.credentialsUrl", &whole, &AWS_CONTAINER);
        }
        address("eks.credentialsUrl", url, &AWS_CONTAINER)
    }

    fn check(&self) -> Result<(), String> {
        plain("eks.clusterName", &self.cluster_name, b"-_")?;
        plain("eks.region", &self.region, b"-")?;
        if let Some(url) = &self.sts_url {
            address("eks.stsUrl", url, &[])?;
        }
        if let Some(url) = &self.credentials_url {
            Eks::credentials_address(url)?;
        }
        match (&self.role_arn, &self.token_file, &self.credentials_url) {
            (Some(_), Some(_), None) | (None, None, Some(_)) => Ok(()),
            _ => Err("eks needs roleArn and tokenFile, or credentialsUrl alone. A setting taken from an environment variable that is not set counts as missing".into()),
        }
    }

    /// The region's STS host, which is the one EKS accepts in a token.
    fn sts_host(&self) -> String {
        let domain = if self.region.starts_with("cn-") {
            "amazonaws.com.cn"
        } else {
            "amazonaws.com"
        };
        format!("sts.{}.{domain}", self.region)
    }
}

impl Identity {
    /// Checks every setting, so that a wrong one stops the connector before it sends anything.
    pub fn new(sign_in: SignIn) -> Result<Self, String> {
        match &sign_in {
            SignIn::Eks(eks) => eks.check()?,
            SignIn::Gke(gke) => {
                if let Some(url) = &gke.metadata_url {
                    address(
                        "gke.metadataUrl",
                        url,
                        &["metadata.google.internal", "169.254.169.254"],
                    )?;
                }
            }
            SignIn::Aks(aks) => {
                plain("aks.tenantId", &aks.tenant_id, b"-.")?;
                plain("aks.clientId", &aks.client_id, b"-")?;
                if let Some(url) = &aks.authority_url {
                    address("aks.authorityUrl", url, &[])?;
                }
            }
        }
        Ok(Identity {
            http: client(true)?,
            near: client(false)?,
            sign_in,
        })
    }

    /// A new bearer token for the cluster's API server.
    pub async fn token(&self) -> Result<String, String> {
        match &self.sign_in {
            SignIn::Eks(eks) => {
                let credentials = self.aws(eks).await?;
                Ok(eks_token(eks, &credentials, SystemTime::now()))
            }
            SignIn::Gke(gke) => self.google(gke).await,
            SignIn::Aks(aks) => self.entra(aks).await,
        }
    }

    fn client(&self, url: &Url) -> &Client {
        match url.scheme() {
            "http" => &self.near,
            _ => &self.http,
        }
    }

    async fn aws(&self, eks: &Eks) -> Result<Credentials, String> {
        if let Some(url) = &eks.credentials_url {
            let url = Eks::credentials_address(url)?;
            let mut request = self.client(&url).get(url);
            let mut sent = String::new();
            if let Some(path) = &eks.credentials_token_file {
                sent = read("eks.credentialsTokenFile", path).await?;
                request = request.header("authorization", &sent);
            }
            let body = answer(request, "AWS container credentials", &sent).await?;
            let body: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            return credentials(
                |field| model::text(&body, &format!("/{field}")).to_owned(),
                "Token",
            );
        }
        let (Some(role), Some(path)) = (&eks.role_arn, &eks.token_file) else {
            return Err("eks needs roleArn and tokenFile".into());
        };
        let jwt = read("eks.tokenFile", path).await?;
        let sts = match &eks.sts_url {
            Some(url) => url.clone(),
            None => format!("https://{}/", eks.sts_host()),
        };
        let url = address("eks.stsUrl", &sts, &[])?;
        let form = [
            ("Action", "AssumeRoleWithWebIdentity"),
            ("Version", "2011-06-15"),
            ("RoleArn", role),
            ("RoleSessionName", "seikika-connector-kubernetes"),
            ("WebIdentityToken", &jwt),
            // The least AWS allows; the token made from them lasts 15 minutes.
            ("DurationSeconds", "900"),
        ];
        let request = post(self.client(&url), url, &form);
        let body = answer(request, "AWS STS", &jwt).await?;
        credentials(|field| element(&body, field).to_owned(), "SessionToken")
    }

    async fn google(&self, gke: &Gke) -> Result<String, String> {
        let base = gke.metadata_url.as_deref().unwrap_or(GOOGLE_METADATA);
        let path = "/computeMetadata/v1/instance/service-accounts/default/token";
        let mut url = Url::parse(base)
            .and_then(|u| u.join(path))
            .map_err(|_| "gke.metadataUrl is not a valid URL")?;
        url.query_pairs_mut().append_pair("scopes", GOOGLE_SCOPES);
        let request = self.near.get(url).header("metadata-flavor", "Google");
        access_token(
            &answer(request, "Google metadata server", "").await?,
            "Google metadata server",
        )
    }

    async fn entra(&self, aks: &Aks) -> Result<String, String> {
        let assertion = read("aks.tokenFile", &aks.token_file).await?;
        let authority = aks
            .authority_url
            .as_deref()
            .unwrap_or("https://login.microsoftonline.com");
        let url = format!(
            "{}/{}/oauth2/v2.0/token",
            authority.trim_end_matches('/'),
            aks.tenant_id
        );
        let url = address("aks.authorityUrl", &url, &[])?;
        let scope = format!("{AKS_SERVER}/.default");
        let form = [
            ("grant_type", "client_credentials"),
            ("client_id", &aks.client_id),
            ("scope", &scope),
            (
                "client_assertion_type",
                "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
            ),
            ("client_assertion", &assertion),
        ];
        let request = post(self.client(&url), url, &form);
        access_token(
            &answer(request, "Microsoft Entra ID", &assertion).await?,
            "Microsoft Entra ID",
        )
    }
}

fn post(client: &Client, url: Url, form: &[(&str, &str)]) -> RequestBuilder {
    let body: Vec<String> = form
        .iter()
        .map(|(k, v)| format!("{k}={}", encode(v)))
        .collect();
    client
        .post(url)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(body.join("&"))
}

/// Read for each sign-in, because Kubernetes replaces these files while a pod runs.
async fn read(setting: &str, path: &Path) -> Result<String, String> {
    let text = tokio::fs::read_to_string(path)
        .await
        .map_err(|e| format!("cannot read {setting}: {}", e.kind()))?;
    match text.trim() {
        "" => Err(format!("{setting} is empty")),
        text => Ok(text.to_owned()),
    }
}

/// The body of a successful answer. A refusal is told in the service's own words, which say what
/// to fix, unless they repeat the credential that was `sent`.
async fn answer(request: RequestBuilder, who: &str, sent: &str) -> Result<String, String> {
    let failed = |e: reqwest::Error| {
        let why = if e.is_timeout() {
            "timed out"
        } else {
            "could not connect"
        };
        format!("sign-in: {who}: {why}")
    };
    let response = request.send().await.map_err(failed)?;
    let status = response.status();
    let body = response.text().await.map_err(failed)?;
    if status.is_success() {
        return Ok(body);
    }
    let json: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let said = [
        model::text(&json, "/error_description"),
        model::text(&json, "/message"),
        element(&body, "Message"),
    ];
    let said = said.into_iter().find(|s| !s.is_empty()).unwrap_or_default();
    let line = said.lines().next().unwrap_or_default();
    // Entra's reason ends with ids that differ each time, on the same line.
    let line = line.split(" Trace ID: ").next().unwrap_or_default();
    let mut message = format!("sign-in: {who} returned HTTP {}", status.as_u16());
    if !line.is_empty() && (sent.is_empty() || !line.contains(sent)) {
        message.push_str(": ");
        message.extend(line.chars().take(MAX_SAID));
    }
    Err(message)
}

/// The text of the first `name` element. STS answers in XML, with values that need no unescaping.
fn element<'a>(xml: &'a str, name: &str) -> &'a str {
    xml.split_once(&format!("<{name}>"))
        .and_then(|(_, rest)| rest.split_once(&format!("</{name}>")))
        .map_or("", |(text, _)| text.trim())
}

fn access_token(body: &str, who: &str) -> Result<String, String> {
    let body: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    match model::text(&body, "/access_token") {
        "" => Err(format!("sign-in: {who} answered without a token")),
        token => Ok(token.to_owned()),
    }
}

fn credentials(field: impl Fn(&str) -> String, session: &str) -> Result<Credentials, String> {
    let c = Credentials {
        key: field("AccessKeyId"),
        secret: field("SecretAccessKey"),
        session: field(session),
    };
    if c.key.is_empty() || c.secret.is_empty() || c.session.is_empty() {
        return Err("sign-in: AWS answered without temporary credentials".into());
    }
    Ok(c)
}

/// Percent-encodes all but the unreserved characters, as Signature Version 4 requires.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(char::from(b));
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn mac(key: &[u8], text: &str) -> Vec<u8> {
    let key = hmac::Key::new(hmac::HMAC_SHA256, key);
    hmac::sign(&key, text.as_bytes()).as_ref().to_vec()
}

/// What `aws eks get-token` prints: a signed address that asks STS who signed it. The cluster
/// opens it to learn the role; nobody can use it for another cluster, or after 15 minutes.
fn eks_token(eks: &Eks, credentials: &Credentials, now: SystemTime) -> String {
    let seconds = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // 20261225T093137Z
    let time = rfc3339(seconds).replace(['-', ':'], "");
    let day = &time[..8];
    let host = eks.sts_host();
    let scope = format!("{day}/{}/sts/aws4_request", eks.region);
    // Signature Version 4 signs the query in order of name.
    let query = [
        ("Action", "GetCallerIdentity"),
        ("Version", "2011-06-15"),
        ("X-Amz-Algorithm", "AWS4-HMAC-SHA256"),
        ("X-Amz-Credential", &format!("{}/{scope}", credentials.key)),
        ("X-Amz-Date", &time),
        ("X-Amz-Expires", "60"),
        ("X-Amz-Security-Token", &credentials.session),
        ("X-Amz-SignedHeaders", "host;x-k8s-aws-id"),
    ]
    .map(|(k, v)| format!("{k}={}", encode(v)))
    .join("&");
    let empty = hex(digest::digest(&digest::SHA256, b"").as_ref());
    let request = format!(
        "GET\n/\n{query}\nhost:{host}\nx-k8s-aws-id:{}\n\nhost;x-k8s-aws-id\n{empty}",
        eks.cluster_name
    );
    let request = hex(digest::digest(&digest::SHA256, request.as_bytes()).as_ref());
    let key = [day, &eks.region, "sts", "aws4_request"].iter().fold(
        format!("AWS4{}", credentials.secret).into_bytes(),
        |key, part| mac(&key, part),
    );
    let signature = hex(&mac(
        &key,
        &format!("AWS4-HMAC-SHA256\n{time}\n{scope}\n{request}"),
    ));
    let url = format!("https://{host}/?{query}&X-Amz-Signature={signature}");
    format!("k8s-aws-v1.{}", URL_SAFE_NO_PAD.encode(url))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eks(region: &str) -> Eks {
        Eks {
            cluster_name: "prod_1".into(),
            region: region.into(),
            role_arn: None,
            token_file: None,
            sts_url: None,
            credentials_url: None,
            credentials_token_file: None,
        }
    }

    /// The signatures are those of AWS's own signer, botocore 1.45.8, for the same request.
    #[test]
    fn an_eks_token_is_signed_as_aws_signs_it() {
        let credentials = Credentials {
            key: "ASIAEXAMPLE".into(),
            secret: "secret/Key+1".into(),
            session: "session/To+ken==".into(),
        };
        // 2026-12-25T09:31:37Z
        let now = UNIX_EPOCH + Duration::from_secs(1_798_191_097);
        for (region, host, signature) in [
            (
                "eu-west-1",
                "sts.eu-west-1.amazonaws.com",
                "8e46d503581c7183ab05a6c626fe3193d7a867a3d386997b13626b86e48ad115",
            ),
            (
                "cn-north-1",
                "sts.cn-north-1.amazonaws.com.cn",
                "973c91b0b04058a50134a5fb9b47ac4f91ae467b226918c3d134a88680bc71e8",
            ),
        ] {
            let token = eks_token(&eks(region), &credentials, now);
            let url = token.strip_prefix("k8s-aws-v1.").unwrap();
            let url = String::from_utf8(URL_SAFE_NO_PAD.decode(url).unwrap()).unwrap();
            assert!(
                url.starts_with(&format!("https://{host}/?Action=GetCallerIdentity&")),
                "{url}"
            );
            assert!(url.contains("&X-Amz-Date=20261225T093137Z&"), "{url}");
            assert!(
                url.ends_with(&format!("&X-Amz-Signature={signature}")),
                "{url}"
            );
        }
    }

    #[test]
    fn a_credential_is_sent_only_to_https_or_to_the_containers_own_addresses() {
        for (url, good) in [
            ("https://sts.example.com/", true),
            ("http://169.254.170.23/v1/credentials", true),
            ("http://[fd00:ec2::23]/v1/credentials", true),
            ("http://127.0.0.1:9/", true),
            ("http://sts.example.com/", false),
            ("http://169.254.170.23.example.com/", false),
            ("file:///etc/passwd", false),
        ] {
            assert_eq!(address("url", url, &AWS_CONTAINER).is_ok(), good, "{url}");
        }
        let ecs = Eks::credentials_address("/v2/credentials/1").unwrap();
        assert_eq!(ecs.as_str(), "http://169.254.170.2/v2/credentials/1");
        let elsewhere = Eks::credentials_address("//example.com/v2").unwrap();
        assert_eq!(elsewhere.host_str(), Some("169.254.170.2"));
    }
}
