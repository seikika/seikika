//! What a caller can rely on in `/v1` and in the MCP tools (docs/design/api-contract.md).
//!
//! `api/openapi.json` is the one source: the server takes each route's audience from it,
//! serves it, and in a debug build checks its own answers against it. [`breaking`] compares two
//! versions of it, so a release can't take back what the one before it promised.

use crate::schema::{API_DOCUMENT, ENTITY_VIEW_SCHEMA};
use jsonschema::Validator;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, OnceLock};

const SCHEMAS: &str = "#/components/schemas/";
const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

/// The contract as the server sends it, with the entity view's schema in place.
pub fn document() -> &'static Value {
    static DOCUMENT: OnceLock<Value> = OnceLock::new();
    DOCUMENT.get_or_init(|| {
        let mut doc: Value =
            serde_json::from_str(API_DOCUMENT).expect("the embedded API document is valid JSON");
        let mut view: Value =
            serde_json::from_str(ENTITY_VIEW_SCHEMA).expect("the embedded schema is JSON");
        point_to_components(&mut view);
        let view = view.as_object_mut().expect("a schema is an object");
        view.remove("$schema");
        view.remove("$id");
        let parts = view.remove("$defs").unwrap_or_default();
        let schemas = &mut doc["components"]["schemas"];
        for (name, part) in parts.as_object().into_iter().flatten() {
            schemas[format!("EntityView_{name}")] = part.clone();
        }
        schemas["EntityView"] = json!(view);
        doc
    })
}

/// The entity view's own definitions become components of the document.
fn point_to_components(schema: &mut Value) {
    match schema {
        Value::Array(items) => items.iter_mut().for_each(point_to_components),
        Value::Object(members) => {
            for (key, value) in members {
                let part = value.as_str().and_then(|r| r.strip_prefix("#/$defs/"));
                match part.filter(|_| key == "$ref") {
                    Some(part) => *value = json!(format!("{SCHEMAS}EntityView_{part}")),
                    None => point_to_components(value),
                }
            }
        }
        _ => {}
    }
}

/// A route as the document writes it: axum's `{*path}` is `{path}` there.
fn documented(route: &str) -> String {
    route.replace("{*", "{")
}

fn operation(method: &str, route: &str) -> Option<&'static Value> {
    let method = match method {
        "HEAD" => "get".to_owned(),
        other => other.to_ascii_lowercase(),
    };
    document()["paths"].get(documented(route))?.get(method)
}

/// Whom an answer is for: `public`, `preview`, `portal`, `connector` or `federation`. None for a
/// route that the contract doesn't name.
pub fn audience(method: &str, route: &str) -> Option<&'static str> {
    operation(method, route)
        .and_then(|o| o["x-seikika-audience"].as_str())
        .or_else(|| {
            let others = &document()["x-seikika-other-routes"];
            others.get(documented(route))?["audience"].as_str()
        })
}

/// Every route that the document names, with the method in capitals, or `*` for one that
/// isn't for callers in general.
pub fn routes() -> BTreeSet<(String, String)> {
    let mut found = BTreeSet::new();
    for (path, item) in document()["paths"].as_object().into_iter().flatten() {
        for method in METHODS.iter().filter(|m| item.get(**m).is_some()) {
            found.insert((method.to_ascii_uppercase(), path.clone()));
        }
    }
    let others = document()["x-seikika-other-routes"].as_object();
    found.extend(
        others
            .into_iter()
            .flat_map(Map::keys)
            .map(|p| ("*".to_owned(), p.clone())),
    );
    found
}

/// Close every object that lists its members, so that an undocumented one is an error.
fn close(schema: &mut Value) {
    match schema {
        Value::Array(items) => items.iter_mut().for_each(close),
        Value::Object(members) => {
            let lists = members.get("properties").is_some_and(Value::is_object);
            if lists && !members.contains_key("additionalProperties") {
                members.insert("additionalProperties".into(), json!(false));
            }
            members.values_mut().for_each(close);
        }
        _ => {}
    }
}

/// What is wrong with `answer` as one of the named schemas, undocumented members included.
fn mismatch(names: &[&str], answer: &Value) -> Option<String> {
    static COMPILED: OnceLock<Mutex<BTreeMap<String, &'static Validator>>> = OnceLock::new();
    let mut said = Vec::new();
    for name in names {
        let mut compiled = COMPILED
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let validator = *compiled.entry((*name).to_owned()).or_insert_with(|| {
            let mut schemas = document()["components"]["schemas"].clone();
            close(&mut schemas);
            let whole =
                json!({"$ref": format!("{SCHEMAS}{name}"), "components": {"schemas": schemas}});
            Box::leak(Box::new(
                jsonschema::options()
                    .with_draft(jsonschema::Draft::Draft202012)
                    .should_validate_formats(true)
                    .build(&whole)
                    .expect("the API document's schemas compile"),
            ))
        });
        drop(compiled);
        let errors: Vec<String> = validator
            .iter_errors(answer)
            .take(3)
            .map(|e| {
                let why: String = e.to_string().chars().take(300).collect();
                format!("{name}{}: {why}", e.instance_path())
            })
            .collect();
        if errors.is_empty() {
            return None;
        }
        said.extend(errors);
    }
    Some(said.join("; "))
}

/// The schema names that a list of references gives.
fn names(references: &Value) -> Vec<&str> {
    let list = references.as_array().map_or(&[][..], Vec::as_slice);
    list.iter()
        .filter_map(|r| r.as_str()?.strip_prefix(SCHEMAS))
        .collect()
}

/// What an answer has that the contract doesn't say, or lacks. None when they agree, and for a
/// route without a documented answer.
pub fn disagreement(method: &str, route: &str, status: u16, answer: &Value) -> Option<String> {
    let operation = operation(method, route)?;
    if status >= 400 {
        return mismatch(&["Problem"], answer).or_else(|| undocumented_code(status, answer));
    }
    let Some(success) = operation["responses"].get(status.to_string()) else {
        return Some(format!("status {status} is not documented"));
    };
    let schema = success["content"]["application/json"]["schema"]["$ref"].as_str()?;
    mismatch(&[schema.strip_prefix(SCHEMAS)?], answer)
}

fn undocumented_code(status: u16, answer: &Value) -> Option<String> {
    let code = answer["code"].as_str().unwrap_or_default();
    let statuses = document()["x-seikika-problem-codes"][code].as_array();
    let mut statuses = statuses.into_iter().flatten();
    let known = statuses.any(|s| s.as_u64() == Some(u64::from(status)));
    (!known).then(|| format!("problem code {code:?} is not documented with status {status}"))
}

/// The same for the structured result of an MCP tool that succeeded.
pub fn tool_disagreement(tool: &str, answer: &Value) -> Option<String> {
    let answers = &document()["x-seikika-mcp-tools"][tool];
    if answers.is_null() {
        return Some(format!("the tool {tool:?} is not documented"));
    }
    mismatch(&names(answers), answer)
}

/// Which side of an exchange a schema describes. A caller reads an answer, so an answer may gain
/// members and lose none. A caller writes a request, so a request may accept more and never less.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Answer,
    Request,
}

struct Comparison<'a> {
    old: &'a Value,
    new: &'a Value,
    /// The pairs being compared already, for schemas that refer to themselves.
    open: Vec<(String, String)>,
    found: Vec<String>,
}

/// What a caller of `old` could trip over in `new`. Both hold `api`, the contract, and `tools`,
/// the MCP tools' definitions. Only what `old` promised counts.
pub fn breaking(old: &Value, new: &Value) -> Vec<String> {
    let mut c = Comparison {
        old: &old["api"],
        new: &new["api"],
        open: Vec::new(),
        found: Vec::new(),
    };
    c.operations();
    c.codes();
    c.tools(&old["tools"], &new["tools"]);
    c.found
}

impl<'a> Comparison<'a> {
    fn say(&mut self, at: &str, what: &str) {
        self.found.push(format!("{at}: {what}"));
    }

    fn operations(&mut self) {
        for (path, item) in self.old["paths"].as_object().into_iter().flatten() {
            for method in METHODS {
                let Some(old) = item.get(method) else {
                    continue;
                };
                if old["x-seikika-audience"] != "public" {
                    continue;
                }
                let at = format!("{} {path}", method.to_ascii_uppercase());
                match self.new["paths"].get(path).and_then(|i| i.get(method)) {
                    None => self.say(&at, "removed"),
                    Some(new) if new["x-seikika-audience"] != "public" => {
                        self.say(&at, "no longer public");
                    }
                    Some(new) => self.operation(&at, old, new),
                }
            }
        }
    }

    fn operation(&mut self, at: &str, old: &'a Value, new: &'a Value) {
        let parameters = |o: &'a Value| {
            let list = o["parameters"].as_array().map_or(&[][..], Vec::as_slice);
            list.iter()
                .map(|p| ((p["in"].to_string(), p["name"].to_string()), p))
                .collect::<BTreeMap<_, _>>()
        };
        let (before, after) = (parameters(old), parameters(new));
        for (key, p) in &before {
            let at = format!("{at} ?{}", p["name"].as_str().unwrap_or_default());
            match after.get(key) {
                None => self.say(&at, "removed"),
                Some(now) => {
                    if now["required"] == true && p["required"] != true {
                        self.say(&at, "now required");
                    }
                    self.schema(&at, &p["schema"], &now["schema"], Side::Request);
                }
            }
        }
        for (key, p) in &after {
            if p["required"] == true && !before.contains_key(key) {
                self.say(at, &format!("now requires {}", key.1));
            }
        }
        let body = |o: &'a Value| &o["requestBody"]["content"]["application/json"]["schema"];
        match (body(old).is_null(), body(new).is_null()) {
            (false, false) => {
                self.schema(&format!("{at} body"), body(old), body(new), Side::Request);
            }
            (true, false) if new["requestBody"]["required"] == true => {
                self.say(at, "now requires a body");
            }
            _ => {}
        }
        for (status, was) in old["responses"].as_object().into_iter().flatten() {
            if status == "default" {
                continue;
            }
            let Some(now) = new["responses"].get(status) else {
                self.say(at, &format!("no longer answers {status}"));
                continue;
            };
            let answer = |r: &'a Value| &r["content"]["application/json"]["schema"];
            if !answer(was).is_null() {
                self.schema(at, answer(was), answer(now), Side::Answer);
            }
        }
    }

    fn codes(&mut self) {
        let old = self.old["x-seikika-problem-codes"].as_object();
        for (code, statuses) in old.into_iter().flatten() {
            let now = &self.new["x-seikika-problem-codes"][code];
            let kept = |s: &Value| now.as_array().is_some_and(|all| all.contains(s));
            if !statuses.as_array().is_some_and(|all| all.iter().all(kept)) {
                self.say(
                    &format!("problem code {code}"),
                    "removed, or has another status",
                );
            }
        }
    }

    fn tools(&mut self, old: &'a Value, new: &'a Value) {
        for was in old.as_array().into_iter().flatten() {
            let name = was["name"].as_str().unwrap_or_default();
            let at = format!("tool {name}");
            let mut all = new.as_array().into_iter().flatten();
            let Some(now) = all.find(|t| t["name"] == was["name"]) else {
                self.say(&at, "removed");
                continue;
            };
            self.schema(&at, &was["inputSchema"], &now["inputSchema"], Side::Request);
            let answers = |d: &'a Value| names(&d["x-seikika-mcp-tools"][name]);
            let kept = answers(self.new);
            for answer in answers(self.old) {
                if !kept.contains(&answer) {
                    self.say(&at, &format!("no longer answers {answer}"));
                    continue;
                }
                let schema = |d: &'a Value| &d["components"]["schemas"][answer];
                self.schema(
                    &format!("{at} {answer}"),
                    schema(self.old),
                    schema(self.new),
                    Side::Answer,
                );
            }
        }
    }

    /// The schema that a reference leads to.
    fn resolved(document: &'a Value, schema: &'a Value) -> &'a Value {
        let name = schema["$ref"]
            .as_str()
            .and_then(|r| r.strip_prefix(SCHEMAS));
        name.map_or(schema, |n| &document["components"]["schemas"][n])
    }

    fn schema(&mut self, at: &str, old: &'a Value, new: &'a Value, side: Side) {
        if old["x-seikika-promise"] == "none" {
            return;
        }
        let pair = (old["$ref"].to_string(), new["$ref"].to_string());
        if old["$ref"].is_string() {
            if self.open.contains(&pair) {
                return;
            }
            self.open.push(pair);
            let (from, to) = (Self::resolved(self.old, old), Self::resolved(self.new, new));
            self.schema(at, from, to, side);
            self.open.pop();
            return;
        }
        let new = Self::resolved(self.new, new);
        if new["x-seikika-promise"] == "none" {
            return self.say(at, "no longer promised");
        }
        self.alternatives(at, old, new, side);
        self.values(at, old, new, side);
        self.members(at, old, new, side);
        for (inner, mark) in [("items", "[]"), ("additionalProperties", ".*")] {
            if old[inner].is_object() && new[inner].is_object() {
                self.schema(&format!("{at}{mark}"), &old[inner], &new[inner], side);
            }
        }
    }

    /// Each way that an answer can look now must be one that a caller knew. Each way that a
    /// request could look must still be accepted.
    fn alternatives(&mut self, at: &str, old: &'a Value, new: &'a Value, side: Side) {
        let ways = |s: &'a Value| match s["anyOf"].as_array() {
            Some(all) => all.iter().collect(),
            None => vec![s],
        };
        if old["anyOf"].is_null() && new["anyOf"].is_null() {
            return;
        }
        let (was, now) = (ways(old), ways(new));
        let (must, among) = match side {
            Side::Answer => (&now, &was),
            Side::Request => (&was, &now),
        };
        for way in must {
            let fits = among.iter().any(|other| {
                let (from, to) = match side {
                    Side::Answer => (*other, *way),
                    Side::Request => (*way, *other),
                };
                let mut trial = Comparison {
                    old: self.old,
                    new: self.new,
                    open: self.open.clone(),
                    found: Vec::new(),
                };
                trial.schema(at, from, to, side);
                trial.found.is_empty()
            });
            if !fits {
                let what = match side {
                    Side::Answer => "can now look in a way that a caller doesn't know",
                    Side::Request => "no longer accepts one of its forms",
                };
                self.say(at, what);
            }
        }
    }

    /// Types, listed values, bounds and defaults.
    fn values(&mut self, at: &str, old: &'a Value, new: &'a Value, side: Side) {
        if old["anyOf"].is_array() || new["anyOf"].is_array() {
            return;
        }
        for key in ["type", "enum", "const"] {
            // None allows everything.
            let (was, now) = (allowed(old, key), allowed(new, key));
            let (narrow, wide) = match side {
                Side::Answer => (now, was),
                Side::Request => (was, now),
            };
            if !within(narrow, wide) {
                self.say(at, &format!("{key} was {}, now {}", old[key], new[key]));
            }
        }
        match side {
            Side::Request => self.request_values(at, old, new),
            Side::Answer => {
                if old.get("format").is_some() && old.get("format") != new.get("format") {
                    self.say(at, "has another format");
                }
            }
        }
    }

    fn request_values(&mut self, at: &str, old: &Value, new: &Value) {
        let tighter = |key: &str, less: fn(f64, f64) -> bool| match new[key].as_f64() {
            None => false,
            Some(now) => old[key].as_f64().is_none_or(|was| less(now, was)),
        };
        if tighter("maximum", |now, was| now < was) || tighter("minimum", |now, was| now > was) {
            self.say(at, "accepts a smaller range");
        }
        if old.get("default").is_some() && old.get("default") != new.get("default") {
            self.say(at, "has another default");
        }
        if new.get("format").is_some() && old.get("format") != new.get("format") {
            self.say(at, "now asks for a format");
        }
    }

    fn members(&mut self, at: &str, old: &'a Value, new: &'a Value, side: Side) {
        let required = |s: &'a Value, name: &str| {
            let list = s["required"].as_array();
            list.is_some_and(|all| all.iter().any(|r| r == name))
        };
        for (name, was) in old["properties"].as_object().into_iter().flatten() {
            if was["x-seikika-promise"] == "none" {
                continue;
            }
            let at = format!("{at}.{name}");
            let Some(now) = new["properties"].get(name) else {
                self.say(&at, "removed");
                continue;
            };
            if side == Side::Answer && required(old, name) && !required(new, name) {
                self.say(&at, "is no longer always there");
            }
            self.schema(&at, was, now, side);
        }
        if side == Side::Request {
            for name in new["required"].as_array().into_iter().flatten() {
                let name = name.as_str().unwrap_or_default();
                if !required(old, name) {
                    self.say(&format!("{at}.{name}"), "now required");
                }
            }
        }
    }
}

/// The values that a keyword lists, or None when it is absent and allows every one.
fn allowed<'a>(schema: &'a Value, key: &str) -> Option<Vec<&'a Value>> {
    match &schema[key] {
        Value::Null => None,
        Value::Array(all) => Some(all.iter().collect()),
        one => Some(vec![one]),
    }
}

fn within(narrow: Option<Vec<&Value>>, wide: Option<Vec<&Value>>) -> bool {
    match (narrow, wide) {
        (_, None) => true,
        (None, Some(_)) => false,
        (Some(narrow), Some(wide)) => narrow.iter().all(|v| wide.contains(v)),
    }
}

/// A copy without the words for people, which can change in any release.
pub fn without_prose(value: &Value) -> Value {
    match value {
        Value::Array(items) => items.iter().map(without_prose).collect(),
        Value::Object(members) => {
            let kept = members.iter().filter(|(key, v)| {
                let words = ["description", "summary", "title", "why"].contains(&key.as_str());
                !(words && v.is_string())
            });
            kept.map(|(k, v)| (k.clone(), without_prose(v))).collect()
        }
        other => other.clone(),
    }
}
