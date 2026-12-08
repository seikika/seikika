//! Source records, pagination and stable identities for a Port installation.

use crate::client::{Failure, PortApi};
use reqwest::Method;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const ENTITY: &str = "port-entity";
pub const BLUEPRINT: &str = "port-blueprint";
pub const ACTION: &str = "port-action";
pub const SCORECARD: &str = "port-scorecard";
pub const RUN: &str = "port-run";
pub const CATALOG: &[&str] = &[BLUEPRINT, ENTITY, ACTION, SCORECARD];

pub fn segment(value: &str) -> bool {
    !matches!(value, "" | "." | "..")
        && value.len() <= 4_000
        && !value.chars().any(char::is_control)
}

pub fn identifier(record: &Value) -> Result<&str, Failure> {
    record["identifier"]
        .as_str()
        .filter(|s| segment(s))
        .ok_or("Port record has no valid string identifier".into())
}

// Encode every byte outside a readable, case-sensitive ID alphabet. Escape the escape
// character too. This keeps '/', ':' and Unicode from changing the identity's scope.
pub fn key(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.') {
            encoded.push(char::from(byte));
        } else {
            use std::fmt::Write;
            write!(encoded, "~{byte:02X}").expect("write to string");
        }
    }
    encoded
}

pub fn unkey(encoded: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < encoded.len() {
        let byte = encoded.as_bytes()[i];
        if byte == b'~' {
            out.push(u8::from_str_radix(encoded.get(i + 1..i + 3)?, 16).ok()?);
            i += 3;
        } else {
            out.push(byte);
            i += 1;
        }
    }
    let decoded = String::from_utf8(out).ok()?;
    (segment(&decoded) && key(&decoded) == encoded).then_some(decoded)
}

pub fn record(
    installation: &str,
    scope: Option<&str>,
    item: Value,
) -> Result<(String, Value), Failure> {
    let identifier = identifier(&item)?;
    let local = match scope {
        Some(scope) => format!("{}/{}", key(scope), key(identifier)),
        None => key(identifier),
    };
    let slug = format!("{installation}/{local}");
    Ok((
        format!("port:{slug}"),
        json!({"installation": installation, "slug": slug, "subject": scope, "item": item}),
    ))
}

fn list(body: Value, field: &str) -> Result<Vec<Value>, Failure> {
    match body.get(field) {
        Some(Value::Array(items)) => Ok(items.clone()),
        _ => Err("Port response did not contain the requested array".into()),
    }
}

pub async fn blueprints(
    api: &mut PortApi,
    selected: &BTreeSet<String>,
) -> Result<BTreeMap<String, Value>, Failure> {
    let body = api
        .request(
            Method::GET,
            &["blueprints"],
            &[],
            None,
            "list blueprints",
            true,
        )
        .await?;
    let mut result = BTreeMap::new();
    for blueprint in list(body, "blueprints")? {
        let id = identifier(&blueprint)?.to_owned();
        if (selected.is_empty() || selected.contains(&id)) && result.insert(id, blueprint).is_some()
        {
            return Err("Port returned duplicate blueprints".into());
        }
    }
    if !selected.iter().all(|id| result.contains_key(id)) {
        return Err("a configured Port blueprint is missing or inaccessible".into());
    }
    Ok(result)
}

pub async fn entities(api: &mut PortApi, blueprint: &str) -> Result<Vec<Value>, Failure> {
    let mut cursor = None;
    let mut seen = BTreeSet::new();
    let mut by_id = BTreeMap::new();
    for _ in 0..10_000 {
        let mut query = json!({"limit": 200});
        if let Some(from) = &cursor {
            query["from"] = json!(from);
        }
        let body = api
            .request(
                Method::POST,
                &["blueprints", blueprint, "entities", "search"],
                &[],
                Some(&query),
                "page entities",
                true,
            )
            .await?;
        let next = match body.get("next") {
            None | Some(Value::Null) => None,
            Some(Value::String(next)) if !next.is_empty() => Some(next.clone()),
            _ => return Err("Port returned an invalid pagination cursor".into()),
        };
        let items = list(body, "entities")?;
        if items.is_empty() && next.is_some() {
            return Err("Port returned an empty page with a continuation".into());
        }
        for item in items {
            let item = scoped_entity(item, blueprint)?;
            let id = identifier(&item)?.to_owned();
            if by_id.insert(id, item).is_some() {
                return Err("Port returned an unexpected blueprint or duplicate entity".into());
            }
        }
        match next {
            Some(next) if seen.insert(next.clone()) => cursor = Some(next),
            Some(_) => return Err("Port pagination repeated a cursor".into()),
            None => return Ok(by_id.into_values().collect()),
        }
    }
    Err("Port entity pagination exceeded 10000 pages".into())
}

pub async fn entity(api: &mut PortApi, blueprint: &str, id: &str) -> Result<Value, Failure> {
    let body = api
        .request(
            Method::GET,
            &["blueprints", blueprint, "entities", id],
            &[],
            None,
            "get entity",
            true,
        )
        .await?;
    let item = scoped_entity(body["entity"].clone(), blueprint)?;
    if identifier(&item)? != id {
        return Err("Port returned a different entity".into());
    }
    Ok(item)
}

pub async fn blueprint(api: &mut PortApi, id: &str) -> Result<Value, Failure> {
    let result = api
        .request(
            Method::GET,
            &["blueprints", id],
            &[],
            None,
            "get blueprint",
            true,
        )
        .await?;
    let blueprint = result["blueprint"].clone();
    if identifier(&blueprint)? != id {
        return Err("Port returned a different blueprint".into());
    }
    Ok(blueprint)
}

pub fn links(installation: &str, blueprint: &Value, entity: &Value) -> BTreeSet<String> {
    let mut links = BTreeSet::new();
    for (relation, value) in entity["relations"].as_object().into_iter().flatten() {
        let Some(target) = blueprint["relations"][relation]["target"]
            .as_str()
            .filter(|s| segment(s))
        else {
            continue;
        };
        for id in value.as_str().into_iter().chain(
            value
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        ) {
            if segment(id) {
                links.insert(format!(
                    "portentity:{installation}/{}/{}",
                    key(target),
                    key(id)
                ));
            }
        }
    }
    links
}

pub async fn scorecards(api: &mut PortApi, blueprint: &str) -> Result<Vec<Value>, Failure> {
    let body = api
        .request(
            Method::GET,
            &["blueprints", blueprint, "scorecards"],
            &[],
            None,
            "list scorecards",
            true,
        )
        .await?;
    list(body, "scorecards")
}

pub async fn actions(api: &mut PortApi) -> Result<Vec<Value>, Failure> {
    let body = api
        .request(
            Method::GET,
            &["actions"],
            &[("version", "v2"), ("trigger_type", "self-service")],
            None,
            "list actions",
            true,
        )
        .await?;
    list(body, "actions")?
        .into_iter()
        .map(action_summary)
        .collect()
}

pub fn action_summary(item: Value) -> Result<Value, Failure> {
    identifier(&item)?;
    // Invocation settings, input defaults and run payloads can contain credentials.
    let trigger = &item["trigger"];
    let inputs = trigger["userInputs"]["properties"].as_object();
    Ok(json!({
        "identifier": item["identifier"], "title": item["title"], "description": item["description"],
        "triggerType": trigger["type"], "operation": trigger["operation"],
        "blueprint": trigger["blueprintIdentifier"], "backendType": item["invocationMethod"]["type"],
        "inputNames": inputs.into_iter().flatten().map(|(k, _)| k).collect::<Vec<_>>()
    }))
}

// Blueprint-scoped search and lookup schemas permit response projections without this field.
fn scoped_entity(mut item: Value, blueprint: &str) -> Result<Value, Failure> {
    identifier(&item)?;
    match item.get("blueprint") {
        None => item["blueprint"] = json!(blueprint),
        Some(value) if value == blueprint => {}
        Some(_) => return Err("Port returned an entity from a different blueprint".into()),
    }
    Ok(item)
}

pub async fn workflows(api: &mut PortApi) -> Result<Vec<Value>, Failure> {
    let body = api
        .request(
            Method::GET,
            &["workflows"],
            &[("isDeleted", "false")],
            None,
            "list workflows",
            true,
        )
        .await?;
    list(body, "workflows")?.into_iter().map(|item| {
        identifier(&item)?;
        Ok(json!({
            "identifier": item["identifier"], "title": item["title"], "description": item["description"],
            "version": item["workflowVersionIdentifier"], "backendType": "WORKFLOW"
        }))
    }).collect()
}
