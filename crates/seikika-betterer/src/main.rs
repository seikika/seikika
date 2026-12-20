//! Read Betterer baselines without evaluating JavaScript.
mod betterer;
use seikika_connect::facts::{config, measure};
use serde_json::json;
fn main() -> Result<(), String> {
    let cfg = measure::options(json!({"betterer":["**/.betterer.results"]}))?;
    let root = measure::root(&cfg);
    let patterns = config::globs(&cfg, "betterer", root.canonicalize().ok().as_deref())?;
    for rel in measure::paths(&root, &cfg)?
        .iter()
        .filter(|p| config::matches(&patterns, p))
    {
        let text = std::fs::read_to_string(root.join(rel)).unwrap_or_default();
        for (test, mut data) in betterer::parse(&text) {
            data["path"] = json!(rel);
            measure::record("betterer", &format!("betterer:{rel}#{test}"), &data);
        }
    }
    Ok(())
}
