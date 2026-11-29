//! Recognize the supported, literal GitHub report action without evaluating workflow code.
use super::shell_arg;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn literal<'a>(object: &'a Value, key: &str, default: &'a str) -> Option<&'a str> {
    match object.get(key) {
        None => Some(default),
        Some(v) => v.as_str().filter(|s| !s.contains("${{")),
    }
}

fn manifest_file(path: &Path) -> Option<PathBuf> {
    let (root, name) = seikika_model::load::resolve(path).ok()?;
    root.join(name).canonicalize().ok()
}

fn step(
    workflow: &Path,
    job: &str,
    definition: &Value,
    step: &Value,
    portal: &Path,
) -> Option<Value> {
    let action = step["uses"].as_str()?;
    if action != "./actions/report" && !action.starts_with("seikika/seikika/actions/report@") {
        return None;
    }
    let config = &step["with"];
    let wd = Path::new(literal(config, "working-directory", ".")?);
    let dir = literal(config, "portal", ".seikika")?;
    if wd.canonicalize().ok()? != std::env::current_dir().ok()?
        || manifest_file(Path::new(dir))? != portal
    {
        return None;
    }
    let mode = literal(config, "mode", "ci")?;
    if !matches!(mode, "ci" | "check" | "report" | "update") {
        return None;
    }
    let skip = literal(config, "skip", "")?;
    let default_base = Path::new(dir).join("results.json");
    let base = literal(config, "baseline", "")?;
    let base = if base.is_empty() {
        default_base.to_str()?
    } else {
        base
    };
    let mut command = format!("seikika report {}", shell_arg(dir));
    if !skip.is_empty() {
        command.push_str(&format!(" --skip {}", shell_arg(skip)));
    }
    if mode != "report" {
        command.push_str(&format!(" --baseline {}", shell_arg(base)));
    }
    if mode == "ci" {
        command.push_str(" --ci");
    }
    if mode == "update" {
        command.push_str(" --update");
    }
    let allowances = [
        step.get("continue-on-error"),
        definition.get("continue-on-error"),
    ];
    let can_fail = if mode == "report" || allowances.contains(&Some(&Value::Bool(true))) {
        Some(false)
    } else if allowances.iter().flatten().all(|v| v.is_boolean()) {
        Some(true)
    } else {
        None
    };
    Some(
        json!({"workflow":workflow,"job":job,"step":step["name"],"mode":mode,"command":command,"skip":skip,
        "canFailJob":can_fail,
        "jobIf":definition["if"],"stepIf":step["if"]}),
    )
}

pub(super) fn gates(portal: &Path) -> Result<Vec<Value>, String> {
    let Some(root) = manifest_file(portal) else {
        return Ok(Vec::new());
    };
    let dir = Path::new(".github/workflows");
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| matches!(p.extension().and_then(|s| s.to_str()), Some("yaml" | "yml")))
        .collect();
    files.sort();
    let mut gates = Vec::new();
    for file in files {
        let source = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        if !source.contains("actions/report") {
            continue;
        }
        let y: Value =
            serde_norway::from_str(&source).map_err(|e| format!("{}: {e}", file.display()))?;
        for (job, definition) in y["jobs"].as_object().into_iter().flatten() {
            for item in definition["steps"].as_array().into_iter().flatten() {
                gates.extend(step(&file, job, definition, item, &root));
            }
        }
    }
    Ok(gates)
}
