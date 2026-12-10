//! Verify collection contracts after package extensions and reserved kinds are resolved.

use super::Checker;
use crate::Manifest;
use crate::manifest::{CatalogCollection, EntityTrait, Field, Kind};
use serde_json::Value;
use std::collections::BTreeMap;

impl Checker {
    pub(super) fn collections(&mut self, m: &Manifest, kinds: &BTreeMap<&str, usize>) {
        self.duplicates(
            "collection",
            "/collections",
            m.collections.iter().map(|v| v.name.as_str()),
        );
        for (index, collection) in m.collections.iter().enumerate() {
            let at = format!("/collections/{index}");
            let names = collection.member_kinds(m);
            let contract = self.collection_trait(m, collection, &at, names.is_empty());
            let members = self.collection_members(m, kinds, names, &at);
            self.collection_cards(collection, &members, &at);
            for (i, name) in collection.columns.iter().enumerate() {
                self.collection_field(name, &format!("{at}/columns/{i}"), contract, &members, None);
            }
            if let Some(predicate) = &collection.predicate {
                self.collection_field(
                    &predicate.field,
                    &format!("{at}/where"),
                    contract,
                    &members,
                    Some(&predicate.equals),
                );
            }
        }
    }

    fn collection_trait<'a>(
        &mut self,
        m: &'a Manifest,
        collection: &CatalogCollection,
        at: &str,
        empty: bool,
    ) -> Option<&'a EntityTrait> {
        let name = collection.target_trait.as_ref()?;
        let declared = m.traits.iter().find(|t| t.name == *name);
        if declared.is_none() {
            self.push(
                "xref.trait",
                format!("{at}/trait"),
                format!("unknown collection trait {name}"),
            );
        } else if empty {
            self.push(
                "trait.no-implementers",
                format!("{at}/trait"),
                format!("no kind declares implements: [{name}]"),
            );
        }
        declared
    }

    fn collection_members<'a>(
        &mut self,
        m: &'a Manifest,
        kinds: &BTreeMap<&str, usize>,
        names: Vec<&str>,
        at: &str,
    ) -> Vec<&'a Kind> {
        names
            .into_iter()
            .enumerate()
            .filter_map(|(i, name)| {
                if let Some(ki) = kinds.get(name) {
                    Some(&m.kinds[*ki])
                } else {
                    self.push(
                        "xref.kind",
                        format!("{at}/kinds/{i}"),
                        format!("unknown collection kind {name}"),
                    );
                    None
                }
            })
            .collect()
    }

    fn collection_field(
        &mut self,
        name: &str,
        path: &str,
        contract: Option<&EntityTrait>,
        members: &[&Kind],
        expected: Option<&Value>,
    ) {
        if let Some(contract) = contract
            && !contract.fields.contains_key(name)
        {
            self.push(
                "xref.collection",
                path.to_owned(),
                format!(
                    "field {name} is outside the {} trait contract",
                    contract.name
                ),
            );
        }
        let mut first: Option<&Field> = None;
        for kind in members {
            let Some(field) = kind.fields.get(name) else {
                self.push(
                    "xref.collection",
                    path.to_owned(),
                    format!("{} has no shared field {name}", kind.name),
                );
                continue;
            };
            if matches!(field.ty.as_str(), "object" | "list")
                || first.is_some_and(|other| {
                    other.ty != field.ty || other.to != field.to || other.unit != field.unit
                })
            {
                self.push(
                    "xref.collection",
                    path.to_owned(),
                    format!(
                        "{name} must have one common scalar type and unit across this collection; {} declares {}",
                        kind.name, field.ty
                    ),
                );
            }
            if let Some(value) = expected
                && !valid_value(field, value)
            {
                self.push(
                    "xref.collection",
                    path.to_owned(),
                    format!(
                        "value {value} does not match {}.{name} ({})",
                        kind.name, field.ty
                    ),
                );
            }
            first.get_or_insert(field);
        }
    }

    fn collection_cards(&mut self, collection: &CatalogCollection, members: &[&Kind], at: &str) {
        for (name, cards) in &collection.cards {
            let path = format!("{at}/cards/{name}");
            let Some(kind) = members.iter().find(|k| k.name == *name) else {
                self.push(
                    "xref.collection",
                    path,
                    format!("card kind {name} is outside this collection"),
                );
                continue;
            };
            let discriminator = kind.fields.get(&cards.discriminator);
            if !discriminator.is_some_and(|f| matches!(f.ty.as_str(), "string" | "enum")) {
                self.push(
                    "xref.collection",
                    format!("{path}/discriminator"),
                    format!("{name}.{} must be a string or enum", cards.discriminator),
                );
            }
            for (tag, fields) in &cards.variants {
                if let Some(f) = discriminator
                    && f.ty == "enum"
                    && !valid_value(f, &Value::String(tag.clone()))
                {
                    self.push(
                        "xref.collection",
                        path.clone(),
                        format!("unknown {} variant {tag}", cards.discriminator),
                    );
                }
                for field in fields {
                    if !kind
                        .fields
                        .get(field)
                        .is_some_and(|f| !matches!(f.ty.as_str(), "object" | "list"))
                    {
                        self.push(
                            "xref.collection",
                            path.clone(),
                            format!("card variant {tag} requires a scalar field {name}.{field}"),
                        );
                    }
                }
            }
        }
    }
}

fn valid_value(field: &Field, v: &Value) -> bool {
    match field.ty.as_str() {
        "enum" => v.as_str().is_some_and(|s| {
            field
                .values
                .as_ref()
                .is_some_and(|values| values.iter().any(|x| x == s))
        }),
        "integer" => v.is_i64() || v.is_u64(),
        "number" => v.is_number(),
        "boolean" => v.is_boolean(),
        "string" | "ref" => v.is_string(),
        _ => false,
    }
}
