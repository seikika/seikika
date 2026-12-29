//! Report warnings only after Clippy has built every member of a trusted workspace.
use crate::{cargo, measure};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

pub(crate) fn run() -> Result<(), String> {
    if std::env::args_os().nth(2).is_some() {
        return Err("run seikika-facts clippy at the trusted workspace root".into());
    }
    if ["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"]
        .iter()
        .any(|key| std::env::var_os(key).is_some_and(|s| !s.is_empty()))
    {
        return Err("review custom Rust flags".into());
    }
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let flags = ["--locked", "--offline"];
    let meta = cargo::cargo_metadata(&root, &flags)?;
    if meta["workspace_root"].as_str().map(Path::new) != Some(root.as_path()) {
        return Err("expected workspace root".into());
    }
    let output = Command::new("cargo")
        .args([
            "clippy",
            "--workspace",
            "--all-targets",
            "--message-format=json",
        ])
        .args(flags)
        .output()
        .map_err(|e| format!("cargo clippy: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo clippy failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    for row in records(&meta, &root, &output.stdout)? {
        measure::record(
            "crate",
            &format!("crate:{}", row["path"].as_str().unwrap_or_default()),
            &row,
        );
    }
    Ok(())
}

fn records(meta: &Value, root: &Path, output: &[u8]) -> Result<Vec<Value>, String> {
    let members = meta["workspace_members"]
        .as_array()
        .filter(|m| !m.is_empty())
        .ok_or("empty workspace")?;
    let mut packages = BTreeMap::new();
    for pkg in meta["packages"].as_array().ok_or("missing packages")? {
        if members.contains(&pkg["id"]) {
            let path = Path::new(pkg["manifest_path"].as_str().ok_or("missing manifest")?)
                .strip_prefix(root)
                .map_err(|e| e.to_string())?;
            packages.insert(
                pkg["id"].as_str().ok_or("missing package id")?,
                (
                    path.to_string_lossy()
                        .replace(std::path::MAIN_SEPARATOR, "/"),
                    BTreeSet::new(),
                ),
            );
        }
    }
    let mut seen = BTreeSet::new();
    let mut finished = false;
    for event in serde_json::Deserializer::from_slice(output).into_iter::<Value>() {
        let event = event.map_err(|e| format!("invalid Clippy event: {e}"))?;
        finished = event["reason"] == "build-finished" && event["success"] == true;
        let Some(id) = event["package_id"].as_str() else {
            continue;
        };
        let Some((_, warnings)) = packages.get_mut(id) else {
            continue;
        };
        match event["reason"].as_str() {
            Some("compiler-artifact") => {
                seen.insert(id.to_owned());
            }
            Some("compiler-message") if event["message"]["level"] == "warning" => {
                warnings.insert(
                    event["message"]["code"]["code"]
                        .as_str()
                        .unwrap_or("compiler")
                        .to_owned(),
                );
            }
            _ => {}
        }
    }
    if seen.len() != members.len() || !finished {
        return Err("incomplete Cargo artifacts".into());
    }
    Ok(packages
        .into_values()
        .map(|(path, warnings)| json!({"path":path,"warnings":warnings}))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_every_artifact_and_a_successful_finish() {
        let meta = json!({"workspace_members":["a","b"], "packages":[
            {"id":"a","manifest_path":"repo/a/Cargo.toml"},
            {"id":"b","manifest_path":"repo/b/Cargo.toml"}]});
        let read = |events: &str| records(&meta, Path::new("repo"), events.as_bytes());
        let a = r#"{"reason":"compiler-artifact","package_id":"a"}"#;
        let b = r#"{"reason":"compiler-artifact","package_id":"b"}"#;
        let warning = r#"{"reason":"compiler-message","package_id":"a","message":{"level":"warning","code":{"code":"clippy::len_zero"}}}"#;
        let done = r#"{"reason":"build-finished","success":true}"#;
        assert!(read(&format!("{a}\n{done}")).is_err());
        assert!(read(&format!("{a}\n{b}")).is_err());
        assert!(read(&format!("{a}\n{b}\n{done}\ninvalid")).is_err());
        let rows = read(&format!("{a}\n{warning}\n{warning}\n{b}\n{done}")).unwrap();
        assert_eq!(
            rows,
            [
                json!({"path":"a/Cargo.toml","warnings":["clippy::len_zero"]}),
                json!({"path":"b/Cargo.toml","warnings":[]})
            ]
        );
    }
}
