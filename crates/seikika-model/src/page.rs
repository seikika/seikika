//! Page specs: the sections and blocks an entity page shows (entity-pages.md §4).
//!
//! Templates are written in the same YAML operators write and ship with Seikika. The report
//! carries them as `pageTemplates`, so every reader lays out the page the same way.

use crate::manifest::Kind;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The templates that ship with Seikika, by name, as YAML.
const TEMPLATES: &[(&str, &str)] = &[("guide", include_str!("../pages/guide.yaml"))];

/// The blocks the built-in pages use. A page spec may name only these, or an extension block
/// (a name containing `/`).
pub const BLOCKS: &[&str] = &[
    "about",
    "facts",
    "standings",
    "next-steps",
    "relations",
    "context",
    "location",
    "actions",
    "fields",
];

/// The template every kind uses until its display chooses another.
pub const DEFAULT_TEMPLATE: &str = "guide";

/// Every template, parsed.
pub fn templates() -> Map<String, Value> {
    TEMPLATES
        .iter()
        .map(|(name, yaml)| {
            let spec: Value =
                serde_norway::from_str(yaml).expect("built-in page templates are valid YAML");
            ((*name).to_owned(), spec)
        })
        .collect()
}

/// The block names a page spec uses, in order.
pub fn block_names(spec: &Value) -> Vec<String> {
    spec["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|s| s["blocks"].as_array().into_iter().flatten())
        .filter_map(|b| b.as_object()?.keys().next().cloned())
        .collect()
}

/// The section ids a page spec has, in order.
pub fn section_ids(spec: &Value) -> Vec<String> {
    spec["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| Some(s["id"].as_str()?.to_owned()))
        .collect()
}

/// A kind's page with its display keys applied, and which key set each part.
#[derive(Debug, Clone)]
pub struct Resolved {
    /// The page spec readers lay out: `template` and `sections`, each block with its parameters.
    pub page: Value,
    /// For each JSON pointer into `page` that a display key set, the key's pointer inside the
    /// kind's `display` (`questions/what`). Everything else comes from the template.
    pub set_by: BTreeMap<String, String>,
    /// Sections the kind hides, with the `hide` entry that hid each.
    pub hidden: Vec<(String, String)>,
}

/// Apply a kind's light display keys to its template: `questions` reword sections, `hide` drops
/// them, `about` and `relations` become the parameters of the blocks that show them. An unknown
/// template falls back to the default (`seikika validate` rejects it).
pub fn resolve(kind: &Kind) -> Resolved {
    let display = kind.display.clone().unwrap_or_default();
    let mut templates = templates();
    let chosen = display
        .template
        .clone()
        .filter(|t| templates.contains_key(t))
        .unwrap_or_else(|| DEFAULT_TEMPLATE.to_owned());
    let spec = templates.remove(&chosen).unwrap_or(Value::Null);
    let mut set_by = BTreeMap::new();
    if display.template.is_some() {
        set_by.insert("/template".to_owned(), "template".to_owned());
    }
    let mut hidden = Vec::new();
    let mut sections = Vec::new();
    for section in spec["sections"].as_array().into_iter().flatten() {
        let id = section["id"].as_str().unwrap_or_default();
        if let Some(i) = display.hide.iter().position(|h| h == id) {
            hidden.push((id.to_owned(), format!("hide/{i}")));
            continue;
        }
        let at = format!("/sections/{}", sections.len());
        let mut section = section.clone();
        if let Some(q) = display.questions.get(id) {
            section["question"] = json!(q);
            set_by.insert(format!("{at}/question"), format!("questions/{id}"));
        }
        for (bi, block) in section["blocks"]
            .as_array_mut()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let Some((name, params)) = block.as_object_mut().and_then(|b| b.iter_mut().next())
            else {
                continue;
            };
            let set = match name.as_str() {
                "about" => display.about.as_ref().map(|a| ("about", json!(a))),
                "relations" if !display.relations.is_empty() => {
                    Some(("relations", json!({"labels": display.relations})))
                }
                _ => None,
            };
            if let Some((key, value)) = set {
                if let (Some(p), Some(v)) = (params.as_object_mut(), value.as_object()) {
                    p.extend(v.clone());
                }
                set_by.insert(format!("{at}/blocks/{bi}/{name}"), key.to_owned());
            }
        }
        sections.push(section);
    }
    Resolved {
        page: json!({"template": chosen, "sections": sections}),
        set_by,
        hidden,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_parse_and_use_known_blocks() {
        let all = templates();
        assert!(all.contains_key(DEFAULT_TEMPLATE));
        for (name, spec) in &all {
            let blocks = block_names(spec);
            assert!(!blocks.is_empty(), "{name} has no blocks");
            for b in blocks {
                assert!(
                    BLOCKS.contains(&b.as_str()),
                    "{name} uses unknown block {b}"
                );
            }
        }
    }

    #[test]
    fn templates_match_the_page_schema() {
        use crate::schema;
        for (name, spec) in templates() {
            assert_eq!(
                schema::errors(schema::page_spec(), &spec),
                Vec::<(String, String)>::new(),
                "{name}"
            );
        }
        let bad = serde_json::json!({"sections": [{"id": "x", "blocks": [{"a": {}, "b": {}}]}]});
        assert!(
            !schema::page_spec().is_valid(&bad),
            "a block is a one-key map"
        );
    }
}
