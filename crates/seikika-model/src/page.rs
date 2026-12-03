//! Page specs: the sections and blocks an entity page shows (entity-pages.md §4).
//!
//! Templates are written in the same YAML operators write and ship with Seikika. The report
//! carries them as `pageTemplates`, so every reader lays out the page the same way.

use serde_json::{Map, Value};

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
