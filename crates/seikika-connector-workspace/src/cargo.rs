//! `crate` records: one per Cargo workspace member, from `cargo metadata` and the `syn` parse in
//! [`crate::rust`].

use crate::{Workspace, rust};
use seikika_connect::facts::history;
use seikika_connect::sdk::Out;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn kinds_of(t: &Value) -> Vec<&str> {
    t["kind"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// A package's target kinds (`lib` for any library crate type, `bin`) and its entry file: the
/// library root, else the first binary's.
fn crate_targets(p: &Value) -> (BTreeSet<&str>, Option<PathBuf>) {
    let targets: Vec<&Value> = p["targets"].as_array().into_iter().flatten().collect();

    let kinds = targets
        .iter()
        .flat_map(|t| kinds_of(t))
        .filter_map(|k| {
            if library_kind(k) {
                Some("lib")
            } else {
                (k == "bin").then_some("bin")
            }
        })
        .collect();
    let entry = targets
        .iter()
        .find(|t| kinds_of(t).into_iter().any(library_kind))
        .or_else(|| targets.iter().find(|t| kinds_of(t).contains(&"bin")))
        .and_then(|t| t["src_path"].as_str())
        .map(PathBuf::from);
    (kinds, entry)
}

/// Cargo target kinds that build a library (`crate-type = ["cdylib", "rlib"]` lists two).
fn library_kind(kind: &str) -> bool {
    matches!(
        kind,
        "lib" | "rlib" | "dylib" | "cdylib" | "staticlib" | "proc-macro"
    )
}

impl Workspace {
    pub(crate) fn cargo_metadata(&self) -> Result<Value, String> {
        let out = std::process::Command::new("cargo")
            .args(["metadata", "--no-deps", "--format-version", "1"])
            .current_dir(&self.root)
            .output()
            .map_err(|e| format!("cargo metadata: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "cargo metadata: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata: {e}"))
    }

    /// `crate` records by crate name.
    fn crate_records(&self) -> Result<BTreeMap<String, Value>, String> {
        let meta = self.cargo_metadata()?;
        let ws_root = PathBuf::from(meta["workspace_root"].as_str().unwrap_or("."));
        let members: BTreeSet<&str> = meta["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| p["name"].as_str())
            .collect();
        let mut out = BTreeMap::new();
        for p in meta["packages"].as_array().into_iter().flatten() {
            let name = p["name"].as_str().unwrap_or_default().to_owned();
            let manifest = PathBuf::from(p["manifest_path"].as_str().unwrap_or_default());
            let dir = manifest.parent().unwrap_or(Path::new(".")).to_path_buf();
            let rel = dir
                .strip_prefix(&ws_root)
                .unwrap_or(&dir)
                .to_string_lossy()
                .into_owned();
            let (kinds, entry) = crate_targets(p);
            let deps = p["dependencies"].as_array().cloned().unwrap_or_default();
            let normal = |d: &&Value| d["kind"].is_null();
            let internal: BTreeSet<&str> = deps
                .iter()
                .filter(normal)
                .filter_map(|d| d["name"].as_str())
                .filter(|n| members.contains(n))
                .collect();
            let external = deps
                .iter()
                .filter(normal)
                .filter(|d| !d["name"].as_str().is_some_and(|n| members.contains(n)))
                .count();
            let metrics = rust::analyse(&dir, entry.as_deref(), &ws_root, &name);
            let mut rec = json!({
                "name": name,
                "path": rel,
                "description": p["description"],
                "targets": kinds,
                "dependsOn": internal,
                "externalDeps": external,
                "readme": dir.join("README.md").is_file(),
                "lastChange": history::last_change(&ws_root, &rel),
            });
            if let (Value::Object(r), Value::Object(m)) = (&mut rec, metrics) {
                r.extend(m);
            }
            out.insert(name, rec);
        }
        Ok(out)
    }

    pub(crate) fn emit_crates(
        &self,
        only: Option<&BTreeSet<String>>,
        out: &mut Out,
    ) -> Result<(), String> {
        let all = self.crate_records()?;
        for (name, rec) in &all {
            if only.is_none_or(|o| o.contains(name)) {
                out.record("crate", &format!("crate:{name}"), rec.clone());
            }
        }
        for missing in only.into_iter().flatten().filter(|n| !all.contains_key(*n)) {
            out.not_found("crate", &format!("crate:{missing}"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod library_kinds {
    #[test]
    fn every_library_crate_type_is_a_library() {
        for kind in ["lib", "rlib", "cdylib", "staticlib", "dylib", "proc-macro"] {
            assert!(super::library_kind(kind), "{kind}");
        }
        assert!(!super::library_kind("bin") && !super::library_kind("test"));
    }
}
