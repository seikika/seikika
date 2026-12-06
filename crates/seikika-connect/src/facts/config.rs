//! Globs and named regexes from a connector's JSON config (`SEIKIKA_CONNECTOR_CONFIG`).

use crate::files::glob;
use regex::Regex;
use serde_json::Value;
use std::path::Path;

/// The `key` globs of `cfg`, matched against paths relative to the checkout root. An absolute
/// glob inside the checkout, as a portal loaded by its absolute path writes them
/// (`seikika report --tree`), is made relative to `root` first; one outside it matches nothing.
///
/// # Errors
///
/// An entry that isn't a string, or a glob that doesn't compile.
pub fn globs(cfg: &Value, key: &str, root: Option<&Path>) -> Result<Vec<Regex>, String> {
    cfg[key]
        .as_array()
        .into_iter()
        .flatten()
        .map(|g| {
            let g = g.as_str().ok_or(format!("{key} entries must be strings"))?;
            let relative = root
                .filter(|_| Path::new(g).is_absolute())
                .and_then(|r| Path::new(g).strip_prefix(r).ok())
                .and_then(Path::to_str);
            glob(relative.unwrap_or(g))
        })
        .collect()
}

/// The `key` object of `cfg` as `(name, regex)` pairs, in key order.
///
/// # Errors
///
/// A value that isn't a string, or a regex that doesn't compile.
pub fn named_regexes(cfg: &Value, key: &str) -> Result<Vec<(String, Regex)>, String> {
    let mut out = Vec::new();
    for (name, v) in cfg[key].as_object().into_iter().flatten() {
        let src = v.as_str().ok_or(format!("{key}.{name} must be a string"))?;
        out.push((
            name.clone(),
            Regex::new(src).map_err(|e| format!("{key}.{name}: {e}"))?,
        ));
    }
    Ok(out)
}

/// Whether any of `set` matches `path`.
pub fn matches(set: &[Regex], path: &str) -> bool {
    set.iter().any(|r| r.is_match(path))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn an_absolute_glob_inside_the_checkout_matches_relative_paths() {
        let cfg = serde_json::json!({"assessments": [
            "/work/repo/.seikika/assessments/**/*.y*ml", "/elsewhere/**/*.yaml", "docs/*.md"]});
        let globs = super::globs(&cfg, "assessments", Some(Path::new("/work/repo"))).unwrap();
        let matches = |p: &str| globs.iter().filter(|g| g.is_match(p)).count();
        assert_eq!(matches(".seikika/assessments/crate-design/x.yaml"), 1);
        assert_eq!(matches("docs/a.md"), 1);
        assert_eq!(matches("elsewhere/a.yaml"), 0);
    }

    #[test]
    fn a_named_regex_must_compile() {
        let cfg = serde_json::json!({"counts": {"todo": "TODO", "bad": "("}});
        let err = super::named_regexes(&cfg, "counts").unwrap_err();
        assert!(err.starts_with("counts.bad"), "{err}");
    }
}
