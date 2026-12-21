//! Read declared YAML and JSON records, preserving the identifiers in the input.
use crate::data;
use crate::measure;
use seikika_connect::facts::config;
use serde_json::json;

pub(crate) fn run() -> Result<(), String> {
    let cfg = measure::options(json!({}))?;
    let root = measure::root(&cfg);
    let paths = measure::paths(&root, &cfg)?;
    for source in data::sources(&cfg)? {
        for rel in paths.iter().filter(|p| config::matches(&source.globs, p)) {
            match data::records(&root, rel, &source) {
                Ok(rows) => {
                    for (id, data) in rows {
                        measure::record(&source.kind, &id, &data);
                    }
                }
                Err(e) => println!(
                    "{}",
                    json!({"type":"log","level":"warn","message":format!("{rel}: {e}")})
                ),
            }
        }
    }
    Ok(())
}
