//! Manifest types, loading, JSON Schema validation and cross-reference checks
//! (docs/v1-spec.md §4, §5).
//!
//! The entry point for `seikika validate` is [`validate_portal`]: load the source (one YAML/JSON file
//! plus any `include`d files, D54), validate it against the embedded manifest schema, run the
//! cross-reference, form-subset and CEL checks, and validate fixture messages.

pub mod action_inputs;
pub mod api;
pub mod artifacts;
pub mod branding;
pub mod ci;
pub mod diagnostics;
pub mod entries;
pub mod executors;
pub mod extend;
pub mod federation;
pub mod forge;
pub mod git;
pub mod languages;
pub mod load;
pub mod manifest;
pub mod markdown;
pub mod messages;
pub mod package;
pub mod page;
pub mod rebellion;
pub mod release;
pub mod reserved;
pub mod rubrics;
pub mod schema;
pub mod sources;
pub mod standard_docs;
pub mod validate;
pub mod vocabulary;

pub use diagnostics::{Diagnostic, Report};
pub use load::{LoadError, Source};
pub use manifest::{KindRole, Manifest};
pub use validate::{validate_manifest, validate_portal, validate_source};

/// A hint for a key that is the tail of a value: in `{reason: Replaced by x, which is better.}`
/// the comma ends the value, and YAML reads `which is better.` as a key with no value.
pub fn split_value_hint(key: &str, value: &serde_json::Value) -> Option<String> {
    (value.is_null() && key.contains(char::is_whitespace)).then(|| {
        format!(
            "{key:?} looks like the rest of a value cut at a comma: quote values that contain \
             commas inside {{…}}"
        )
    })
}
