//! One web service that a template changes: its address, its access and its answers.

use crate::step::{lost, unclear};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use reqwest::{Certificate, Method};
use serde_json::{Map, Value};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(30);
const MAX_ANSWER: usize = 8 * 1024 * 1024;
pub const TOO_LARGE: &str = "the answer is too large";

/// A JSON API with one token.
#[derive(Clone)]
pub struct Service {
    http: reqwest::Client,
    /// Without a slash at the end.
    url: String,
    token: String,
    authorization: HeaderValue,
}

/// A status and the JSON that came with it.
pub struct Answer {
    pub status: u16,
    pub body: Value,
    text: String,
}

impl Answer {
    pub fn succeeded(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The service's own words, for a person.
    pub fn problem(&self) -> String {
        let said = ["message", "error"].iter().find_map(|key| {
            let found = self.body[key].as_str();
            found.filter(|text| !text.is_empty())
        });
        let said = said.unwrap_or(&self.text);
        let said: String = said.trim().chars().take(500).collect();
        format!("HTTP {} {said}", self.status)
    }
}

impl Service {
    /// Read `url`, `token` and `ca` of a setting. `ca` holds the certificates, in PEM, that the
    /// service's own certificate is signed with. `scheme` comes before the token in a request.
    pub fn parse(at: &str, fields: &Map<String, Value>, scheme: &str) -> Result<Service, String> {
        let text = |key: &str| {
            let found = fields.get(key).and_then(Value::as_str);
            found.map(str::trim).filter(|s| !s.is_empty())
        };
        let url = text("url").ok_or(format!("{at} needs url"))?;
        let url = url.trim_end_matches('/').to_owned();
        let plain = url::Url::parse(&url).is_ok_and(|u| {
            ["http", "https"].contains(&u.scheme())
                && u.username().is_empty()
                && u.query().is_none()
                && u.fragment().is_none()
        });
        if !plain {
            return Err(format!("{at}.url must be an http or https address"));
        }
        let token = text("token").ok_or(format!("{at} needs token"))?.to_owned();
        let mut authorization = HeaderValue::try_from(format!("{scheme} {token}"))
            .map_err(|_| format!("{at}.token cannot be sent in a request"))?;
        authorization.set_sensitive(true);
        let mut http = reqwest::Client::builder()
            // A redirect could carry the token elsewhere.
            .redirect(reqwest::redirect::Policy::none())
            .timeout(TIMEOUT);
        if let Some(ca) = text("ca") {
            let found = Certificate::from_pem_bundle(ca.as_bytes());
            let found = found.ok().filter(|found| !found.is_empty());
            let found = found.ok_or(format!("{at}.ca holds no certificate in PEM"))?;
            http = http.tls_certs_merge(found);
        }
        Ok(Service {
            http: http.build().map_err(|e| format!("{at}: {e}"))?,
            url,
            token,
            authorization,
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    /// The host in its address, with a port when it has one.
    pub fn host(&self) -> &str {
        let address = self.url.split_once("://").map_or("", |(_, rest)| rest);
        address.split('/').next().unwrap_or_default()
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    /// Send a request. An answer that is not a success is no error here, unless it leaves open
    /// whether a change was made.
    pub async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<(&'static str, Vec<u8>)>,
    ) -> Result<Answer, String> {
        let mut request = self
            .http
            .request(method.clone(), format!("{}{path}", self.url))
            .header(AUTHORIZATION, &self.authorization);
        if let Some((kind, body)) = body {
            request = request.header(CONTENT_TYPE, kind).body(body);
        }
        let answer = self.read(request).await;
        // A dry run changes nothing.
        if method == Method::GET || path.contains("dryRun=") {
            return answer.map_err(|e| format!("{method} {path}: {e}"));
        }
        match answer {
            Ok(answer) if unclear(answer.status) => {
                Err(lost(&format!("{method} {path}: {}", answer.problem())))
            }
            answer => answer.map_err(|e| lost(&format!("{method} {path}: {e}"))),
        }
    }

    pub async fn json(&self, method: Method, path: &str, body: &Value) -> Result<Answer, String> {
        let body = Some(("application/json", body.to_string().into_bytes()));
        self.send(method, path, body).await
    }

    pub async fn get(&self, path: &str) -> Result<Answer, String> {
        self.send(Method::GET, path, None).await
    }

    /// Send what is not JSON, with another access than the token's own header.
    pub async fn post_as(
        &self,
        (user, password): (&str, &str),
        path: &str,
        kind: &str,
        body: Vec<u8>,
    ) -> Result<(u16, Vec<u8>), String> {
        let request = self
            .http
            .post(format!("{}{path}", self.url))
            .basic_auth(user, Some(password))
            .header(CONTENT_TYPE, kind)
            .body(body);
        match Self::bytes(request).await {
            Ok((status, _)) if unclear(status) => Err(lost(&format!("POST {path}: HTTP {status}"))),
            answer => answer.map_err(|e| lost(&format!("POST {path}: {e}"))),
        }
    }

    async fn read(&self, request: reqwest::RequestBuilder) -> Result<Answer, String> {
        let (status, bytes) = Self::bytes(request).await?;
        Ok(Answer {
            status,
            body: serde_json::from_slice(&bytes).unwrap_or_default(),
            text: String::from_utf8_lossy(&bytes).into_owned(),
        })
    }

    async fn bytes(request: reqwest::RequestBuilder) -> Result<(u16, Vec<u8>), String> {
        let failed = |e: reqwest::Error| e.without_url().to_string();
        let mut answer = request.send().await.map_err(failed)?;
        let mut bytes = vec![];
        while let Some(part) = answer.chunk().await.map_err(failed)? {
            bytes.extend_from_slice(&part);
            if bytes.len() > MAX_ANSWER {
                return Err(TOO_LARGE.into());
            }
        }
        Ok((answer.status().as_u16(), bytes))
    }
}
