//! Compile a self-contained portal, recipe and guide without a checkout or connectors.
//! The docs playground replays one workspace record through the normal scoring pipeline.

use seikika_derive::{DerivedState, FullRecompute, Score};
use seikika_model::{standard_docs::Recipe, validate_manifest};
use seikika_store::{InputSnapshot, Record};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

#[derive(Deserialize)]
struct Request {
    manifest: String,
    recipe: String,
    guide: String,
    record: Record,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Output<'a> {
    name: &'a str,
    card: &'a seikika_model::manifest::Scorecard,
    rubric: Option<&'a seikika_model::manifest::Rubric>,
    guide_sections: String,
    skill: String,
    review_rule: String,
    score: Option<&'a Score>,
}

fn compile(input: Request) -> Result<Value, String> {
    let recipe: Recipe = serde_json::from_str::<Recipe>(&input.recipe)
        .map_err(|e| format!("recipe.json: {e}"))?
        .validate()?;
    if recipe.portal != Path::new("seikika.yaml") || recipe.guide != Path::new("README.md") {
        return Err(
            "recipe.json: use seikika.yaml and README.md, the files in this playground".into(),
        );
    }
    let document: Value =
        serde_norway::from_str(&input.manifest).map_err(|e| format!("seikika.yaml: {e}"))?;
    if document.get("include").is_some() {
        return Err("seikika.yaml: use a self-contained manifest in the playground".into());
    }
    let (manifest, errors) = validate_manifest(&document, "seikika.yaml");
    if !errors.is_empty() {
        return Err(errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let manifest = manifest.ok_or("seikika.yaml: expected a portal manifest")?;
    let standard = recipe.resolve(&manifest)?;
    let guide_sections = recipe.guide_sections(&input.guide)?;
    let recipe_path = Path::new("recipe.json");
    let skill = standard.skill(recipe_path, &input.guide)?;
    let review_rule = standard.review_rule(recipe_path, &input.guide)?;
    let derived = FullRecompute.recompute(
        &manifest,
        &InputSnapshot {
            records: vec![input.record],
            ..InputSnapshot::default()
        },
    );
    let score = derived
        .scores
        .get(&standard.card.name)
        .and_then(|rows| rows.get(&recipe.example_entity));
    serde_json::to_value(Output {
        name: &recipe.name,
        card: standard.card,
        rubric: standard.rubric,
        guide_sections,
        skill,
        review_rule,
        score,
    })
    .map_err(|e| e.to_string())
}

/// Answer a JSON request with the compiled artifacts or a diagnostic.
pub fn call(input: &[u8]) -> Vec<u8> {
    let output = serde_json::from_slice(input)
        .map_err(|e| e.to_string())
        .and_then(compile)
        .unwrap_or_else(|error| json!({ "error": error }));
    serde_json::to_vec(&output).expect("JSON value serializes")
}

#[cfg(target_arch = "wasm32")]
mod abi;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_the_example_and_replays_its_score() {
        let example =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/standards-playground");
        let read = |name: &str| std::fs::read_to_string(example.join(name)).unwrap();
        let manifest = read("seikika.yaml");
        let mut request = json!({
            "manifest": manifest,
            "recipe": read("recipe.json"),
            "guide": read("README.md"),
            "record": {
                "connector": "workspace",
                "kind": "receipt-file",
                "external_id": "src/receipt.py",
                "data": {"path": "src/receipt.py", "lines": 3, "hash": "fixture"}
            }
        });
        let run = |request: &Value| -> Value {
            serde_json::from_slice(&call(request.to_string().as_bytes())).unwrap()
        };

        let failed = run(&request);
        assert_eq!(failed["score"]["rules"]["line-limit"], "fail");
        request["manifest"] = json!(manifest.replace("entity.lines <= 2", "entity.lines <= 3"));
        let passed = run(&request);
        assert_eq!(passed["score"]["rules"]["line-limit"], "pass");
        for format in ["skill", "reviewRule"] {
            assert!(
                passed[format]
                    .as_str()
                    .unwrap()
                    .contains("entity.lines <= 3")
            );
        }
        request["guide"] = json!("# Missing heading");
        let broken = run(&request);
        assert!(
            broken["error"]
                .as_str()
                .unwrap()
                .contains("missing guide heading")
        );
        assert!(broken.get("skill").is_none());
    }
}
