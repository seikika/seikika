//! Standalone npm measurements. Run in a checkout or supply --json CONFIG.
mod npm;
use seikika_connect::facts::{config, measure};
use serde_json::json;

fn main() -> Result<(), String> {
    let cfg = measure::options(json!({"packages":["**/package.json"]}))?;
    let root = measure::root(&cfg);
    let patterns = config::globs(&cfg, "packages", root.canonicalize().ok().as_deref())?;
    let paths = measure::paths(&root, &cfg)?;
    let selected = paths.iter().filter(|p| config::matches(&patterns, p));
    for rel in selected {
        measure::record(
            "package-json",
            &format!("package-json:{rel}"),
            &npm::analyse(&root, rel),
        );
    }
    Ok(())
}
