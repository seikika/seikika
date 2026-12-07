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

/// Attempts per request: the first and up to three retries.
const ATTEMPTS: u32 = 4;
/// The first retry's wait; each later one doubles it.
const BACKOFF: Duration = Duration::from_secs(2);
/// The longest wait a `Retry-After` may ask for before giving up instead.
const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// A proxy at `url`, reached with tokens for `audience` (by default the URL itself).
///
/// Every request is safe to repeat (a publication is keyed by its run's attempt, so the same
/// report twice is `already`), so connection failures and answers that say to come back (429,
/// 502, 503, 504) are retried with backoff, honouring `Retry-After`.
pub struct Client {
    url: String,
    audience: String,
    http: reqwest::Client,
    token: Option<String>,
    backoff: Duration,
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
            token: None,
            backoff: BACKOFF,
        })
    }

    /// The same client presenting `token` rather than asking for one.
    #[must_use]
    pub fn with_token(mut self, token: String) -> Self {
        self.token = Some(token);
        self
    }

    /// The same client waiting `first` before its first retry.
    #[must_use]
    pub fn with_backoff(mut self, first: Duration) -> Self {
        self.backoff = first;
        self
    }

    fn token(&self) -> Result<String, Error> {
        if let Some(t) = self.token.clone().or_else(|| process_env(TOKEN_VARIABLE)) {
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

    /// Send the request `build` makes, retrying what is worth retrying.
    async fn send(
        &self,
        build: impl Fn() -> reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, Error> {
        let mut wait = self.backoff;
        for attempt in 1..=ATTEMPTS {
            let last = attempt == ATTEMPTS;
            let token = self.token()?;
            let retry_in = match build().bearer_auth(token).send().await {
                Ok(r) if !last && matches!(r.status().as_u16(), 429 | 502 | 503 | 504) => {
                    let asked = r
                        .headers()
                        .get(reqwest::header::RETRY_AFTER)
                        .and_then(|v| v.to_str().ok()?.trim().parse::<u64>().ok())
                        .map(Duration::from_secs);
                    match asked {
                        Some(a) if a > LONGEST_WAIT => return Ok(r),
                        Some(a) => a.max(wait),
                        None => wait,
                    }
                }
                Ok(r) => return Ok(r),
                // Not connected, or no answer in time: the proxy may be starting or moving.
                Err(e) if !last && (e.is_connect() || e.is_timeout()) => wait,
                Err(e) => return Err(Error::Failed(format!("{}: {e}", self.url))),
            };
            eprintln!(
                "seikika-dx: {} did not answer usefully; retrying in {} s ({attempt} of {})",
                self.url,
                retry_in.as_secs_f32(),
                ATTEMPTS - 1
            );
            tokio::time::sleep(retry_in).await;
            wait *= 2;
        }
        unreachable!("the last attempt returns")
    }

    /// The proxy's JSON answer, as an error unless it succeeded.
    async fn json(&self, response: reqwest::Response) -> Result<Value, Error> {
        let status = response.status();
        // The proxy's id for this request, to find its log line.
        let request = response
            .headers()
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .filter(|id| {
                id.len() <= 64
                    && id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
            })
            .map(|id| format!(" (request {id})"))
            .unwrap_or_default();
        let body: Value = response
            .json()
            .await
            .unwrap_or_else(|_| serde_json::json!({"message": format!("answered {status}")}));
        let message = format!("{}{request}", body["message"].as_str().unwrap_or_default());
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
        let url = format!("{}/v1/publications", self.url);
        let r = self
            .send(|| {
                self.http
                    .post(&url)
                    .header("content-type", "application/json")
                    .body(bytes.clone())
            })
            .await?;
        self.json(r).await
    }

    /// A publisher's newest report of a portal, checked again here: its digest, and that it
    /// names that publisher.
    pub async fn read(&self, portal: &str, publisher: &PortalId) -> Result<Vec<u8>, Error> {
        let url = format!("{}/v1/publications/{portal}", self.url);
        let r = self
            .send(|| {
                self.http
                    .get(&url)
                    .query(&[("publisher", publisher.to_string())])
            })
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
        let url = format!("{}/v1/audit", self.url);
        let r = self.send(|| self.http.get(&url)).await?;
        self.json(r).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read as _, Write as _};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// A stand-in proxy answering each request with the next of `answers` (status, headers),
    /// recording the requests' bearer tokens.
    fn proxy(answers: Vec<(u16, &'static str)>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for ((status, extra), stream) in answers.into_iter().zip(listener.incoming()) {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let (mut length, mut token) = (0, String::new());
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    let lower = line.to_ascii_lowercase();
                    if let Some(v) = lower.strip_prefix("content-length:") {
                        length = v.trim().parse().unwrap_or(0);
                    }
                    if let Some(v) = line.strip_prefix("authorization: Bearer ") {
                        token = v.trim().to_owned();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                log.lock().unwrap().push(token);
                let json = r#"{"outcome":"published","message":"ok"}"#;
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\n{extra}content-type: application/json\r\n\
                     content-length: {}\r\nconnection: close\r\n\r\n{json}",
                    json.len()
                );
            }
        });
        (url, seen)
    }

    fn client(url: &str) -> Client {
        Client::new(url, Some("https://dx-proxy.example"))
            .unwrap()
            .with_token("t0ken".into())
            .with_backoff(Duration::from_millis(10))
    }

    #[tokio::test]
    async fn answers_that_say_come_back_are_retried_with_the_same_report() {
        let (url, seen) = proxy(vec![
            (503, "retry-after: 0\r\n"),
            (502, ""),
            (429, ""),
            (201, ""),
        ]);
        let answer = client(&url).publish(b"{}".to_vec()).await.unwrap();
        assert_eq!(answer["outcome"], "published");
        assert_eq!(*seen.lock().unwrap(), vec!["t0ken"; 4]);
    }

    #[tokio::test]
    async fn refusals_are_not_retried_and_retries_end() {
        let (url, seen) = proxy(vec![(403, "")]);
        assert!(matches!(
            client(&url).publish(b"{}".to_vec()).await,
            Err(Error::Refused(_))
        ));
        assert_eq!(seen.lock().unwrap().len(), 1);
        let (url, seen) = proxy(vec![(503, ""); 5]);
        assert!(matches!(
            client(&url).publish(b"{}".to_vec()).await,
            Err(Error::Failed(_))
        ));
        assert_eq!(seen.lock().unwrap().len(), ATTEMPTS as usize);
        // A wait longer than a CI step should sit through is not taken.
        let (url, seen) = proxy(vec![(503, "retry-after: 3600\r\n"); 2]);
        assert!(client(&url).publish(b"{}".to_vec()).await.is_err());
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_refusal_names_the_proxy_request_to_find_in_its_log() {
        let (url, _) = proxy(vec![(403, "x-request-id: 18c2f-7\r\n")]);
        let e = client(&url).publish(b"{}".to_vec()).await.unwrap_err();
        assert!(e.to_string().contains("(request 18c2f-7)"), "{e}");
        let (url, _) = proxy(vec![(403, "x-request-id: a<script>\r\n")]);
        let e = client(&url).publish(b"{}".to_vec()).await.unwrap_err();
        assert!(!e.to_string().contains("request"), "{e}");
    }

    #[tokio::test]
    async fn a_proxy_that_is_not_listening_is_retried_then_fails() {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let e = client(&format!("http://127.0.0.1:{port}"))
            .audit()
            .await
            .unwrap_err();
        assert!(matches!(e, Error::Failed(_)), "{e:?}");
    }

    #[test]
    fn a_token_goes_over_https_or_to_loopback_only() {
        assert!(Client::new("http://dx-proxy.example", None).is_err());
        assert!(Client::new("http://localhost.example:80", None).is_err());
        assert!(Client::new("https://dx-proxy.example", None).is_ok());
        assert!(Client::new("http://127.0.0.1:8080", None).is_ok());
        assert!(Client::new("http://[::1]:8080/", None).is_ok());
    }
}
