//! Reusable checkout primitives. Each invocation reads one input family.
//! Packages own their record selection, interpretation and scoring.
mod cargo;
mod clippy;
mod contracts;
mod data;
mod declared;
mod deps;
mod files;
mod manifest;
mod measure;
mod npm;
mod packages;
mod rust;
mod workflows;

mod legacy;

use seikika_connect::facts::config;
use serde_json::{Value, json};

fn main() -> Result<(), String> {
    match std::env::args().nth(1).as_deref() {
        Some("files") => files::run(),
        Some("data") => declared::run(),
        Some("cargo") => cargo::run(),
        Some("clippy") => clippy::run(),
        Some("npm") => packages::run(),
        Some("select") => select(),
        Some("legacy-workflows") => legacy::workflows(),
        Some("legacy-expo") => legacy::expo(),
        Some("legacy-storybook") => legacy::storybook(),
        Some("legacy-betterer") => legacy::betterer(),
        _ => Err("usage: seikika-facts files|data|cargo|clippy|npm|select [--json CONFIG]".into()),
    }
}

/// Use the same Git visibility, glob syntax and YAML parser across package scripts.
fn select() -> Result<(), String> {
    let cfg = measure::options(json!({}))?;
    let root = measure::root(&cfg);
    let globs = config::globs(&cfg, "globs", root.canonicalize().ok().as_deref())?;
    let paths = measure::paths(&root, &cfg)?;
    let matches = paths.iter().filter(|p| config::matches(&globs, p));
    if cfg["yaml"] == true {
        for path in matches {
            if let Ok(text) = std::fs::read_to_string(root.join(path)) {
                let row = match serde_norway::from_str::<Value>(&text) {
                    Ok(doc) => json!({"path":path, "text":text, "doc":doc}),
                    Err(e) => json!({"path":path, "error":e.to_string()}),
                };
                println!("{row}");
            }
        }
    } else {
        println!(
            "{}",
            json!({"matches":matches.collect::<Vec<_>>(), "paths":paths})
        );
    }
    Ok(())
}

#[cfg(test)]
fn scratch(files: &[(&str, &str)]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    for (rel, text) in files {
        let path = root.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}
