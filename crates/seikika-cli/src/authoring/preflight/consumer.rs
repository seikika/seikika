//! Portal-owned recipes describe consumer tests without executing repository commands.
use regex::Regex;
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    name: String,
    paths: Vec<String>,
    #[serde(default)]
    except: Vec<String>,
    command: Vec<String>,
    artifacts: Vec<String>,
}

impl Recipe {
    fn subject(&self, path: &str) -> Result<Option<String>, String> {
        if self.except.iter().any(|excluded| excluded == path) {
            return Ok(None);
        }
        for pattern in &self.paths {
            let matcher = Regex::new(pattern).map_err(|e| e.to_string())?;
            if !matcher.capture_names().any(|c| c == Some("subject")) {
                return Err(format!(
                    "{}: path pattern needs a named subject capture",
                    self.name
                ));
            }
            if let Some(subject) = matcher.captures(path).and_then(|c| c.name("subject")) {
                return Ok(Some(subject.as_str().to_owned()));
            }
        }
        Ok(None)
    }
}

pub(super) fn checks(policy: Option<&Value>, path: Option<&Path>) -> Result<Vec<Value>, String> {
    let (Some(policy), Some(path)) = (policy, path) else {
        return Ok(vec![]);
    };
    let recipes: Vec<Recipe> = serde_json::from_value(policy.clone())
        .map_err(|e| format!("invalid policies.consumerChecks: {e}"))?;
    let mut checks = Vec::new();
    let path = path
        .to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/");
    for recipe in recipes {
        let Some(subject) = recipe.subject(&path)? else {
            continue;
        };
        let expand = |items: &[String]| {
            items
                .iter()
                .map(|s| s.replace("{subject}", &subject))
                .collect::<Vec<_>>()
        };
        checks.push(
            json!({"name":recipe.name,"subject":subject,"status":"not-run",
            "command":expand(&recipe.command),"artifacts":expand(&recipe.artifacts)}),
        );
    }
    Ok(checks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_party_policy_selects_individual_packages() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.seikika");
        let source = seikika_model::load::load(&root).unwrap();
        let policy = source.document["policies"].get("consumerChecks");
        for path in [
            "packages/future/fragments/new.yaml",
            "npm/site/src/content/docs/packages/future.md",
            "npm/site/src/content/docs/packages/future/reference.mdx",
            "npm/site/public/packages/screens/future.png",
        ] {
            let rows = checks(policy, Some(Path::new(path))).unwrap();
            assert_eq!(
                rows[0]["command"],
                json!(["pnpm", "verify:package", "future"])
            );
        }
        let index = Path::new("npm/site/src/content/docs/packages/index.mdx");
        assert!(checks(policy, Some(index)).unwrap().is_empty());
    }

    #[test]
    fn prospective_paths_use_only_explicit_consumer_policy() {
        let path = Some(Path::new("packages/future/tests/fixture.json"));
        let recipe = json!([{"name":"package","paths":["^packages/(?P<subject>[^/]+)/"],
            "command":["check","{subject}"],"artifacts":["/packages/{subject}/example/"]}]);
        let rows = checks(Some(&recipe), path).unwrap();
        assert_eq!(rows[0]["command"], json!(["check", "future"]));
        assert_eq!(rows[0]["artifacts"], json!(["/packages/future/example/"]));
        assert_eq!(rows[0]["status"], "not-run");
        assert!(checks(None, path).unwrap().is_empty());
        assert!(
            checks(Some(&recipe), Some(Path::new("src/new.rs")))
                .unwrap()
                .is_empty()
        );
    }
}
