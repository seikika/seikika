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
        "system" | "domain" | "subcomponentOf" | "subdomainOf" | "partOf" => ("partOf", "hasPart"),
        "parent" => ("childOf", "parentOf"),
        "providesApi" => ("providesApi", "apiProvidedBy"),
        "consumesApi" => ("consumesApi", "apiConsumedBy"),
        "dependsOn" => ("dependsOn", "dependencyOf"),
        "hasMember" => ("hasMember", "memberOf"),
        other => return (other.to_owned(), format!("{other}By")),
    };
    (pair.0.to_owned(), pair.1.to_owned())
}

/// String fields whose values are entity ids, and the kinds each may name. As in Backstage, each is
/// a relation even when the caller's catalog has no such entity: the field already names it.
const ID_FIELDS: [(&str, &[&str]); 7] = [
    ("owner", &["group", "user"]),
    ("system", &["system"]),
    ("domain", &["domain"]),
    ("subcomponentOf", &["component"]),
    ("subdomainOf", &["domain"]),
    ("parent", &["group"]),
    ("dependsOn", &["component", "resource", "api", "system"]),
];

/// `spec` keys whose values are references, and the kind a short one means. Backstage keeps the
/// spelling of the descriptor, so a client may filter by `spec.owner=team-a`.
const REF_KEYS: [(&str, &str); 12] = [
    ("spec.children", "group"),
    ("spec.consumesapis", "api"),
    ("spec.dependson", ""),
    ("spec.domain", "domain"),
    ("spec.memberof", "group"),
    ("spec.members", "user"),
    ("spec.owner", "group"),
    ("spec.parent", "group"),
    ("spec.providesapis", "api"),
    ("spec.subcomponentof", "component"),
    ("spec.subdomainof", "domain"),
    ("spec.system", "system"),
];

/// The same keys as a descriptor spells them.
const WRITTEN_KEYS: [(&str, &str); 12] = [
    ("children", "group"),
    ("consumesApis", "api"),
    ("dependsOn", ""),
    ("domain", "domain"),
    ("memberOf", "group"),
    ("members", "user"),
    ("owner", "group"),
    ("parent", "group"),
    ("providesApis", "api"),
    ("subcomponentOf", "component"),
    ("subdomainOf", "domain"),
    ("system", "system"),
];

/// Fields that the Backstage package adds for the portal's own use. No descriptor has them.
const PACKAGE_FIELDS: [&str; 7] = [
    "apiSuppliers",
    "backstageLink",
    "backstageRef",
    "consumers",
    "externalIds",
    "kubernetes",
    "providers",
];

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

/// The reference Backstage `deployment` itself gave an entity, from the record it came from.
/// Several people with one email are one user here, so there can be more than one.
fn original_refs(item: &Value, deployment: &str) -> Vec<EntityRef> {
    let fields = &item["fields"];
    let prefix = format!("{deployment}:");
    let kind = item["kind"].as_str().unwrap_or("Entity");
    let external = strings(&fields["externalIds"])
        .into_iter()
        .filter_map(|id| id.strip_prefix("backstage:"));
    let written = text(&fields["backstage"]["metadata"]["name"]);
    text(&fields["backstageRef"])
        .into_iter()
        .chain(external)
        .filter_map(|r| EntityRef::parse(r.strip_prefix(&prefix)?))
        .filter(|r| r.kind.eq_ignore_ascii_case(kind))
        .map(|r| EntityRef {
            kind: kind.to_owned(),
            name: written
                .filter(|w| w.eq_ignore_ascii_case(&r.name))
                .map_or(r.name, str::to_owned),
            namespace: r.namespace,
        })
        .collect()
}

/// The ref of an id that no listed entity has: the one `deployment` gives it, or a rewritten one.
fn missing_ref(id: &str, kinds: &[&str], deployment: Option<&str>) -> Option<String> {
    let (kind, rest) = id.split_once(':')?;
    if !kinds.contains(&kind) || rest.is_empty() {
        return None;
    }
    let own = deployment
        .and_then(|d| rest.strip_prefix(d)?.strip_prefix('/'))
        .and_then(|slug| EntityRef::parse(&format!("{kind}:{slug}")));
    Some(own.unwrap_or_else(|| ref_for(id, kind)).key())
}

/// An entity's relations to APIs that its Backstage names and does not have.
fn missing_apis(item: &Value, deployment: &str) -> Vec<(String, String)> {
    let from = text(&item["fields"]["backstageRef"]).and_then(|r| r.split_once(':'));
    if from.is_none_or(|(d, _)| d != deployment) {
        return Vec::new();
    }
    let missing = &item["fields"]["backstage"]["missing"];
    ["consumesApi", "providesApi"]
        .into_iter()
        .flat_map(|relation| {
            strings(&missing[relation])
                .into_iter()
                .filter_map(EntityRef::parse)
                .map(move |r| (relation.to_owned(), r.key()))
        })
        .collect()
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
    /// Per entity, the shorter spellings of its references, which only filters read.
    short: Vec<Search>,
    keys: Vec<String>,
    by_ref: HashMap<String, usize>,
    by_uid: HashMap<String, usize>,
    /// Per entity, where `/v1` has its definition.
    definitions: Vec<Option<String>>,
}

impl View {
    /// Build the catalog from `/v1/entities?include=relations` items. `origin` names the portal
    /// in each entity's `managed-by-location`; entities of the Backstage `deployment` keep the
    /// reference they have there.
    pub fn build(items: &[Value], snapshot: &str, origin: &str, deployment: Option<&str>) -> View {
        let mut items: Vec<&Value> = items.iter().filter(|i| i["id"].is_string()).collect();
        items.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
        items.dedup_by(|a, b| a["id"] == b["id"]);
        let (refs, others) = assign_refs(&items, deployment);
        let key_of = |id: &str| refs.get(id).map(EntityRef::key);
        let any_key =
            |id: &str, kinds: &[&str]| key_of(id).or_else(|| missing_ref(id, kinds, deployment));
        let mut relations = relations_between(&items, &key_of, &any_key);
        if let Some(deployment) = deployment {
            for item in &items {
                let own = relations.entry(item["id"].as_str().unwrap_or_default().to_owned());
                own.or_default().extend(missing_apis(item, deployment));
            }
        }
        let none = BTreeSet::new();
        // How each entity's name is written, by ref.
        let names: HashMap<String, &EntityRef> = refs.values().map(|r| (r.key(), r)).collect();
        let mut built: Vec<(String, Value, Option<String>, bool)> = items
            .iter()
            .map(|item| {
                let id = item["id"].as_str().unwrap_or_default();
                let r = &refs[id];
                let rels = relations.get(id).unwrap_or(&none);
                let own = deployment.is_some_and(|d| {
                    item["fields"]["backstage"].is_object() && original_refs(item, d).contains(r)
                });
                let names = own.then_some(&names);
                let entity = envelope(item, r, rels, &any_key, names, snapshot, origin);
                let written = own && item["fields"]["backstage"]["references"].is_object();
                (r.key(), entity, definition_path(item), written)
            })
            .collect();
        // Ref order, as Backstage lists an unordered catalog.
        built.sort_by(|a, b| a.0.cmp(&b.0));
        let mut view = View {
            snapshot: snapshot.to_owned(),
            entities: Vec::with_capacity(built.len()),
            search: Vec::with_capacity(built.len()),
            short: Vec::with_capacity(built.len()),
            keys: Vec::with_capacity(built.len()),
            by_ref: HashMap::new(),
            by_uid: HashMap::new(),
            definitions: Vec::with_capacity(built.len()),
        };
        for (key, entity, definition, written) in built {
            let i = view.entities.len();
            view.by_ref.insert(key.clone(), i);
            if let Some(uid) = entity["metadata"]["uid"].as_str() {
                view.by_uid.insert(uid.to_owned(), i);
            }
            let search = search_of(&entity);
            // An entity that is written as in its descriptor matches what it matches in Backstage.
            view.short.push(if written {
                Search::new()
            } else {
                let namespace = entity["metadata"]["namespace"].as_str();
                short_spellings(&search, namespace.unwrap_or("default"))
            });
            view.definitions.push(definition);
            view.search.push(search);
            view.entities.push(entity);
            view.keys.push(key);
        }
        for (other, id) in others {
            if let Some(i) = key_of(id).and_then(|key| view.by_ref.get(&key).copied()) {
                view.by_ref.entry(other).or_insert(i);
            }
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

    /// Where `/v1` has the definition of the API at `i`, if it came from Backstage.
    pub fn definition_path(&self, i: usize) -> Option<&str> {
        self.definitions[i].as_deref()
    }

    /// Indexes of the entities every filter set admits, in ref order.
    pub fn matching(&self, filter: &Filter) -> Vec<usize> {
        (0..self.entities.len())
            .filter(|i| filter.admits(&self.search[*i], &self.short[*i]))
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

fn definition_path(item: &Value) -> Option<String> {
    if item["kind"] != "API" {
        return None;
    }
    // The Backstage package names the document after the deployment that wins.
    let (deployment, _) = item["fields"]["backstageRef"].as_str()?.split_once(':')?;
    let encode = crate::encode;
    Some(format!(
        "/v1/entities/{}/docs/{}/definition",
        encode(item["id"].as_str()?),
        encode(deployment)
    ))
}

/// Each item's ref, in id order, and the other refs `deployment` has for it. Entities of
/// `deployment` take their own refs first; then a second id that sanitizes to a taken ref gets a
/// hash suffix.
fn assign_refs<'a>(
    items: &[&'a Value],
    deployment: Option<&str>,
) -> (HashMap<&'a str, EntityRef>, Vec<(String, &'a str)>) {
    let mut refs = HashMap::new();
    let mut others = Vec::new();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    if let Some(deployment) = deployment {
        for item in items {
            let id = item["id"].as_str().unwrap_or_default();
            for r in original_refs(item, deployment) {
                if refs.contains_key(id) {
                    others.push((r.key(), id));
                } else if taken.insert(r.key()) {
                    refs.insert(id, r);
                }
            }
        }
    }
    for item in items {
        let id = item["id"].as_str().unwrap_or_default();
        if refs.contains_key(id) {
            continue;
        }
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
    (refs, others)
}

/// Every relation of the listed entities, by entity id: each item's outbound edges and a group's
/// members, both ways, and its id-valued fields, whose target may be missing.
fn relations_between(
    items: &[&Value],
    key_of: &dyn Fn(&str) -> Option<String>,
    any_key: &dyn Fn(&str, &[&str]) -> Option<String>,
) -> HashMap<String, BTreeSet<(String, String)>> {
    let mut relations: HashMap<String, BTreeSet<(String, String)>> = HashMap::new();
    let mut add = |from: &str, rel: &str, to: &str, to_key: Option<String>| {
        let (Some(from_key), Some(to_key)) = (key_of(from), to_key) else {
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
                add(id, rel, t, key_of(t));
            }
        }
        for (field, kinds) in ID_FIELDS {
            for t in strings(&item["fields"][field]) {
                // Old imports kept dependency IDs only in the field. Reconstruct a Backstage
                // dependency only for an allowed target, as the typed import does.
                let key = any_key(t, kinds);
                if field == "dependsOn"
                    && !key
                        .as_deref()
                        .and_then(|key| key.split_once(':'))
                        .is_some_and(|(kind, _)| kinds.contains(&kind))
                {
                    continue;
                }
                add(id, field, t, key);
            }
        }
        if item["kind"] == "Group" {
            for login in strings(&item["fields"]["members"]) {
                let user = format!("user:{login}");
                add(id, "hasMember", &user, key_of(&user));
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

fn title_of(metadata: &mut Map<String, Value>, title: &Value) {
    if let Some(title) = text(title) {
        metadata.insert("title".into(), json!(title));
    }
}

/// A reference as its descriptor writes it: `form` names the parts it has, which leave out what the
/// key and the entity's `namespace` already say. In full when that would mean something else.
fn as_written(full: &str, form: &str, kind: &str, namespace: &str, name: Option<&str>) -> String {
    let Some((k, (ns, n))) = full
        .split_once(':')
        .and_then(|(k, rest)| Some((k, rest.split_once('/')?)))
    else {
        return full.to_owned();
    };
    let n = name.unwrap_or(n);
    let here = ns.eq_ignore_ascii_case(namespace);
    match form {
        "name" if here && k == kind => n.to_owned(),
        "kind:name" if here => format!("{k}:{n}"),
        "namespace/name" if k == kind => format!("{ns}/{n}"),
        _ => format!("{k}:{ns}/{n}"),
    }
}

/// Make `spec` what the entity's own Backstage serves: references as the descriptor writes them, no
/// key that it lacks, and none of the package's own fields.
fn restore(
    spec: &mut Map<String, Value>,
    fields: &Value,
    r: &EntityRef,
    names: &HashMap<String, &EntityRef>,
) {
    for field in PACKAGE_FIELDS {
        spec.remove(field);
    }
    if r.kind == "Group" && fields["backstage"]["spec"]["email"].is_null() {
        spec.remove("email"); // it is in `profile`, as Backstage has it
    }
    let Some(forms) = fields["backstage"]["references"].as_object() else {
        return;
    };
    for (key, kind) in WRITTEN_KEYS {
        let Some(form) = forms.get(key).and_then(Value::as_str) else {
            if spec.get(key).is_some_and(|v| v != "unknown") {
                spec.remove(key);
            }
            continue;
        };
        let write = |v: &Value| match v.as_str() {
            Some(full) => {
                let name = names.get(full).map(|r| r.name.as_str());
                json!(as_written(full, form, kind, &r.namespace, name))
            }
            None => v.clone(),
        };
        match spec.get_mut(key) {
            Some(Value::Array(list)) => list.iter_mut().for_each(|v| *v = write(v)),
            Some(v) => *v = write(v),
            None => {}
        }
    }
    // The portal shows a name where the descriptor has no display name.
    let carried = &fields["backstage"];
    if carried["spec"]["profile"]["displayName"].is_null()
        && let Some(profile) = spec.get_mut("profile").and_then(Value::as_object_mut)
    {
        let stands_in = [&carried["metadata"]["title"], &json!(r.name)]
            .into_iter()
            .any(|name| profile.get("displayName") == Some(name));
        if stands_in {
            profile.remove("displayName");
        }
    }
    if fields["email"].is_null()
        && spec.get("profile").is_some_and(|p| p == &json!({}))
        && carried["spec"]["profile"].is_null()
    {
        spec.remove("profile");
    }
}

/// An entity's `metadata`: what its Backstage holds, under what the portal says.
fn metadata_of(kind: &str, id: &str, fields: &Value, r: &EntityRef) -> Map<String, Value> {
    let carried = fields["backstage"]["metadata"].as_object();
    let mut metadata = carried.cloned().unwrap_or_default();
    metadata.insert("name".into(), json!(r.name));
    metadata.insert("namespace".into(), json!(r.namespace));
    metadata.insert("uid".into(), json!(uid_of(id)));
    // The portal repeats the name when Backstage has no title. Backstage has a person's or team's
    // display name in `spec.profile` instead.
    match (kind, carried) {
        ("User", _)
            if strings(&fields["externalIds"])
                .iter()
                .any(|id| id.starts_with("backstage:")) => {}
        ("User", _) => title_of(&mut metadata, &fields["name"]),
        ("Group", Some(_)) => {}
        (_, Some(m)) if !m.contains_key("title") => {}
        _ => title_of(&mut metadata, &fields["title"]),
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
    if !metadata.contains_key("links")
        && let Some(links) = fields["links"].as_array().filter(|l| !l.is_empty())
    {
        metadata.insert("links".into(), json!(links));
    }
    metadata
}

/// One `/v1` entity as a Backstage entity. `names` is given for an entity of the deployment whose
/// answers the surface keeps.
fn envelope(
    item: &Value,
    r: &EntityRef,
    relations: &BTreeSet<(String, String)>,
    any_key: &dyn Fn(&str, &[&str]) -> Option<String>,
    names: Option<&HashMap<String, &EntityRef>>,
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
    let (mut spec, defaulted) = spec_of(kind, id, fields, r, &targets, any_key);
    if let Some(names) = names {
        restore(&mut spec, fields, r, names);
    }
    let mut metadata = metadata_of(kind, id, fields, r);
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
    any_key: &dyn Fn(&str, &[&str]) -> Option<String>,
) -> (Map<String, Value>, Vec<String>) {
    let carried = fields["backstage"]["spec"].as_object();
    let mut spec = carried.cloned().unwrap_or_default();
    if kind == "User" {
        let login = id.strip_prefix("user:").unwrap_or(id);
        let mut profile = spec
            .get("profile")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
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
        // An entity from Backstage has these in `metadata`, where Backstage's clients read them.
        let moved = match k.as_str() {
            "title" | "description" | "tags" => true,
            "annotations" | "links" => from_backstage(fields),
            "backstage" => carried.is_some(),
            _ => false,
        };
        if !moved && !v.is_null() {
            let kinds = ID_FIELDS
                .iter()
                .find(|(f, _)| f == k)
                .map_or(&[][..], |f| f.1);
            spec.insert(k.clone(), as_refs(v, &|id| any_key(id, kinds)));
        }
    }
    let defaulted = by_kind(kind, &mut spec, fields, r, targets);
    // Backstage's validators type these as strings or string lists.
    for key in [
        "system",
        "domain",
        "subcomponentOf",
        "subdomainOf",
        "parent",
    ] {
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
            let mut profile = spec
                .get("profile")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            profile.insert("displayName".into(), json!(display));
            if let Some(email) = text(&fields["email"]) {
                profile.insert("email".into(), json!(email));
            }
            spec.insert("profile".into(), Value::Object(profile));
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

/// Whether the entity was imported from a Backstage catalog.
fn from_backstage(fields: &Value) -> bool {
    text(&fields["backstageRef"]).is_some() || fields["backstage"].is_object()
}

/// The entity's own annotations, and where it came from: the portal, its id and snapshot, each field's source, and what
/// the surface filled in.
fn annotations_of(item: &Value, snapshot: &str, origin: &str, defaulted: &[String]) -> Value {
    let mut annotations = Map::new();
    let fields = &item["fields"];
    if from_backstage(fields) {
        for own in [&fields["annotations"], &fields["backstage"]["annotations"]] {
            for (k, v) in own.as_object().into_iter().flatten() {
                if v.is_string() {
                    annotations.insert(k.clone(), v.clone());
                }
            }
        }
    }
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

/// The shorter spellings of each reference in `spec` that a descriptor in `namespace` may use.
fn short_spellings(search: &Search, namespace: &str) -> Search {
    let mut out = Search::new();
    for (path, kind) in REF_KEYS {
        for (full, _) in search.get(path).into_iter().flatten() {
            let Some((k, rest)) = full.split_once(':') else {
                continue;
            };
            let mut spellings = Vec::new();
            if k == kind {
                spellings.push(rest.to_owned());
            }
            if let Some((ns, name)) = rest.split_once('/')
                && ns.eq_ignore_ascii_case(namespace)
            {
                spellings.push(format!("{k}:{name}"));
                if k == kind {
                    spellings.push(name.to_owned());
                }
            }
            out.entry(path.to_owned())
                .or_default()
                .extend(spellings.into_iter().map(|s| (s, String::new())));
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

    fn admits(&self, search: &Search, short: &Search) -> bool {
        self.0.is_empty()
            || self.0.iter().any(|set| {
                set.iter()
                    .all(|(key, values)| match (search.get(key), values) {
                        (None, _) => false,
                        (Some(_), None) => true,
                        (Some(have), Some(want)) => have
                            .iter()
                            .chain(short.get(key).into_iter().flatten())
                            .any(|(l, _)| want.contains(l)),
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

/// Whether an answer with these `fields` shows an API's definition.
pub fn wants_definition(fields: &[String]) -> bool {
    fields.is_empty() || fields.iter().any(|f| f == "spec" || f == "spec.definition")
}

/// Give an API its definition, and no longer say that the surface filled it in.
pub fn set_definition(entity: &mut Value, text: &str) {
    entity["spec"]["definition"] = json!(text);
    let Some(annotations) = entity["metadata"]["annotations"].as_object_mut() else {
        return;
    };
    let rest: Vec<String> = annotations
        .get("seikika.com/defaulted")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .split(',')
        .filter(|k| !k.is_empty() && *k != "definition")
        .map(str::to_owned)
        .collect();
    if rest.is_empty() {
        annotations.remove("seikika.com/defaulted");
    } else {
        annotations.insert("seikika.com/defaulted".into(), json!(rest.join(",")));
    }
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
            None,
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
            None,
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
        // As in Backstage, the owner is a relation too: `spec.owner` already names it.
        assert_eq!(
            a["relations"][1],
            json!({"type": "ownedBy", "targetRef": "group:secret/team"})
        );
        assert_eq!(
            entity(&v, "repository:payments")["apiVersion"],
            "seikika.com/v1alpha1"
        );
    }

    /// A catalog as the Backstage package imports it from the deployment `default`.
    fn imported(deployment: Option<&str>) -> View {
        View::build(
            &[
                item(
                    "api:default/shop/pay",
                    "API",
                    json!({"title": "Pay", "owner": "group:default/shop/gone", "type": "openapi",
                        "backstageRef": "default:api:shop/pay",
                        "links": [{"title": "Docs", "url": "https://docs.example"}],
                        "annotations": {"acme.example/slug": "pay",
                            "backstage.io/managed-by-location": "url:elsewhere"},
                        "backstage": {
                            "metadata": {"name": "Pay", "labels": {"tier": "1"},
                                "links": [{"title": "Docs", "url": "https://docs.example", "icon": "docs"}]},
                            "spec": {"type": "old", "environments": ["eu"]}},
                        "dependsOn": ["resource:default/shop/queue", "component:other/x"]}),
                    json!({}),
                ),
                item(
                    "user:ada@acme.example",
                    "User",
                    json!({"name": "Ada", "email": "ada@acme.example",
                        "externalIds": ["backstage:default:user:default/ada",
                            "backstage:default:user:ops/ada", "backstage:other:user:default/al"]}),
                    json!({}),
                ),
                item(
                    "component:shop/pay",
                    "Component",
                    json!({"title": "Not from Backstage", "annotations": {"a": "b"}}),
                    json!({}),
                ),
            ],
            "1",
            "p",
            deployment,
        )
    }

    #[test]
    fn a_deployment_keeps_its_own_references() {
        let v = imported(Some("default"));
        let api = entity(&v, "api:shop/pay");
        assert_eq!(api["metadata"]["name"], "Pay");
        assert_eq!(api["metadata"]["namespace"], "shop");
        assert_eq!(api["spec"]["owner"], "group:shop/gone");
        assert_eq!(
            api["relations"],
            json!([{"type": "dependsOn", "targetRef": "component:other/x"},
                {"type": "dependsOn", "targetRef": "resource:shop/queue"},
                {"type": "ownedBy", "targetRef": "group:shop/gone"}])
        );
        assert_eq!(entity(&v, "user:default/ada")["metadata"]["name"], "ada");
        assert_eq!(
            v.by_ref("user:ops/ada"),
            v.by_ref("user:ada"),
            "a second account leads to the same person"
        );
        assert!(v.by_ref("user:al").is_none(), "another deployment's name");
        assert!(
            v.by_ref("component:shop/pay").is_some(),
            "not from Backstage"
        );
        let v = imported(None);
        assert!(v.by_ref("api:default-shop/pay").is_some());
        assert!(v.by_ref("user:ada-acme.example").is_some());
    }

    #[test]
    fn what_backstage_held_is_where_its_clients_read_it() {
        let v = imported(Some("default"));
        let api = entity(&v, "api:shop/pay");
        let metadata = &api["metadata"];
        assert_eq!(metadata["annotations"]["acme.example/slug"], "pay");
        assert_eq!(
            metadata["annotations"]["backstage.io/managed-by-location"], "seikika:p",
            "the portal says where its copy came from"
        );
        assert_eq!(metadata["labels"], json!({"tier": "1"}));
        assert_eq!(metadata["links"][0]["icon"], "docs");
        assert!(metadata.get("title").is_none(), "Backstage had none");
        assert_eq!(api["spec"]["environments"], json!(["eu"]));
        assert_eq!(api["spec"]["type"], "openapi", "the portal's value wins");
        for moved in ["annotations", "links", "backstage"] {
            assert!(api["spec"].get(moved).is_none(), "{moved}");
        }
        assert!(entity(&v, "user:ada")["metadata"].get("title").is_none());
        let own = entity(&v, "component:shop/pay");
        assert_eq!(own["spec"]["annotations"], json!({"a": "b"}));
        assert_eq!(own["metadata"]["title"], "Not from Backstage");
    }

    #[test]
    fn a_filter_accepts_the_spelling_of_the_descriptor() {
        let v = imported(Some("default"));
        let found = |f: &str| v.matching(&Filter::parse([f])).len();
        for spelling in ["gone", "group:gone", "shop/gone", "group:shop/gone"] {
            assert_eq!(found(&format!("spec.owner={spelling}")), 1, "{spelling}");
        }
        assert_eq!(found("spec.owner=default/gone"), 0);
        assert_eq!(found("spec.dependsOn=resource:queue"), 1);
        assert_eq!(found("spec.dependsOn=queue"), 0, "a kind is required");
        let all: Vec<usize> = (0..v.entities.len()).collect();
        assert_eq!(v.facet(&all, "spec.owner").len(), 2);
    }

    #[test]
    fn references_are_spelled_as_the_descriptor_spells_them() {
        let service = |references: Value| {
            item(
                "component:default/shop/cart",
                "Component",
                json!({"title": "Cart", "type": "service", "lifecycle": "production",
                    "owner": "group:default/shop/team", "system": "system:default/sales",
                    "dependsOn": ["component:default/shop/pay"], "apiSuppliers": [],
                    "backstageRef": "default:component:shop/cart", "source": {"tier": "1"},
                    "backstage": {"metadata": {"name": "cart"},
                        "spec": {"type": "service", "lifecycle": "production"},
                        "references": references}}),
                json!({}),
            )
        };
        let team = item(
            "group:default/shop/team",
            "Group",
            json!({"title": "Team", "email": "team@acme.example",
                "backstageRef": "default:group:shop/team",
                "externalIds": ["backstage:default:group:shop/team"],
                "backstage": {"metadata": {"name": "Team"}, "spec": {"type": "team"},
                    "references": {"children": "name"}}}),
            json!({}),
        );
        let build = |references: Value, deployment: Option<&str>| {
            View::build(&[service(references), team.clone()], "1", "p", deployment)
        };
        let v = build(
            json!({"owner": "name", "system": "name", "dependsOn": "kind:name"}),
            Some("default"),
        );
        let spec = &entity(&v, "component:shop/cart")["spec"];
        assert_eq!(
            spec,
            &json!({"type": "service", "lifecycle": "production", "source": {"tier": "1"},
                "owner": "Team", "dependsOn": ["component:pay"],
                // `sales` alone would mean the one in `shop`.
                "system": "system:default/sales"})
        );
        let found = |v: &View, f: &str| v.matching(&Filter::parse([f])).len();
        assert_eq!(found(&v, "spec.owner=team"), 1);
        assert_eq!(
            found(&v, "spec.owner=group:shop/team"),
            0,
            "as in Backstage"
        );
        assert_eq!(found(&v, "relations.ownedBy=group:shop/team"), 1);
        assert_eq!(
            entity(&v, "group:shop/team")["spec"],
            json!({"type": "team", "children": [], "profile": {"email": "team@acme.example"}})
        );
        // Without `dependsOn` in the descriptor, the answer has none.
        let v = build(json!({"owner": "kind:namespace/name"}), Some("default"));
        let spec = &entity(&v, "component:shop/cart")["spec"];
        assert_eq!(spec["owner"], "group:shop/Team");
        assert!(spec.get("dependsOn").is_none() && spec.get("system").is_none());
        // Other portals write references in full, and a filter may shorten them.
        let v = build(json!({"owner": "name"}), None);
        assert_eq!(found(&v, "spec.owner=team"), 1);
        assert_eq!(found(&v, "spec.owner=group:default-shop/team"), 1);
    }

    #[test]
    fn an_api_that_backstage_lacks_keeps_its_consumers() {
        let build = |deployment: Option<&str>| {
            let cart = item(
                "component:cart",
                "Component",
                json!({"title": "Cart", "backstageRef": "default:component:default/cart",
                    "backstage": {"metadata": {"name": "cart"}, "spec": {},
                        "references": {"consumesApis": "name"},
                        "missing": {"consumesApi": ["api:default/vault"]}}}),
                json!({"consumesApi": ["api:pay"]}),
            );
            let pay = item("api:pay", "API", json!({"title": "Pay"}), json!({}));
            View::build(&[cart, pay], "1", "p", deployment)
        };
        let v = build(Some("default"));
        let cart = entity(&v, "component:cart");
        assert_eq!(cart["spec"]["consumesApis"], json!(["pay", "vault"]));
        assert_eq!(
            cart["relations"],
            json!([{"type": "consumesApi", "targetRef": "api:default/pay"},
                {"type": "consumesApi", "targetRef": "api:default/vault"}])
        );
        let users = Filter::parse(["relations.consumesApi=api:default/vault"]);
        assert_eq!(v.matching(&users).len(), 1);
        assert!(
            v.by_ref("api:vault").is_none(),
            "the API itself is not there"
        );
        // Another deployment's name would mean nothing here.
        let v = build(None);
        assert_eq!(v.matching(&users).len(), 0);
    }

    #[test]
    fn a_definition_replaces_the_stand_in() {
        let v = imported(Some("default"));
        let i = v.by_ref("api:shop/pay").unwrap();
        assert_eq!(
            v.definition_path(i).unwrap(),
            "/v1/entities/api%3Adefault%2Fshop%2Fpay/docs/default/definition"
        );
        let mut api = v.entities[i].clone();
        set_definition(&mut api, "openapi: 3.1.0");
        assert_eq!(api["spec"]["definition"], "openapi: 3.1.0");
        assert_eq!(
            api["metadata"]["annotations"]["seikika.com/defaulted"],
            "lifecycle"
        );
        assert!(!wants_definition(&["metadata.name".into()]));
        assert!(wants_definition(&[]) && wants_definition(&["spec".into()]));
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
            [
                json!({"value": "group:acme/payments", "count": 1}),
                json!({"value": "group:secret/team", "count": 1})
            ]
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
