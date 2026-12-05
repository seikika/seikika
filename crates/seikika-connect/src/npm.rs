//! npm manifests (`package.json`), read the same way from a checkout and through a forge.

use serde_json::Value;

/// The manifest's dependency sections, in the order `requirements` reads them.
pub const DEPENDENCY_SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

/// Every dependency as `name@spec` across [`DEPENDENCY_SECTIONS`], sorted: the `requirements`
/// field of a `package-json` record.
///
/// # Examples
///
/// ```
/// let pkg = serde_json::json!({"dependencies": {"vue": "^3.5.0"}, "devDependencies": {"eslint": "catalog:"}});
/// assert_eq!(seikika_connect::npm::requirements(&pkg), ["eslint@catalog:", "vue@^3.5.0"]);
/// ```
pub fn requirements(pkg: &Value) -> Vec<String> {
    let mut all: Vec<String> = DEPENDENCY_SECTIONS
        .iter()
        .filter_map(|section| pkg[*section].as_object())
        .flatten()
        .map(|(name, spec)| format!("{name}@{}", spec.as_str().unwrap_or("")))
        .collect();
    all.sort();
    all
}
