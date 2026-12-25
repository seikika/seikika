//! Reads from one cluster's API server. It sends `GET` and nothing else.

use crate::model::{self, Objects};
use crate::signin::{Identity, SignIn};
use base64::Engine;
use reqwest::{Certificate, Client, StatusCode, Url};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

/// Objects per page, as `kubectl` asks for them.
const PAGE: &str = "500";
/// How often a list starts again after its pages expired under it.
const ATTEMPTS: usize = 3;

/// `SEIKIKA_CONNECTOR_CONFIG`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    pub cluster: String,
    url: String,
    token: Option<String>,
    token_file: Option<PathBuf>,
    sign_in: Option<SignIn>,
    ca: Option<String>,
    ca_file: Option<PathBuf>,
    #[serde(default)]
    namespaces: BTreeSet<String>,
    pub workload_url: Option<String>,
}

/// What is read, children before their controllers: a pod listed before its replica set finds it
/// unless it was deleted in between, while the other order would miss a new one. Those that are
/// not `required` add to a workload, so a token that may not list them still reads workloads.
const RESOURCES: [Resource; 10] = [
    Resource::new("api/v1", "pods", "Pod", true),
    Resource::new("apis/apps/v1", "replicasets", "ReplicaSet", true),
    Resource::new("apis/batch/v1", "jobs", "Job", true),
    Resource::new("apis/apps/v1", "deployments", "Deployment", true),
    Resource::new("apis/apps/v1", "statefulsets", "StatefulSet", true),
    Resource::new("apis/apps/v1", "daemonsets", "DaemonSet", true),
    Resource::new("apis/batch/v1", "cronjobs", "CronJob", true),
    Resource::new("api/v1", "services", "Service", false),
    Resource::new("apis/networking.k8s.io/v1", "ingresses", "Ingress", false),
    Resource::new(
        "apis/autoscaling/v2",
        "horizontalpodautoscalers",
        "HorizontalPodAutoscaler",
        false,
    ),
];

/// What a live read adds to those. It is never part of a record.
const EVENTS: Resource = Resource::new("api/v1", "events", "Event", false);
const USAGE: Resource = Resource::new("apis/metrics.k8s.io/v1beta1", "pods", "PodMetrics", false);

/// The most bytes of one log asked for, and the most of its end kept.
const LOG_ASKED: usize = 32 * 1024 * 1024;
const LOG_KEPT: usize = 256 * 1024;

struct Resource {
    api: &'static str,
    plural: &'static str,
    kind: &'static str,
    required: bool,
}

impl Resource {
    const fn new(
        api: &'static str,
        plural: &'static str,
        kind: &'static str,
        required: bool,
    ) -> Self {
        Resource {
            api,
            plural,
            kind,
            required,
        }
    }
}

/// A failed request.
pub struct Failure {
    pub status: Option<StatusCode>,
    pub message: String,
}

/// The end of one container's log.
pub struct Log {
    pub text: Vec<u8>,
    /// Whether the start of what was asked for is left out.
    pub cut: bool,
}

/// Which log to read.
pub struct LogQuery<'a> {
    pub pod: &'a str,
    pub container: &'a str,
    /// The run before the last restart.
    pub previous: bool,
    pub lines: u64,
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure {
            status: None,
            message,
        }
    }
}

/// How the connector shows who it is.
enum Credential {
    None,
    Token(String),
    /// Read for each command, because Kubernetes replaces a pod's token file while it runs.
    File(PathBuf),
    /// A new token for each command.
    SignIn(Box<Identity>),
}

/// One cluster's API server, and what the operator lets the connector read of it.
pub struct Cluster {
    http: Client,
    base: Url,
    credential: Credential,
    /// Empty reads every namespace, with lists at the cluster's scope.
    namespaces: BTreeSet<String>,
}

fn base_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| "url is not a valid URL")?;
    let host = url.host_str().ok_or("url has no host")?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err("put credentials in token, not in url".into());
    }
    let loopback = matches!(host, "localhost" | "127.0.0.1" | "[::1]");
    match url.scheme() {
        "https" => Ok(url),
        "http" if loopback => Ok(url),
        _ => Err("url must use https, except to this machine (as `kubectl proxy` serves)".into()),
    }
}

/// The cluster's own certificate authority: PEM, or PEM in base64 as a kubeconfig carries it.
fn authority(config: &Config) -> Result<Option<Vec<Certificate>>, String> {
    let given = match (&config.ca, &config.ca_file) {
        (Some(_), Some(_)) => return Err("set ca or caFile, not both".into()),
        (Some(ca), None) => ca.trim().as_bytes().to_vec(),
        (None, Some(path)) => {
            std::fs::read(path).map_err(|e| format!("cannot read caFile: {}", e.kind()))?
        }
        (None, None) => return Ok(None),
    };
    let pem = if given.starts_with(b"-----BEGIN") {
        given
    } else {
        base64::engine::general_purpose::STANDARD
            .decode(given.trim_ascii())
            .map_err(|_| "the certificate authority is neither PEM nor base64")?
    };
    match Certificate::from_pem_bundle(&pem) {
        Ok(certs) if !certs.is_empty() => Ok(Some(certs)),
        _ => Err("the certificate authority holds no certificate".into()),
    }
}

fn credential(config: &mut Config) -> Result<Credential, String> {
    let token = config.token.take();
    let token = token.as_deref().map(str::trim).filter(|t| !t.is_empty());
    match (token, config.token_file.take(), config.sign_in.take()) {
        (None, None, None) => Ok(Credential::None),
        (Some(token), None, None) => Ok(Credential::Token(token.to_owned())),
        (None, Some(path), None) => Ok(Credential::File(path)),
        (None, None, Some(sign_in)) => Ok(Credential::SignIn(Box::new(Identity::new(sign_in)?))),
        _ => Err("set only one of token, tokenFile and signIn".into()),
    }
}

impl Cluster {
    pub fn new(mut config: Config) -> Result<Self, String> {
        let base = base_url(&config.url)?;
        let credential = credential(&mut config)?;
        if let Some(bad) = config.namespaces.iter().find(|n| !model::dns_name(n)) {
            return Err(format!("{bad:?} is not a namespace name"));
        }
        let mut http = Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none());
        // With an authority of its own, a cluster is trusted by that one alone.
        if let Some(certs) = authority(&config)? {
            http = http.tls_certs_only(certs);
        }
        Ok(Cluster {
            http: http
                .build()
                .map_err(|_| "could not initialize the HTTP client")?,
            base,
            credential,
            namespaces: config.namespaces,
        })
    }

    /// Whether the operator lets the connector read `namespace`.
    pub fn reads(&self, namespace: &str) -> bool {
        self.namespaces.is_empty() || self.namespaces.contains(namespace)
    }

    /// Every object the connector may read.
    pub async fn everything(&self) -> Result<Objects, String> {
        if self.namespaces.is_empty() {
            return self.objects(&[None]).await;
        }
        let scopes: Vec<Option<&str>> = self.namespaces.iter().map(|n| Some(n.as_str())).collect();
        self.objects(&scopes).await
    }

    /// The objects of one namespace.
    pub async fn namespace(&self, namespace: &str) -> Result<Objects, String> {
        self.objects(&[Some(namespace)]).await
    }

    async fn objects(&self, scopes: &[Option<&str>]) -> Result<Objects, String> {
        let token = self.token().await?;
        let mut objects = Objects::default();
        for resource in &RESOURCES {
            for scope in scopes {
                match self.list(resource, *scope, token.as_deref()).await {
                    Ok(items) => objects
                        .by_kind
                        .entry(resource.kind)
                        .or_default()
                        .extend(items),
                    // 403: the role leaves it out. 404: this cluster's version does not serve it.
                    Err(f)
                        if !resource.required
                            && matches!(
                                f.status,
                                Some(StatusCode::FORBIDDEN | StatusCode::NOT_FOUND)
                            ) =>
                    {
                        objects.unread.insert(resource.plural);
                    }
                    Err(f) => return Err(f.message),
                }
            }
        }
        Ok(objects)
    }

    /// The events of one namespace.
    pub async fn events(&self, namespace: &str) -> Result<Vec<Value>, Failure> {
        let token = self.token().await?;
        self.list(&EVENTS, Some(namespace), token.as_deref()).await
    }

    /// What the pods of one namespace use, from the cluster's metrics API.
    pub async fn usage(&self, namespace: &str) -> Result<Vec<Value>, Failure> {
        let token = self.token().await?;
        self.list(&USAGE, Some(namespace), token.as_deref()).await
    }

    /// One object of a kind the connector lists, or `None` when there is none.
    pub async fn object(
        &self,
        namespace: &str,
        kind: &str,
        name: &str,
    ) -> Result<Option<Value>, Failure> {
        let Some(resource) = RESOURCES.iter().find(|r| r.kind == kind) else {
            return Ok(None);
        };
        let token = self.token().await?;
        let url = self.address(resource, Some(namespace), &format!("/{name}"));
        let request = self.request(url, token.as_deref());
        match send(request, resource.plural).await {
            Ok(object) => Ok(Some(object)),
            Err(f) if f.status == Some(StatusCode::NOT_FOUND) => Ok(None),
            Err(f) => Err(f),
        }
    }

    /// The end of a container's log. Kubernetes' `limitBytes` drops the newest lines, not the
    /// oldest, so the end is kept here.
    pub async fn log(&self, namespace: &str, query: &LogQuery<'_>) -> Result<Log, Failure> {
        let token = self.token().await?;
        let pods = &RESOURCES[0];
        let url = self.address(pods, Some(namespace), &format!("/{}/log", query.pod));
        let lines = query.lines.to_string();
        let asked = LOG_ASKED.to_string();
        let request = self.request(url, token.as_deref()).query(&[
            ("container", query.container),
            ("tailLines", &lines),
            ("previous", if query.previous { "true" } else { "false" }),
            ("timestamps", "true"),
            ("limitBytes", &asked),
        ]);
        let mut response = request.send().await.map_err(|e| unanswered(&e, "log"))?;
        if !response.status().is_success() {
            return Err(refused(response, "log").await);
        }
        let (mut text, mut read) = (Vec::new(), 0);
        while let Some(chunk) = response.chunk().await.map_err(|e| unanswered(&e, "log"))? {
            read += chunk.len();
            text.extend_from_slice(&chunk);
            if text.len() > 2 * LOG_KEPT {
                text.drain(..text.len() - LOG_KEPT);
            }
        }
        if read >= LOG_ASKED {
            let message = "the log's lines are too long; ask for fewer".to_owned();
            return Err(message.into());
        }
        if text.len() > LOG_KEPT {
            text.drain(..text.len() - LOG_KEPT);
        }
        let cut = read > text.len();
        // What is left may start in the middle of a line.
        if cut && let Some(end) = text.iter().position(|b| *b == b'\n') {
            text.drain(..=end);
        }
        Ok(Log { text, cut })
    }

    async fn token(&self) -> Result<Option<String>, String> {
        let path = match &self.credential {
            Credential::None => return Ok(None),
            Credential::Token(token) => return Ok(Some(token.clone())),
            Credential::SignIn(identity) => return identity.token().await.map(Some),
            Credential::File(path) => path,
        };
        let token = tokio::fs::read_to_string(path)
            .await
            .map_err(|e| format!("cannot read tokenFile: {}", e.kind()))?;
        match token.trim() {
            "" => Err("tokenFile is empty".into()),
            token => Ok(Some(token.to_owned())),
        }
    }

    /// Every item of one list. Pages of a list expire after some minutes (HTTP 410); it then
    /// starts again, so that a result is never two halves of different lists.
    async fn list(
        &self,
        resource: &Resource,
        namespace: Option<&str>,
        token: Option<&str>,
    ) -> Result<Vec<Value>, Failure> {
        let mut attempt = 1;
        loop {
            match self.pages(resource, namespace, token).await {
                Err(f) if f.status == Some(StatusCode::GONE) && attempt < ATTEMPTS => attempt += 1,
                result => return result,
            }
        }
    }

    /// The address of a resource, with `rest` after it.
    fn address(&self, resource: &Resource, namespace: Option<&str>, rest: &str) -> Url {
        let base = self.base.path().trim_end_matches('/');
        let scope = namespace.map_or(String::new(), |n| format!("/namespaces/{n}"));
        let mut url = self.base.clone();
        url.set_path(&format!(
            "{base}/{}{scope}/{}{rest}",
            resource.api, resource.plural
        ));
        url
    }

    fn request(&self, url: Url, token: Option<&str>) -> reqwest::RequestBuilder {
        let request = self.http.get(url);
        match token {
            Some(t) => request.bearer_auth(t),
            None => request,
        }
    }

    async fn pages(
        &self,
        resource: &Resource,
        namespace: Option<&str>,
        token: Option<&str>,
    ) -> Result<Vec<Value>, Failure> {
        let url = self.address(resource, namespace, "");
        let mut items = Vec::new();
        let mut next = String::new();
        loop {
            let mut query = vec![("limit", PAGE)];
            if !next.is_empty() {
                query.push(("continue", next.as_str()));
            }
            let request = self.request(url.clone(), token).query(&query);
            let mut body = send(request, resource.plural).await?;
            match body.get_mut("items").map(Value::take) {
                Some(Value::Array(page)) => items.extend(page),
                Some(Value::Null) => {}
                _ => {
                    let what = resource.plural;
                    return Err(format!(
                        "Kubernetes {what} list has no items; check that url is the API server"
                    )
                    .into());
                }
            }
            let token = model::text(&body, "/metadata/continue");
            if token.is_empty() {
                return Ok(items);
            }
            if token == next {
                return Err(format!("Kubernetes {} list does not end", resource.plural).into());
            }
            next = token.to_owned();
        }
    }
}

/// Why a request got no answer.
fn unanswered(e: &reqwest::Error, what: &str) -> Failure {
    let why = if e.is_timeout() {
        "timed out"
    } else {
        "could not connect. Check url, and ca if the cluster signs its own certificate"
    };
    Failure::from(format!("Kubernetes {what} request: {why}"))
}

/// A refusal. Kubernetes says which permission is missing:
/// `pods is forbidden: User "…" cannot list …`.
async fn refused(response: reqwest::Response, what: &str) -> Failure {
    let status = response.status();
    let body = response.json::<Value>().await.unwrap_or(Value::Null);
    let said: String = model::text(&body, "/message").chars().take(300).collect();
    let mut message = format!(
        "Kubernetes {what} request returned HTTP {}",
        status.as_u16()
    );
    if !said.is_empty() {
        message = format!("{message}: {said}");
    }
    Failure {
        status: Some(status),
        message,
    }
}

async fn send(request: reqwest::RequestBuilder, what: &str) -> Result<Value, Failure> {
    let response = request.send().await.map_err(|e| unanswered(&e, what))?;
    if !response.status().is_success() {
        return Err(refused(response, what).await);
    }
    let bytes = response.bytes().await.map_err(|e| unanswered(&e, what))?;
    Ok(serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}
