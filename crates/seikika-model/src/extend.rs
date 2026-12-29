//! Kind extensions (D01M8W1HS7H5R80QYAAWY2MXASE, docs/design/enterprise-federation.md §3): one
//! kind, many owners.
//!
//! A kind has one owner. Other teams add their own fields to it under a namespace they own:
//!
//! ```yaml
//! kindExtensions:
//!   - kind: Service
//!     namespace: ci
//!     owner: group:ci-platform
//!     fields: {pipeline: {type: string}}
//!     map:
//!       - from: gitlab/project
//!         id: "'service:' + record.path"
//!         set: "{'pipeline': record.ci_config_path}"
//! ```
//!
//! The fold runs when the typed [`crate::Manifest`] is deserialized, so derive, validate and the
//! report see one kind with the field `ci.pipeline`. Derive nests it, so CEL reads
//! `entity.ci.pipeline`. An extension's map rules carry its namespace and can't create entities:
//! the kind's `identityFrom` still decides which entities exist.
//!
//! Namespaces are how two teams evolve the same kind without coordinating. Two extensions with the
//! same namespace merge only when they have the same owner. Otherwise the fold records a conflict
//! naming both owners, and keeps the first. A namespace may not shadow a field of the kind.

use serde::Serialize;
use serde_json::{Map, Value};

/// A conflict found while folding extensions; validate reports it as an error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Conflict {
    /// `extension.kind`, `extension.closed`, `extension.namespace`, `extension.field` or
    /// `extension.relation`.
    pub code: &'static str,
    /// JSON pointer into the merged manifest.
    pub path: String,
    /// What is wrong, naming the owners involved.
    pub message: String,
}

/// What a fold did.
#[derive(Debug, Default)]
pub struct Folded {
    /// The conflicts found.
    pub conflicts: Vec<Conflict>,
    /// Where each part that was folded in is written: its JSON pointer in the folded kind, and the
    /// one under `kindExtensions` ([`crate::Manifest::written_at`]).
    pub written: Vec<(String, String)>,
}

/// Names an extension may not take as its namespace: `entity.id` is the entity's own key, and
/// `seikika` is kept for the core (D01M91JBYV2Z4TGTJ6YQ1XVXJ61).
pub const RESERVED: &[&str] = &["id", "seikika"];

/// Separator between an extension's namespace and its field names in the folded kind.
pub const SEPARATOR: char = '.';

fn str_at<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn owner_label(owner: Option<&str>) -> String {
    owner.map_or_else(|| "an unnamed owner".to_owned(), |o| o.to_owned())
}

/// One extension being folded: where it sits, what it extends, and who owns it.
struct Ext<'a> {
    index: usize,
    at: String,
    kind: &'a str,
    ns: &'a str,
    owner: Option<String>,
    value: &'a Value,
}

impl Ext<'_> {
    fn conflict(&self, code: &'static str, key: &str, message: String) -> Conflict {
        Conflict {
            code,
            path: format!("{}/{key}", self.at),
            message,
        }
    }
}

/// Namespaces claimed so far: (kind index, namespace, owner, extension index).
type Claims = Vec<(usize, String, Option<String>, usize)>;

/// Fold `kindExtensions` into the kinds they extend. Leaves `kindExtensions` in place (the typed
/// manifest keeps it for describing who owns what) and returns the conflicts, and where
/// each folded part was written.
pub fn fold(doc: &mut Value) -> Folded {
    let mut conflicts = Vec::new();
    let mut written = Vec::new();
    let Some(extensions) = doc.get("kindExtensions").and_then(Value::as_array).cloned() else {
        return Folded::default();
    };
    let mut claimed = Claims::new();
    for (index, value) in extensions.iter().enumerate() {
        let (Some(kind), Some(ns)) = (str_at(value, "kind"), str_at(value, "namespace")) else {
            continue; // the schema reports the missing key
        };
        let ext = Ext {
            index,
            at: format!("/kindExtensions/{index}"),
            kind,
            ns,
            owner: str_at(value, "owner").map(str::to_owned),
            value,
        };
        let ki = match target(doc, &ext, &claimed) {
            Ok(ki) => ki,
            Err(c) => {
                conflicts.push(c);
                continue;
            }
        };
        claimed.push((ki, ns.to_owned(), ext.owner.clone(), index));
        let kind = &mut doc["kinds"][ki];
        let mut wrote = |at: String, from: String| {
            written.push((format!("/kinds/{ki}/{at}"), format!("{}/{from}", ext.at)));
        };
        let added = add_fields(kind, &ext, &mut conflicts);
        for (name, folded) in &added {
            wrote(format!("fields/{folded}"), format!("fields/{name}"));
        }
        for name in add_relations(kind, &ext, &mut conflicts) {
            wrote(format!("relations/{name}"), format!("relations/{name}"));
        }
        for (at, from) in rule_places(kind, &ext) {
            wrote(format!("map/{at}"), format!("map/{from}"));
        }
        let labels = add_rules(kind, &ext);
        check_sources(&ext, &labels, &mut conflicts);
        add_sources(kind, &ext, &added, labels);
    }
    Folded { conflicts, written }
}

/// The index of the kind `ext` may extend, or the conflict that stops it.
fn target(doc: &Value, ext: &Ext, claimed: &Claims) -> Result<usize, Conflict> {
    let (name, ns) = (ext.kind, ext.ns);
    let kinds = doc.get("kinds").and_then(Value::as_array).ok_or_else(|| {
        ext.conflict(
            "extension.kind",
            "kind",
            format!("extends kind {name}, but this portal declares no kinds"),
        )
    })?;
    let ki = kinds
        .iter()
        .position(|k| str_at(k, "name") == Some(name))
        .ok_or_else(|| {
            ext.conflict(
                "extension.kind",
                "kind",
                format!(
                    "extends kind {name}, which this portal doesn't declare; include the package \
                     that owns {name} before extending it"
                ),
            )
        })?;
    if RESERVED.contains(&ns) {
        return Err(ext.conflict(
            "extension.reserved",
            "namespace",
            format!(
                "namespace {ns} is reserved: entity.{ns} already means something in CEL. Choose \
                 another namespace"
            ),
        ));
    }
    let kind = &kinds[ki];
    let kind_owner = owner_label(str_at(kind, "owner"));
    if kind.get("extensible").and_then(Value::as_bool) == Some(false) {
        return Err(ext.conflict(
            "extension.closed",
            "kind",
            format!(
                "kind {name} is closed to extensions (extensible: false, owned by {kind_owner}); \
                 ask its owner to add the field, or declare your own kind"
            ),
        ));
    }
    if kind.get("fields").and_then(|f| f.get(ns)).is_some() {
        return Err(ext.conflict(
            "extension.namespace",
            "namespace",
            format!(
                "namespace {ns} would shadow field {name}.{ns}, owned by {kind_owner}; choose \
                 another namespace"
            ),
        ));
    }
    if let Some((_, _, other_owner, other)) = claimed
        .iter()
        .find(|(k, n, o, _)| *k == ki && n == ns && *o != ext.owner)
    {
        return Err(ext.conflict(
            "extension.namespace",
            "namespace",
            format!(
                "{} and {} both extend {name} with namespace {ns} (kindExtensions/{other} and \
                 kindExtensions/{}); a namespace has one owner, so rename one or agree to move it \
                 into one package",
                owner_label(other_owner.as_deref()),
                owner_label(ext.owner.as_deref()),
                ext.index,
            ),
        ));
    }
    Ok(ki)
}

/// Add the extension's fields as `<namespace>.<field>`, each marked with its namespace and owner.
/// Returns (field, folded name) for each field added.
fn add_fields(kind: &mut Value, ext: &Ext, conflicts: &mut Vec<Conflict>) -> Vec<(String, String)> {
    let fields = ext
        .value
        .get("fields")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let Some(kind_fields) = kind.as_object_mut().and_then(|k| {
        k.entry("fields")
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
    }) else {
        return Vec::new();
    };
    let mut added = Vec::new();
    for (name, spec) in fields {
        let folded = format!("{}{SEPARATOR}{name}", ext.ns);
        if kind_fields.contains_key(&folded) {
            conflicts.push(ext.conflict(
                "extension.field",
                &format!("fields/{name}"),
                format!(
                    "{}.{folded} is declared twice by {}; declare each field once",
                    ext.kind,
                    owner_label(ext.owner.as_deref())
                ),
            ));
            continue;
        }
        let mut spec = spec.as_object().cloned().unwrap_or_default();
        spec.insert("namespace".into(), ext.ns.into());
        if let Some(o) = &ext.owner {
            spec.insert("owner".into(), o.clone().into());
        }
        kind_fields.insert(folded.clone(), Value::Object(spec));
        added.push((name, folded));
    }
    added
}

/// Add the extension's relations to the kind. A relation keeps its name, so it may not shadow one
/// the kind or another extension already declares. Returns the names of those added.
fn add_relations(kind: &mut Value, ext: &Ext, conflicts: &mut Vec<Conflict>) -> Vec<String> {
    let mut added = Vec::new();
    let Some(relations) = ext.value.get("relations").and_then(Value::as_object) else {
        return added;
    };
    let Some(kind_relations) = kind.as_object_mut().and_then(|k| {
        k.entry("relations")
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
    }) else {
        return added;
    };
    for (name, spec) in relations {
        if kind_relations.contains_key(name) {
            conflicts.push(ext.conflict(
                "extension.relation",
                &format!("relations/{name}"),
                format!(
                    "{}.{name} is already a relation of {}; {} must name its relation differently",
                    ext.kind,
                    ext.kind,
                    owner_label(ext.owner.as_deref())
                ),
            ));
            continue;
        }
        kind_relations.insert(name.clone(), spec.clone());
        added.push(name.clone());
    }
    added
}

/// Where the extension's map rules are about to land in the kind's `map`, each with the index it
/// was written at: a rule over every connector entry has become several by now.
fn rule_places(kind: &Value, ext: &Ext) -> Vec<(usize, usize)> {
    let rules = |v: &Value| v.get("map").and_then(Value::as_array).map_or(0, Vec::len);
    let start = rules(kind);
    (0..rules(ext.value))
        .map(|i| {
            let authored = ext.value["map"][i][crate::entries::AT].as_u64();
            (start + i, authored.map_or(i, |at| at as usize))
        })
        .collect()
}

/// Append the extension's map rules, tagged with its namespace so derive prefixes what they set.
/// Returns their source labels in order, for default precedence.
fn add_rules(kind: &mut Value, ext: &Ext) -> Vec<Value> {
    let rules: Vec<Value> = ext
        .value
        .get("map")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|mut r| {
            if let Some(o) = r.as_object_mut() {
                o.insert("namespace".into(), ext.ns.into());
            }
            r
        })
        .collect();
    let mut labels: Vec<Value> = Vec::new();
    for r in &rules {
        let label = str_at(r, "source").map(str::to_owned).unwrap_or_else(|| {
            let from = str_at(r, "from").unwrap_or_default();
            format!("connector:{}", from.split('/').next().unwrap_or_default())
        });
        if !labels.iter().any(|l| l.as_str() == Some(label.as_str())) {
            labels.push(label.into());
        }
    }
    if let (false, Some(kind)) = (rules.is_empty(), kind.as_object_mut()) {
        match kind
            .entry("map")
            .or_insert_with(|| Value::Array(Vec::new()))
        {
            Value::Array(a) => a.extend(rules),
            other => *other = Value::Array(rules),
        }
    }
    labels
}

/// An extension's `sources` must name fields it declares, and sources its own map rules produce
/// (or `native`). Otherwise the precedence is silently ignored, or points at a connector whose
/// rules never set the extension's fields, so the field would stay empty.
fn check_sources(ext: &Ext, labels: &[Value], conflicts: &mut Vec<Conflict>) {
    let Some(own) = ext.value.get("sources") else {
        return;
    };
    let declared = ext.value.get("fields").and_then(Value::as_object);
    if let Some(default) = own.get("default") {
        check_provided(ext, labels, "sources/default", default, conflicts);
    }
    for (field, list) in own
        .get("fields")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if declared.is_none_or(|d| !d.contains_key(field)) {
            let names = declared.map_or_else(String::new, |d| {
                d.keys().cloned().collect::<Vec<_>>().join(", ")
            });
            conflicts.push(ext.conflict(
                "extension.sources-field",
                &format!("sources/fields/{field}"),
                format!(
                    "sources for {field}, which the {} extension doesn't declare (declared: {names})",
                    ext.ns
                ),
            ));
        } else {
            check_provided(
                ext,
                labels,
                &format!("sources/fields/{field}"),
                list,
                conflicts,
            );
        }
    }
}

/// Each source in `list` must be `native` or read by one of the extension's own map rules.
fn check_provided(ext: &Ext, labels: &[Value], at: &str, list: &Value, out: &mut Vec<Conflict>) {
    for source in list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if source == "native" || labels.iter().any(|l| l.as_str() == Some(source)) {
            continue;
        }
        out.push(ext.conflict(
            "extension.source",
            at,
            format!(
                "source {source} is read by none of the {} extension's map rules, so its fields \
                 would stay empty; name a source its rules provide, or native",
                ext.ns
            ),
        ));
    }
}

/// Set each added field's precedence: the extension's own `sources`, else its map rules in order,
/// else native.
fn add_sources(kind: &mut Value, ext: &Ext, added: &[(String, String)], labels: Vec<Value>) {
    let own = ext.value.get("sources");
    let default: Vec<Value> = own
        .and_then(|s| s.get("default"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or(labels);
    let per_field = own
        .and_then(|s| s.get("fields"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let Some(by_field) = kind
        .as_object_mut()
        .map(|k| {
            k.entry("sources")
                .or_insert_with(|| serde_json::json!({"default": []}))
        })
        .and_then(Value::as_object_mut)
        .and_then(|s| {
            s.entry("fields")
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()
        })
    else {
        return;
    };
    for (name, folded) in added {
        let order = per_field
            .get(name)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_else(|| default.clone());
        let order = if order.is_empty() {
            vec![Value::from("native")]
        } else {
            order
        };
        by_field.insert(folded.clone(), Value::Array(order));
    }
}

/// Put `value` at a possibly namespaced field name: `ci.pipeline` lands in `fields.ci.pipeline`.
pub fn put(fields: &mut Map<String, Value>, name: &str, value: Value) {
    match name.split_once(SEPARATOR) {
        Some((ns, rest)) => {
            let slot = fields
                .entry(ns.to_owned())
                .or_insert_with(|| Value::Object(Map::new()));
            if !slot.is_object() {
                *slot = Value::Object(Map::new());
            }
            if let Some(inner) = slot.as_object_mut() {
                inner.insert(rest.to_owned(), value);
            }
        }
        None => {
            fields.insert(name.to_owned(), value);
        }
    }
}

/// Read a possibly namespaced field.
pub fn get<'a>(fields: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    match name.split_once(SEPARATOR) {
        Some((ns, rest)) => fields.get(ns).and_then(|v| v.get(rest)),
        None => fields.get(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn base() -> Value {
        json!({
            "kinds": [{
                "name": "Service", "owner": "group:catalog",
                "identityFrom": ["connector:inv"],
                "fields": {"title": {"type": "string"}},
                "sources": {"default": ["connector:inv"]},
                "map": [{"from": "inv/service", "id": "record.id", "set": "{'title': record.name}"}]
            }]
        })
    }

    #[test]
    fn two_teams_extend_one_kind_independently() {
        let mut doc = base();
        doc["kindExtensions"] = json!([
            {"kind": "Service", "namespace": "ci", "owner": "group:ci",
             "fields": {"coverage": {"type": "number"}},
             "map": [{"from": "ci/pipeline", "id": "record.service", "set": "{'coverage': record.cov}"}]},
            {"kind": "Service", "namespace": "quality", "owner": "group:qa",
             "fields": {"coverage": {"type": "number"}}}
        ]);
        assert!(fold(&mut doc).conflicts.is_empty());
        let fields = &doc["kinds"][0]["fields"];
        assert_eq!(fields["ci.coverage"]["owner"], "group:ci");
        assert_eq!(fields["quality.coverage"]["namespace"], "quality");
        assert_eq!(doc["kinds"][0]["map"][1]["namespace"], "ci");
        assert_eq!(
            doc["kinds"][0]["sources"]["fields"]["ci.coverage"],
            json!(["connector:ci"])
        );
        assert_eq!(
            doc["kinds"][0]["sources"]["fields"]["quality.coverage"],
            json!(["native"])
        );
    }

    #[test]
    fn same_namespace_from_two_owners_is_a_conflict_naming_both() {
        let mut doc = base();
        doc["kindExtensions"] = json!([
            {"kind": "Service", "namespace": "ci", "owner": "group:ci", "fields": {"a": {"type": "string"}}},
            {"kind": "Service", "namespace": "ci", "owner": "group:startup", "fields": {"b": {"type": "string"}}}
        ]);
        let c = fold(&mut doc).conflicts;
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].code, "extension.namespace");
        assert!(c[0].message.contains("group:ci") && c[0].message.contains("group:startup"));
        assert!(doc["kinds"][0]["fields"].get("ci.b").is_none());
    }

    #[test]
    fn same_owner_can_extend_a_namespace_from_two_files() {
        let mut doc = base();
        doc["kindExtensions"] = json!([
            {"kind": "Service", "namespace": "ci", "owner": "group:ci", "fields": {"a": {"type": "string"}}},
            {"kind": "Service", "namespace": "ci", "owner": "group:ci", "fields": {"b": {"type": "string"}}}
        ]);
        assert!(fold(&mut doc).conflicts.is_empty());
        assert!(doc["kinds"][0]["fields"].get("ci.b").is_some());
    }

    #[test]
    fn closed_kinds_unknown_kinds_and_shadowing_are_reported() {
        let mut doc = base();
        doc["kinds"][0]["extensible"] = json!(false);
        doc["kindExtensions"] = json!([{"kind": "Service", "namespace": "ci", "fields": {}}]);
        assert_eq!(fold(&mut doc).conflicts[0].code, "extension.closed");

        let mut doc = base();
        doc["kindExtensions"] = json!([
            {"kind": "Component", "namespace": "ci", "fields": {}},
            {"kind": "Service", "namespace": "title", "fields": {}}
        ]);
        let codes: Vec<_> = fold(&mut doc).conflicts.iter().map(|c| c.code).collect();
        assert_eq!(codes, ["extension.kind", "extension.namespace"]);
    }

    #[test]
    fn put_and_get_nest_namespaced_fields() {
        let mut m = Map::new();
        put(&mut m, "title", json!("x"));
        put(&mut m, "ci.coverage", json!(0.8));
        put(&mut m, "ci.pipeline", json!("main"));
        assert_eq!(
            Value::Object(m.clone()),
            json!({"title": "x", "ci": {"coverage": 0.8, "pipeline": "main"}})
        );
        assert_eq!(get(&m, "ci.pipeline"), Some(&json!("main")));
    }
}
