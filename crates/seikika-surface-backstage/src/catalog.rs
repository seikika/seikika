//! A caller's catalog in Backstage's terms: the entity envelope built from `/v1` entities, and the
//! Catalog API's query language over it (docs/design/backstage-compatibility.md §7). Nothing here
//! does I/O, so every rule is tested on plain values.

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The kinds Backstage's own model defines; any other kind keeps Seikika's `apiVersion`.
const BACKSTAGE_KINDS: [&str; 9] = [
    "API",
    "Component",
    "Domain",
    "Group",
    "Location",
    "Resource",
    "System",
    "Template",
    "User",
];

/// A Seikika relation or reference field, as Backstage's relation type and its inverse.
pub fn relation_names(rel: &str) -> (String, String) {
    let pair = match rel {
        "owner" | "ownedBy" => ("ownedBy", "ownerOf"),
        "system" | "domain" | "subcomponentOf" | "partOf" => ("partOf", "hasPart"),
        "parent" => ("childOf", "parentOf"),
        "providesApi" => ("providesApi", "apiProvidedBy"),
        "consumesApi" => ("consumesApi", "apiConsumedBy"),
        "dependsOn" => ("dependsOn", "dependencyOf"),
        "hasMember" => ("hasMember", "memberOf"),
        other => return (other.to_owned(), format!("{other}By")),
    };
    (pair.0.to_owned(), pair.1.to_owned())
}

/// String fields whose values are entity ids, read as relations when they name a listed entity.
const ID_FIELDS: [&str; 2] = ["owner", "dependsOn"];

/// A Backstage entity reference: kind, namespace and name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntityRef {
    pub kind: String,
    pub namespace: String,
    pub name: String,
}

impl EntityRef {
    /// `kind:namespace/name`, lowercased, as Backstage compares and stores refs.
    pub fn key(&self) -> String {
        format!("{}:{}/{}", self.kind, self.namespace, self.name).to_lowercase()
    }

    /// Parse a ref as Backstage's clients write it: `kind:namespace/name`, or `kind:name` in the
    /// default namespace.
    pub fn parse(text: &str) -> Option<EntityRef> {
        let (kind, rest) = text.split_once(':')?;
        let (namespace, name) = rest.split_once('/').unwrap_or(("default", rest));
        (!kind.is_empty() && !name.is_empty() && !namespace.is_empty()).then(|| EntityRef {
            kind: kind.to_owned(),
            namespace: namespace.to_owned(),
            name: name.to_owned(),
        })
    }
}

/// A Backstage namespace: lowercase `[a-z0-9]` runs joined by `-`, at most 63 characters.
pub fn namespace_of(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.truncate(63);
    let out = out.trim_end_matches('-');
    if out.is_empty() {
        "default".into()
    } else {
        out.into()
    }
}

/// A Backstage name: `[A-Za-z0-9]` runs joined by one of `-`, `_` or `.`, at most 63 characters.
pub fn name_of(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        let c = if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
            c
        } else {
            '-'
        };
        let separator = !c.is_ascii_alphanumeric();
        if separator && (out.is_empty() || out.ends_with(['-', '_', '.'])) {
            continue;
        }
        out.push(c);
    }
    out.truncate(63);
    let out = out.trim_end_matches(['-', '_', '.']);
    if out.is_empty() {
        "x".into()
    } else {
        out.into()
    }
}

fn sha256(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A stable uid for an entity id, in the UUID layout Backstage's clients expect.
pub fn uid_of(id: &str) -> String {
    let h = sha256(id);
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// The ref an entity id takes: `<kind>:<a>/<b>/<name>` becomes namespace `a-b`, name `name`.
fn ref_for(id: &str, kind: &str) -> EntityRef {
    let rest = id.split_once(':').map_or(id, |(_, r)| r);
    let (namespace, name) = match rest.rsplit_once('/') {
        Some((ns, name)) if !ns.is_empty() => (namespace_of(ns), name_of(name)),
        _ => ("default".to_owned(), name_of(rest)),
    };
    EntityRef {
        kind: kind.to_owned(),
        namespace,
        name,
    }
}

/// One entity's searchable values: each dotted path, lowercased, to its values, original case
/// kept for facets. Backstage builds the same table to filter, order and count.
type Search = HashMap<String, Vec<(String, String)>>;

/// A caller's catalog at one snapshot.
pub struct View {
    pub snapshot: String,
    /// Backstage entities, in ref order.
    pub entities: Vec<Value>,
    search: Vec<Search>,
    keys: Vec<String>,
    by_ref: HashMap<String, usize>,
    by_uid: HashMap<String, usize>,
}

impl View {
    /// Build the catalog from `/v1/entities?include=relations` items. `origin` names the portal
    /// in each entity's `managed-by-location`.
    pub fn build(items: &[Value], snapshot: &str, origin: &str) -> View {
        let mut items: Vec<&Value> = items.iter().filter(|i| i["id"].is_string()).collect();
        items.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
        items.dedup_by(|a, b| a["id"] == b["id"]);
        let refs = assign_refs(&items);
        let key_of = |id: &str| refs.get(id).map(EntityRef::key);
        let relations = relations_between(&items, &key_of);
        let none = BTreeSet::new();
        let mut built: Vec<(String, Value)> = items
            .iter()
            .map(|item| {
                let id = item["id"].as_str().unwrap_or_default();
                let r = &refs[id];
                let rels = relations.get(id).unwrap_or(&none);
                (r.key(), envelope(item, r, rels, &key_of, snapshot, origin))
            })
            .collect();
        // Ref order, as Backstage lists an unordered catalog.
        built.sort_by(|a, b| a.0.cmp(&b.0));
        let mut view = View {
            snapshot: snapshot.to_owned(),
            entities: Vec::with_capacity(built.len()),
            search: Vec::with_capacity(built.len()),
            keys: Vec::with_capacity(built.len()),
            by_ref: HashMap::new(),
            by_uid: HashMap::new(),
        };
        for (key, entity) in built {
            let i = view.entities.len();
            view.by_ref.insert(key.clone(), i);
            if let Some(uid) = entity["metadata"]["uid"].as_str() {
                view.by_uid.insert(uid.to_owned(), i);
            }
            view.search.push(search_of(&entity));
            view.entities.push(entity);
            view.keys.push(key);
        }
        view
    }

    /// The entity a Backstage ref names, if this caller may see it.
    pub fn by_ref(&self, text: &str) -> Option<usize> {
        EntityRef::parse(text).and_then(|r| self.by_ref.get(&r.key()).copied())
    }

    /// The entity with a uid.
    pub fn by_uid(&self, uid: &str) -> Option<usize> {
        self.by_uid.get(uid).copied()
    }

    /// The listed entity's ref, lowercased.
    pub fn key(&self, i: usize) -> &str {
        &self.keys[i]
    }

    /// Indexes of the entities every filter set admits, in ref order.
    pub fn matching(&self, filter: &Filter) -> Vec<usize> {
        (0..self.entities.len())
            .filter(|i| filter.admits(&self.search[*i]))
            .collect()
    }

    /// Whether entity `i` has a value at `path`.
    pub fn has(&self, i: usize, path: &str) -> bool {
        self.search[i].contains_key(&path.to_lowercase())
    }

    /// The first value at `path`, lowercased, by which an entity sorts.
    pub fn sort_value(&self, i: usize, path: &str) -> Option<&str> {
        self.search[i]
            .get(&path.to_lowercase())
            .and_then(|v| v.iter().map(|(l, _)| l.as_str()).min())
    }

    /// Sort `list` by `orders`, then by ref; entities without a field go last.
    pub fn order(&self, list: &mut [usize], orders: &[Order]) {
        list.sort_by(|a, b| {
            for o in orders {
                let (x, y) = (self.sort_value(*a, &o.field), self.sort_value(*b, &o.field));
                let c = match (x, y) {
                    (Some(x), Some(y)) if o.descending => y.cmp(x),
                    (Some(x), Some(y)) => x.cmp(y),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => std::cmp::Ordering::Equal,
                };
                if c.is_ne() {
                    return c;
                }
            }
            self.keys[*a].cmp(&self.keys[*b])
        });
    }

    /// Whether any value at one of `fields` contains `term`, case ignored.
    pub fn contains_text(&self, i: usize, fields: &[String], term: &str) -> bool {
        let term = term.to_lowercase();
        fields.iter().any(|f| {
            self.search[i]
                .get(&f.to_lowercase())
                .is_some_and(|v| v.iter().any(|(l, _)| l.contains(&term)))
        })
    }

    /// Counts of each value at `facet` over `list`, most common first.
    pub fn facet(&self, list: &[usize], facet: &str) -> Vec<Value> {
        let mut counts: BTreeMap<&str, u64> = BTreeMap::new();
        let path = facet.to_lowercase();
        for i in list {
            let seen: BTreeSet<&str> = self.search[*i]
                .get(&path)
                .into_iter()
                .flatten()
                .map(|(_, original)| original.as_str())
                .collect();
            for v in seen {
                *counts.entry(v).or_default() += 1;
            }
        }
        let mut out: Vec<(&str, u64)> = counts.into_iter().collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        out.into_iter()
            .map(|(value, count)| json!({"value": value, "count": count}))
            .collect()
    }
}

/// Each item's ref, in id order; a second id that sanitizes to a taken ref gets a hash suffix.
fn assign_refs<'a>(items: &[&'a Value]) -> HashMap<&'a str, EntityRef> {
    let mut refs = HashMap::new();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    for item in items {
        let id = item["id"].as_str().unwrap_or_default();
        let mut r = ref_for(id, item["kind"].as_str().unwrap_or("Entity"));
        if taken.contains(&r.key()) {
            let mut stem = r.name.clone();
            stem.truncate(54);
            let stem = stem.trim_end_matches(['-', '_', '.']);
            r.name = name_of(&format!("{stem}-{}", &sha256(id)[..8]));
        }
        taken.insert(r.key());
        refs.insert(id, r);
    }
    refs
}

/// Every relation between listed entities, both ways, by entity id: each item's outbound edges,
/// its id-valued fields, and a group's members.
fn relations_between(
    items: &[&Value],
    key_of: &dyn Fn(&str) -> Option<String>,
) -> HashMap<String, BTreeSet<(String, String)>> {
    let mut relations: HashMap<String, BTreeSet<(String, String)>> = HashMap::new();
    let mut add = |from: &str, rel: &str, to: &str| {
        let (Some(from_key), Some(to_key)) = (key_of(from), key_of(to)) else {
            return;
        };
        let (forward, inverse) = relation_names(rel);
        relations
            .entry(from.to_owned())
            .or_default()
            .insert((forward, to_key));
        relations
            .entry(to.to_owned())
            .or_default()
            .insert((inverse, from_key));
    };
    for item in items {
        let id = item["id"].as_str().unwrap_or_default();
        for (rel, targets) in item["outbound"].as_object().into_iter().flatten() {
            for t in strings(targets) {
                add(id, rel, t);
            }
        }
        for field in ID_FIELDS {
            for t in strings(&item["fields"][field]) {
                // Old imports kept dependency IDs only in the field. Reconstruct a Backstage
                // dependency only for an allowed target, as the typed import does.
                if field == "dependsOn"
                    && !key_of(t).is_some_and(|key| {
                        key.starts_with("component:") || key.starts_with("resource:")
                    })
                {
                    continue;
                }
                add(id, field, t);
            }
        }
        if item["kind"] == "Group" {
            for login in strings(&item["fields"]["members"]) {
                add(id, "hasMember", &format!("user:{login}"));
            }
        }
    }
    relations
}

fn strings(v: &Value) -> Vec<&str> {
    match v {
        Value::String(s) => vec![s.as_str()],
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// A non-empty string, or `None` for anything else, including a redacted facet.
fn text(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty())
}

/// A Backstage tag: lowercase `[a-z0-9:+#]` runs joined by `-`, at most 63 characters.
fn is_tag(tag: &str) -> bool {
    tag.len() <= 63
        && !tag.is_empty()
        && tag.split('-').all(|run| {
            !run.is_empty()
                && run.chars().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, ':' | '+' | '#')
                })
        })
}

/// One `/v1` entity as a Backstage entity.
fn envelope(
    item: &Value,
    r: &EntityRef,
    relations: &BTreeSet<(String, String)>,
    key_of: &dyn Fn(&str) -> Option<String>,
    snapshot: &str,
    origin: &str,
) -> Value {
    let id = item["id"].as_str().unwrap_or_default();
    let kind = r.kind.as_str();
    let fields = &item["fields"];
    let targets = |rel: &str| -> Vec<Value> {
        relations
            .iter()
            .filter(|(t, _)| t == rel)
            .map(|(_, target)| Value::String(target.clone()))
            .collect()
    };
    let (spec, defaulted) = spec_of(kind, id, fields, r, &targets, key_of);
    let mut metadata = Map::new();
    metadata.insert("name".into(), json!(r.name));
    metadata.insert("namespace".into(), json!(r.namespace));
    metadata.insert("uid".into(), json!(uid_of(id)));
    let title = if kind == "User" {
        &fields["name"]
    } else {
        &fields["title"]
    };
    if let Some(title) = text(title) {
        metadata.insert("title".into(), json!(title));
    }
    if let Some(description) = text(&fields["description"]) {
        metadata.insert("description".into(), json!(description));
    }
    let tags: Vec<String> = strings(&fields["tags"])
        .into_iter()
        .map(str::to_lowercase)
        .filter(|t| is_tag(t))
        .collect();
    if !tags.is_empty() {
        metadata.insert("tags".into(), json!(tags));
    }
    metadata.insert(
        "annotations".into(),
        annotations_of(item, snapshot, origin, &defaulted),
    );
    let relations: Vec<Value> = relations
        .iter()
        .map(|(t, target)| json!({"type": t, "targetRef": target}))
        .collect();
    let api_version = if BACKSTAGE_KINDS.contains(&kind) {
        "backstage.io/v1alpha1"
    } else {
        "seikika.com/v1alpha1"
    };
    let mut entity = json!({
        "apiVersion": api_version,
        "kind": kind,
        "metadata": metadata,
        "spec": spec,
        "relations": relations,
    });
    let etag = sha256(&entity.to_string())[..40].to_owned();
    entity["metadata"]["etag"] = json!(etag);
    entity
}

/// An entity's `spec`, and the keys Backstage requires that it filled in.
fn spec_of(
    kind: &str,
    id: &str,
    fields: &Value,
    r: &EntityRef,
    targets: &dyn Fn(&str) -> Vec<Value>,
    key_of: &dyn Fn(&str) -> Option<String>,
) -> (Map<String, Value>, Vec<String>) {
    let mut spec = Map::new();
    if kind == "User" {
        let login = id.strip_prefix("user:").unwrap_or(id);
        let mut profile = Map::new();
        let name = text(&fields["name"]).unwrap_or(login);
        profile.insert("displayName".into(), json!(name));
        if let Some(email) = text(&fields["email"]) {
            profile.insert("email".into(), json!(email));
        }
        spec.insert("profile".into(), Value::Object(profile));
        spec.insert("memberOf".into(), Value::Array(targets("memberOf")));
        return (spec, Vec::new());
    }
    for (k, v) in fields.as_object().into_iter().flatten() {
        if !matches!(k.as_str(), "title" | "description" | "tags") && !v.is_null() {
            spec.insert(k.clone(), as_refs(v, key_of));
        }
    }
    let defaulted = by_kind(kind, &mut spec, fields, r, targets);
    // Backstage's validators type these as strings or string lists.
    for key in ["system", "domain", "subcomponentOf", "parent"] {
        if spec.get(key).is_some_and(|v| !v.is_string()) {
            spec.remove(key);
        }
    }
    if spec.get("dependsOn").is_some_and(|v| !v.is_array()) {
        spec.remove("dependsOn");
    }
    (spec, defaulted)
}

/// What each Backstage kind's validator requires in `spec`, filled in where the portal has no
/// value; returns the keys it filled.
fn by_kind(
    kind: &str,
    spec: &mut Map<String, Value>,
    fields: &Value,
    r: &EntityRef,
    targets: &dyn Fn(&str) -> Vec<Value>,
) -> Vec<String> {
    let mut defaulted = Vec::new();
    let mut need = |spec: &mut Map<String, Value>, key: &str, value: &str| {
        if spec.get(key).and_then(text).is_none() {
            spec.insert(key.into(), json!(value));
            defaulted.push(key.to_owned());
        }
    };
    match kind {
        "Group" => {
            let display = text(&fields["title"]).unwrap_or(&r.name);
            spec.insert("profile".into(), json!({"displayName": display}));
            spec.insert("children".into(), Value::Array(targets("parentOf")));
            spec.insert("members".into(), Value::Array(targets("hasMember")));
            need(spec, "type", "team");
        }
        "Component" | "API" | "Resource" => {
            need(spec, "type", "unknown");
            need(spec, "owner", "unknown");
            if kind != "Resource" {
                need(spec, "lifecycle", "unknown");
            }
            if kind == "API" {
                need(spec, "definition", "unknown");
            }
        }
        "System" | "Domain" => need(spec, "owner", "unknown"),
        _ => {}
    }
    if kind == "Component" {
        for (field, rel) in [
            ("providesApis", "providesApi"),
            ("consumesApis", "consumesApi"),
        ] {
            let list = targets(rel);
            if !list.is_empty() {
                spec.insert(field.into(), Value::Array(list));
            }
        }
    }
    defaulted
}

/// A field's value with each id the caller can see written as its ref.
fn as_refs(v: &Value, key_of: &dyn Fn(&str) -> Option<String>) -> Value {
    match v {
        Value::String(s) => key_of(s).map_or_else(|| v.clone(), Value::String),
        Value::Array(a) => Value::Array(a.iter().map(|x| as_refs(x, key_of)).collect()),
        _ => v.clone(),
    }
}

/// Where the entity came from: the portal, its id and snapshot, each field's source, and what
/// the surface filled in.
fn annotations_of(item: &Value, snapshot: &str, origin: &str, defaulted: &[String]) -> Value {
    let mut annotations = Map::new();
    let location = format!("seikika:{origin}");
    annotations.insert("backstage.io/managed-by-location".into(), json!(location));
    annotations.insert(
        "backstage.io/managed-by-origin-location".into(),
        json!(location),
    );
    annotations.insert("seikika.com/id".into(), item["id"].clone());
    annotations.insert("seikika.com/snapshot".into(), json!(snapshot));
    for (field, source) in item["provenance"].as_object().into_iter().flatten() {
        let value = source
            .as_str()
            .map_or_else(|| source.to_string(), str::to_owned);
        annotations.insert(
            format!("seikika.com/source.{}", name_of(field)),
            json!(value),
        );
    }
    if !defaulted.is_empty() {
        annotations.insert("seikika.com/defaulted".into(), json!(defaulted.join(",")));
    }
    Value::Object(annotations)
}

/// Backstage's search table for one entity: every scalar under a dotted path, arrays flattened,
/// and `relations.<type>` for each relation.
fn search_of(entity: &Value) -> Search {
    fn walk(path: &str, v: &Value, out: &mut Search) {
        match v {
            Value::Object(m) => {
                for (k, v) in m {
                    let p = if path.is_empty() {
                        k.to_lowercase()
                    } else {
                        format!("{path}.{}", k.to_lowercase())
                    };
                    walk(&p, v, out);
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(path, x, out)),
            Value::Null => {}
            Value::String(s) => push(out, path, s),
            other => push(out, path, &other.to_string()),
        }
    }
    fn push(out: &mut Search, path: &str, value: &str) {
        out.entry(path.to_owned())
            .or_default()
            .push((value.to_lowercase(), value.to_owned()));
    }
    let mut out = Search::new();
    for key in ["apiVersion", "kind", "metadata", "spec"] {
        walk(&key.to_lowercase(), &entity[key], &mut out);
    }
    for r in entity["relations"].as_array().into_iter().flatten() {
        if let (Some(t), Some(target)) = (r["type"].as_str(), r["targetRef"].as_str()) {
            push(&mut out, &format!("relations.{}", t.to_lowercase()), target);
        }
    }
    out
}

/// Backstage's entity filter: several `filter` parameters are alternatives; within one, each key
/// must match, a key with several values matches any of them, and a bare key needs only exist.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter(Vec<BTreeMap<String, Option<BTreeSet<String>>>>);

impl Filter {
    /// Parse `filter` parameters as Backstage's clients write them: `key=value,key2,…` each.
    pub fn parse<'a>(params: impl IntoIterator<Item = &'a str>) -> Filter {
        let mut sets = Vec::new();
        for param in params {
            let mut set: BTreeMap<String, Option<BTreeSet<String>>> = BTreeMap::new();
            for term in param.split(',').map(str::trim).filter(|t| !t.is_empty()) {
                match term.split_once('=') {
                    None => {
                        set.entry(term.to_lowercase()).or_insert(None);
                    }
                    Some((key, value)) => {
                        let slot = set
                            .entry(key.trim().to_lowercase())
                            .or_insert_with(|| Some(BTreeSet::new()));
                        if let Some(values) = slot {
                            values.insert(value.trim().to_lowercase());
                        }
                    }
                }
            }
            if !set.is_empty() {
                sets.push(set);
            }
        }
        Filter(sets)
    }

    fn admits(&self, search: &Search) -> bool {
        self.0.is_empty()
            || self.0.iter().any(|set| {
                set.iter()
                    .all(|(key, values)| match (search.get(key), values) {
                        (None, _) => false,
                        (Some(_), None) => true,
                        (Some(have), Some(want)) => have.iter().any(|(l, _)| want.contains(l)),
                    })
            })
    }
}

/// One sort key.
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub field: String,
    pub descending: bool,
}

/// Keep only `fields` (dotted paths) of an entity; no fields keeps it whole.
pub fn project(entity: &Value, fields: &[String]) -> Value {
    if fields.is_empty() {
        return entity.clone();
    }
    let mut out = Value::Object(Map::new());
    for path in fields {
        let parts: Vec<&str> = path.split('.').collect();
        let mut src = entity;
        let mut found = true;
        for part in &parts {
            match src.get(part) {
                Some(v) => src = v,
                None => {
                    found = false;
                    break;
                }
            }
        }
        if !found {
            continue;
        }
        let mut dst = &mut out;
        for (i, part) in parts.iter().enumerate() {
            if i == parts.len() - 1 {
                dst[*part] = src.clone();
            } else {
                if !dst[*part].is_object() {
                    dst[*part] = Value::Object(Map::new());
                }
                dst = &mut dst[*part];
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, kind: &str, fields: Value, outbound: Value) -> Value {
        json!({"id": id, "kind": kind, "fields": fields, "outbound": outbound,
            "provenance": {"title": "connector:acme"}})
    }

    fn catalog() -> View {
        View::build(
            &[
                item(
                    "group:acme/payments",
                    "Group",
                    json!({"title": "Payments", "members": ["ada@acme.example"], "parent": "group:acme/eng"}),
                    json!({"parent": ["group:acme/eng"]}),
                ),
                item(
                    "group:acme/eng",
                    "Group",
                    json!({"title": "Engineering"}),
                    json!({}),
                ),
                item(
                    "user:ada@acme.example",
                    "User",
                    json!({"name": "Ada", "email": "ada@acme.example"}),
                    json!({}),
                ),
                item(
                    "component:acme/payments",
                    "Component",
                    json!({"title": "Payments API", "owner": "group:acme/payments", "type": "service",
                        "lifecycle": "production", "tags": ["Payments", "not a tag"], "system": null}),
                    json!({"providesApi": ["api:acme/pay"]}),
                ),
                item(
                    "api:acme/pay",
                    "API",
                    json!({"owner": "group:secret/team"}),
                    json!({}),
                ),
                item(
                    "repository:payments",
                    "Repository",
                    json!({"title": "payments"}),
                    json!({}),
                ),
            ],
            "7.abc",
            "acme-portal",
        )
    }

    fn entity<'a>(v: &'a View, r: &str) -> &'a Value {
        &v.entities[v.by_ref(r).unwrap_or_else(|| panic!("no {r}"))]
    }

    #[test]
    fn names_and_namespaces_are_what_backstage_accepts() {
        assert_eq!(namespace_of("Initech/Legacy"), "initech-legacy");
        assert_eq!(namespace_of("__"), "default");
        assert_eq!(name_of("ada@acme.example"), "ada-acme.example");
        assert_eq!(name_of("a@@b._c"), "a-b.c");
        assert_eq!(name_of("-x-"), "x");
        assert_eq!(name_of(&"n".repeat(80)).len(), 63);
        assert_eq!(
            ref_for("component:initech/legacy/tps", "Component").key(),
            "component:initech-legacy/tps"
        );
        assert_eq!(ref_for("user:ada", "User").key(), "user:default/ada");
        assert_eq!(
            EntityRef::parse("Component:payments").unwrap().key(),
            "component:default/payments"
        );
        assert!(EntityRef::parse("payments").is_none());
    }

    #[test]
    fn ids_that_sanitize_alike_get_distinct_refs() {
        let v = View::build(
            &[
                item("component:acme/a b", "Component", json!({}), json!({})),
                item("component:acme/a@b", "Component", json!({}), json!({})),
            ],
            "1",
            "p",
        );
        let keys: BTreeSet<&str> = (0..2).map(|i| v.key(i)).collect();
        assert_eq!(keys.len(), 2, "{keys:?}");
    }

    #[test]
    fn an_entity_reads_as_backstage_writes_it() {
        let v = catalog();
        let c = entity(&v, "component:acme/payments");
        assert_eq!(c["apiVersion"], "backstage.io/v1alpha1");
        assert_eq!(c["metadata"]["title"], "Payments API");
        assert_eq!(c["metadata"]["tags"], json!(["payments"]));
        assert_eq!(c["spec"]["owner"], "group:acme/payments");
        assert_eq!(c["spec"]["providesApis"], json!(["api:acme/pay"]));
        assert!(
            c["spec"].get("system").is_none(),
            "a null field is left out"
        );
        assert_eq!(
            c["metadata"]["annotations"]["seikika.com/id"],
            "component:acme/payments"
        );
        assert_eq!(
            c["metadata"]["annotations"]["seikika.com/source.title"],
            "connector:acme"
        );
        assert_eq!(
            c["metadata"]["annotations"]["backstage.io/managed-by-location"],
            "seikika:acme-portal"
        );
        assert_eq!(
            c["metadata"]["uid"],
            json!(uid_of("component:acme/payments"))
        );
        assert_eq!(c["metadata"]["etag"].as_str().unwrap().len(), 40);
        let rels: Vec<String> = c["relations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                format!(
                    "{} {}",
                    r["type"].as_str().unwrap(),
                    r["targetRef"].as_str().unwrap()
                )
            })
            .collect();
        assert_eq!(
            rels,
            ["ownedBy group:acme/payments", "providesApi api:acme/pay"]
        );
        // Everything Backstage requires of a Component is there, and what was filled in says so.
        let a = entity(&v, "api:acme/pay");
        assert_eq!(a["spec"]["definition"], "unknown");
        assert_eq!(
            a["spec"]["owner"], "group:secret/team",
            "an owner the caller cannot see stays an id"
        );
        assert_eq!(
            a["metadata"]["annotations"]["seikika.com/defaulted"],
            "type,lifecycle,definition"
        );
        assert!(
            a["relations"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["type"] != "ownedBy")
        );
        assert_eq!(
            entity(&v, "repository:payments")["apiVersion"],
            "seikika.com/v1alpha1"
        );
    }

    #[test]
    fn groups_and_people_carry_both_ends_of_each_line() {
        let v = catalog();
        let g = entity(&v, "group:acme/payments");
        assert_eq!(g["spec"]["profile"]["displayName"], "Payments");
        assert_eq!(
            g["spec"]["members"],
            json!(["user:default/ada-acme.example"])
        );
        assert_eq!(g["spec"]["parent"], "group:acme/eng");
        assert_eq!(g["spec"]["type"], "team");
        assert_eq!(
            entity(&v, "group:acme/eng")["spec"]["children"],
            json!(["group:acme/payments"])
        );
        let u = entity(&v, "user:ada-acme.example");
        assert_eq!(
            u["spec"],
            json!({"profile": {"displayName": "Ada", "email": "ada@acme.example"},
            "memberOf": ["group:acme/payments"]})
        );
        assert_eq!(u["metadata"]["title"], "Ada");
        let owner_of: Vec<&Value> = g["relations"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["type"] == "ownerOf")
            .collect();
        assert_eq!(owner_of[0]["targetRef"], "component:acme/payments");
    }

    #[test]
    fn filters_follow_backstages_grammar() {
        let v = catalog();
        let names = |filters: &[&str]| -> Vec<String> {
            v.matching(&Filter::parse(filters.iter().copied()))
                .into_iter()
                .map(|i| v.key(i).to_owned())
                .collect()
        };
        assert_eq!(names(&["kind=component"]), ["component:acme/payments"]);
        assert_eq!(
            names(&["kind=API,kind=Component"]),
            ["api:acme/pay", "component:acme/payments"]
        );
        assert_eq!(
            names(&["kind=component", "kind=api"]),
            ["api:acme/pay", "component:acme/payments"]
        );
        assert_eq!(
            names(&["kind=component,spec.lifecycle=experimental"]),
            Vec::<String>::new()
        );
        assert_eq!(
            names(&["relations.ownedBy=group:acme/payments"]),
            ["component:acme/payments"]
        );
        assert_eq!(
            names(&["spec.profile.email"]),
            ["user:default/ada-acme.example"]
        );
        assert_eq!(
            names(&["metadata.annotations.seikika.com/id=repository:payments"]),
            ["repository:default/payments"]
        );
        assert_eq!(names(&[]).len(), 6);
    }

    #[test]
    fn ordering_puts_entities_without_the_field_last() {
        let v = catalog();
        let mut all: Vec<usize> = (0..v.entities.len()).collect();
        v.order(
            &mut all,
            &[Order {
                field: "metadata.title".into(),
                descending: false,
            }],
        );
        let titled: Vec<&str> = all.iter().map(|i| v.key(*i)).collect();
        assert_eq!(
            titled,
            [
                "user:default/ada-acme.example",
                "group:acme/eng",
                "group:acme/payments",
                "repository:default/payments",
                "component:acme/payments",
                "api:acme/pay",
            ]
        );
        v.order(
            &mut all,
            &[Order {
                field: "metadata.title".into(),
                descending: true,
            }],
        );
        assert_eq!(v.key(all[0]), "component:acme/payments");
        assert_eq!(v.key(all[5]), "api:acme/pay");
    }

    #[test]
    fn facets_count_each_entity_once_per_value() {
        let v = catalog();
        let all: Vec<usize> = (0..v.entities.len()).collect();
        let kinds = v.facet(&all, "kind");
        assert_eq!(kinds[0], json!({"value": "Group", "count": 2}));
        assert_eq!(
            v.facet(&all, "relations.ownedBy"),
            [json!({"value": "group:acme/payments", "count": 1})]
        );
    }

    #[test]
    fn a_projection_keeps_only_the_named_paths() {
        let v = catalog();
        let e = entity(&v, "component:acme/payments");
        assert_eq!(
            project(
                e,
                &["kind".into(), "metadata.name".into(), "spec.nothing".into()]
            ),
            json!({"kind": "Component", "metadata": {"name": "payments"}})
        );
        assert_eq!(&project(e, &[]), e);
    }
}
