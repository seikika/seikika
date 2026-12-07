//! The CI side of the proxy: ask the forge for an ID token minted for the proxy, and send it with
//! each request. No database credential is in the job.

use crate::db::{Error, check_bytes};
use crate::report::sha256;
use seikika_identity::{PortalId, process_env, request_token};
use serde_json::Value;
use std::time::Duration;

/// The variable holding an ID token for the proxy: GitLab's `id_tokens:` puts it there, and any
/// other CI can too. On GitHub Actions the token is requested instead (`id-token: write`).
pub const TOKEN_VARIABLE: &str = "DX_ID_TOKEN";

/// A proxy at `url`, reached with tokens for `audience` (by default the URL itself).
pub struct Client {
    url: String,
    audience: String,
    http: reqwest::Client,
}

fn loopback(url: &str) -> bool {
    let rest = url.strip_prefix("http://").unwrap_or("");
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let name = match host.rsplit_once(':') {
        Some((name, port)) if !port.contains(']') => name,
        _ => host,
    };
    matches!(name, "127.0.0.1" | "localhost" | "[::1]")
}

impl Client {
    /// A client of the proxy at `url`, which must be HTTPS or loopback; it follows no redirect.
    pub fn new(url: &str, audience: Option<&str>) -> Result<Self, Error> {
        let url = url.trim_end_matches('/').to_owned();
        // The token is a bearer credential for as long as it lives.
        if !url.starts_with("https://") && !loopback(&url) {
            return Err(Error::Failed(format!(
                "{url} is not HTTPS: an ID token is a credential, so it goes over HTTPS only"
            )));
        }
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(180))
            .connect_timeout(Duration::from_secs(20))
            // A redirect could carry the token elsewhere.
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("seikika-dx/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| Error::Failed(e.to_string()))?;
        Ok(Client {
            audience: audience.map_or_else(|| url.clone(), str::to_owned),
            url,
            http,
        })
    }

    fn token(&self) -> Result<String, Error> {
        if let Some(t) = process_env(TOKEN_VARIABLE) {
            return Ok(t);
        }
        request_token(&self.audience, TOKEN_VARIABLE, &process_env)
            .map_err(|e| Error::Failed(format!("asking the forge for an ID token: {e}")))?
            .ok_or_else(|| {
                Error::Failed(format!(
                    "no ID token for {}: on GitHub Actions grant the job `id-token: write`; on \
                     GitLab CI declare `id_tokens: {{{TOKEN_VARIABLE}: {{aud: {}}}}}`; \
                     elsewhere put one in {TOKEN_VARIABLE}",
                    self.audience, self.audience
                ))
            })
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> Result<reqwest::Response, Error> {
        let token = self.token()?;
        request
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| Error::Failed(format!("{}: {e}", self.url)))
    }

    /// The proxy's JSON answer, as an error unless it succeeded.
    async fn json(&self, response: reqwest::Response) -> Result<Value, Error> {
        let status = response.status();
        let body: Value = response
            .json()
            .await
            .unwrap_or_else(|_| serde_json::json!({"message": format!("answered {status}")}));
        let message = body["message"].as_str().unwrap_or_default().to_owned();
        match status.as_u16() {
            200..=299 => Ok(body),
            // A report that is not one, or a request that is not: a usage error.
            400 | 413 => Err(Error::Failed(message)),
            401 | 403 | 404 | 409 | 422 => Err(Error::Refused(message)),
            _ => Err(Error::Failed(format!("{}: {status}: {message}", self.url))),
        }
    }

    /// Send a report; the proxy's answer.
    pub async fn publish(&self, bytes: Vec<u8>) -> Result<Value, Error> {
        let r = self
            .send(
                self.http
                    .post(format!("{}/v1/publications", self.url))
                    .header("content-type", "application/json")
                    .body(bytes),
            )
            .await?;
        self.json(r).await
    }

    /// A publisher's newest report of a portal, checked again here: its digest, and that it
    /// names that publisher.
    pub async fn read(&self, portal: &str, publisher: &PortalId) -> Result<Vec<u8>, Error> {
        let r = self
            .send(
                self.http
                    .get(format!("{}/v1/publications/{portal}", self.url))
                    .query(&[("publisher", publisher.to_string())]),
            )
            .await?;
        if !r.status().is_success() {
            return self.json(r).await.map(|_| Vec::new());
        }
        let said = r
            .headers()
            .get("x-seikika-sha256")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let bytes = r
            .bytes()
            .await
            .map_err(|e| Error::Failed(format!("{}: {e}", self.url)))?
            .to_vec();
        let digest = said.unwrap_or_else(|| sha256(&bytes));
        check_bytes(
            &bytes,
            &digest,
            publisher,
            &format!("{portal} from {}", self.url),
        )?;
        Ok(bytes)
    }

    /// The proxy's audit.
    pub async fn audit(&self) -> Result<Value, Error> {
        let r = self
            .send(self.http.get(format!("{}/v1/audit", self.url)))
            .await?;
        self.json(r).await
    }
}
