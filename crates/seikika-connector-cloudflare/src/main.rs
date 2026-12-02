//! Read Cloudflare Workers deployment history and Cron Trigger schedules through the Seikika stdio SDK.
//!
//! `SEIKIKA_CONNECTOR_CONFIG` carries `accountId`, `token`, optional `apiUrl`, and
//! `targets` mapping service/environment pairs to Worker scripts.
//! - `worker-schedules`: configured UTC cron expressions when includeSchedules is enabled.
//! - `worker-deployments`: five recent rollouts with version IDs and traffic shares.

use reqwest::{Client, Url};
use seikika_connect::sdk::{Out, Source, run_stdio};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DEPLOYMENTS: &str = "worker-deployments";
const SCHEDULES: &str = "worker-schedules";
const DEPLOYMENTS_PER_WORKER: u8 = 5;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Config {
    account_id: Option<String>,
    api_url: Option<String>,
    token: Option<String>,
    #[serde(default)]
    targets: BTreeMap<String, String>,
    #[serde(default)]
    include_schedules: bool,
}

#[derive(Deserialize)]
struct Envelope<T> {
    success: bool,
    result: Option<T>,
}

#[derive(Deserialize)]
struct History {
    deployments: Vec<Deployment>,
}

impl History {
    fn recent(mut self) -> Vec<Deployment> {
        // Cloudflare lists the currently serving deployment first.
        self.deployments.truncate(DEPLOYMENTS_PER_WORKER.into());
        self.deployments
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
struct Deployment {
    id: String,
    created_on: String,
    versions: Vec<Version>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
struct Version {
    version_id: String,
    percentage: f64,
}

#[derive(Deserialize)]
struct Schedules {
    schedules: Vec<Trigger>,
}

#[derive(Deserialize)]
struct Trigger {
    cron: String,
}

struct Cloudflare {
    http: Client,
    api: Url,
    config: Config,
}

impl Cloudflare {
    fn new(config: Config) -> Result<Self, String> {
        if !config.targets.is_empty()
            && !config
                .account_id
                .as_deref()
                .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err("targets require a 32-digit hex accountId".into());
        }
        if config.targets.iter().any(|(id, worker)| {
            !id.split_once('@').is_some_and(|(service, environment)| {
                valid_slug(service) && valid_slug(environment)
            }) || !valid_slug(worker)
        }) {
            return Err("targets must map <service>@<environment> to a Worker script name".into());
        }
        let api = Url::parse(
            config
                .api_url
                .as_deref()
                .unwrap_or("https://api.cloudflare.com/client/v4"),
        )
        .map_err(|_| "invalid Cloudflare apiUrl")?;
        if !matches!(api.scheme(), "http" | "https")
            || api.host_str().is_none()
            || !api.username().is_empty()
            || api.password().is_some()
            || api.query().is_some()
            || api.fragment().is_some()
        {
            return Err(
                "apiUrl must be an HTTP(S) base URL without credentials, query or fragment".into(),
            );
        }
        let http = Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "could not initialize HTTP client")?;
        Ok(Self { http, api, config })
    }

    fn request(&self, worker: &str, resource: &str) -> Result<reqwest::RequestBuilder, String> {
        let account = self
            .config
            .account_id
            .as_deref()
            .ok_or("accountId required")?;
        let token = self
            .config
            .token
            .as_deref()
            .filter(|t| !t.is_empty())
            .ok_or("Cloudflare Workers read token required")?;
        let mut url = self.api.clone();
        url.path_segments_mut()
            .map_err(|_| "invalid Cloudflare API path")?
            .pop_if_empty()
            .extend(["accounts", account, "workers", "scripts", worker, resource]);
        Ok(self.http.get(url).bearer_auth(token))
    }

    /// The record's data and the Unix second the response arrived.
    async fn record(&self, kind: &str, target: &str, worker: &str) -> Result<(Value, u64), String> {
        let (field, values) = match kind {
            DEPLOYMENTS => {
                let request = self
                    .request(worker, "deployments")?
                    .query(&[("page", 1), ("per_page", DEPLOYMENTS_PER_WORKER)]);
                let history: History = read_result(request, "deployments").await?;
                ("recent", json!(history.recent()))
            }
            SCHEDULES => {
                let request = self.request(worker, "schedules")?;
                let result: Schedules = read_result(request, "schedules").await?;
                let mut expressions: Vec<_> =
                    result.schedules.into_iter().map(|s| s.cron).collect();
                expressions.sort();
                ("cron", json!(expressions))
            }
            _ => return Err("unsupported record kind".into()),
        };
        let observed_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "system time precedes the Unix epoch")?
            .as_secs();
        Ok((
            json!({"target": target, "worker": worker, (field): values}),
            observed_at,
        ))
    }
}

async fn read_result<T: serde::de::DeserializeOwned>(
    request: reqwest::RequestBuilder,
    resource: &str,
) -> Result<T, String> {
    let response = request
        .send()
        .await
        .map_err(|_| format!("Cloudflare {resource} request failed"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Cloudflare {resource} returned HTTP {}",
            response.status().as_u16()
        ));
    }
    let envelope: Envelope<T> = response
        .json()
        .await
        .map_err(|_| format!("invalid Cloudflare {resource} response"))?;
    envelope
        .result
        .filter(|_| envelope.success)
        .ok_or_else(|| format!("Cloudflare {resource} read was unsuccessful"))
}

fn valid_slug(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl Source for Cloudflare {
    fn name(&self) -> &str {
        "cloudflare"
    }
    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }
    fn capabilities(&self) -> Value {
        let mut kinds = vec![DEPLOYMENTS];
        if self.config.include_schedules {
            kinds.push(SCHEDULES);
        }
        let refresh: BTreeMap<_, _> = kinds.iter().map(|kind| (kind, ["external_ids"])).collect();
        json!({"refresh": refresh, "resync": kinds, "max_concurrency": 1})
    }

    async fn handle(&mut self, command: &Value, out: &mut Out) -> Result<(), String> {
        match command["command"].as_str() {
            Some("resync") => {
                let kinds = command["kinds"].as_array().ok_or("kinds required")?;
                if kinds.is_empty()
                    || kinds
                        .iter()
                        .any(|k| !matches!(k.as_str(), Some(DEPLOYMENTS | SCHEDULES)))
                {
                    return Err("unsupported record kind".into());
                }
                for kind in [DEPLOYMENTS, SCHEDULES] {
                    if !kinds.contains(&json!(kind)) {
                        continue;
                    }
                    let mut records = Vec::new();
                    if kind == DEPLOYMENTS || self.config.include_schedules {
                        for (target, worker) in &self.config.targets {
                            records.push((
                                format!("{kind}:{target}"),
                                self.record(kind, target, worker).await?,
                            ));
                        }
                    }
                    for (id, (record, observed_at)) in records {
                        out.record_observed(kind, &id, record, observed_at);
                    }
                    out.snapshot_complete(kind);
                }
            }
            Some("refresh") => {
                let kind = command["kind"]
                    .as_str()
                    .filter(|k| matches!(*k, DEPLOYMENTS | SCHEDULES))
                    .ok_or("unsupported record kind")?;
                let ids = command["external_ids"]
                    .as_array()
                    .ok_or("external_ids required")?;
                for id in ids {
                    let id = id.as_str().ok_or("expected a string external ID")?;
                    let target = id
                        .split_once(':')
                        .filter(|(prefix, _)| {
                            *prefix == kind
                                && (kind == DEPLOYMENTS || self.config.include_schedules)
                        })
                        .and_then(|(_, target)| self.config.targets.get_key_value(target));
                    if let Some((target, worker)) = target {
                        let (record, observed_at) = self.record(kind, target, worker).await?;
                        out.record_observed(kind, id, record, observed_at);
                    } else {
                        out.not_found(kind, id);
                    }
                }
            }
            _ => return Err("unsupported command or record kind".into()),
        }
        Ok(())
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let config = std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into());
    let result = serde_json::from_str(&config)
        .map_err(|_| "invalid SEIKIKA_CONNECTOR_CONFIG for Cloudflare".into())
        .and_then(Cloudflare::new);
    match result {
        Ok(source) => run_stdio(source).await,
        Err(error) => {
            eprintln!("seikika-connector-cloudflare: {error}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deployment_only_manifests_keep_their_original_registration() -> Result<(), String> {
        for (config, expected) in [
            (json!({}), vec![DEPLOYMENTS]),
            (
                json!({"includeSchedules": true}),
                vec![DEPLOYMENTS, SCHEDULES],
            ),
        ] {
            let source =
                Cloudflare::new(serde_json::from_value(config).map_err(|e| e.to_string())?)?;
            let capabilities = source.capabilities();
            assert_eq!(capabilities["resync"], json!(expected));
            let refresh = capabilities["refresh"]
                .as_object()
                .ok_or("missing refresh")?;
            assert_eq!(refresh.len(), expected.len());
            for kind in expected {
                assert_eq!(refresh[kind], json!(["external_ids"]));
            }
        }
        Ok(())
    }

    #[test]
    fn retains_the_active_deployment_and_bounds_public_history() -> Result<(), String> {
        let upstream = json!({"success": true, "result": {"deployments": (0..7).map(|id| json!({
            "id": id.to_string(),
            "created_on": format!("2026-11-28T02:00:0{id}Z"),
            "versions": [{"version_id": "version", "percentage": 100}],
            "annotations": {"workers/message": "operator details"},
            "author_email": "author@example.test"
        })).collect::<Vec<_>>()}});
        let response: Envelope<History> =
            serde_json::from_value(upstream).map_err(|error| error.to_string())?;
        let recent = response.result.ok_or("missing history")?.recent();
        assert_eq!(recent.len(), 5);
        assert_eq!(
            json!(recent[0]),
            json!({
                "id": "0", "createdOn": "2026-11-28T02:00:00Z",
                "versions": [{"versionId": "version", "percentage": 100.0}]
            })
        );
        Ok(())
    }
}
