//! Fixed reads and explicit action previews. SQL never supplies an origin or credentials.
use super::{Options, Result, now};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU32, Ordering},
};
use std::time::{Duration, Instant};
use url::Url;

struct Transport {
    client: reqwest::Client,
    runtime: tokio::runtime::Runtime,
}
#[derive(Clone)]
pub(super) struct Reads {
    transport: Arc<OnceLock<Transport>>,
    pub(super) deadline: Instant,
    bytes: Arc<AtomicU32>,
    count: Arc<AtomicU32>,
    budget: u32,
    pub(super) github: BTreeSet<String>,
    pub(super) argocd: BTreeSet<String>,
    storage: Option<(std::path::PathBuf, u64)>,
    offline: bool,
    dev_user: Option<String>,
    #[cfg(test)]
    pub(super) github_mock: Option<String>,
}

fn valid_part(s: &str) -> bool {
    !matches!(s, "" | "." | "..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

pub(super) fn endpoint(base: &str, parts: &[&str]) -> Result<Url> {
    let mut url = Url::parse(base).map_err(|_| "invalid provider URL")?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if !(url.scheme() == "https" || (url.scheme() == "http" && local))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(
            "use an HTTPS origin or loopback HTTP without credentials, query or fragment".into(),
        );
    }
    if parts.iter().any(|part| matches!(*part, "" | "." | "..")) {
        return Err("invalid provider path segment".into());
    }
    url.path_segments_mut()
        .map_err(|_| "expected provider base URL")?
        .pop_if_empty()
        .extend(parts);
    Ok(url)
}

fn cached_observation(path: &Path, id: &str, ttl: u64) -> Result<Option<Value>> {
    if let Ok(file) = std::fs::File::open(path)
        && file
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() < 1024 * 1024)
        && let Ok(mut value) =
            serde_json::from_reader::<_, Value>(std::io::Read::take(file, 1024 * 1024))
        && value["data"].is_object()
        && value.get("error").is_none()
        && value["resource"] == id
        && value["digest"].as_str() == Some(&super::hash(&(id, &value["at"], &value["data"]))?)
        && value["at"]
            .as_u64()
            .and_then(|at| now().checked_sub(at))
            .is_some_and(|age| age < ttl)
    {
        if let Some(obj) = value.as_object_mut() {
            obj.remove("digest");
            obj.remove("resource");
        }
        value["cached"] = json!(true);
        return Ok(Some(value));
    }
    Ok(None)
}

impl Reads {
    pub(super) fn new(o: &Options, offline: bool) -> Result<Self> {
        for key in &o.github {
            if !key
                .split_once('/')
                .is_some_and(|(a, b)| valid_part(a) && valid_part(b))
            {
                return Err("expected --github owner/repo".into());
            }
        }
        if !o.argocd.iter().all(|s| valid_part(s)) {
            return Err("invalid Argo CD application name".into());
        }
        Ok(Self {
            transport: Arc::default(),
            deadline: Instant::now() + Duration::from_secs(o.timeout),
            bytes: Arc::default(),
            count: Arc::default(),
            budget: o.budget,
            github: o.github.iter().cloned().collect(),
            storage: o.cache.clone().zip(o.ttl),
            dev_user: o.dev_user.clone(),
            argocd: o.argocd.iter().cloned().collect(),
            offline,
            #[cfg(test)]
            github_mock: None,
        })
    }

    // Most calls are local. Defer the TLS root store and the HTTP runtime
    // until the first authorized request, including on offline replays.
    fn transport(&self) -> Result<&Transport> {
        if self.offline {
            return Err("offline read refused".into());
        }
        if self.transport.get().is_none() {
            let client = reqwest::Client::builder()
                .user_agent("seikika-sql")
                .redirect(reqwest::redirect::Policy::none())
                .build()?;
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let _ = self.transport.set(Transport { client, runtime });
        }
        self.transport
            .get()
            .ok_or_else(|| "HTTP unavailable".into())
    }
    pub(super) fn remaining(&self) -> Result<Duration> {
        self.deadline
            .checked_duration_since(Instant::now())
            .ok_or_else(|| "SQL deadline exceeded".into())
    }
    pub(super) fn received(&self) -> u32 {
        self.bytes.load(Ordering::Relaxed)
    }

    pub(super) fn count(&self) -> u32 {
        self.count.load(Ordering::Relaxed)
    }

    #[cfg(feature = "portal")]
    pub(super) fn map_repository(&mut self, org: &str, slug: &str) -> Result<String> {
        if !valid_part(org) || !valid_part(slug) {
            return Err("invalid organization or repository slug".into());
        }
        let name = format!("{org}/{slug}");
        self.github.insert(name.clone());
        Ok(name)
    }

    fn materialized(
        &self,
        source: &str,
        key: &str,
        cache: &BTreeMap<String, Value>,
    ) -> Result<Option<std::path::PathBuf>> {
        let Some((dir, _)) = &self.storage else {
            return Ok(None);
        };
        let (origin, token) = if source == "application" {
            (
                std::env::var("ARGOCD_URL").unwrap_or_default(),
                "ARGOCD_TOKEN",
            )
        } else {
            ("https://api.github.com".to_owned(), "GITHUB_TOKEN")
        };
        let dependency = if source == "protection" {
            cache
                .get(&format!("repository:{key}"))
                .and_then(|v| v.pointer("/data/default_branch"))
        } else {
            None
        };
        let id = super::hash(&(
            1,
            source,
            key,
            dependency,
            origin,
            std::env::var(token).ok(),
        ))?;
        std::fs::create_dir_all(dir)?;
        Ok(Some(dir.join(id)))
    }

    pub(super) fn get(&self, url: Url, token: &str) -> Result<Value> {
        self.request(self.transport()?.client.get(url), token)
    }

    pub(super) fn preview(
        &self,
        child: &str,
        base: &str,
        action: &str,
        subject: &str,
        inputs: &Value,
    ) -> Result<Value> {
        if !valid_part(action) || !valid_part(child) || !inputs.is_object() {
            return Err("invalid child, action name or inputs".into());
        }
        let url = endpoint(base, &["v1", "actions", action, "previews"])?;
        let body = json!({"entity":subject,"inputs":inputs});
        let token = format!("SEIKIKA_SQL_{}_TOKEN", child.to_ascii_uppercase());
        self.request(self.transport()?.client.post(url).json(&body), &token)
    }

    fn request(&self, mut request: reqwest::RequestBuilder, token: &str) -> Result<Value> {
        if self.offline {
            return Err("offline read refused".into());
        }
        self.count
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n < self.budget).then(|| n + 1)
            })
            .map_err(|_| "HTTP budget exhausted")?;
        if token.starts_with("SEIKIKA_SQL_")
            && let Some(user) = &self.dev_user
        {
            let url = request
                .try_clone()
                .ok_or("invalid child request")?
                .build()?
                .url()
                .clone();
            if !matches!(url.host_str(), Some("127.0.0.1" | "[::1]")) {
                return Err("dev user only works with numeric loopback addresses".into());
            }
            request = request.header("x-seikika-user", user);
        } else if let Ok(secret) = std::env::var(token) {
            request = request.bearer_auth(secret)
        }
        // A sleeping portal may have to start a container. Keep the shared
        // deadline, including when the caller grants less than the per-read cap.
        let cap = if token.starts_with("SEIKIKA_SQL_") {
            45
        } else {
            12
        };
        let request = request.timeout(self.remaining()?.min(Duration::from_secs(cap)));
        self.transport()?.runtime.block_on(async {
            let mut response = request
                .send()
                .await
                .map_err(|_| "provider request failed")?;
            if !response.status().is_success() {
                return Err(format!("HTTP {}", response.status().as_u16()).into());
            }
            let mut bytes = Vec::new();
            while let Some(chunk) = response
                .chunk()
                .await
                .map_err(|_| "incomplete provider response")?
            {
                if bytes.len() + chunk.len() > 8 * 1024 * 1024 {
                    return Err("provider response too large".into());
                }
                self.bytes
                    .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                        let next = n.checked_add(u32::try_from(chunk.len()).ok()?)?;
                        (next <= 64 * 1024 * 1024).then_some(next)
                    })
                    .map_err(|_| "HTTP response budget exceeded")?;
                bytes.extend_from_slice(&chunk);
            }
            Ok(serde_json::from_slice(&bytes).map_err(|_| "invalid provider JSON")?)
        })
    }

    pub(super) fn observe<'a>(
        &self,
        source: &str,
        key: &str,
        cache: &'a mut BTreeMap<String, Value>,
    ) -> Result<&'a Value> {
        let id = format!("{source}:{key}");
        if !cache.contains_key(&id) {
            if self.offline {
                return Err(format!("missing captured observation {id}").into());
            }
            if source == "protection" {
                self.observe("repository", key, cache)?;
            }
            let path = self.materialized(source, key, cache)?;
            if let (Some(path), Some((_, ttl))) = (&path, &self.storage)
                && let Some(value) = cached_observation(path, &id, *ttl)?
            {
                return Ok(&cache.entry(id).or_insert(value)["data"]);
            }
            let observation = match self.fetch(source, key, cache) {
                Ok(data) => json!({"at":now(),"data":data}),
                Err(e) => json!({"at":now(),"error":e.to_string()}),
            };
            if let Some(path) = path
                && observation["data"].is_object()
            {
                let mut file = tempfile::NamedTempFile::new_in(
                    path.parent().ok_or("invalid cache directory")?,
                )?;
                let mut record = observation.clone();
                record["resource"] = json!(&id);
                record["digest"] = json!(super::hash(&(&id, &record["at"], &record["data"]))?);
                serde_json::to_writer(&mut file, &record)?;
                file.persist(path)?;
            }
            cache.insert(id.clone(), observation);
        }
        Ok(&cache[&id]["data"])
    }

    fn fetch(&self, source: &str, key: &str, cache: &mut BTreeMap<String, Value>) -> Result<Value> {
        if source == "application" && self.argocd.contains(key) {
            let base = std::env::var("ARGOCD_URL").map_err(|_| "set ARGOCD_URL")?;
            let data = self.get(
                endpoint(&base, &["api", "v1", "applications", key])?,
                "ARGOCD_TOKEN",
            )?;
            if data["metadata"]["name"] != key {
                return Err("application identity mismatch".into());
            }
            return Ok(json!({
                "health_status":data["status"]["health"]["status"].as_str().ok_or("missing health")?,
                "sync_status":data["status"]["sync"]["status"].as_str().ok_or("missing sync")?
            }));
        }
        if !self.github.contains(key) {
            return Err("unconfigured repository".into());
        }
        let (owner, repo) = key.split_once('/').ok_or("invalid repository")?;
        let base = "https://api.github.com";
        let token = "GITHUB_TOKEN";
        #[cfg(test)]
        let (base, token) = self
            .github_mock
            .as_deref()
            .map_or((base, token), |url| (url, "SEIKIKA_SQL_MOCK_ONLY"));
        if source == "repository" {
            let data = self.get(endpoint(base, &["repos", owner, repo])?, token)?;
            if !data["full_name"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(key))
            {
                return Err("repository identity mismatch".into());
            }
            return Ok(json!({
                "default_branch":data["default_branch"].as_str().ok_or("missing default branch")?,
                "archived":data["archived"].as_bool().ok_or("missing archived flag")?
            }));
        }
        if source != "protection" {
            return Err("unknown provider".into());
        }
        let branch = cache[&format!("repository:{key}")]["data"]["default_branch"]
            .as_str()
            .ok_or("default branch unknown")?;
        let data = self.get(
            endpoint(
                base,
                &["repos", owner, repo, "branches", branch, "protection"],
            )?,
            token,
        )?;
        let reviews = data
            .get("required_pull_request_reviews")
            .ok_or("missing review settings")?;
        let count = if reviews.is_null() {
            0
        } else {
            reviews["required_approving_review_count"]
                .as_u64()
                .ok_or("missing approval count")?
        };
        Ok(json!({"requires_reviews":!reviews.is_null(),"required_approvals":count}))
    }
}
