//! GitLab as a source host: gitlab.com or an instance of your own.
//!
//! Reads and writes go through its REST API with one token. The connector for GitLab uses it for the
//! templates that it reads there, and the connector for GitHub for the ones that publish to GitLab.

use crate::step::{Context, Made, blocked, lost, segment, unclear};
use crate::{
    Entry, GENERATED, Host, Listing, MARKER, Stand, Stop, generated_id, generated_record, only,
    valid_group,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use futures_util::future::BoxFuture;
use reqwest::Method;
use seikika_connect::sdk::Out;
use seikika_scaffold::Operation;
use seikika_scaffold::publish::GITLAB;
use seikika_scaffold::run::Outputs;
use serde_json::{Value, json};
use std::time::Duration;

mod steps;

/// GitLab lists 100 files in a page.
const MAX_LISTED: usize = 20_000;

/// Access to one GitLab.
#[derive(Clone)]
pub struct GitLab {
    http: reqwest::Client,
    /// The address that people see, without a slash at the end.
    url: String,
    api: String,
    token: String,
    /// The group that templates may change.
    group: String,
}

impl GitLab {
    /// `api` is `<url>/api/v4` unless it says something else.
    pub fn new(url: &str, api: Option<&str>, token: &str, group: &str) -> Result<GitLab, String> {
        let url = url.trim_end_matches('/').to_owned();
        let known = url::Url::parse(&url).is_ok_and(|u| ["http", "https"].contains(&u.scheme()));
        if !known {
            return Err(format!("{url:?} is not the address of a GitLab"));
        }
        if !valid_group(group) {
            return Err(format!("{group:?} is not the path of a GitLab group"));
        }
        if token.trim().is_empty() {
            return Err("the token for GitLab is empty".into());
        }
        Ok(GitLab {
            // A redirect could carry the token elsewhere.
            http: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(30))
                .build()
                .map_err(|e| e.to_string())?,
            api: api.map_or_else(|| format!("{url}/api/v4"), str::to_owned),
            url,
            token: token.to_owned(),
            group: group.to_owned(),
        })
    }

    /// Read the `gitlab` setting of a connector for another host:
    /// `{"url"?: "https://gitlab.acme.dev", "token": "…", "group": "acme"}`.
    pub fn parse(setting: &Value) -> Result<Option<GitLab>, String> {
        let fields = match setting {
            Value::Null => return Ok(None),
            Value::Object(fields) => fields,
            _ => return Err("gitlab must be an object".into()),
        };
        only("gitlab", fields, &["url", "token", "group"])?;
        let text = |key: &str| setting[key].as_str().filter(|s| !s.is_empty());
        let need = |key: &str| text(key).ok_or(format!("gitlab needs {key}"));
        let url = text("url").unwrap_or("https://gitlab.com");
        let made = GitLab::new(url, None, need("token")?, need("group")?);
        made.map(Some).map_err(|e| format!("gitlab: {e}"))
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    async fn answer(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<reqwest::Response, String> {
        let what = format!("{method} {path}");
        let mut wait = true;
        loop {
            let url = format!("{}{path}", self.api);
            let mut request = self.http.request(method.clone(), url);
            request = request.header("PRIVATE-TOKEN", &self.token);
            if let Some(body) = body {
                request = request.json(body);
            }
            let answer = request.send().await.map_err(|e| format!("{what}: {e}"))?;
            let header = answer.headers().get(reqwest::header::RETRY_AFTER);
            let seconds = header.and_then(|v| v.to_str().ok()?.parse().ok());
            match seconds.filter(|s: &u64| *s <= 60 && answer.status() == 429 && wait) {
                Some(seconds) => tokio::time::sleep(Duration::from_secs(seconds)).await,
                None => return Ok(answer),
            }
            wait = false;
        }
    }

    /// Send a request. The error says what GitLab answered.
    async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, Refused> {
        let what = format!("{method} {path}");
        let writes = method != Method::GET;
        let failed = |status, message: String| Refused {
            status,
            message: match writes && unclear(status) {
                true => lost(&message),
                false => message,
            },
        };
        let answer = self.answer(method, path, body).await;
        let answer = answer.map_err(|e| failed(0, e))?;
        let status = answer.status();
        let bytes = answer.bytes().await;
        let bytes = bytes.map_err(|e| failed(0, format!("{what}: {e}")))?;
        let value: Value = serde_json::from_slice(&bytes).unwrap_or_default();
        if status.is_success() {
            return Ok(value);
        }
        // `message` is a text, or the problems of each field.
        let said = ["message", "error_description", "error"]
            .iter()
            .map(|key| &value[key])
            .find(|v| !v.is_null());
        let said = said.map_or_else(String::new, |v| {
            v.as_str().map_or_else(|| v.to_string(), str::to_owned)
        });
        let status = status.as_u16();
        Err(failed(status, format!("{what}: HTTP {status} {said}")))
    }

    async fn write(&self, method: Method, path: &str, body: &Value) -> Result<Value, String> {
        let sent = self.send(method, path, Some(body)).await;
        sent.map_err(|refused| refused.message)
    }

    /// What a path holds, or `None` when it is missing or the token cannot see it.
    async fn get(&self, path: &str) -> Result<Option<Value>, String> {
        match self.send(Method::GET, path, None).await {
            Ok(found) => Ok(Some(found)),
            Err(refused) if refused.status == 404 => Ok(None),
            Err(refused) => Err(refused.message),
        }
    }

    async fn project(&self, slug: &str) -> Result<Option<Value>, String> {
        self.get(&format!("/projects/{}", segment(slug))).await
    }

    /// The records of the projects that a template created: of these `ids`, or of the whole group.
    /// Returns their external ids.
    pub async fn emit_generated(
        &self,
        ids: Option<&[String]>,
        out: &mut Out,
    ) -> Result<Vec<String>, String> {
        let projects = match ids {
            None => self.projects().await?,
            Some(ids) => {
                let mut found = vec![];
                for id in ids
                    .iter()
                    .filter_map(|id| id.strip_prefix("gitlab:generated/"))
                {
                    found.extend(self.project(id).await?);
                }
                found
            }
        };
        let mut seen = vec![];
        for project in projects {
            let marker = format!(
                "/projects/{}/repository/files/{}?ref=HEAD",
                project["id"],
                segment(MARKER)
            );
            let file = match self.send(Method::GET, &marker, None).await {
                Ok(file) => file,
                // The project has no such file, or no repository that the token can read.
                Err(refused) if [403, 404].contains(&refused.status) => continue,
                Err(refused) => return Err(refused.message),
            };
            let text = BASE64.decode(file["content"].as_str().unwrap_or_default());
            let text = String::from_utf8(text.unwrap_or_default()).unwrap_or_default();
            let found = json!({
                "id": project["id"], "name": project["path"], "path": project["path_with_namespace"],
                "web_url": project["web_url"], "description": project["description"],
                "archived": project["archived"].as_bool().unwrap_or(false),
            });
            if let Some(data) = generated_record(found, &text) {
                let id = generated_id("gitlab", &project["id"]);
                out.record(GENERATED, &id, data);
                seen.push(id);
            }
        }
        Ok(seen)
    }

    /// Every project in the group and the groups below it.
    async fn projects(&self) -> Result<Vec<Value>, String> {
        let group = segment(&self.group);
        let path = format!(
            "/groups/{group}/projects?include_subgroups=true&with_shared=false&order_by=id&sort=asc&per_page=100"
        );
        let mut projects = vec![];
        for page in 1.. {
            let found = self.get(&format!("{path}&page={page}")).await?;
            let Some(Value::Array(found)) = found else {
                return Err(format!("there is no GitLab group {}", self.group));
            };
            let more = found.len() == 100;
            projects.extend(found);
            if !more {
                break;
            }
        }
        Ok(projects)
    }

    async fn files(&self, slug: &str, reference: &str) -> Result<Listing, Stop> {
        let tree = format!(
            "/projects/{}/repository/tree?recursive=true&per_page=100&ref={}",
            segment(slug),
            segment(reference)
        );
        let mut listing = Listing::new();
        for page in 1.. {
            let found = self.get(&format!("{tree}&page={page}")).await?;
            let found = found.unwrap_or_default();
            let found = found.as_array().map(Vec::as_slice).unwrap_or_default();
            for entry in found.iter().filter(|entry| entry["type"] == "blob") {
                let text = |key: &str| entry[key].as_str().unwrap_or_default().to_owned();
                let (id, mode) = (text("id"), text("mode"));
                let size = None;
                listing.insert(text("path"), Entry { id, mode, size });
            }
            if listing.len() > MAX_LISTED {
                return blocked(format!("{slug} holds too many files to read"));
            }
            if found.len() < 100 {
                break;
            }
        }
        Ok(listing)
    }
}

/// An answer that is not a success. The status is 0 when there was none.
struct Refused {
    status: u16,
    message: String,
}

impl Host for GitLab {
    fn kind(&self) -> &'static str {
        "gitlab"
    }

    fn web(&self) -> String {
        let address = self.url.split_once("://").map_or("", |(_, rest)| rest);
        address.split('/').next().unwrap_or_default().to_owned()
    }

    fn account(&self) -> &str {
        &self.group
    }

    fn names(&self, slug: &str) -> bool {
        slug.contains('/') && valid_group(slug)
    }

    fn address(&self, slug: &str, reference: &str, path: &str) -> String {
        format!("{}/{slug}/-/blob/{reference}/{path}", self.url)
    }

    fn commit<'a>(
        &'a self,
        slug: &'a str,
        reference: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        Box::pin(async move {
            let (slug, reference) = (segment(slug), segment(reference));
            let path = format!("/projects/{slug}/repository/commits/{reference}?stats=false");
            let found = self.get(&path).await?;
            Ok(found.and_then(|c| c["id"].as_str().map(str::to_owned)))
        })
    }

    fn listing<'a>(
        &'a self,
        slug: &'a str,
        commit: &'a str,
    ) -> BoxFuture<'a, Result<Listing, Stop>> {
        Box::pin(self.files(slug, commit))
    }

    fn blob<'a>(
        &'a self,
        slug: &'a str,
        entry: &'a Entry,
        limit: u64,
    ) -> BoxFuture<'a, Result<Vec<u8>, String>> {
        Box::pin(async move {
            let path = format!(
                "/projects/{}/repository/blobs/{}/raw",
                segment(slug),
                segment(&entry.id)
            );
            let failed = |e: String| format!("GET {path}: {e}");
            let mut answer = self.answer(Method::GET, &path, None).await?;
            if !answer.status().is_success() {
                return Err(failed(format!("HTTP {}", answer.status().as_u16())));
            }
            // GitLab's listing does not say how large a file is.
            let mut content = vec![];
            while let Some(part) = answer.chunk().await.map_err(|e| failed(e.to_string()))? {
                content.extend_from_slice(&part);
                if content.len() as u64 > limit {
                    return Err(failed(format!("the file is larger than {limit} bytes")));
                }
            }
            Ok(content)
        })
    }

    fn runs(&self, action: &str) -> bool {
        GITLAB.contains(&action)
    }

    fn fills(&self, action: &str) -> bool {
        action == "publish:gitlab"
    }

    fn operate<'a>(
        &'a self,
        context: &'a Context<'a>,
        operation: &'a Operation,
        made: &'a mut Made,
        out: Option<&'a mut Out>,
    ) -> BoxFuture<'a, Result<Outputs, Stop>> {
        Box::pin(self.step(context, operation, made, out))
    }

    fn stand_in<'a>(
        &'a self,
        context: &'a Context<'a>,
        operation: &'a Operation,
        started: &'a Stand,
        made: &'a mut Made,
        out: Option<&'a mut Out>,
    ) -> BoxFuture<'a, Result<Outputs, Stop>> {
        Box::pin(async move {
            let Stand::Pipeline { project, reference } = started else {
                return Ok(vec![]);
            };
            // The people who can see a project's pipelines can see their variables.
            let sent = context.template.without_secrets(&operation.input);
            let started = (project.as_str(), reference.as_str());
            self.start_pipeline(context, operation, started, sent, made, out)
                .await
        })
    }
}

/// An output of a step, for the lists that the steps build.
fn output(name: &str, value: impl Into<Value>) -> (String, Value) {
    (name.to_owned(), json!(value.into()))
}
