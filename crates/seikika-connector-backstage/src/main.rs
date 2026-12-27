//! Read a Backstage software catalog through its Catalog REST API.
//!
//! `SEIKIKA_CONNECTOR_CONFIG` carries `deployment` (required: the label of this Backstage
//! deployment in records and ids, usually the connector entry's name), `url` (required: the
//! Backstage backend's base URL; the API is under `/api/catalog`), optional `token` (sent as a
//! bearer token, such as a static `backend.auth.externalAccess` token restricted to the catalog;
//! it needs `catalog.entity.read`, is trimmed, and never appears in a record or message), optional
//! `uiUrl` (the Backstage app, for each record's `link`), optional `kinds` (the Backstage kinds
//! offered as record kinds; default Component, API, System, Domain, Resource, Group and User) and
//! optional `allowEmpty` (accept a catalog with no entities and no users; Backstage answers a token
//! without `catalog.entity.read` that way, so by default such a read fails and removes nothing).
//!
//! Each Backstage kind is a record kind, `backstage-<kind>` lowercased, and the connector entry's
//! `records` choose which are read. A record is one entity, `<deployment>:<kind>:<namespace>/<name>`,
//! lowercased. The data is the entity as Backstage serves it, plus `deployment`, `ref`,
//! `namespace`, `name`, `slug`, each relation's parsed `target`, a `login` for users and relations
//! to them, and `link`. A resync pages `GET /entities/by-query` with Backstage's cursor and closes
//! each kind's snapshot only after the last page; a refresh by `external_ids` reads
//! `GET /entities/by-name/{kind}/{namespace}/{name}`, and a 404 that is Backstage's own
//! `NotFoundError` is `not_found`. The connector keeps no state and only reads: compatibility with
//! Backstage's stable seams, not its plugins (D01M96M10XSZJYC4C76G674BR14,
//! docs/design/backstage-compatibility.md).

use reqwest::{Client, RequestBuilder, StatusCode, Url};
use seikika_connect::sdk::{Out, Source, run_stdio};
use seikika_connector_backstage::model::{self, DEFAULT_KINDS, EntityRef};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::time::Duration;

/// Entities per page. Backstage's catalog has no maximum; APIs carry their definitions inline,
/// so a page is kept small enough to arrive within the request timeout.
const PAGE: usize = 100;
/// A catalog of more pages than this is read as a loop in Backstage's cursors, not as data.
const MAX_PAGES: usize = 10_000;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Config {
    deployment: String,
    url: String,
    token: Option<String>,
    ui_url: Option<String>,
    kinds: Option<Vec<String>>,
    /// Accept a catalog with no entities and no users. Off, because a token Backstage denies
    /// `catalog.entity.read` is answered with an empty list, which would remove every entity.
    #[serde(default)]
    allow_empty: bool,
}

struct Backstage {
    http: Client,
    deployment: String,
    api: Url,
    ui: Option<String>,
    token: Option<String>,
    /// The kinds offered, lowercased, as Backstage's filters compare them.
    kinds: BTreeSet<String>,
    allow_empty: bool,
}

/// A failed request: what to say, and whether Backstage asked to wait.
#[derive(Clone)]
struct Failure {
    message: String,
    not_found: bool,
    /// The credential, or a proxy in front of Backstage, does not allow this request.
    refused: bool,
    retry_after: Option<u64>,
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure {
            message,
            not_found: false,
            refused: false,
            retry_after: None,
        }
    }
}

fn base_url(raw: &str, what: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| format!("{what} is not a valid URL"))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(format!("{what} must be an http or https URL with a host"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(format!("put credentials in token, not in {what}"));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(format!("{what} must not have a query or fragment"));
    }
    Ok(url)
}

impl Backstage {
    fn new(config: Config) -> Result<Self, String> {
        if !model::valid_deployment(&config.deployment) {
            return Err(
                "deployment must be lowercase letters, digits and hyphens, like a connector name"
                    .into(),
            );
        }
        let mut api = base_url(&config.url, "url")?;
        api.path_segments_mut()
            .map_err(|_| "url cannot be a base URL")?
            .pop_if_empty()
            .extend(["api", "catalog", ""]);
        let ui = config
            .ui_url
            .as_deref()
            .map(|u| base_url(u, "uiUrl").map(|u| u.as_str().trim_end_matches('/').to_owned()))
            .transpose()?;
        let kinds: BTreeSet<String> = match config.kinds {
            Some(k) if k.is_empty() => return Err("kinds must name at least one kind".into()),
            Some(k) => k.iter().map(|k| k.to_lowercase()).collect(),
            None => DEFAULT_KINDS.iter().map(|k| k.to_lowercase()).collect(),
        };
        if let Some(bad) = kinds
            .iter()
            .find(|k| !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        {
            return Err(format!("kinds: {bad:?} is not a Backstage kind name"));
        }
        // A secret file often ends in a newline, which a header cannot carry.
        let token = config
            .token
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty());
        if let Some(t) = &token
            && reqwest::header::HeaderValue::from_str(&format!("Bearer {t}")).is_err()
        {
            return Err("token has characters an HTTP header cannot carry".into());
        }
        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "could not initialize HTTP client")?;
        Ok(Self {
            http,
            deployment: config.deployment,
            api,
            ui,
            token,
            kinds,
            allow_empty: config.allow_empty,
        })
    }

    fn get(&self, path: &[&str]) -> Result<RequestBuilder, String> {
        let mut url = self.api.clone();
        url.path_segments_mut()
            .map_err(|_| "invalid Backstage URL path")?
            .pop_if_empty()
            .extend(path);
        let request = self.http.get(url).header("Accept", "application/json");
        Ok(match &self.token {
            Some(token) => request.bearer_auth(token),
            None => request,
        })
    }

    /// Send a request and read a JSON object. Errors name the deployment, the status and
    /// Backstage's own error name and message, never the request's credentials.
    async fn send(&self, request: RequestBuilder, what: &str) -> Result<Value, Failure> {
        let at = &self.deployment;
        let response = request.send().await.map_err(|e| {
            Failure::from(format!(
                "Backstage {at} {what}: {}",
                if e.is_timeout() {
                    "timed out"
                } else {
                    "could not connect"
                }
            ))
        })?;
        let status = response.status();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse().ok());
        let bytes = response.bytes().await.unwrap_or_default();
        let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        if status.is_success() {
            // A proxy or Backstage's app answers a wrong path with a 200 HTML page. Read as an
            // empty catalog, it would close the snapshot and remove every entity.
            return if body.is_object() {
                Ok(body)
            } else {
                Err(Failure::from(format!(
                    "Backstage {at} {what} returned HTTP {} without a JSON object; check that url is \
                     the Backstage backend, whose catalog API is under /api/catalog",
                    status.as_u16()
                )))
            };
        }
        // Backstage's errors: {"error": {"name", "message"}, "response": {"statusCode"}}.
        let name = body["error"]["name"].as_str().unwrap_or("");
        let said: String = body["error"]["message"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(300)
            .collect();
        let hint = match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                "; check the token and that it may read the catalog"
            }
            _ => "",
        };
        Err(Failure {
            message: match (name.is_empty(), said.is_empty()) {
                (true, true) => format!(
                    "Backstage {at} {what} returned HTTP {}{hint}",
                    status.as_u16()
                ),
                _ => format!(
                    "Backstage {at} {what} returned HTTP {}: {name}: {said}{hint}",
                    status.as_u16()
                ),
            },
            // Only Backstage's own NotFoundError: a proxy's 404 is not an answer about an entity.
            not_found: status == StatusCode::NOT_FOUND && name == "NotFoundError",
            refused: matches!(status.as_u16(), 403 | 404 | 405 | 501),
            retry_after: (status == StatusCode::TOO_MANY_REQUESTS
                || status == StatusCode::SERVICE_UNAVAILABLE)
                .then_some(retry_after)
                .flatten(),
        })
    }

    /// Every entity of `kinds`, and every user for logins, paged with Backstage's cursor.
    async fn list(&self, kinds: &BTreeSet<String>) -> Result<Vec<Value>, Failure> {
        let mut kinds = kinds.clone();
        kinds.insert("user".into());
        let filters: Vec<(&str, String)> = kinds
            .iter()
            .map(|k| ("filter", format!("kind={k}")))
            .collect();
        let limit = PAGE.to_string();
        let mut items = Vec::new();
        let mut cursor: Option<String> = None;
        for page in 0..MAX_PAGES {
            let mut request = self.get(&["entities", "by-query"])?;
            request = match &cursor {
                // A cursor carries the query; Backstage ignores filters sent with one, and the
                // test stand-in refuses them.
                Some(c) => request.query(&[("cursor", c.as_str()), ("limit", limit.as_str())]),
                None => request.query(&filters).query(&[("limit", limit.as_str())]),
            };
            let body = self.send(request, "entity list").await?;
            let Some(batch) = body["items"].as_array() else {
                return Err(Failure::from(format!(
                    "Backstage {} entity list page {} has no items",
                    self.deployment,
                    page + 1
                )));
            };
            let next = body["pageInfo"]["nextCursor"].as_str();
            if batch.is_empty() && next.is_some() {
                // Backstage looks ahead before it gives a cursor, so an empty page with one
                // came from something between: reading it as the end would close a partial read.
                return Err(Failure::from(format!(
                    "Backstage {} entity list page {} is empty but has a next cursor",
                    self.deployment,
                    page + 1
                )));
            }
            items.extend(batch.iter().cloned());
            match next {
                Some(next) => {
                    if cursor.as_deref() == Some(next) {
                        return Err(Failure::from(format!(
                            "Backstage {} returned the same cursor twice",
                            self.deployment
                        )));
                    }
                    cursor = Some(next.to_owned());
                }
                None => return Ok(items),
            }
        }
        Err(Failure::from(format!(
            "Backstage {} entity list did not end after {MAX_PAGES} pages",
            self.deployment
        )))
    }

    /// The Backstage kinds, lowercased, of the record kinds a command names, each one offered.
    fn requested<'a>(
        &self,
        record_kinds: impl Iterator<Item = &'a str>,
    ) -> Result<BTreeSet<String>, String> {
        record_kinds
            .map(|rk| {
                model::backstage_kind(rk)
                    .filter(|k| self.kinds.contains(*k))
                    .map(str::to_owned)
                    .ok_or_else(|| {
                        format!(
                            "{rk} is not offered: record kinds are backstage-<kind> for the kinds \
                             in config kinds ({})",
                            self.kinds.iter().cloned().collect::<Vec<_>>().join(", ")
                        )
                    })
            })
            .collect()
    }

    async fn resync(&self, kinds: &BTreeSet<String>, out: &mut Out) -> Result<(), String> {
        let items = self.list(kinds).await.map_err(|f| {
            if let Some(secs) = f.retry_after {
                out.retry_after(secs);
            }
            f.message
        })?;
        if items.is_empty() && !self.allow_empty {
            return Err(self.empty_catalog());
        }
        let absent = match self.absent_apis(&items, &items).await {
            Ok(absent) => absent,
            Err(f) if f.refused => {
                out.log(
                    "warn",
                    &format!(
                        "APIs that Backstage does not have are not named as missing, because POST \
                         /entities/by-refs is refused: {}",
                        f.message
                    ),
                );
                BTreeSet::new()
            }
            Err(f) => {
                if let Some(secs) = f.retry_after {
                    out.retry_after(secs);
                }
                return Err(f.message);
            }
        };
        let logins = model::logins(&items);
        if kinds.contains("user")
            && let Some(shared) = model::shared_logins(&logins)
        {
            out.log("warn", &shared);
        }
        let mut seen = BTreeSet::new();
        for entity in &items {
            // Backstage filters kinds without case; users are listed for logins whether or not
            // they were asked for; a catalog changed between pages can repeat an entity, and a
            // record is sent once.
            let Some(kind) = entity["kind"].as_str().map(str::to_lowercase) else {
                continue;
            };
            if !kinds.contains(&kind) {
                continue;
            }
            match model::record(&self.deployment, entity, self.ui.as_deref(), &logins) {
                Some((id, mut data)) => {
                    model::name_missing_apis(&mut data, &absent);
                    if seen.insert(id.clone()) {
                        out.record(&model::record_kind(&kind), &id, data);
                    }
                }
                None => out.error(
                    "source",
                    &format!(
                        "Backstage {} listed an entity without a valid kind and name",
                        self.deployment
                    ),
                    None,
                ),
            }
        }
        for kind in kinds {
            out.snapshot_complete(&model::record_kind(kind));
        }
        Ok(())
    }

    async fn refresh(&self, kind: &str, ids: &[Value], out: &mut Out) -> Result<(), String> {
        let record_kind = model::record_kind(kind);
        // Backstage answers a lookup by a token without catalog.entity.read as it answers a
        // deleted entity. Before the first not_found, one listing tells the two apart.
        let mut visible: Option<Result<bool, Failure>> = None;
        for id in ids {
            let id = id.as_str().ok_or("external_ids must be strings")?;
            let Some((deployment, r)) = EntityRef::from_external_id(id) else {
                out.not_found(&record_kind, id);
                continue;
            };
            if deployment != self.deployment || r.kind != kind {
                out.not_found(&record_kind, id);
                continue;
            }
            let found = match self.lookup(&r).await {
                Ok(Some(entity)) => self.related(&entity).await.map(|r| (entity, r)),
                Ok(None) if self.allow_empty => {
                    out.not_found(&record_kind, id);
                    continue;
                }
                Ok(None) => {
                    let seen = match &visible {
                        Some(v) => v.clone(),
                        None => {
                            let v = self.catalog_visible().await;
                            visible = Some(v.clone());
                            v
                        }
                    };
                    match seen {
                        Ok(true) => {
                            out.not_found(&record_kind, id);
                            continue;
                        }
                        Ok(false) => Err(Failure::from(self.empty_catalog())),
                        Err(f) => Err(f),
                    }
                }
                Err(f) => Err(f),
            };
            match found {
                Ok((entity, (logins, absent))) => {
                    match model::record(&self.deployment, &entity, self.ui.as_deref(), &logins) {
                        Some((got, mut data)) if got == id => {
                            model::name_missing_apis(&mut data, &absent);
                            out.record(&record_kind, id, data);
                        }
                        _ => out.error(
                            "source",
                            &format!("Backstage {} returned a different entity", self.deployment),
                            Some(id),
                        ),
                    }
                }
                Err(f) => {
                    if let Some(secs) = f.retry_after {
                        out.retry_after(secs);
                    }
                    out.error("source", &f.message, Some(id));
                }
            }
        }
        Ok(())
    }

    fn empty_catalog(&self) -> String {
        format!(
            "Backstage {} listed no entities and no users, which is what it answers a token that \
             may not read the catalog; check that the token has catalog.entity.read, or set \
             allowEmpty if the catalog is empty",
            self.deployment
        )
    }

    /// Whether the token sees any entity at all: one entity of any kind, not a full read.
    async fn catalog_visible(&self) -> Result<bool, Failure> {
        let request = self
            .get(&["entities", "by-query"])?
            .query(&[("limit", "1")]);
        let body = self.send(request, "entity list").await?;
        Ok(body["items"].as_array().is_some_and(|a| !a.is_empty()))
    }

    /// One entity by reference; `None` when Backstage says it has none.
    async fn lookup(&self, r: &EntityRef) -> Result<Option<Value>, Failure> {
        let request = self.get(&["entities", "by-name", &r.kind, &r.namespace, &r.name])?;
        match self.send(request, "entity").await {
            Ok(entity) => Ok(Some(entity)),
            Err(f) if f.not_found => Ok(None),
            Err(f) => Err(f),
        }
    }

    /// The logins a refreshed entity needs: its own if it is a user, and each user it relates to,
    /// read one by one, so a refresh gives the login a resync would. A user Backstage no longer
    /// has gets its slug, as in a resync.
    async fn logins_for(&self, entity: &Value) -> Result<model::Logins, Failure> {
        let mut users = vec![entity.clone()];
        let mut asked = BTreeSet::new();
        for rel in entity["relations"].as_array().into_iter().flatten() {
            let Some(t) = rel["targetRef"]
                .as_str()
                .and_then(|t| EntityRef::parse(t, None, "default"))
            else {
                continue;
            };
            if t.kind.eq_ignore_ascii_case("user") && asked.insert(t.canonical()) {
                users.extend(self.lookup(&t).await?);
            }
        }
        Ok(model::logins(&users))
    }

    /// What a refreshed entity's record says about others: people's logins and absent APIs.
    async fn related(&self, entity: &Value) -> Result<(model::Logins, BTreeSet<String>), Failure> {
        let logins = self.logins_for(entity).await?;
        let absent = match self.absent_apis(std::slice::from_ref(entity), &[]).await {
            Err(f) if f.refused => BTreeSet::new(),
            absent => absent?,
        };
        Ok((logins, absent))
    }

    /// The APIs that `entities` provide or consume and Backstage does not have, such as one whose
    /// definition it could not load. `listed` are entities it has just answered with.
    async fn absent_apis(
        &self,
        entities: &[Value],
        listed: &[Value],
    ) -> Result<BTreeSet<String>, Failure> {
        let mut unknown: BTreeSet<String> = entities
            .iter()
            .flat_map(model::apis_of)
            .map(|(_, api)| api)
            .collect();
        for r in listed.iter().filter_map(EntityRef::of) {
            unknown.remove(&r.canonical());
        }
        let unknown: Vec<String> = unknown.into_iter().collect();
        let mut absent = BTreeSet::new();
        for refs in unknown.chunks(PAGE) {
            let mut url = self.api.clone();
            if let Ok(mut path) = url.path_segments_mut() {
                path.pop_if_empty().extend(["entities", "by-refs"]);
            }
            let mut request = self.http.post(url).header("Accept", "application/json");
            if let Some(token) = &self.token {
                request = request.bearer_auth(token);
            }
            let request = request.json(&json!({"entityRefs": refs, "fields": ["kind"]}));
            let body = self.send(request, "entity lookup").await?;
            let found = body["items"]
                .as_array()
                .filter(|items| items.len() == refs.len());
            let Some(found) = found else {
                return Err(Failure::from(format!(
                    "Backstage {} entity lookup did not answer each reference",
                    self.deployment
                )));
            };
            let gone = refs.iter().zip(found).filter(|(_, item)| item.is_null());
            absent.extend(gone.map(|(r, _)| r.clone()));
        }
        Ok(absent)
    }
}

impl Source for Backstage {
    fn name(&self) -> &str {
        "backstage"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        let kinds: Vec<String> = self.kinds.iter().map(|k| model::record_kind(k)).collect();
        let refresh: serde_json::Map<String, Value> = kinds
            .iter()
            .map(|k| (k.clone(), json!(["external_ids"])))
            .collect();
        json!({"refresh": refresh, "resync": kinds})
    }

    async fn handle(&mut self, command: &Value, out: &mut Out) -> Result<(), String> {
        match command["command"].as_str() {
            Some("refresh") => {
                let kind = self.requested(command["kind"].as_str().into_iter())?;
                let kind = kind.first().ok_or("kind required")?;
                let ids = command["external_ids"]
                    .as_array()
                    .ok_or("only external_ids refreshes are supported")?;
                self.refresh(kind, ids, out).await
            }
            Some("resync") => {
                let kinds = command["kinds"].as_array().ok_or("kinds required")?;
                let names: Vec<&str> = kinds.iter().filter_map(Value::as_str).collect();
                if names.len() != kinds.len() || names.is_empty() {
                    return Err("kinds must name record kinds".into());
                }
                let kinds = self.requested(names.into_iter())?;
                self.resync(&kinds, out).await
            }
            _ => Err("unsupported command".into()),
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let config = std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into());
    let result = serde_json::from_str(&config)
        .map_err(|e: serde_json::Error| {
            // Field errors name the field; type errors can quote a value, such as a token.
            let said = e.to_string();
            if said.starts_with("unknown field") || said.starts_with("missing field") {
                format!("invalid SEIKIKA_CONNECTOR_CONFIG for Backstage: {said}")
            } else {
                format!(
                    "invalid SEIKIKA_CONNECTOR_CONFIG for Backstage at line {} column {}",
                    e.line(),
                    e.column()
                )
            }
        })
        .and_then(Backstage::new);
    match result {
        Ok(source) => run_stdio(source).await,
        Err(error) => {
            eprintln!("seikika-connector-backstage: {error}");
            std::process::exit(2);
        }
    }
}
