//! What deployments and workflows name, compared with 0.20.0: the environment variables that its
//! documentation lists and the inputs and outputs of its GitHub steps. Nobody can edit those files
//! for their owners, so a name goes only after a release that announces it
//! (docs/design/operations-contract.md).

use serde::Deserialize;
use serde_norway::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Released {
    actions: BTreeMap<String, Step>,
    variables: Vec<String>,
}

#[derive(Deserialize)]
struct Step {
    inputs: BTreeMap<String, Input>,
    outputs: Vec<String>,
}

#[derive(Deserialize)]
struct Input {
    default: Option<String>,
}

fn released() -> Released {
    serde_json::from_str(include_str!("released/operations-v0.20.0.json")).unwrap()
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The product code of every crate, without the unit tests at the end of a file.
fn product_code() -> String {
    fn collect(dir: &Path, code: &mut String) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(&path, code);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                code.push_str(text.split("#[cfg(test)]\nmod ").next().unwrap());
            }
        }
    }
    let mut code = String::new();
    for entry in std::fs::read_dir(repository().join("crates")).unwrap() {
        let source = entry.unwrap().path().join("src");
        if source.is_dir() {
            collect(&source, &mut code);
        }
    }
    code
}

/// This finds a renamed or removed variable. It can't tell whether a value still means the same.
#[test]
fn every_variable_that_0_20_0_documents_is_still_used() {
    let (code, variables) = (product_code(), released().variables);
    assert!(variables.len() > 40, "{}", variables.len());
    let gone: Vec<_> = variables
        .iter()
        .filter(|name| !code.contains(&format!("\"{name}\"")))
        .collect();
    assert!(gone.is_empty(), "{gone:?}");
}

#[test]
fn github_steps_keep_the_inputs_defaults_and_outputs_of_0_20_0() {
    let mut problems = Vec::new();
    for (name, step) in released().actions {
        let path = repository().join(format!("actions/{name}/action.yml"));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        let now: Value = serde_norway::from_str(&text).unwrap();
        for (input, was) in &step.inputs {
            match now["inputs"].get(input.as_str()) {
                None => problems.push(format!("{name}: input {input} is gone")),
                // An input without a default and one with an empty default read the same.
                Some(is) => {
                    let default = is.get("default").and_then(Value::as_str);
                    if default.unwrap_or_default() != was.default.as_deref().unwrap_or_default() {
                        problems.push(format!("{name}: input {input} defaults to {default:?}"));
                    }
                }
            }
        }
        for (input, is) in now["inputs"].as_mapping().into_iter().flatten() {
            let input = input.as_str().unwrap();
            if is["required"] == Value::Bool(true) {
                problems.push(format!("{name}: input {input} is now required"));
            }
        }
        for output in &step.outputs {
            if now["outputs"].get(output.as_str()).is_none() {
                problems.push(format!("{name}: output {output} is gone"));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
