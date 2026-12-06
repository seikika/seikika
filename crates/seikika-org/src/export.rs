//! Write a scenario's tree out as an ordinary checkout, for the full CLI.
//!
//! The scenario root becomes `<out>/.seikika`, each child portal `<parent dir>/<key>/.seikika`,
//! declared as a component of its parent. Each package becomes a real package directory under
//! `<out>/packages/`, included by path, so the package loader does the merge the harness does in
//! memory. Each portal's records become `fixtures/<connector>.ndjson` record messages, so
//! `seikika report --tree --fixtures` replays exactly what the harness evaluated.
//!
//! Keeping file IO out of `lib.rs` keeps the harness usable in the browser; this module only
//! returns the files to write.

use crate::scenario::Scenario;
use crate::{document, inputs, source_path, tree_order};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The directory a package key is written to: `ci@2` → `ci-v2`.
pub fn package_dir(key: &str) -> String {
    key.replace('@', "-v")
}

/// Files to write, as (path relative to the checkout, contents).
pub type Files = Vec<(String, String)>;

/// One portal's place in the exported checkout.
#[derive(Debug, Clone)]
pub struct Placed {
    /// The portal key.
    pub key: String,
    /// Source path below the root (`""` for the root).
    pub source: String,
    /// Working directory relative to the checkout (`""` for the root).
    pub directory: String,
}

/// The files of the checkout for `root`'s tree, as (relative path, contents), and where each
/// portal landed.
pub fn files(s: &Scenario, root: &str) -> Result<(Files, Vec<Placed>), String> {
    if !s.portals.contains_key(root) {
        return Err(format!("no portal {root}"));
    }
    let mut out = Vec::new();
    let mut placed = Vec::new();
    let mut used = BTreeSet::new();
    for key in tree_order(s) {
        let Some(source) = source_path(s, root, &key) else {
            continue;
        };
        let manifest_dir = if source.is_empty() {
            ".seikika".to_owned()
        } else {
            format!("{source}/.seikika")
        };
        let spec = &s.portals[&key];
        used.extend(spec.include.iter().cloned());
        out.push(manifest(s, &key, &manifest_dir)?);
        out.extend(fixtures(s, &key, &manifest_dir)?);
        placed.push(Placed {
            key: key.clone(),
            directory: source.clone(),
            source,
        });
    }
    for key in &used {
        out.extend(package(s, key)?);
    }
    Ok((out, placed))
}

fn yaml(v: &Value) -> Result<String, String> {
    serde_norway::to_string(v).map_err(|e| e.to_string())
}

/// The portal's own fragment and federation block (components included), with its packages
/// included by path rather than merged.
fn manifest(s: &Scenario, key: &str, manifest_dir: &str) -> Result<(String, String), String> {
    let spec = &s.portals[key];
    let up = "../".repeat(manifest_dir.matches('/').count() + 1);
    let own_only = crate::scenario::PortalSpec {
        include: vec![],
        ..spec.clone()
    };
    let (mut doc, errors) = document(s, key, &own_only);
    if !errors.is_empty() {
        return Err(format!("{key}: {}", errors.join("; ")));
    }
    let includes: Vec<Value> = spec
        .include
        .iter()
        .map(|i| json!({"package": format!("{up}packages/{}", package_dir(i))}))
        .collect();
    if !includes.is_empty() {
        doc["include"] = includes.into();
    }
    Ok((format!("{manifest_dir}/seikika.yaml"), yaml(&doc)?))
}

/// The records the harness evaluates for this portal, as one fixture file per connector.
fn fixtures(s: &Scenario, key: &str, manifest_dir: &str) -> Result<Files, String> {
    let spec = &s.portals[key];
    let (full, _) = document(s, key, spec);
    let mut by_connector: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let snapshot = inputs(s, spec, &full);
    for r in &snapshot.records {
        let msg =
            json!({"type": "record", "kind": r.kind, "externalId": r.external_id, "data": r.data});
        by_connector
            .entry(r.connector.as_str())
            .or_default()
            .push(serde_json::to_string(&msg).map_err(|e| e.to_string())?);
    }
    Ok(by_connector
        .into_iter()
        .map(|(c, lines)| {
            (
                format!("{manifest_dir}/fixtures/{c}.ndjson"),
                lines.join("\n") + "\n",
            )
        })
        .collect())
}

/// A package directory: its metadata and one fragment with owners filled in.
fn package(s: &Scenario, key: &str) -> Result<Files, String> {
    let p = &s.packages[key];
    let meta = json!({
        "apiVersion": "seikika.com/package/v0",
        "name": p.name.clone().unwrap_or_else(|| package_dir(key)),
        "version": p.version,
        "description": p.description,
    });
    let dir = format!("packages/{}", package_dir(key));
    Ok(vec![
        (format!("{dir}/seikika-package.yaml"), yaml(&meta)?),
        (
            format!("{dir}/fragments/standards.yaml"),
            yaml(&crate::own(&p.manifest, &p.owner))?,
        ),
    ])
}
