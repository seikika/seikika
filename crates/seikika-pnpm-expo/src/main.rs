//! Print pnpm and Expo records from the working tree. Pass an app glob to narrow discovery.
mod expo;
mod js_workspace;

use seikika_connect::{facts::config, facts::measure};
use serde_json::json;
use std::path::Path;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let cfg = match args.next().as_deref() {
        Some("--json") => serde_json::from_str(&args.next().ok_or("expected JSON")?)
            .map_err(|e| format!("invalid config: {e}"))?,
        Some("--apps") => {
            json!({"jsWorkspace":true,"expoApps":[args.next().ok_or("expected a glob")?]})
        }
        None => json!({"jsWorkspace":true,"expoApps":["apps/*/app.json"]}),
        _ => return Err("usage: seikika-pnpm-expo [--apps GLOB | --json CONFIG]".into()),
    };
    let root = Path::new(cfg["root"].as_str().unwrap_or("."));
    let base = root.canonicalize().ok();
    let paths = measure::paths(root, &cfg)?;
    let globs = config::globs(&cfg, "expoApps", base.as_deref())?;
    let mut found = false;
    for path in paths.iter().filter(|p| config::matches(&globs, p)) {
        found = true;
        let data = expo::analyse(root, path, &paths);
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
            &js_workspace::record(root, &paths, found),
        );
    }
    Ok(())
}
