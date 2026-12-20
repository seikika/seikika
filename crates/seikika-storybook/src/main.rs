//! Standalone storybook measurements. Run in a checkout or supply --json CONFIG.
mod storybook;
use seikika_connect::facts::{config, measure};
use serde_json::json;

fn main() -> Result<(), String> {
    let cfg = measure::options(json!({"storybooks":["**/.storybook/main.*"]}))?;
    let root = measure::root(&cfg);
    let patterns = config::globs(&cfg, "storybooks", root.canonicalize().ok().as_deref())?;
    let paths = measure::paths(&root, &cfg)?;
    let selected = paths.iter().filter(|p| config::matches(&patterns, p));
    for rel in selected {
        let data = storybook::analyse(&root, rel, &paths);
        let dir = data["path"].as_str().unwrap_or(rel);
        measure::record("storybook", &format!("storybook:{dir}"), &data);
    }
    Ok(())
}
