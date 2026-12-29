//! What a remote connector asks its portal outside a command: store a batch now, and read back
//! what it stored before.
//!
//! A connector whose source only sends changes keeps what it learned in records of the kind
//! [`MEMORY_KIND`]. They are stored in the same transaction as the records for the catalog, so
//! after a crash of either side the two still agree. Use both only once the portal's `welcome`
//! lists `memory`.

use serde_json::Value;
use std::time::Duration;

pub use seikika_connect_core::check::MEMORY_KIND;

/// The portal answers within 27 seconds, also when it could not store a batch in time.
const TIMEOUT: Duration = Duration::from_secs(30);

/// Why the portal did not do what it was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortalError {
    /// A record was no longer at the version a message named in `if_version`. Nothing was stored:
    /// read what changed, and decide again.
    Changed(String),
    /// The portal refused the request. Sending it again cannot help.
    Refused(String),
    /// The portal did not answer, or could not store the batch now. It may still store it later.
    Failed(String),
}

impl std::fmt::Display for PortalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (PortalError::Changed(why) | PortalError::Refused(why) | PortalError::Failed(why)) =
            self;
        f.write_str(why)
    }
}

/// One record this connector stored, as it stored it.
#[derive(Debug, Clone, PartialEq)]
pub struct Stored {
    /// The record's external id.
    pub external_id: String,
    /// The input version that stored it, for `if_version`.
    pub version: u64,
    /// The record's data.
    pub data: Value,
}

/// What [`Portal::records`] read.
#[derive(Debug, Clone, PartialEq)]
pub struct Records {
    /// What the store's versions count from. They compare only within one epoch.
    pub epoch: String,
    /// Everything stored up to this input version is in `stored`. Later changes may be: ask again
    /// with this as `since` to have them all.
    pub version: u64,
    /// The records, by external id.
    pub stored: Vec<Stored>,
}

/// A portal, as one remote connector reaches it.
pub struct Portal {
    http: reqwest::Client,
    url: String,
    connector: String,
    token: Option<String>,
}

impl Portal {
    /// Pass the portal's base URL without a trailing slash, and the connector's bearer token, or
    /// `None` to name the connector in a header, which only a development portal accepts.
    ///
    /// # Panics
    ///
    /// Panics if the HTTP client cannot initialize, for example if TLS setup fails.
    pub fn new(url: &str, connector: &str, token: Option<&str>) -> Self {
        let http = reqwest::Client::builder().timeout(TIMEOUT).build();
        Portal {
            http: http.expect("HTTP client"),
            url: url.to_owned(),
            connector: connector.to_owned(),
            token: token.map(str::to_owned),
        }
    }

    async fn answer(&self, request: reqwest::RequestBuilder) -> Result<Value, PortalError> {
        let request = match &self.token {
            Some(token) => request.bearer_auth(token),
            None => request.header("x-seikika-connector", &self.connector),
        };
        let failed = |e: reqwest::Error| PortalError::Failed(e.to_string());
        let answer = request.send().await.map_err(failed)?;
        let status = answer.status();
        let text = answer.text().await.map_err(failed)?;
        if status.is_success() {
            return serde_json::from_str(&text)
                .map_err(|_| PortalError::Refused("the portal's answer is not JSON".into()));
        }
        let why = format!("{status}: {text}");
        Err(match status {
            reqwest::StatusCode::CONFLICT => PortalError::Changed(why),
            s if s.is_client_error() && s != reqwest::StatusCode::TOO_MANY_REQUESTS => {
                PortalError::Refused(why)
            }
            _ => PortalError::Failed(why),
        })
    }

    /// Stores `messages` as one batch, all of them or none, and returns its input version.
    ///
    /// # Errors
    ///
    /// Returns why the batch was not stored, or may not have been.
    pub async fn push(&self, messages: &[Value]) -> Result<u64, PortalError> {
        let request = self.http.post(format!("{}/v1/ingest", self.url));
        let answer = self.answer(request.json(messages)).await?;
        answer["input_version"]
            .as_u64()
            .ok_or_else(|| PortalError::Refused("the portal's answer names no version".into()))
    }

    /// The records of `kind` that this connector stored after input version `since`. A record that
    /// was deleted is not listed.
    ///
    /// # Errors
    ///
    /// Returns why they could not be read. A portal whose `welcome` does not list `memory` refuses.
    pub async fn records(&self, kind: &str, since: u64) -> Result<Records, PortalError> {
        let mut found: Option<Records> = None;
        loop {
            let last = found.as_ref().and_then(|f| f.stored.last());
            let after = last.map_or("", |r| r.external_id.as_str());
            let url = format!("{}/v1/connectors/{}/records", self.url, self.connector);
            let since = since.to_string();
            let request = self.http.get(url);
            let request = request.query(&[("kind", kind), ("since", &since), ("after", after)]);
            let answer = self.answer(request).await?;
            let unknown = || PortalError::Refused("the portal did not list records".into());
            let page = answer["records"].as_array().ok_or_else(unknown)?;
            let all = match &mut found {
                Some(all) => all,
                None => found.insert(Records {
                    epoch: answer["epoch"].as_str().ok_or_else(unknown)?.to_owned(),
                    version: answer["version"].as_u64().ok_or_else(unknown)?,
                    stored: Vec::new(),
                }),
            };
            for record in page {
                all.stored.push(Stored {
                    external_id: record["externalId"].as_str().ok_or_else(unknown)?.into(),
                    version: record["version"].as_u64().ok_or_else(unknown)?,
                    data: record["data"].clone(),
                });
            }
            if page.is_empty() {
                return found.ok_or_else(unknown);
            }
        }
    }
}
