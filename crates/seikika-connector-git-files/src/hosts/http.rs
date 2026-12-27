//! Requests to a code host: credentials, waiting when it asks to, and answers that mean what they
//! say.

use super::cache::Kept;
use reqwest::header::{HeaderMap, RETRY_AFTER};
use reqwest::{RequestBuilder, Response, StatusCode};
use serde_json::Value;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Longest wait here for a host that asks for one. A longer one is the portal's to keep.
const PATIENCE: u64 = 60;
/// How often one request is sent.
const TRIES: u32 = 4;
/// The wait to ask for when a host limits requests and does not say for how long.
const UNSAID: u64 = 300;
/// Largest JSON answer.
const MAX_JSON: usize = 64 << 20;
const TIMEOUT: Duration = Duration::from_secs(60);

/// How requests are signed.
pub enum Auth {
    None,
    Bearer(String),
    Basic(String, String),
    /// A token that Microsoft Entra issues for an application.
    Entra(super::azure::Entra),
}

/// An answer that is not a success.
#[derive(Debug)]
pub struct Refusal {
    /// The HTTP status, or 0 when there was no answer.
    pub status: u16,
    /// The answer, if it was JSON.
    pub body: Value,
    /// What to tell an operator.
    pub message: String,
}

impl From<Refusal> for String {
    fn from(refusal: Refusal) -> String {
        refusal.message
    }
}

impl From<String> for Refusal {
    fn from(message: String) -> Refusal {
        Refusal {
            status: 0,
            body: Value::Null,
            message,
        }
    }
}

/// A host's API, and the credentials for it.
pub struct Http {
    client: reqwest::Client,
    auth: Auth,
    /// Send nothing before this.
    pause: Mutex<Option<Instant>>,
    /// Seconds a failed read was asked to wait.
    wait: Mutex<Option<u64>>,
}

fn number(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers.get(name)?.to_str().ok()?.trim().parse().ok()
}

/// Seconds that a refusal asks for: `Retry-After`, or the time at which the limit starts anew.
fn asked(headers: &HeaderMap) -> Option<u64> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    let reset = ["ratelimit-reset", "x-ratelimit-reset"]
        .iter()
        .find_map(|name| number(headers, name))
        .filter(|at| *at > now)
        .map(|at| at - now + 1);
    number(headers, RETRY_AFTER.as_str()).or(reset)
}

/// The host's own words for a refusal, on one line. Each host has its own shape.
fn reason(body: &Value) -> String {
    let said = [
        &body["message"],
        &body["error"]["message"],
        &body["errors"][0]["message"],
        &body["error_description"],
        &body["error"],
    ];
    let said = said.iter().find_map(|v| v.as_str()).unwrap_or_default();
    let line = said.lines().next().unwrap_or_default();
    line.chars().take(300).collect()
}

impl Http {
    /// A client that signs its requests with `auth`.
    pub fn new(auth: Auth) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            // A sign-in page is not an answer, and a token goes to no other server.
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("seikika-connector-git-files")
            .timeout(TIMEOUT)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Http {
            client,
            auth,
            pause: Mutex::default(),
            wait: Mutex::default(),
        })
    }

    /// Whether requests are signed.
    pub fn has_credentials(&self) -> bool {
        !matches!(self.auth, Auth::None)
    }

    /// Seconds a failed read was asked to wait, told once.
    pub fn asked_to_wait(&self) -> Option<u64> {
        self.wait.lock().expect("no holder panics").take()
    }

    fn hold(&self, secs: u64) {
        let until = Instant::now() + Duration::from_secs(secs);
        let mut pause = self.pause.lock().expect("no holder panics");
        *pause = Some(pause.map_or(until, |p| p.max(until)));
    }

    /// Wait while the host asked for that, then add the credentials.
    async fn sign(&self, request: RequestBuilder) -> Result<RequestBuilder, String> {
        let pause = *self.pause.lock().expect("no holder panics");
        if let Some(until) = pause {
            tokio::time::sleep_until(until.into()).await;
        }
        Ok(match &self.auth {
            Auth::None => request,
            Auth::Bearer(token) => request.bearer_auth(token),
            Auth::Basic(user, token) => request.basic_auth(user, Some(token)),
            Auth::Entra(entra) => request.bearer_auth(entra.token(&self.client).await?),
        })
    }

    /// Hold requests as long as a refusal asks for, or fail when that is too long to wait here.
    fn held_back(&self, answer: &Response, tries: u32) -> Result<(), String> {
        let given = asked(answer.headers());
        // Without a time, a little longer after each try.
        let secs = given.unwrap_or(5 * u64::from(tries * tries));
        if tries < TRIES && secs <= PATIENCE {
            self.hold(secs);
            return Ok(());
        }
        let secs = given.unwrap_or(UNSAID);
        *self.wait.lock().expect("no holder panics") = Some(secs);
        Err(format!(
            "HTTP {}: the host limits requests; asked to wait {secs} s. What was read so far is \
             kept for the next try",
            answer.status().as_u16()
        ))
    }

    /// Send a request, again when the host asks to wait or did not answer.
    async fn send(
        &self,
        make: impl Fn(&reqwest::Client) -> RequestBuilder,
    ) -> Result<Response, String> {
        let mut tries = 0;
        loop {
            tries += 1;
            let request = self.sign(make(&self.client)).await?;
            let answer = request.send().await;
            let last = tries == TRIES;
            match answer {
                Ok(answer) => match answer.status() {
                    StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE => {
                        self.held_back(&answer, tries)?;
                    }
                    StatusCode::BAD_GATEWAY | StatusCode::GATEWAY_TIMEOUT if !last => {
                        tokio::time::sleep(Duration::from_secs(u64::from(tries))).await;
                    }
                    status => {
                        // Azure DevOps slows a caller down and says so in an answer that succeeds.
                        if status.is_success()
                            && let Some(secs) = number(answer.headers(), RETRY_AFTER.as_str())
                        {
                            self.hold(secs.min(PATIENCE));
                        }
                        return Ok(answer);
                    }
                },
                Err(e) if last || !(e.is_connect() || e.is_timeout()) => return Err(cause(&e)),
                Err(_) => tokio::time::sleep(Duration::from_secs(u64::from(tries))).await,
            }
        }
    }

    /// The answer, if it is a success.
    async fn accept(&self, answer: Response) -> Result<Response, Refusal> {
        let status = answer.status().as_u16();
        // Azure DevOps answers a refused token with 203 or a redirect to its sign-in page.
        if (200..300).contains(&status) && status != 203 {
            return Ok(answer);
        }
        let bytes = limited(answer, MAX_JSON).await.unwrap_or_default();
        let body: Value = serde_json::from_slice(&bytes.unwrap_or_default()).unwrap_or(Value::Null);
        let why = match status {
            401 | 203 | 300..=399 if self.has_credentials() => {
                "the token was refused; it may be wrong, expired or revoked"
            }
            401 | 203 | 300..=399 => "this needs a `token`",
            403 => "the token may not read this",
            _ => "",
        };
        let said = reason(&body);
        let parts = [why, &said].into_iter().filter(|p| !p.is_empty());
        let parts: Vec<&str> = parts.collect();
        let message = match parts.is_empty() {
            true => format!("HTTP {status}"),
            false => format!("HTTP {status}: {}", parts.join(": ")),
        };
        Err(Refusal {
            status,
            body,
            message,
        })
    }

    /// GET a JSON answer.
    pub async fn json(&self, url: &str) -> Result<Value, Refusal> {
        let answer = self.send(|c| c.get(url)).await?;
        self.read_json(answer).await
    }

    /// GET a page of a list, and the address of the next page: the same one with the query the host
    /// gives. Its own name for itself can differ from the one that reaches it here.
    pub async fn page(&self, url: &str) -> Result<(Value, Option<String>), Refusal> {
        let answer = self.send(|c| c.get(url)).await?;
        let next = answer.headers().get_all("link").iter().find_map(next_query);
        let next = next.map(|query| {
            let path = url.split('?').next().unwrap_or(url);
            format!("{path}?{query}")
        });
        Ok((self.read_json(answer).await?, next))
    }

    /// POST a JSON body, for a query.
    pub async fn post(&self, url: &str, body: &Value) -> Result<Value, Refusal> {
        let answer = self.send(|c| c.post(url).json(body)).await?;
        self.read_json(answer).await
    }

    async fn read_json(&self, answer: Response) -> Result<Value, Refusal> {
        let answer = self.accept(answer).await?;
        let bytes = limited(answer, MAX_JSON).await?;
        let bytes = bytes.ok_or_else(|| "the answer is too large".to_owned())?;
        // A proxy's own page can come with a 200.
        serde_json::from_slice(&bytes)
            .map_err(|_| Refusal::from("the answer is not JSON; check `url`".to_owned()))
    }

    /// GET a file of at most `limit` bytes. `None` when `not_a_file` says that the answer is about
    /// something else.
    pub async fn file(
        &self,
        url: &str,
        limit: u64,
        not_a_file: impl Fn(&HeaderMap) -> bool,
    ) -> Result<Kept, Refusal> {
        let answer = self.accept(self.send(|c| c.get(url)).await?).await?;
        if not_a_file(answer.headers()) {
            return Ok(Kept::Missing);
        }
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        Ok(match limited(answer, limit).await? {
            Some(bytes) => Kept::Bytes(bytes.into()),
            None => Kept::Over(limit as u64),
        })
    }
}

/// The query of the next page, from a `Link` header.
fn next_query(header: &reqwest::header::HeaderValue) -> Option<String> {
    let links = header.to_str().ok()?.split(',');
    let next = links.filter_map(|link| link.split_once(';'));
    let next = next.filter(|(_, rel)| rel.contains("rel=\"next\""));
    let mut queries = next.filter_map(|(url, _)| url.trim().trim_end_matches('>').split_once('?'));
    queries.next().map(|(_, query)| query.to_owned())
}

/// A body, or `None` when it has more than `limit` bytes.
async fn limited(mut answer: Response, limit: usize) -> Result<Option<Vec<u8>>, String> {
    let mut bytes = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(|e| cause(&e))? {
        if bytes.len() + chunk.len() > limit {
            return Ok(None);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Some(bytes))
}

/// An error with what caused it, without the address, which can hold more than an operator needs.
pub fn cause(error: &reqwest::Error) -> String {
    let mut said = if error.is_timeout() {
        "the host did not answer in time".to_owned()
    } else {
        "the host could not be reached".to_owned()
    };
    let mut source = std::error::Error::source(error);
    let mut last = None;
    while let Some(e) = source {
        last = Some(e.to_string());
        source = e.source();
    }
    if let Some(last) = last {
        said = format!("{said}: {last}");
    }
    said
}
