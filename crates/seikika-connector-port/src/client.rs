//! Port REST transport. Upstream bodies and URLs are never included in errors.

use reqwest::{Client, Method, RequestBuilder, StatusCode, Url};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub struct Failure {
    pub message: String,
    pub not_found: bool,
    pub retry_after: Option<u64>,
    status: Option<StatusCode>,
}

impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        Self {
            message: message.into(),
            not_found: false,
            retry_after: None,
            status: None,
        }
    }
}

pub struct PortApi {
    http: Client,
    base: Url,
    client_id: String,
    client_secret: String,
    token: Option<(String, Instant)>,
}

pub fn base_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| "invalid Port URL")?;
    let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if !(url.scheme() == "https" && url.host_str().is_some() || url.scheme() == "http" && loopback)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(
            "Port URL must be HTTPS, or loopback HTTP, with no credentials, query or fragment"
                .into(),
        );
    }
    Ok(url)
}

pub fn path(base: &Url, segments: &[&str]) -> Url {
    let mut url = base.clone();
    url.path_segments_mut()
        .expect("validated hierarchical URL")
        .pop_if_empty()
        .extend(segments);
    url
}

impl PortApi {
    pub fn new(url: &str, client_id: &str, client_secret: &str) -> Result<Self, String> {
        if client_id.trim().is_empty() || client_secret.trim().is_empty() {
            return Err("Port requires clientId and clientSecret".into());
        }
        let mut base = base_url(url)?;
        if !base.path().trim_end_matches('/').ends_with("/v1") {
            base = path(&base, &["v1"]);
        }
        let http = Client::builder()
            .user_agent(concat!("seikika-port/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(25))
            .redirect(reqwest::redirect::Policy::none())
            // The run journal, not HTTP transport, owns redelivery of a mutation.
            .retry(reqwest::retry::never())
            .build()
            .map_err(|_| "could not initialize Port HTTP client")?;
        Ok(Self {
            http,
            base,
            client_id: client_id.trim().into(),
            client_secret: client_secret.trim().into(),
            token: None,
        })
    }

    async fn token(&mut self) -> Result<&str, Failure> {
        if !self
            .token
            .as_ref()
            .is_some_and(|(_, expires)| *expires > Instant::now())
        {
            let body = send(
                self.http
                    .post(path(&self.base, &["auth", "access_token"]))
                    .json(&json!({"clientId": self.client_id, "clientSecret": self.client_secret})),
                "authenticate",
            )
            .await?;
            let token = body["accessToken"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("Port token response has no accessToken")?;
            if !body["tokenType"]
                .as_str()
                .is_some_and(|t| t.eq_ignore_ascii_case("bearer"))
                || reqwest::header::HeaderValue::from_str(&format!("Bearer {token}")).is_err()
            {
                return Err("Port returned an invalid bearer token".into());
            }
            let ttl = body["expiresIn"]
                .as_u64()
                .filter(|n| *n > 0 && *n <= 86_400)
                .ok_or("Port token response has invalid expiresIn")?;
            let expires = Instant::now() + Duration::from_secs(ttl - 30.min(ttl / 2));
            self.token = Some((token.into(), expires));
        }
        Ok(&self.token.as_ref().expect("token initialized").0)
    }

    pub async fn request(
        &mut self,
        method: Method,
        segments: &[&str],
        query: &[(&str, &str)],
        body: Option<&Value>,
        operation: &'static str,
        read: bool,
    ) -> Result<Value, Failure> {
        let url = path(&self.base, segments);
        let req = self.http.request(method, url).query(query);
        let req = match body {
            Some(body) => req.json(body),
            None => req,
        };
        let token = self.token().await?;
        let request = req
            .try_clone()
            .ok_or("could not prepare Port request")?
            .bearer_auth(token);
        match send(request, operation).await {
            Err(e) if read && e.status == Some(StatusCode::UNAUTHORIZED) => {
                self.token = None;
                send(req.bearer_auth(self.token().await?), operation).await
            }
            answer => answer,
        }
    }
}

const MAX_RESPONSE: usize = 32 * 1024 * 1024;

async fn send(request: RequestBuilder, operation: &str) -> Result<Value, Failure> {
    let mut response = request
        .header("accept", "application/json")
        .send()
        .await
        .map_err(|e| {
            let reason = if e.is_timeout() {
                "timed out"
            } else {
                "transport failed"
            };
            Failure {
                message: format!("Port {operation}: {reason}"),
                status: None,
                not_found: false,
                retry_after: None,
            }
        })?;
    let status = response.status();
    let retry_after = matches!(
        status,
        StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE
    )
    .then(|| {
        response
            .headers()
            .get("retry-after")?
            .to_str()
            .ok()?
            .trim()
            .parse::<u64>()
            .ok()
    })
    .flatten();
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| Failure::from("Port response interrupted"))?
    {
        if bytes.len() + chunk.len() > MAX_RESPONSE {
            return Err("Port response exceeded 32 MiB".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    if status.is_success()
        && body.is_object()
        && (body["ok"] == true || (operation == "authenticate" && body.get("ok").is_none()))
    {
        return Ok(body);
    }
    Err(Failure {
        message: format!(
            "Port {operation}: HTTP {} or invalid JSON envelope",
            status.as_u16()
        ),
        status: Some(status),
        not_found: status == StatusCode::NOT_FOUND
            && body["ok"] == false
            && body["error"].as_str().is_some(),
        retry_after,
    })
}
