//! The web requests of a Backstage template: `http:backstage:request` and `catalog:fetch`.
//!
//! In Backstage these go to a plugin or the proxy of the Backstage backend, with its access. Here an
//! operator says where each path goes, under the template's `endpoints`, and nothing else is reachable:
//! `{"/api/proxy/billing": {"url": "https://billing.example/api", "headers": {"Authorization": "..."}}}`.

use crate::run::Stop;
use crate::step::{Context, Does, Made, effect_on};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::{Method, Url};
use seikika_connect::sdk::Out;
use seikika_scaffold::Operation;
use seikika_scaffold::run::Outputs;
use serde_json::{Map, Value, json};
use std::time::Duration;

/// The scaffolder action that asks the Backstage backend.
pub const REQUEST: &str = "http:backstage:request";
const CATALOG: &str = "/catalog";
const TIMEOUT: Duration = Duration::from_secs(30);
const MAX_ANSWER: usize = 1024 * 1024;

/// Headers whose values anyone may see.
const PLAIN: [&str; 4] = ["accept", "accept-language", "content-type", "user-agent"];
/// What a template may not set: they lead a request elsewhere, or change what it does or how it is
/// framed.
const RESERVED: [&str; 11] = [
    "host",
    "forwarded",
    "x-forwarded-host",
    "x-forwarded-for",
    "x-forwarded-proto",
    "content-length",
    "transfer-encoding",
    "connection",
    "x-http-method",
    "x-http-method-override",
    "x-method-override",
];

/// Where the paths under one prefix go, and what every request there carries.
#[derive(Debug, Clone, PartialEq)]
pub struct Endpoint {
    prefix: String,
    url: Url,
    headers: HeaderMap,
}

impl Endpoint {
    /// What an answer could repeat, and nobody should see.
    pub fn secrets(&self) -> impl Iterator<Item = &str> {
        let told = self
            .headers
            .iter()
            .filter(|(name, _)| !PLAIN.contains(&name.as_str()));
        let values = told.filter_map(|(_, v)| v.to_str().ok());
        // A version number or a flag is no secret, and hiding it would garble everything else.
        let values = values.filter(|v| v.len() >= 6);
        // `Bearer TOKEN`: the token alone is a secret too.
        values.flat_map(|v| [v, v.rsplit(' ').next().unwrap_or(v)])
    }
}

/// `/api/proxy/billing/`, `proxy/billing` and `/proxy/billing` are the same place in Backstage.
fn normal(path: &str) -> String {
    let path = path.trim_matches('/');
    let path = path.strip_prefix("api/").unwrap_or(path);
    format!("/{path}")
}

fn headers(at: &str, given: &Value) -> Result<HeaderMap, String> {
    let mut headers = HeaderMap::new();
    for (name, value) in given.as_object().into_iter().flatten() {
        let text = match value {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        let name = HeaderName::try_from(name.as_str());
        let mut text = HeaderValue::try_from(text)
            .map_err(|_| format!("{at} has a value that a request cannot carry"))?;
        text.set_sensitive(true);
        headers.insert(name.map_err(|_| format!("{at} has an invalid name"))?, text);
    }
    Ok(headers)
}

/// Read `endpoints` of a template: what serves each path of the Backstage backend.
pub fn endpoints(at: &str, given: &Map<String, Value>) -> Result<Vec<Endpoint>, String> {
    let mut found = vec![];
    for (path, entry) in given {
        let at = format!("{at}.{path}");
        let fields = entry.as_object().ok_or(format!("{at} must be an object"))?;
        crate::only(&at, fields, &["url", "headers"])?;
        let url = entry["url"].as_str().and_then(|u| Url::parse(u).ok());
        let url = url.filter(|u| {
            matches!(u.scheme(), "https" | "http") && u.query().is_none() && u.fragment().is_none()
        });
        found.push(Endpoint {
            prefix: normal(path),
            url: url.ok_or(format!(
                "{at}.url must be an http or https address without a query"
            ))?,
            headers: headers(&format!("{at}.headers"), &entry["headers"])?,
        });
    }
    // The longest prefix wins.
    found.sort_by_key(|e| std::cmp::Reverse(e.prefix.len()));
    Ok(found)
}

/// The endpoint that `path` belongs to, and the whole address.
fn place<'a>(endpoints: &'a [Endpoint], path: &str) -> Result<(&'a Endpoint, Url), String> {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let path = normal(path);
    let found = endpoints.iter().find_map(|e| {
        let rest = path.strip_prefix(&e.prefix)?;
        (rest.is_empty() || rest.starts_with('/')).then_some((e, rest))
    });
    let (endpoint, rest) = found.ok_or(format!(
        "it calls {path} of the Backstage backend: say where that is under the template's `endpoints`"
    ))?;
    let base = endpoint.url.path().trim_end_matches('/').to_owned();
    let mut url = endpoint.url.clone();
    url.set_path(&format!("{base}{rest}"));
    url.set_query((!query.is_empty()).then_some(query));
    // The parser resolves `..`, also when it is encoded.
    let inside = url.path().strip_prefix(&base);
    if !inside.is_some_and(|r| r.is_empty() || r.starts_with('/')) {
        return Err(format!("{path} leaves {}", endpoint.prefix));
    }
    Ok((endpoint, url))
}

/// Send a request and read its answer as Backstage's action does.
async fn send(request: reqwest::RequestBuilder) -> Result<(u16, Value, Value), String> {
    let failed = |e: reqwest::Error| e.without_url().to_string();
    let mut answer = request.send().await.map_err(failed)?;
    let code = answer.status().as_u16();
    let headers: Map<String, Value> = answer
        .headers()
        .iter()
        .map(|(name, value)| {
            let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
            (name.to_string(), json!(value))
        })
        .collect();
    let mut bytes = vec![];
    while let Some(chunk) = answer.chunk().await.map_err(failed)? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_ANSWER {
            return Err("the answer is larger than 1 MiB".into());
        }
    }
    let kind = headers.get("content-type").and_then(Value::as_str);
    let body = if kind.is_some_and(|k| k.contains("application/json")) && !bytes.is_empty() {
        serde_json::from_slice(&bytes).map_err(|e| format!("the answer is not JSON: {e}"))?
    } else {
        json!({"message": String::from_utf8_lossy(&bytes)})
    };
    Ok((code, json!(headers), body))
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        // A redirect could lead anywhere, with the headers.
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| e.to_string())
}

/// `http:backstage:request`. A read is sent in a preview too, because later steps use its answer.
/// Anything else is an effect, and a preview answers for it.
pub async fn request(
    context: &Context<'_>,
    operation: &Operation,
    made: &mut Made,
    out: Option<&mut Out>,
) -> Result<Outputs, Stop> {
    let input = &operation.input;
    let blocked =
        |why: String| Stop::Blocked(vec![format!("step {} ({REQUEST}): {why}", operation.step)]);
    let path = input["path"]
        .as_str()
        .ok_or_else(|| blocked("it has no path".into()))?;
    let (endpoint, mut url) = place(&context.template.endpoints, path).map_err(blocked)?;
    for (name, value) in input["params"].as_object().into_iter().flatten() {
        let value = value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned);
        url.query_pairs_mut().append_pair(name, &value);
    }
    let method = input["method"].as_str().unwrap_or("GET").to_uppercase();
    let reads = matches!(method.as_str(), "GET" | "HEAD" | "OPTIONS");
    let headers = carried(operation, endpoint, made).map_err(blocked)?;
    if !reads {
        let effect = change(operation, &method, &url);
        let Some(out) = out else {
            made.effects.push(effect);
            made.asked.insert(operation.step.clone());
            return Ok(outputs((200, json!({}), json!({}))));
        };
        context.confirm(&effect, None, made)?;
        // It counts as made from here on: a failed answer does not say that nothing happened.
        made.record(effect, out);
    }
    let method = Method::from_bytes(method.as_bytes())
        .map_err(|_| blocked("its method is not valid".into()))?;
    let mut request = client()?.request(method, url).headers(headers);
    if !reads && !input["body"].is_null() {
        let body = input["body"].as_str().map(str::to_owned);
        request = request.body(body.unwrap_or_else(|| input["body"].to_string()));
    }
    let answer = send(request)
        .await
        .map_err(|e| blocked(format!("{path}: {e}")))?;
    if answer.0 >= 400 && input["continueOnBadResponse"] != true {
        return Err(blocked(format!("{path} answered HTTP {}", answer.0)));
    }
    Ok(outputs(answer))
}

/// What the step gives to later ones, from the status, headers and body of an answer.
fn outputs((code, headers, body): (u16, Value, Value)) -> Outputs {
    vec![
        ("code".into(), json!(code)),
        ("headers".into(), headers),
        ("body".into(), body),
    ]
}

/// The headers of a request: the template's, without those it may not set, and the operator's.
fn carried(
    operation: &Operation,
    endpoint: &Endpoint,
    made: &mut Made,
) -> Result<HeaderMap, String> {
    let mut carried = headers("headers", &operation.input["headers"])?;
    for name in RESERVED {
        if carried.remove(name).is_some() {
            made.warnings.push(format!(
                "step {}: its header {name} is ignored",
                operation.step
            ));
        }
    }
    if operation.input["body"].is_object() && !carried.contains_key("content-type") {
        carried.insert("content-type", HeaderValue::from_static("application/json"));
    }
    // What the operator set wins over the template, and a person's token stays out.
    carried.extend(endpoint.headers.clone());
    Ok(carried)
}

/// A request that may change something, as its requester confirms it.
fn change(operation: &Operation, method: &str, url: &Url) -> Value {
    let does = match method {
        "DELETE" => Does::Delete,
        _ => Does::Update,
    };
    let mut shown = url.clone();
    shown.set_query(None);
    let mut after = json!({"method": method, "body": operation.input["body"]});
    if let Some(query) = url.query() {
        after["query"] = json!(query);
    }
    let detail = format!("Send {method} {shown}");
    effect_on(
        format!("http:{shown}#{}", operation.step),
        does,
        after,
        detail,
    )
}

/// `catalog:fetch`, from the Backstage-compatible catalog that `/api/catalog` leads to: null for an
/// entity that it does not have.
pub async fn entities(endpoints: &[Endpoint], references: &[String]) -> Result<Vec<Value>, Stop> {
    let (endpoint, url) = place(endpoints, &format!("{CATALOG}/entities/by-refs"))
        .map_err(|_| {
            Stop::Blocked(vec![format!(
                "the template reads {} from the catalog: name a Backstage-compatible catalog as /api/catalog under its `endpoints`",
                references.join(", ")
            )])
        })?;
    let request = client()?
        .post(url)
        .headers(endpoint.headers.clone())
        .json(&json!({"entityRefs": references}));
    let failed = |e: String| Stop::Failed(format!("the catalog: {e}"));
    let (code, _, mut body) = send(request).await.map_err(failed)?;
    if code != 200 {
        return Err(failed(format!("HTTP {code}")));
    }
    match body["items"].take() {
        Value::Array(items) if items.len() == references.len() => Ok(items),
        _ => Err(failed("it did not answer for every entity".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Vec<Endpoint> {
        let given = json!({
            "/api/proxy/billing": {"url": "https://billing.example/v1/"},
            "proxy/billing/admin": {"url": "http://admin.example"},
        });
        endpoints("endpoints", given.as_object().unwrap()).unwrap()
    }

    #[test]
    fn a_path_goes_where_the_operator_said() {
        let table = table();
        for (path, url) in [
            (
                "/proxy/billing/plans?x=1",
                "https://billing.example/v1/plans?x=1",
            ),
            ("api/proxy/billing", "https://billing.example/v1"),
            ("/api/proxy/billing/admin/keys", "http://admin.example/keys"),
        ] {
            assert_eq!(place(&table, path).unwrap().1.as_str(), url, "{path}");
        }
    }

    #[test]
    fn no_other_place_is_reachable() {
        let table = table();
        for path in [
            "/proxy/billings",
            "/proxy/other",
            "https://evil.example/",
            "/proxy/billing/../../secret",
            "/proxy/billing/%2e%2e/%2e%2e/secret",
            "",
        ] {
            assert!(place(&table, path).is_err(), "{path}");
        }
        let escaped = place(&table, "/proxy/billing//evil.example/x").unwrap().1;
        assert_eq!(escaped.host_str(), Some("billing.example"));
    }

    #[test]
    fn an_endpoint_needs_a_plain_address() {
        for url in ["file:///etc", "https://a.example/?q=1", "billing", ""] {
            let given = json!({"/x": {"url": url}});
            assert!(
                endpoints("endpoints", given.as_object().unwrap()).is_err(),
                "{url}"
            );
        }
    }

    fn one(given: Value) -> Endpoint {
        endpoints("endpoints", given.as_object().unwrap())
            .unwrap()
            .pop()
            .unwrap()
    }

    #[test]
    fn the_operators_header_wins_and_a_reserved_one_is_dropped() {
        // The operator points the path at a backend and attaches its own credential.
        let endpoint = one(json!({
            "/api/proxy/billing": {
                "url": "https://billing.example/v1/",
                "headers": {"authorization": "Bearer operator-secret"},
            }
        }));
        // A hostile template tries to replace the credential and to steer the request elsewhere.
        let operation = Operation {
            step: "call".into(),
            action: REQUEST.into(),
            input: json!({
                "headers": {
                    "authorization": "Bearer template-forged",
                    "host": "evil.example",
                    "x-forwarded-for": "10.0.0.1",
                    "accept": "application/json",
                },
                "body": {"amount": 1},
            }),
            files: None,
        };
        let mut made = Made::default();
        let carried = carried(&operation, &endpoint, &mut made).unwrap();

        // The operator's credential is the only authorization that leaves, not the template's forgery.
        let authorization: Vec<_> = carried
            .get_all("authorization")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .collect();
        assert_eq!(authorization, vec!["Bearer operator-secret"]);
        // The reserved headers that steer a request are dropped, each with a warning.
        assert!(!carried.contains_key("host"));
        assert!(!carried.contains_key("x-forwarded-for"));
        assert_eq!(made.warnings.len(), 2, "{:?}", made.warnings);
        assert!(made.warnings.iter().any(|w| w.contains("host")));
        // A plain template header is still carried.
        assert_eq!(carried.get("accept").unwrap(), "application/json");
        // An object body without a declared type is sent as JSON.
        assert_eq!(carried.get("content-type").unwrap(), "application/json");
    }

    #[test]
    fn a_secret_header_value_is_named_for_redaction_but_a_short_flag_is_not() {
        let endpoint = one(json!({
            "/x": {
                "url": "https://x.example",
                "headers": {
                    "authorization": "Bearer supersecrettoken",
                    "x-flag": "on",
                    "accept": "application/json",
                },
            }
        }));
        let secrets: Vec<&str> = endpoint.secrets().collect();
        // The whole credential and the bare token after "Bearer " are both redacted.
        assert!(secrets.contains(&"Bearer supersecrettoken"));
        assert!(secrets.contains(&"supersecrettoken"));
        // A known plain header is never treated as a secret, even with a long value.
        assert!(!secrets.contains(&"application/json"));
        // A short value is left visible so a version or flag is not garbled out of logs.
        assert!(!secrets.contains(&"on"));
    }
}
