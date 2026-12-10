//! Port representations of a single caller's authorized Seikika catalog.

use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub kinds: BTreeMap<String, Native>,
    #[serde(default)]
    pub include_imports: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Native {
    pub blueprint: String,
    #[serde(default)]
    pub properties: Map<String, Value>,
    #[serde(default)]
    pub relations: BTreeMap<String, Relation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Relation {
    target: String,
    #[serde(default)]
    many: bool,
}

pub type Entities = BTreeMap<String, BTreeMap<String, Value>>;

pub struct Catalog {
    pub blueprints: BTreeMap<String, Value>,
    pub entities: Entities,
}

fn visible(value: &Value) -> bool {
    !(value["redacted"] == true && value.get("requires").is_some())
}

pub fn hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn imported(installation: &str, blueprint: &str) -> String {
    // '$' identifies Port's system blueprints. Give them ordinary federated identifiers.
    let prefixed = format!("{installation}__{blueprint}");
    if valid_blueprint(&prefixed) && !blueprint.starts_with("encoded_") {
        prefixed
    } else {
        format!("{installation}__encoded_{}", hash(blueprint))
    }
}

fn valid_blueprint(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '@' | '_' | '=' | '-'))
}

impl Config {
    pub fn validate(&self) -> Result<(), String> {
        let names = self
            .kinds
            .values()
            .map(|k| k.blueprint.as_str())
            .collect::<BTreeSet<_>>();
        if names.len() != self.kinds.len()
            || names
                .iter()
                .any(|n| !valid_blueprint(n) || n.contains("__"))
        {
            return Err(
                "native Port blueprint IDs must be unique and valid and may not contain '__'"
                    .into(),
            );
        }
        for mapping in self.kinds.values() {
            if mapping
                .relations
                .values()
                .any(|r| !names.contains(r.target.as_str()))
                || mapping.properties.values().any(|p| !p.is_object())
            {
                return Err("Port projection relations must name configured blueprints and properties must be objects".into());
            }
        }
        Ok(())
    }
}

impl Catalog {
    pub fn build(config: &Config, items: &[Value]) -> Self {
        let mut blueprints = BTreeMap::new();
        let mut imported_origins = BTreeMap::new();
        let mut entities = Entities::new();
        let native_ids: BTreeMap<&str, &Native> = items
            .iter()
            .filter_map(|item| {
                Some((
                    item["id"].as_str()?,
                    config.kinds.get(item["kind"].as_str()?)?,
                ))
            })
            .collect();
        let imports: BTreeSet<(&str, &str, &str)> = items
            .iter()
            .filter_map(|item| {
                let f = &item["fields"];
                (config.include_imports && item["kind"] == "PortEntity").then_some(())?;
                Some((
                    f["portInstallation"].as_str()?,
                    f["portBlueprint"].as_str()?,
                    f["portIdentifier"].as_str()?,
                ))
            })
            .collect();

        for item in items {
            let fields = &item["fields"];
            let Some(id) = item["id"].as_str() else {
                continue;
            };
            let Some(kind) = item["kind"].as_str() else {
                continue;
            };
            if let Some(mapping) = native_ids.get(id) {
                let blueprint = &mapping.blueprint;
                blueprints
                    .entry(blueprint.clone())
                    .or_insert_with(|| native_blueprint(kind, mapping));
                let relations: Map<String, Value> = mapping
                    .relations
                    .iter()
                    .map(|(name, relation)| {
                        let ids: Vec<Value> = item["outbound"][name]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .filter(|t| {
                                native_ids
                                    .get(t)
                                    .is_some_and(|m| m.blueprint == relation.target)
                            })
                            .map(|id| json!(native_entity_id(id)))
                            .collect();
                        (name.clone(), cardinality(ids, relation.many))
                    })
                    .collect();
                let properties: Map<String, Value> = mapping
                    .properties
                    .keys()
                    .filter_map(|key| {
                        fields
                            .get(key)
                            .filter(|v| visible(v))
                            .map(|v| (key.clone(), v.clone()))
                    })
                    .collect();
                let id = native_entity_id(id);
                let entity = json!({"identifier": id, "blueprint": blueprint,
                    "title": fields["title"].as_str().unwrap_or(&id), "properties": properties, "relations": relations});
                entities
                    .entry(blueprint.clone())
                    .or_default()
                    .insert(id, entity);
            }
            if config.include_imports
                && kind == "PortBlueprint"
                && let (Some(install), Some(original), Some(definition)) = (
                    fields["portInstallation"].as_str(),
                    fields["portIdentifier"].as_str(),
                    fields["definition"]
                        .as_object()
                        .filter(|d| visible(&Value::Object((*d).clone()))),
                )
            {
                let blueprint = imported(install, original);
                let mut data = definition.clone();
                data.insert("identifier".into(), json!(blueprint));
                // Rebase definitions as well as entity relations so Port clients can follow them.
                if let Some(relations) = data.get_mut("relations").and_then(Value::as_object_mut) {
                    for relation in relations.values_mut() {
                        if let Some(target) = relation["target"].as_str() {
                            relation["target"] = json!(imported(install, target));
                        }
                    }
                }
                imported_origins.insert(blueprint.clone(), original);
                blueprints.insert(blueprint, Value::Object(data));
            }
        }

        if config.include_imports {
            for item in items.iter().filter(|v| v["kind"] == "PortEntity") {
                let f = &item["fields"];
                let (Some(install), Some(original), Some(id)) = (
                    f["portInstallation"].as_str(),
                    f["portBlueprint"].as_str(),
                    f["portIdentifier"].as_str(),
                ) else {
                    continue;
                };
                let blueprint = imported(install, original);
                let Some(definition) = blueprints.get(&blueprint) else {
                    continue;
                };
                let mut relations = Map::new();
                for (name, relation) in f["portRelations"].as_object().into_iter().flatten() {
                    let Some(target) = definition["relations"][name]["target"].as_str() else {
                        continue;
                    };
                    let target = imported_origins.get(target).copied();
                    let ids = relation_ids(relation)
                        .filter(|id| target.is_some_and(|b| imports.contains(&(install, b, id))))
                        .map(|id| json!(id))
                        .collect();
                    relations.insert(name.clone(), cardinality(ids, relation.is_array()));
                }
                let team: Vec<&str> = relation_ids(&f["portTeams"])
                    .filter(|id| imports.contains(&(install, "$team", id)))
                    .collect();
                let properties = f["portProperties"]
                    .as_object()
                    .filter(|_| visible(&f["portProperties"]))
                    .cloned()
                    .unwrap_or_default();
                let entity = json!({"identifier": id, "blueprint": blueprint,
                    "title": f["title"].as_str().unwrap_or(id), "team": team, "properties": properties, "relations": relations});
                entities
                    .entry(blueprint)
                    .or_default()
                    .insert(id.into(), entity);
            }
        }
        Self {
            blueprints,
            entities,
        }
    }
}

fn relation_ids(value: &Value) -> impl Iterator<Item = &str> {
    value.as_str().into_iter().chain(
        value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str),
    )
}

fn cardinality(ids: Vec<Value>, many: bool) -> Value {
    if many {
        json!(ids)
    } else {
        // A scalar projection can represent exactly one distinct target. Picking the first of
        // several would publish a relationship that depends on enumeration order.
        match ids.as_slice() {
            [first, rest @ ..] if rest.iter().all(|id| id == first) => first.clone(),
            _ => Value::Null,
        }
    }
}

fn native_blueprint(kind: &str, mapping: &Native) -> Value {
    let relations: Map<String, Value> = mapping
        .relations
        .iter()
        .map(|(k, r)| {
            (
                k.clone(),
                json!({"title": k, "target": r.target, "many": r.many, "required": false}),
            )
        })
        .collect();
    json!({"identifier": mapping.blueprint, "title": kind, "schema": {"properties": mapping.properties},
        "relations": relations, "createdBy": "seikika", "updatedBy": "seikika",
        "createdAt": "1970-01-01T00:00:00Z", "updatedAt": "1970-01-01T00:00:00Z"})
}

fn native_entity_id(id: &str) -> String {
    if id.len() <= 1000
        && id.chars().all(|c| {
            c.is_alphanumeric() || matches!(c, ':' | '/' | '_' | '-' | '.' | '@' | '+' | '=' | '\\')
        })
        && !id.starts_with("seikika-hash:")
    {
        id.into()
    } else {
        format!("seikika-hash:{}", hash(id))
    }
}

#[cfg(test)]
mod cardinality_tests {
    use super::*;

    #[test]
    fn scalar_relation_exports_only_an_unambiguous_target() {
        let a = json!("service:a");
        let b = json!("service:b");
        assert_eq!(cardinality(vec![], false), Value::Null);
        assert_eq!(cardinality(vec![a.clone()], false), a);
        assert_eq!(cardinality(vec![a.clone(), a.clone()], false), a);
        assert_eq!(cardinality(vec![a.clone(), b.clone()], false), Value::Null);
        assert_eq!(cardinality(vec![b.clone(), a.clone()], false), Value::Null);
        assert_eq!(cardinality(vec![a.clone(), b.clone()], true), json!([a, b]));
    }
}
