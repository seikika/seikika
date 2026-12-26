//! Cross-kind contracts are checked on the resolved manifest. Resolving a contract never changes
//! an entity's identity, observations, field provenance or visibility.

use super::Checker;
use crate::manifest::{EntityTrait, Field, Kind, Manifest, TraitField};
use seikika_expr::analysis::{Analysis, analyse};
use std::collections::{BTreeMap, BTreeSet};

impl Checker {
    pub(super) fn traits(&mut self, manifest: &Manifest, kinds: &BTreeMap<&str, usize>) {
        self.duplicates(
            "trait",
            "/traits",
            manifest.traits.iter().map(|t| t.name.as_str()),
        );
        let traits: BTreeMap<_, _> = manifest
            .traits
            .iter()
            .map(|t| (t.name.as_str(), t))
            .collect();
        for (i, contract) in manifest.traits.iter().enumerate() {
            if kinds.contains_key(contract.name.as_str()) {
                self.push("trait.name", format!("/traits/{i}/name"), format!(
                    "{} is already a concrete kind; choose a distinct name for the shared contract", contract.name));
            }
            for (name, field) in &contract.fields {
                if let Some(target) = &field.to
                    && !kinds.contains_key(target.as_str())
                {
                    self.push(
                        "xref.kind",
                        format!("/traits/{i}/fields/{name}/to"),
                        format!(
                            "trait {} field {name} references unknown kind {target}",
                            contract.name
                        ),
                    );
                }
            }
        }
        for (i, kind) in manifest.kinds.iter().enumerate() {
            for (j, name) in kind.implements.iter().enumerate() {
                let path = format!("/kinds/{i}/implements/{j}");
                let Some(contract) = traits.get(name.as_str()) else {
                    self.push(
                        "xref.trait",
                        path,
                        format!("kind {} implements unknown trait {name}", kind.name),
                    );
                    continue;
                };
                for (field, required) in &contract.fields {
                    let Some(actual) = kind.fields.get(field) else {
                        self.push("trait.field", path.clone(), format!(
                            "{} implements {name} but is missing the declared field {field}; declare and map it on {}", kind.name, kind.name));
                        continue;
                    };
                    if !compatible(required, actual) {
                        self.push("trait.type", format!("/kinds/{i}/fields/{field}"), format!(
                            "{}.{field} does not implement {name}.{field}: expected {}, found {}",
                            kind.name, signature(&required.ty, &required.to, &required.items, &required.values, &required.unit),
                            signature(&actual.ty, &actual.to, &actual.items, &actual.values, &actual.unit)));
                    }
                }
            }
        }
        for (i, card) in manifest.scorecards.iter().enumerate() {
            let Some(name) = &card.target_trait else {
                continue;
            };
            if !traits.contains_key(name.as_str()) {
                self.push(
                    "xref.trait",
                    format!("/scorecards/{i}/trait"),
                    format!("scorecard {} targets unknown trait {name}", card.name),
                );
            } else if !manifest.kinds.iter().any(|kind| card.targets_kind(kind)) {
                self.push(
                    "trait.no-implementers",
                    format!("/scorecards/{i}/trait"),
                    format!(
                        "scorecard {} targets {name}, but no kind declares implements: [{name}]",
                        card.name
                    ),
                );
            }
        }
    }

    /// A shared score must keep the inputs private on every implementing kind. A field can
    /// have different facets on different kinds even when its type and meaning are identical.
    pub(super) fn trait_visibility(
        &mut self,
        manifest: &Manifest,
        contract: &EntityTrait,
        pointer: &str,
        analysis: &Analysis,
    ) {
        let Some(index) = pointer
            .strip_prefix("/scorecards/")
            .and_then(|rest| rest.split('/').next()?.parse::<usize>().ok())
        else {
            return;
        };
        let card = &manifest.scorecards[index];
        let mut required = Facet::Public;
        let mut origin = String::new();
        if analysis.identifiers.contains("cards") || analysis.identifiers.contains("executionGaps")
        {
            required = Facet::Operator;
            origin = if analysis.identifiers.contains("cards") {
                "cross-entity score summaries in cards"
            } else {
                "execution coverage in executionGaps"
            }
            .into();
        } else {
            let fields = contract.fields.keys().filter(|name| {
                analysis.value_identifiers.contains("entity") || analysis.fields.contains(name)
            });
            for field in fields {
                for kind in manifest.kinds.iter().filter(|k| card.targets_kind(k)) {
                    let level = field_visibility(kind, field, &mut BTreeSet::new());
                    if level > required {
                        required = level;
                        origin = format!("{}.{}", kind.name, field);
                    }
                }
            }
        }
        let parts: &[&str] = if pointer.ends_with("/evidence") {
            &["details"]
        } else {
            &["summary", "details"]
        };
        for part in parts {
            if Facet::read(Some(card.facet(part))) < required {
                self.push(
                    "trait.facet",
                    pointer.to_owned(),
                    format!(
                        "{} reads {origin}, which requires {} access. Set facets.{part} to {} or use a public observation",
                        card.name, required.name(), required.name()
                    ),
                );
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Facet {
    Public,
    Owner,
    Operator,
}

impl Facet {
    fn read(facet: Option<&str>) -> Self {
        match facet {
            None | Some("public") => Self::Public,
            Some("operator") => Self::Operator,
            Some(_) => Self::Owner,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Owner => "owner",
            Self::Operator => "operator",
        }
    }
}

fn field_visibility(kind: &Kind, name: &str, visiting: &mut BTreeSet<String>) -> Facet {
    let Some(field) = kind.fields.get(name) else {
        return Facet::Public;
    };
    let own = Facet::read(field.facet.as_deref());
    if own == Facet::Operator || !visiting.insert(name.to_owned()) {
        return own;
    }
    let from = if let Some(authority) = &field.authority {
        let claim = field_visibility(kind, &authority.claim, visiting);
        claim.max(field_visibility(kind, &authority.rules, visiting))
    } else if let Some(analysis) = field
        .computed
        .as_deref()
        .and_then(|source| analyse(source).ok())
    {
        if analysis.identifiers.contains("inbound") || analysis.identifiers.contains("paths") {
            Facet::Operator
        } else {
            kind.fields
                .keys()
                .filter(|source| {
                    analysis.value_identifiers.contains("entity")
                        || analysis.fields.contains(source)
                        || source.split_once(crate::extend::SEPARATOR).is_some_and(
                            |(namespace, _)| analysis.fields.iter().any(|f| f == namespace),
                        )
                })
                .map(|source| field_visibility(kind, source, visiting))
                .max()
                .unwrap_or(Facet::Public)
        }
    } else {
        Facet::Public
    };
    visiting.remove(name);
    own.max(from)
}

fn compatible(required: &TraitField, actual: &Field) -> bool {
    required.ty == actual.ty
        && required.to == actual.to
        && required.items == actual.items
        && as_set(&required.values) == as_set(&actual.values)
        && required.unit == actual.unit
}

fn as_set(values: &Option<Vec<String>>) -> Option<BTreeSet<&String>> {
    values.as_ref().map(|values| values.iter().collect())
}

fn signature(
    ty: &str,
    to: &Option<String>,
    items: &Option<String>,
    values: &Option<Vec<String>>,
    unit: &Option<String>,
) -> String {
    let mut result = ty.to_owned();
    if let Some(target) = to {
        result.push_str(&format!(" to {target}"));
    }
    if let Some(items) = items {
        result.push_str(&format!(" of {items}"));
    }
    if let Some(values) = values {
        result.push_str(&format!(" choices {values:?}"));
    }
    if let Some(unit) = unit {
        result.push_str(&format!(" in {unit}"));
    }
    result
}

/// A shared rule must keep working when a new kind implements the contract.
pub(super) fn undeclared(
    contract: &EntityTrait,
    analysis: &seikika_expr::analysis::Analysis,
) -> Vec<String> {
    analysis
        .fields
        .iter()
        .filter(|name| name.as_str() != "id" && !contract.fields.contains_key(*name))
        .map(|name| {
            format!(
                "reads entity.{name}, but trait {} declares no field {name}",
                contract.name
            )
        })
        .collect()
}
