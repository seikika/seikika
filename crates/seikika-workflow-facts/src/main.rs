//! Standalone workflows measurements. Run in a checkout or supply --json CONFIG.
mod workflows;
use seikika_connect::facts::{config, measure};
use serde_json::json;

fn main() -> Result<(), String> {
    let cfg = measure::options(
        json!({"workflows":[".github/workflows/*.y*ml", "actions/*/action.y*ml"]}),
    )?;
    let root = measure::root(&cfg);
    let patterns = config::globs(&cfg, "workflows", root.canonicalize().ok().as_deref())?;
    let paths = measure::paths(&root, &cfg)?;
    let selected = paths.iter().filter(|p| config::matches(&patterns, p));
    let mut records = Vec::new();
    for rel in selected {
        if let Ok(text) = std::fs::read_to_string(root.join(rel)) {
            let data = workflows::record(rel, &text);
            measure::record("workflow", &format!("workflow:{rel}"), &data);
            records.push(data);
        }
    }
    for (name, data) in workflows::action_refs(&records) {
        measure::record("action-ref", &format!("action-ref:{name}"), &data);
    }
    Ok(())
}
