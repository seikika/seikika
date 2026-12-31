//! Reads from one API. It sends `GET` and nothing else, to one origin and base path, and follows
//! no redirect.

use crate::config::{Config, Get, Kind, List, Next, With};
use crate::scope::Scope;
use futures_util::StreamExt;
use reqwest::header::{
    ACCEPT, AUTHORIZATION, HeaderMap, HeaderName, HeaderValue, LINK, RETRY_AFTER,
};
use reqwest::{Certificate, Client, StatusCode, Url};
use seikika_connect::github_app::{Installation, request_failure};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(12);
/// Largest answer read. A record must also fit in one protocol message.
const MAX_BODY: usize = 8 << 20;
/// Most pages of one list.
const MAX_PAGES: usize = 1000;
/// Items whose `with` requests run at once.
const AT_ONCE: usize = 4;
/// The REST API version GitHub Apps ask for.
const GITHUB_VERSION: &str = "2022-11-28";

enum Credential {
    None,
    /// What stands before a token, and the token.
    Token(String, String),
    Basic(String, String),
    GithubApp(Installation),
}

pub struct Api {
    http: Client,
    base: Url,
    pub tool: String,
    credential: Credential,
    probe: Option<Get>,
}

/// What one item gives: a record with an id, or, when read by key, any number without.
pub struct Item {
    pub id: Option<String>,
    pub records: Vec<Value>,
}

/// What a read found.
pub enum Found {
    /// The tool has no such key.
    Unknown,
    Items(Vec<Item>),
}

/// A failed read, in words for a reader. It never holds a secret or what the tool answered.
pub struct Failure {
    pub message: String,
    /// Seconds the tool asked to be left alone.
    pub retry_after: Option<u64>,
    /// The tool said that the portal may not read this.
    refused: bool,
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure {
            message,
            retry_after: None,
            refused: false,
        }
    }
}

struct Answer {
    body: Value,
    next: Option<Url>,
}

fn base_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| "url is not a valid address")?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("url must be an http or https address with a host".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("put credentials in auth, not in url".into());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("url must hold no query".into());
    }
    Ok(url)
}

fn headers(config: &Config) -> Result<HeaderMap, String> {
    let mut out = HeaderMap::new();
    out.insert(ACCEPT, HeaderValue::from_static("application/json"));
    let secret = config.auth.as_ref().map(|a| &a.headers);
    for (name, value) in config.headers.iter().chain(secret.into_iter().flatten()) {
        let header = HeaderName::try_from(name).map_err(|_| format!("{name:?} is no header"))?;
        let mut value =
            HeaderValue::try_from(value).map_err(|_| format!("header {name} has a bad value"))?;
        value.set_sensitive(true);
        out.insert(header, value);
    }
    Ok(out)
}

fn credential(config: &mut Config) -> Result<Credential, String> {
    let Some(auth) = config.auth.as_mut() else {
        return Ok(Credential::None);
    };
    let others = auth.bearer.is_some() || auth.basic.is_some() || auth.github_app.is_some();
    if auth.none && !others && auth.headers.is_empty() {
        return Ok(Credential::None);
    }
    let basic = auth.basic.take();
    match (auth.bearer.take(), basic, auth.github_app.take()) {
        (Some(token), None, None) if !token.is_empty() => {
            let scheme = auth.scheme.take().unwrap_or_else(|| "Bearer ".into());
            Ok(Credential::Token(scheme, token))
        }
        (None, Some(b), None) => match (b.user, b.password) {
            // An API that takes no password says so with an empty one.
            (Some(user), Some(password)) => Ok(Credential::Basic(user, password)),
            _ => Err("auth.basic needs user and password; is a secret not set?".into()),
        },
        (None, None, Some(app)) => Ok(Credential::GithubApp(app)),
        (None, None, None) if !auth.headers.is_empty() => Ok(Credential::None),
        _ => Err(
            "auth needs one of bearer, basic, headers, githubApp and none; is its secret set?"
                .into(),
        ),
    }
}

impl Api {
    pub fn new(mut config: Config) -> Result<Self, String> {
        let base = base_url(&config.url)?;
        let credential = credential(&mut config)?;
        let probe = config.probe()?;
        let mut http = Client::builder()
            .timeout(TIMEOUT)
            .user_agent(concat!(
                "seikika-connector-http/",
                env!("CARGO_PKG_VERSION")
            ))
            .redirect(reqwest::redirect::Policy::none())
            .default_headers(headers(&config)?);
        if let Some(pem) = &config.ca {
            let found = Certificate::from_pem_bundle(pem.as_bytes())
                .map_err(|_| "ca is not a PEM certificate")?;
            if found.is_empty() {
                return Err("ca holds no PEM certificate".into());
            }
            http = http.tls_certs_merge(found);
        }
        Ok(Api {
            http: http.build().map_err(|_| "cannot start an HTTP client")?,
            base,
            tool: config.tool.trim().to_owned(),
            credential,
            probe,
        })
    }

    /// The `Authorization` header for one command: a GitHub App's token is made here.
    async fn sign_in(&self) -> Result<Option<String>, Failure> {
        match &self.credential {
            Credential::Token(scheme, token) => Ok(Some(format!("{scheme}{token}"))),
            Credential::GithubApp(app) => {
                let token = app
                    .token(&self.http, self.base.as_str(), GITHUB_VERSION)
                    .await?;
                let token = token.ok_or("auth.githubApp needs appId and privateKey".to_owned())?;
                Ok(Some(format!("Bearer {token}")))
            }
            _ => Ok(None),
        }
    }

    fn url(&self, get: &Get, scope: &Scope) -> Result<Url, Failure> {
        let path = get.path.path(&get.slash, scope)?;
        let base = self.base.as_str().trim_end_matches('/');
        let mut url = Url::parse(&format!("{base}{path}"))
            .map_err(|_| "the request's path is not valid".to_owned())?;
        for (name, value) in &get.query {
            for value in value.query(scope)? {
                url.query_pairs_mut().append_pair(name, &value);
            }
        }
        Ok(url)
    }

    /// `None` for an answer that means there is no such thing.
    async fn send(
        &self,
        url: Url,
        unknown: &[u16],
        token: Option<&str>,
    ) -> Result<Option<Answer>, Failure> {
        let tool = &self.tool;
        let path = self.shown(&url);
        if url.origin() != self.base.origin() {
            return Err(format!("{tool} sent a next page on another host").into());
        }
        let mut request = self.http.get(url.clone());
        if let Some(token) = token {
            let value = HeaderValue::try_from(token);
            let mut value = value.map_err(|_| "auth.bearer has a bad value".to_owned())?;
            value.set_sensitive(true);
            request = request.header(AUTHORIZATION, value);
        }
        if let Credential::Basic(user, password) = &self.credential {
            request = request.basic_auth(user, Some(password));
        }
        let mut response = request
            .send()
            .await
            .map_err(|e| {
                let why = request_failure(&e);
                format!("{tool} could not be reached: {why}; check the connector's `url`, and that the portal's network reaches it")
            })?;
        let status = response.status();
        if unknown.contains(&status.as_u16()) {
            return Ok(None);
        }
        let header = |name| response.headers().get(name).and_then(|v| v.to_str().ok());
        if !status.is_success() {
            let says = match status {
                StatusCode::UNAUTHORIZED => {
                    ": it does not accept the portal's credentials; check the secret in the connector's `auth`"
                }
                StatusCode::FORBIDDEN => {
                    ": the portal's credentials may not read this; check what its account may see"
                }
                StatusCode::TOO_MANY_REQUESTS => ": it has had too many requests; try again later",
                s if s.is_redirection() => ": it redirects; check the connector's `url`",
                _ => "",
            };
            return Err(Failure {
                message: format!("{tool} answered HTTP {} to {path}{says}", status.as_u16()),
                retry_after: header(RETRY_AFTER).and_then(|v| v.parse().ok()),
                refused: matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN),
            });
        }
        // A tool may send one `Link` header for each relation, as Okta does.
        let links = response.headers().get_all(LINK).iter();
        let mut links = links.filter_map(|v| v.to_str().ok());
        let next = links.find_map(next_link).and_then(|l| url.join(l).ok());
        let mut body = Vec::new();
        let broken = |_| format!("{tool} broke off its answer to {path}");
        while let Some(chunk) = response.chunk().await.map_err(broken)? {
            if body.len() + chunk.len() > MAX_BODY {
                return Err(format!("{tool} answered more than 8 MiB to {path}").into());
            }
            body.extend_from_slice(&chunk);
        }
        // A login page in front of the tool answers 200 with HTML. Read as an empty list, it
        // would remove every record.
        let body = serde_json::from_slice(&body).map_err(|_| {
            format!("{tool} did not answer {path} with JSON; check the connector's `url`")
        })?;
        Ok(Some(Answer { body, next }))
    }

    /// Reads one kind: what belongs to `key`, or everything.
    pub async fn read(&self, kind: &Kind, key: Option<&str>) -> Result<Found, Failure> {
        let token = self.sign_in().await?;
        let token = token.as_deref();
        let scope = match key {
            Some(key) => Scope::default().with("key", &json!(key)),
            None => Scope::default(),
        };
        let Some(items) = self.pages(&kind.list, &scope, token).await? else {
            if key.is_some() {
                self.is_there(token).await?;
                return Ok(Found::Unknown);
            }
            // A list that does not exist is a wrong address.
            let at = self.shown(&self.url(&kind.list.get, &scope)?);
            return Err(format!(
                "{} has nothing at {at}; check the connector's `url`",
                self.tool
            )
            .into());
        };
        let items = items
            .iter()
            .map(|item| self.item(kind, &scope, item, token));
        let mut read = futures_util::stream::iter(items).buffered(AT_ONCE);
        let mut out = Vec::new();
        while let Some(item) = read.next().await {
            out.push(item?);
        }
        Ok(Found::Items(out))
    }

    /// The path below `url`: a reader need not know where the tool stands.
    fn shown(&self, url: &Url) -> String {
        let base = self.base.path().trim_end_matches('/');
        let path = url.path();
        path.strip_prefix(base).unwrap_or(path).to_owned()
    }

    /// Fails when `url` leads somewhere else than to the tool's API, which answers any key with
    /// 404 too. A refusal is an answer: the API is there.
    async fn is_there(&self, token: Option<&str>) -> Result<(), Failure> {
        let Some(probe) = &self.probe else {
            return Ok(());
        };
        let url = self.url(probe, &Scope::default())?;
        let at = self.shown(&url);
        match self.send(url, &probe.unknown, token).await {
            Ok(None) => Err(format!(
                "the connector's `url` does not seem to lead to {}: there is nothing at {at}, which should always answer",
                self.tool
            )
            .into()),
            Err(failure) if failure.refused => Ok(()),
            answered => answered.map(|_| ()),
        }
    }

    /// The items of every page, or `None` when the tool has no such thing.
    async fn pages(
        &self,
        list: &List,
        scope: &Scope,
        token: Option<&str>,
    ) -> Result<Option<Vec<Value>>, Failure> {
        let first = self.url(&list.get, scope)?;
        let (mut number, mut url) = first_page(list, &first);
        let mut items = Vec::new();
        let mut seen = BTreeSet::new();
        let mut left_out = Vec::new();
        for page in 0..MAX_PAGES {
            // An API that ignores the page asked for would give the first one for ever.
            if !seen.insert(url.to_string()) {
                return Err(format!("{} sends the same page again", self.tool).into());
            }
            let Some(answer) = self.send(url, &list.get.unknown, token).await? else {
                if page == 0 {
                    return Ok(None);
                }
                // Some APIs answer so past the last numbered page. A page that the tool itself
                // named must exist.
                let past_the_end = matches!(list.next, Next::Page { .. });
                if list.part || past_the_end {
                    return Ok(Some(items));
                }
                return Err(format!("{} has nothing at {}", self.tool, self.shown(&first)).into());
            };
            let found = self.items(list, scope, &answer.body)?;
            let empty = found.is_empty() && past_the_end(&answer.body, &mut left_out);
            items.extend(found);
            if let Next::Page { step, .. } = &list.next {
                number += step;
            }
            let next = self.next(list, &first, number, answer, empty)?;
            if list.part && items.len() >= list.limit {
                items.truncate(list.limit);
                return Ok(Some(items));
            }
            if items.len() > list.limit {
                break;
            }
            match next {
                Some(next) => url = next,
                None => return Ok(Some(items)),
            }
        }
        Err(self.too_much(list, &self.shown(&first), items.len()))
    }

    /// Why a list of which `read` items were read is not a full one.
    fn too_much(&self, list: &List, at: &str, read: usize) -> Failure {
        let (tool, limit) = (&self.tool, list.limit);
        if read <= limit {
            return format!("{tool} did not end its list at {at} in {MAX_PAGES} pages").into();
        }
        format!("{tool} has more than {limit} items at {at}; raise its `limit` or read fewer")
            .into()
    }

    /// The address after a page, or `None` when it was the last. `number` is the next page's.
    fn next(
        &self,
        list: &List,
        first: &Url,
        number: usize,
        answer: Answer,
        empty: bool,
    ) -> Result<Option<Url>, Failure> {
        Ok(match &list.next {
            Next::None if !list.part && answer.next.is_some() => {
                let (tool, at) = (&self.tool, self.shown(first));
                return Err(
                    format!("{tool} has more pages at {at}; set `next` to read them").into(),
                );
            }
            Next::None => None,
            Next::Link => answer.next,
            Next::Page { query, .. } => (!empty).then(|| with(first, query, &number.to_string())),
            Next::Cursor { query, value } => {
                let at = Scope::default().with("response", &answer.body);
                let at = at.eval(value);
                match at.map_err(|e| self.wrong("next.cursor.value", &e))? {
                    Value::String(s) if !s.is_empty() => Some(with(first, query, &s)),
                    Value::Number(n) => Some(with(first, query, &n.to_string())),
                    _ => None,
                }
            }
        })
    }

    fn items(&self, list: &List, scope: &Scope, body: &Value) -> Result<Vec<Value>, Failure> {
        let given = match &list.items {
            Some(items) => scope
                .with("response", body)
                .eval(items)
                .map_err(|e| self.wrong("items", &e))?,
            None => body.clone(),
        };
        match given {
            Value::Array(items) => Ok(items),
            one @ Value::Object(_) => Ok(vec![one]),
            _ => Err(self.wrong("items", "it gives neither a list nor an object")),
        }
    }

    async fn item(
        &self,
        kind: &Kind,
        scope: &Scope,
        item: &Value,
        token: Option<&str>,
    ) -> Result<Item, Failure> {
        let scope = scope.with("item", item);
        let mut with = serde_json::Map::new();
        for (name, more) in &kind.with {
            let given = match more {
                With::Answer(get) => {
                    let answer = self.send(self.url(get, &scope)?, &get.unknown, token);
                    answer.await?.map(|a| a.body)
                }
                With::Items(list) => self.pages(list, &scope, token).await?.map(Value::Array),
            };
            with.insert(name.clone(), given.unwrap_or_default());
        }
        let scope = scope.with("with", &Value::Object(with));
        let eval = |name: &str, expr| scope.eval(expr).map_err(|e| self.wrong(name, &e));
        let id = match &kind.id {
            Some(id) => match eval("id", id)? {
                Value::String(id) => Some(id),
                _ => return Err(self.wrong("id", "it gives no text")),
            },
            None => None,
        };
        let record = match &kind.record {
            Some(record) => eval("record", record)?,
            None => item.clone(),
        };
        let records = match record {
            Value::Array(records) if kind.key.is_some() => records,
            one => vec![one],
        };
        if !records.iter().all(Value::is_object) {
            return Err(self.wrong("record", "it gives no map"));
        }
        Ok(Item { id, records })
    }

    /// An expression that fails on what the tool answered.
    fn wrong(&self, name: &str, why: &str) -> Failure {
        let message = format!("`{name}` failed on what {} answered: {why}", self.tool);
        message.into()
    }
}

/// `url` with one more query parameter.
fn with(url: &Url, name: &str, value: &str) -> Url {
    let mut url = url.clone();
    url.query_pairs_mut().append_pair(name, value);
    url
}

/// The number and the address of the first page of `list`, which is at `url`.
fn first_page(list: &List, url: &Url) -> (usize, Url) {
    match &list.next {
        Next::Page { query, first, .. } => (*first, with(url, query, &first.to_string())),
        _ => (0, url.clone()),
    }
}

/// Whether a page without items is after the last one. `items` may leave out everything a page
/// holds, and the next one can hold more. Past the end there is nothing, or the same again, such
/// as the names of filters. `left_out` is what the page before held.
fn past_the_end(page: &Value, left_out: &mut Vec<Value>) -> bool {
    let mut lists = Vec::new();
    filled_lists(page, &mut lists);
    let end = lists.is_empty() || lists == *left_out;
    *left_out = lists;
    end
}

/// The lists of an answer that have items.
fn filled_lists(body: &Value, out: &mut Vec<Value>) {
    match body {
        Value::Array(items) if !items.is_empty() => out.push(body.clone()),
        Value::Object(fields) => fields.values().for_each(|v| filled_lists(v, out)),
        _ => {}
    }
}

/// The `rel="next"` address of a `Link` header (RFC 8288).
fn next_link(header: &str) -> Option<&str> {
    header.split(',').find_map(|link| {
        let (target, params) = link.split_once(';')?;
        let next = params
            .split(';')
            .any(|p| matches!(p.trim(), "rel=\"next\"" | "rel=next"));
        next.then(|| target.trim().trim_start_matches('<').trim_end_matches('>'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_header_names_the_next_page() {
        let header =
            r#"<https://a.example/x?page=1>; rel="prev", <https://a.example/x?page=3>; rel="next""#;
        assert_eq!(next_link(header), Some("https://a.example/x?page=3"));
        assert_eq!(next_link(r#"<https://a.example/x>; rel="last""#), None);
    }
}
