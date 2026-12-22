//! Standalone npm measurements. Run in a checkout or supply --json CONFIG.
use crate::measure;
use crate::npm;
use seikika_connect::facts::config;
use serde_json::json;

pub(crate) fn run() -> Result<(), String> {
    let cfg = measure::options(json!({"packages":["**/package.json"]}))?;
    let root = measure::root(&cfg);
    let patterns = config::globs(&cfg, "packages", root.canonicalize().ok().as_deref())?;
    let paths = measure::paths(&root, &cfg)?;
    let selected = paths.iter().filter(|p| config::matches(&patterns, p));
    let packages = std::cell::LazyCell::new(|| npm::Packages::read(&root));
    for rel in selected {
        measure::record(
            "package-json",
            &format!("package-json:{rel}"),
            &packages.analyse(rel),
        );
    }
    Ok(())
}
