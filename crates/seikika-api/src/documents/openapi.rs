//! OpenAPI 3.x and Swagger 2.0 definitions as an API reference: an overview that lists the
//! operations, and one operation at a time with its schemas resolved. References inside the
//! document are followed; one to another file or host is named and never fetched.

use super::markdown;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

const METHODS: [&str; 8] = [
    "get", "put", "post", "delete", "options", "head", "patch", "trace",
];
/// How deep a schema is shown, and how many schema nodes one operation may expand to.
const MAX_SCHEMA_DEPTH: usize = 8;
const MAX_SCHEMA_NODES: usize = 1500;
/// How much JSON references may add to one answer, in bytes. A file is bounded when it is read,
/// but a long text in it can be referred to thousands of times.
const MAX_REFERENCED: usize = 8 << 20;
/// Media types shown for one Swagger 2.0 body.
const MAX_MEDIA_TYPES: usize = 20;

/// Read a definition from YAML or JSON.
pub(super) fn parse(text: &str) -> Result<Value, String> {
    let doc: Value = if text.trim_start().starts_with('{') {
        serde_json::from_str(text).map_err(|e| e.to_string())?
    } else {
        serde_norway::from_str(text).map_err(|e| e.to_string())?
    };
    if doc["openapi"].is_string() || doc["swagger"].is_string() || doc["swagger"].is_number() {
        Ok(doc)
    } else {
        Err("it has no `openapi` or `swagger` version".into())
    }
}

pub(super) fn title(doc: &Value) -> Option<String> {
    doc["info"]["title"].as_str().map(str::to_owned)
}

/// One operation's place in the definition.
pub(super) struct Operation<'a> {
    pub(super) method: &'a str,
    pub(super) path: &'a str,
    item: &'a Value,
    pub(super) operation: &'a Value,
}

impl Operation<'_> {
    /// `GET /payments/{id}`: what links and search results name it by.
    pub(super) fn key(&self) -> String {
        format!("{} {}", self.method.to_ascii_uppercase(), self.path)
    }

    pub(super) fn text(&self, field: &str) -> &str {
        self.operation[field].as_str().unwrap_or_default()
    }

    pub(super) fn tags(&self) -> Vec<&str> {
        strings(&self.operation["tags"])
    }
}

fn strings(list: &Value) -> Vec<&str> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// The length of `value` as JSON.
fn size(value: &Value) -> usize {
    value.to_string().len()
}

/// Every operation, by path. Path items beyond what references may add are left out.
pub(super) fn operations(doc: &Value) -> Vec<Operation<'_>> {
    let mut out = Vec::new();
    let mut left = MAX_REFERENCED;
    for (path, item) in doc["paths"].as_object().into_iter().flatten() {
        let (item, reference) = follow(doc, item);
        if reference.is_some() {
            if left == 0 {
                continue;
            }
            left = left.saturating_sub(size(item));
        }
        for method in METHODS {
            if item[method].is_object() {
                out.push(Operation {
                    method,
                    path,
                    item,
                    operation: &item[method],
                });
            }
        }
    }
    out
}

/// What the definition's own page shows.
pub(super) fn overview(doc: &Value) -> Value {
    let operations: Vec<Value> = operations(doc)
        .iter()
        .map(|o| {
            json!({"key": o.key(), "method": o.method.to_ascii_uppercase(), "path": o.path,
                "summary": o.text("summary"), "tags": o.tags(),
                "deprecated": o.operation["deprecated"] == true})
        })
        .collect();
    let version = doc["openapi"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| doc["swagger"].as_str().unwrap_or("2.0").to_owned());
    json!({"spec": version, "version": scalar(&doc["info"]["version"]),
        "description": prose(&doc["info"]["description"]),
        "servers": servers(doc), "operations": operations})
}

/// A definition's `version: 1.0` is a number in YAML; readers see what was written.
fn scalar(value: &Value) -> Value {
    match value {
        Value::Number(n) => n.to_string().into(),
        Value::String(_) => value.clone(),
        _ => Value::Null,
    }
}

fn servers(doc: &Value) -> Vec<String> {
    if let Some(servers) = doc["servers"].as_array() {
        return servers
            .iter()
            .filter_map(|s| s["url"].as_str().map(str::to_owned))
            .collect();
    }
    let Some(host) = doc["host"].as_str() else {
        return Vec::new();
    };
    let base = doc["basePath"].as_str().unwrap_or_default();
    let schemes = strings(&doc["schemes"]);
    let schemes = if schemes.is_empty() {
        vec!["https"]
    } else {
        schemes
    };
    schemes
        .iter()
        .map(|s| format!("{s}://{host}{base}"))
        .collect()
}

/// A description's Markdown as nodes. Its relative links lead nowhere the portal knows.
fn prose(text: &Value) -> Value {
    text.as_str()
        .filter(|t| !t.trim().is_empty())
        .map_or(Value::Null, |t| {
            Value::Array(markdown::page(t, &|_| None).body)
        })
}

/// One operation in full.
pub(super) fn operation(doc: &Value, key: &str) -> Option<Value> {
    let found = operations(doc).into_iter().find(|o| o.key() == key)?;
    let mut schemas = Schemas {
        doc,
        nodes: MAX_SCHEMA_NODES,
        text: MAX_REFERENCED,
    };
    let mut parameters = Vec::new();
    let mut body = Value::Null;
    let mut form = Vec::new();
    for parameter in effective_parameters(doc, &found) {
        match parameter["in"].as_str() {
            // Swagger 2.0 describes the request body as parameters.
            Some("body") => {
                let types = media_types(doc, found.operation, "consumes");
                body = json!({"description": schemas.prose(&parameter["description"]),
                    "required": parameter["required"] == true,
                    "content": schemas.typed(&types, &parameter["schema"])});
            }
            Some("formData") => form.push(parameter),
            _ => parameters.push(schemas.parameter(parameter)),
        }
    }
    if !form.is_empty() {
        let fields: Vec<Value> = form.iter().map(|p| schemas.parameter(p)).collect();
        body = json!({"required": true, "content": [{"type": "form data", "schema":
            {"type": "object", "properties": fields}}]});
    }
    let request = follow(doc, &found.operation["requestBody"]).0;
    if request.is_object() {
        body = json!({"description": prose(&request["description"]),
            "required": request["required"] == true,
            "content": schemas.content(&request["content"])});
    }
    let mut responses = Vec::new();
    for (status, response) in found.operation["responses"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let response = follow(doc, response).0;
        let content = if response["schema"].is_object() {
            let types = media_types(doc, found.operation, "produces");
            schemas.typed(&types, &response["schema"])
        } else {
            schemas.content(&response["content"])
        };
        responses.push(json!({"status": status, "content": content,
            "description": schemas.prose(&response["description"])}));
    }
    Some(
        json!({"key": found.key(), "method": found.method.to_ascii_uppercase(),
        "path": found.path, "summary": found.text("summary"),
        "operationId": found.text("operationId"), "tags": found.tags(),
        "deprecated": found.operation["deprecated"] == true,
        "description": prose(&found.operation["description"]),
        "security": security(doc, found.operation),
        "parameters": parameters, "requestBody": body, "responses": responses}),
    )
}

/// The path's parameters, each replaced by the operation's own of the same name and place.
fn effective_parameters<'a>(doc: &'a Value, found: &Operation<'a>) -> Vec<&'a Value> {
    let mut out: Vec<&Value> = Vec::new();
    let mut places = HashMap::new();
    for list in [&found.item["parameters"], &found.operation["parameters"]] {
        for parameter in list.as_array().into_iter().flatten() {
            let parameter = follow(doc, parameter).0;
            let at = *places
                .entry((parameter["name"].as_str(), parameter["in"].as_str()))
                .or_insert(out.len());
            match out.get_mut(at) {
                Some(replaced) => *replaced = parameter,
                None => out.push(parameter),
            }
        }
    }
    out
}

fn media_types(doc: &Value, operation: &Value, field: &str) -> Vec<String> {
    let own = strings(&operation[field]);
    let types = if own.is_empty() {
        strings(&doc[field])
    } else {
        own
    };
    if types.is_empty() {
        vec!["application/json".into()]
    } else {
        types.into_iter().map(str::to_owned).collect()
    }
}

/// Names of the schemes that let a caller in: each entry is one way, with everything it needs.
fn security(doc: &Value, operation: &Value) -> Vec<String> {
    let own = &operation["security"];
    let requirements = if own.is_array() {
        own
    } else {
        &doc["security"]
    };
    requirements
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .map(|all| match all.len() {
            0 => "none".to_owned(),
            _ => all.keys().cloned().collect::<Vec<_>>().join(" and "),
        })
        .collect()
}

/// Follow `$ref` within the document. Gives the last reference that was followed, and an empty
/// value for one that leads outside, nowhere or in a circle.
fn follow<'a>(doc: &'a Value, mut value: &'a Value) -> (&'a Value, Option<&'a str>) {
    static NOTHING: Value = Value::Null;
    let mut name = None;
    for _ in 0..16 {
        let Some(reference) = value["$ref"].as_str() else {
            return (value, name);
        };
        name = Some(reference);
        let target = reference
            .strip_prefix('#')
            .map(|pointer| pointer.replace("%7B", "{").replace("%7D", "}"))
            .and_then(|pointer| doc.pointer(&pointer));
        match target {
            Some(target) => value = target,
            None => return (&NOTHING, name),
        }
    }
    (&NOTHING, name)
}

/// What a schema says of its own values, leaving out the schemas it is made of.
fn facts(schema: &Value, out: &mut Map<String, Value>) {
    let types = match &schema["type"] {
        Value::String(t) => t.clone(),
        Value::Array(_) => strings(&schema["type"]).join(" or "),
        _ if schema["properties"].is_object() => "object".into(),
        _ => String::new(),
    };
    if !types.is_empty() {
        out.insert("type".into(), types.into());
    }
    for key in ["format", "pattern"] {
        if let Some(text) = schema[key].as_str() {
            out.insert(key.into(), text.into());
        }
    }
    for key in ["nullable", "deprecated", "readOnly", "writeOnly"] {
        if schema[key] == true {
            out.insert(key.into(), true.into());
        }
    }
    for key in [
        "default",
        "example",
        "const",
        "minimum",
        "maximum",
        "minLength",
        "maxLength",
        "minItems",
        "maxItems",
    ] {
        if let Some(value) = schema.get(key).filter(|v| !v.is_null()) {
            out.insert(key.into(), value.to_string().into());
        }
    }
    // JSON Schema, which OpenAPI 3.1 follows, lists its examples.
    if !out.contains_key("example")
        && let Some(value) = schema["examples"].get(0).filter(|v| !v.is_null())
    {
        out.insert("example".into(), value.to_string().into());
    }
    if let Some(values) = schema["enum"].as_array() {
        let shown: Vec<String> = values
            .iter()
            .take(100)
            .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
            .collect();
        out.insert("enum".into(), shown.into());
    }
}

struct Schemas<'a> {
    doc: &'a Value,
    /// Schema nodes this operation may still show.
    nodes: usize,
    /// Bytes this operation may still show.
    text: usize,
}

impl Schemas<'_> {
    /// Count `value` as shown.
    fn spend(&mut self, value: &Value) {
        self.text = self.text.saturating_sub(size(value));
    }

    /// A description as nodes, while the operation has room for it.
    fn prose(&mut self, text: &Value) -> Value {
        if self.text == 0 {
            return Value::Null;
        }
        let shown = prose(text);
        self.spend(&shown);
        shown
    }

    fn parameter(&mut self, parameter: &Value) -> Value {
        // Swagger 2.0 writes the type on the parameter itself.
        let schema = if parameter["schema"].is_object() {
            &parameter["schema"]
        } else {
            parameter
        };
        let mut shown = self.schema(schema, &mut Vec::new());
        if let Some(fields) = shown.as_object_mut() {
            fields.remove("description");
        }
        json!({"name": parameter["name"].as_str().unwrap_or_default(),
            "in": parameter["in"].as_str().unwrap_or_default(),
            "required": parameter["required"] == true,
            "deprecated": parameter["deprecated"] == true,
            "description": self.prose(&parameter["description"]), "schema": shown})
    }

    fn typed(&mut self, types: &[String], schema: &Value) -> Vec<Value> {
        let shown = self.schema(schema, &mut Vec::new());
        let mut out = Vec::new();
        for media in types.iter().take(MAX_MEDIA_TYPES) {
            if self.text == 0 {
                break;
            }
            self.spend(&shown);
            out.push(json!({"type": media, "schema": shown}));
        }
        out
    }

    fn content(&mut self, content: &Value) -> Vec<Value> {
        let mut out = Vec::new();
        for (media, body) in content.as_object().into_iter().flatten() {
            if self.text == 0 {
                break;
            }
            let named = body["examples"]
                .as_object()
                .and_then(|e| e.values().next())
                .map(|e| &follow(self.doc, e).0["value"]);
            let example = body.get("example").or(named).filter(|e| !e.is_null());
            let mut entry = json!({"type": media,
                "schema": self.schema(&body["schema"], &mut Vec::new())});
            if let Some(example) = example {
                entry["example"] = match example {
                    Value::String(text) => text.clone(),
                    other => serde_json::to_string_pretty(other).unwrap_or_default(),
                }
                .into();
            }
            self.spend(&entry);
            out.push(entry);
        }
        out
    }

    /// A schema as readers see it. `within` holds the references being expanded, so a schema
    /// that contains itself is named the second time instead of expanded.
    fn schema(&mut self, schema: &Value, within: &mut Vec<String>) -> Value {
        if schema.is_null() {
            return Value::Null;
        }
        let (target, reference) = follow(self.doc, schema);
        let mut out = Map::new();
        if let Some(reference) = reference {
            let name = reference.rsplit('/').next().unwrap_or(reference);
            out.insert("name".into(), name.into());
            if target.is_null() {
                out.insert("external".into(), reference.into());
                return Value::Object(out);
            }
            if within.iter().any(|r| r == reference) {
                out.insert("recursive".into(), true.into());
                return Value::Object(out);
            }
        }
        if self.nodes == 0 || self.text == 0 || within.len() >= MAX_SCHEMA_DEPTH {
            self.nodes = self.nodes.saturating_sub(1);
            out.insert("truncated".into(), true.into());
            return Value::Object(out);
        }
        self.nodes -= 1;
        within.push(reference.unwrap_or_default().to_owned());
        self.describe(target, &mut out, within);
        within.pop();
        Value::Object(out)
    }

    fn describe(&mut self, schema: &Value, out: &mut Map<String, Value>, within: &mut Vec<String>) {
        let mut own = Map::new();
        facts(schema, &mut own);
        let description = self.prose(&schema["description"]);
        if !description.is_null() {
            own.insert("description".into(), description);
        }
        let mut own = Value::Object(own);
        self.spend(&own);
        out.append(own.as_object_mut().expect("made above"));
        let required = strings(&schema["required"]);
        let mut properties = Vec::new();
        for (name, property) in schema["properties"].as_object().into_iter().flatten() {
            if self.nodes == 0 || self.text == 0 {
                out.insert("truncated".into(), true.into());
                break;
            }
            properties.push(
                json!({"name": name, "required": required.contains(&name.as_str()),
                "schema": self.schema(property, within)}),
            );
        }
        if !properties.is_empty() {
            out.insert("properties".into(), properties.into());
        }
        if schema["items"].is_object() {
            out.insert("items".into(), self.schema(&schema["items"], within));
        }
        if schema["additionalProperties"].is_object() {
            let values = self.schema(&schema["additionalProperties"], within);
            out.insert("values".into(), values);
        }
        for key in ["allOf", "oneOf", "anyOf"] {
            if let Some(parts) = schema[key].as_array() {
                let shown: Vec<Value> = parts.iter().map(|p| self.schema(p, within)).collect();
                out.insert(key.into(), shown.into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(yaml: &str) -> Value {
        parse(yaml).unwrap()
    }

    #[test]
    fn a_schema_shows_the_first_of_its_examples() {
        let doc = doc("\
openapi: 3.1.0
info: {title: Pets, version: '1'}
paths:
  /pets:
    get:
      parameters:
        - {name: a, in: query, schema: {type: string, examples: [cat, dog]}}
        - {name: b, in: query, schema: {type: string, example: owl, examples: [cat]}}
        - {name: c, in: query, schema: {type: string, examples: []}}
      responses: {}
");
        let shown = operation(&doc, "GET /pets").unwrap();
        let example = |at: usize| &shown["parameters"][at]["schema"]["example"];
        assert_eq!(
            [example(0), example(1), example(2)],
            [&json!("\"cat\""), &json!("\"owl\""), &Value::Null]
        );
    }

    #[test]
    fn an_operation_resolves_its_references_and_numeric_statuses() {
        let doc = doc("\
openapi: 3.0.3
info: {title: Pets, version: '1'}
security: [{key: []}, {}]
paths:
  /pets/{id}:
    parameters:
      - {$ref: '#/components/parameters/Id'}
      - {name: page, in: query, schema: {type: integer}}
    get:
      tags: [pets]
      parameters: [{name: page, in: query, required: true, schema: {type: string}}]
      responses:
        200: {$ref: '#/components/responses/Pet'}
        404: {description: None such.}
components:
  parameters:
    Id: {name: id, in: path, required: true, description: 'The *id*.', schema: {type: string}}
  responses:
    Pet:
      description: A pet.
      content: {application/json: {schema: {$ref: '#/components/schemas/Pet'}}}
  schemas:
    Pet:
      required: [name]
      properties:
        name: {type: string}
        parent: {$ref: '#/components/schemas/Pet'}
        vet: {$ref: 'https://evil.example/vet.json#/Vet'}
");
        let shown = operation(&doc, "GET /pets/{id}").unwrap();
        assert_eq!(shown["security"], json!(["key", "none"]));
        assert_eq!(shown["parameters"][0]["name"], "id");
        assert_eq!(
            shown["parameters"][0]["description"][0]["type"],
            "paragraph"
        );
        // The operation's own `page` replaces the path's.
        assert_eq!(shown["parameters"].as_array().unwrap().len(), 2);
        assert_eq!(shown["parameters"][1]["required"], true);
        assert_eq!(shown["responses"][0]["status"], "200");
        let pet = &shown["responses"][0]["content"][0]["schema"];
        assert_eq!(
            (&pet["name"], &pet["type"]),
            (&json!("Pet"), &json!("object"))
        );
        assert_eq!(pet["properties"][0]["required"], true);
        assert_eq!(
            pet["properties"][1]["schema"],
            json!({"name": "Pet", "recursive": true})
        );
        assert_eq!(
            pet["properties"][2]["schema"]["external"],
            "https://evil.example/vet.json#/Vet"
        );
        assert!(operation(&doc, "POST /pets/{id}").is_none());
        assert_eq!(overview(&doc)["operations"][0]["key"], "GET /pets/{id}");
    }

    #[test]
    fn swagger_2_bodies_and_types_are_read() {
        let doc = doc("\
swagger: 2.0
info: {title: Old, version: 1}
consumes: [application/xml]
paths:
  /things:
    post:
      parameters:
        - {name: body, in: body, required: true, schema: {type: object}}
        - {name: dry, in: query, type: boolean}
      responses: {200: {description: ok, schema: {type: string}}}
");
        let shown = operation(&doc, "POST /things").unwrap();
        assert_eq!(
            shown["requestBody"]["content"][0]["type"],
            "application/xml"
        );
        assert_eq!(shown["parameters"][0]["schema"]["type"], "boolean");
        assert_eq!(
            shown["responses"][0]["content"][0]["schema"]["type"],
            "string"
        );
        assert_eq!(overview(&doc)["version"], "1");
    }

    #[test]
    fn hostile_definitions_stay_bounded() {
        // Each level refers to the next twenty times: 20^8 nodes when expanded without a limit.
        let schemas: Vec<String> = (0..9)
            .map(|level| {
                let fields: Vec<String> = (0..20)
                    .map(|n| format!("p{n}: {{$ref: '#/components/schemas/L{}'}}", level + 1))
                    .collect();
                format!("    L{level}: {{properties: {{{}}}}}", fields.join(", "))
            })
            .collect();
        let doc = doc(&format!(
            "openapi: 3.1.0\npaths:\n  /x:\n    get:\n      responses:\n        '200':\n          \
             content: {{a/b: {{schema: {{$ref: '#/components/schemas/L0'}}}}}}\n        '201': \
             {{$ref: '#/components/responses/Loop'}}\ncomponents:\n  responses:\n    Loop: {{$ref: \
             '#/components/responses/Loop'}}\n  schemas:\n{}\n    L9: {{type: string}}\n",
            schemas.join("\n")
        ));
        let shown = operation(&doc, "GET /x").unwrap().to_string();
        assert!(shown.contains("truncated"));
        assert!(shown.len() < 1 << 20, "{}", shown.len());

        let mut bomb = String::from("openapi: 3.1.0\na0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
        for level in 1..12 {
            let row = vec![format!("*a{}", level - 1); 10].join(", ");
            bomb.push_str(&format!("a{level}: &a{level} [{row}]\n"));
        }
        assert!(parse(&bomb).is_err());
        assert!(parse(&"[".repeat(100_000)).is_err());
        assert!(parse(&"{\"a\":".repeat(100_000)).is_err());
        assert!(parse("just text").is_err());
        // Wrong shapes everywhere are empty, not a panic.
        let odd =
            parse("{\"openapi\":\"3\",\"info\":[],\"paths\":{\"/a\":{\"get\":7},\"b\":null}}");
        let odd = odd.unwrap();
        overview(&odd);
        for found in operations(&odd) {
            operation(&odd, &found.key());
        }
    }

    #[test]
    fn a_long_text_cannot_be_multiplied_by_references() {
        let long = "x".repeat(1 << 20);
        let many = |item: &dyn Fn(usize) -> (String, Value)| -> Value {
            Value::Object((0..1000).map(item).collect())
        };
        let reference = |to: &str| json!({"$ref": format!("#/{to}")});
        let types: Vec<String> = (0..1000).map(|n| format!("a/{n}")).collect();
        let doc = json!({
            "swagger": "2.0",
            "schema": {"description": long},
            "response": {"description": long, "content": {"a/b": {"example": long}}},
            "item": {"get": {"summary": long}},
            "paths": {
                "/schemas": {"get": {"parameters": [{"in": "body", "name": "b", "schema":
                    {"properties": many(&|n| (format!("p{n}"), reference("schema")))}}]}},
                "/responses": {"get": {"responses":
                    many(&|n| (n.to_string(), reference("response")))}},
                "/types": {"get": {"consumes": types, "parameters": [{"in": "body", "name": "b",
                    "schema": reference("schema")}]}},
            },
        });
        for path in ["/schemas", "/responses", "/types"] {
            let shown = size(&operation(&doc, &format!("GET {path}")).unwrap());
            assert!(shown < 4 * MAX_REFERENCED, "{path}: {shown}");
        }
        let paths = many(&|n| (format!("/{n}"), reference("item")));
        let items = json!({"openapi": "3.1.0", "item": doc["item"], "paths": paths});
        assert!(size(&overview(&items)) < 2 * MAX_REFERENCED);
    }

    #[test]
    fn descriptions_cannot_carry_html_or_scripts() {
        let doc = doc("\
openapi: 3.0.0
info: {title: T, description: '<img src=x onerror=steal()>Hi [x](javascript:steal())'}
paths: {}
");
        let shown = overview(&doc)["description"].to_string();
        assert!(shown.contains("Hi") && !shown.contains("steal"), "{shown}");
    }
}
