//! Direct HTTP reads only. The local operator chooses one origin. No
//! cross-origin redirects, proxy inheritance, query strings or credentials in URLs.
use super::INVALID;
use reqwest::{Client, StatusCode, Url};
use std::net::IpAddr;

/// Keep the client for reuse between authenticated reads.
pub(super) struct Http {
    client: Client,
    base: Url,
    token: Option<String>,
}

/// Validate the transport before reading any credentials.
pub(super) fn base_url(base: &str) -> Result<Url, String> {
    let mut url = Url::parse(base).map_err(|_| INVALID)?;
    let loopback = url
        .host_str()
        .and_then(|v| v.trim_matches(['[', ']']).parse::<IpAddr>().ok())
        .is_some_and(|ip| ip.is_loopback());
    if !(url.scheme() == "https" || (url.scheme() == "http" && loopback))
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("expected an HTTPS dataset URL or a loopback HTTP address".into());
    }
    if !url.path().ends_with('/') {
        url.path_segments_mut().map_err(|_| INVALID)?.push("");
    }
    Ok(url)
}

impl Http {
    /// Prepare one origin. Resolve the bearer only when a fetch is needed.
    pub(super) fn new(base: &str, token: Option<String>) -> Result<Self, String> {
        let base = base_url(base)?;
        if token
            .as_ref()
            .is_some_and(|s| !super::adapters::variable(s) || base.scheme() != "https")
        {
            return Err("dataset bearer credentials require HTTPS and an environment name".into());
        }
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "cannot initialize dataset HTTP client")?;
        Ok(Self {
            client,
            base,
            token,
        })
    }

    /// Stream one whole response, stopping at the remaining read budget.
    pub(super) async fn fetch(&self, name: &str, limit: u64) -> Result<Vec<u8>, String> {
        let failure = "dataset HTTP read failed";
        let mut request = self.client.get(self.base.join(name).map_err(|_| INVALID)?);
        if let Some(token) = &self.token {
            let value = std::env::var(token)
                .ok()
                .filter(|s| !s.trim().is_empty())
                .ok_or("dataset token missing")?;
            request = request.bearer_auth(value);
        }
        let mut response = request.send().await.map_err(|_| failure)?;
        if response.status() != StatusCode::OK {
            return Err(format!("{failure} ({})", response.status().as_u16()));
        }
        let mut bytes = Vec::new();
        if response.content_length().is_some_and(|size| size > limit) {
            return Err("dataset object too large".into());
        }
        while let Some(chunk) = response.chunk().await.map_err(|_| failure)? {
            if chunk.len() as u64 > limit - bytes.len() as u64 {
                return Err("dataset object too large".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }
}
