//! Frozen readers for old package pins. Current packages carry their own scripts.
mod betterer;
mod expo;
mod js_workspace;
mod storybook;
mod workflows;
use crate::measure;
use seikika_connect::facts::config;
use serde_json::json;

pub(crate) fn expo() -> Result<(), String> {
    let cfg = measure::options(json!({}))?;
    let root = measure::root(&cfg);
    let base = root.canonicalize().ok();
    let paths = measure::paths(&root, &cfg)?;
    let globs = config::globs(&cfg, "expoApps", base.as_deref())?;
    let mut found = false;
    for path in paths.iter().filter(|p| config::matches(&globs, p)) {
        found = true;
        let data = expo::analyse(&root, path, &paths);
        measure::record(
            "expo-app",
            &format!("expo-app:{}", data["path"].as_str().unwrap_or(path)),
            &data,
        );
    }
    if cfg["jsWorkspace"] == true {
        measure::record(
            "js-workspace",
            "js-workspace:.",
            &js_workspace::record(&root, &paths, found),
        );
    }
    Ok(())
}

pub(crate) fn storybook() -> Result<(), String> {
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

pub(crate) fn betterer() -> Result<(), String> {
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

pub(crate) fn workflows() -> Result<(), String> {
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
