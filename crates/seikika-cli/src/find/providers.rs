//! Explicit runner declarations. Defaults, inherited configs and dynamic CI values stay unknown.
use super::Tree;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Serialize)]
pub(super) struct Provider {
    pub name: &'static str,
    pub path: String,
    pub declarations: BTreeSet<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn qlty(text: &str) -> Result<BTreeSet<String>, String> {
    let doc = toml_edit::Document::parse(text).map_err(|e| e.to_string())?;
    let mut names = BTreeSet::new();
    if let Some(plugins) = doc.get("plugin") {
        if let Some(tables) = plugins.as_array_of_tables() {
            for t in tables {
                if t.get("mode").and_then(|v| v.as_str()) == Some("disabled") {
                    continue;
                }
                if let Some(name) = t.get("name").and_then(|v| v.as_str()) {
                    names.insert(name.into());
                }
            }
        } else if let Some(array) = plugins.as_array() {
            for p in array {
                if p.as_inline_table()
                    .and_then(|t| t.get("mode"))
                    .and_then(|v| v.as_str())
                    == Some("disabled")
                {
                    continue;
                }
                if let Some(name) = p
                    .as_inline_table()
                    .and_then(|t| t.get("name"))
                    .and_then(|v| v.as_str())
                {
                    names.insert(name.into());
                }
            }
        } else {
            return Err("expected plugin tables".into());
        }
    }
    Ok(names)
}

fn declarations(provider: &str, doc: &Value) -> BTreeSet<String> {
    match provider {
        "trunk" => strings(&doc["lint"]["enabled"])
            .filter_map(|s| {
                let id = s.split('@').next()?;
                (!strings(&doc["lint"]["disabled"]).any(|d| d == id)).then(|| id.to_owned())
            })
            .collect(),
        "megalinter" => strings(&doc["ENABLE_LINTERS"])
            .filter(|s| !strings(&doc["DISABLE_LINTERS"]).any(|d| d == *s))
            .map(str::to_owned)
            .collect(),
        "pre-commit" => doc["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|r| r["hooks"].as_array().into_iter().flatten())
            .filter_map(|h| h["id"].as_str().map(str::to_owned))
            .collect(),
        _ => BTreeSet::new(),
    }
}

// Environment precedence is per step. An inherited false or dynamic expression must not
// become evidence that a validator is enabled.
fn super_linter(doc: &Value) -> Option<BTreeSet<String>> {
    let mut declarations = BTreeSet::new();
    let mut found = false;
    for job in doc["jobs"].as_object()?.values() {
        for step in job["steps"].as_array().into_iter().flatten() {
            let Some((action, _)) = step["uses"].as_str().and_then(|s| s.split_once('@')) else {
                continue;
            };
            if !matches!(
                action,
                "super-linter/super-linter"
                    | "super-linter/super-linter/slim"
                    | "github/super-linter"
                    | "github/super-linter/slim"
            ) {
                continue;
            }
            found = true;
            let mut env = serde_json::Map::new();
            for block in [doc, job, step] {
                if let Some(e) = block["env"].as_object() {
                    env.extend(e.clone());
                }
            }
            declarations.extend(
                env.iter()
                    .filter(|(k, v)| {
                        k.as_str() != "VALIDATE_ALL_CODEBASE"
                            && (**v == true || v.as_str() == Some("true"))
                    })
                    .filter_map(|(k, _)| k.strip_prefix("VALIDATE_").map(str::to_owned)),
            );
        }
    }
    found.then_some(declarations)
}

fn provider_for(path: &str) -> Option<&'static str> {
    let file = path.rsplit('/').next().unwrap_or(path);
    Some(match file {
        "qlty.toml" if path.ends_with(".qlty/qlty.toml") => "qlty",
        "trunk.yaml" if path.ends_with(".trunk/trunk.yaml") => "trunk",
        ".mega-linter.yml" | ".mega-linter.yaml" => "megalinter",
        ".pre-commit-config.yaml" => "pre-commit",
        _ if path.starts_with(".github/workflows/")
            && (path.ends_with(".yml") || path.ends_with(".yaml")) =>
        {
            "super-linter"
        }
        _ => return None,
    })
}

pub(super) fn discover(tree: &Tree) -> Vec<Provider> {
    let mut providers = Vec::new();
    for path in &tree.files {
        let Some(name) = provider_for(path) else {
            continue;
        };
        let text = tree.read(path);
        let declared = if name == "qlty" {
            qlty(&text)
        } else {
            if name == "super-linter" && !text.contains("super-linter") {
                continue;
            }
            match serde_norway::from_str::<Value>(&text) {
                Ok(doc) if name == "super-linter" => match super_linter(&doc) {
                    Some(ids) => Ok(ids),
                    None => continue,
                },
                Ok(doc) => Ok(declarations(name, &doc)),
                Err(e) => Err(e.to_string()),
            }
        };
        let (declarations, warning) = match declared {
            Ok(ids) => (ids, None),
            Err(e) => (BTreeSet::new(), Some(e)),
        };
        providers.push(Provider {
            name,
            path: path.clone(),
            declarations,
            warning,
        });
    }
    providers
}
