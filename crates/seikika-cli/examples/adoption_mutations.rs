//! Offline fault injection into the resolved portal. Never write the operator's files.
use seikika_derive::{Derived, DerivedState, FullRecompute, testing};
use seikika_model::Manifest;
use serde_json::{Value, json};
use std::{path::Path, sync::Arc};

struct Suite {
    name: String,
    files: Vec<String>,
    snapshot: seikika_store::InputSnapshot,
    baseline: Arc<Derived>,
}

fn suites(root: &Path, m: &Manifest) -> Vec<Suite> {
    let mut result = Vec::new();
    for (name, files) in seikika_model::messages::fixture_sets(root, &m.tests).unwrap() {
        let dir = if name.is_empty() {
            root.to_owned()
        } else {
            root.join("fixture-sets").join(&name)
        };
        let snapshot = seikika_store::load_fixtures(&dir).unwrap().snapshot();
        let baseline = Arc::new(FullRecompute.recompute(m, &snapshot));
        let cases = testing::run(root, &files, baseline.clone()).unwrap();
        assert!(!cases.is_empty() && cases.iter().all(|r| r.passed));
        eprintln!("clean {name:?}: {} assertions", cases.len());
        result.push(Suite {
            name,
            files,
            snapshot,
            baseline,
        });
    }
    result
}

fn observe(root: &Path, m: &Manifest, s: &Suite, card: &str, rule: &str) -> Value {
    let after = Arc::new(FullRecompute.recompute(m, &s.snapshot));
    let mut flips = Vec::new();
    for (id, score) in s.baseline.scores.get(card).into_iter().flatten() {
        let old = score.rules.as_ref().and_then(|r| r.get(rule));
        let new = after
            .scores
            .get(card)
            .and_then(|scores| scores.get(id))
            .and_then(|v| v.rules.as_ref())
            .and_then(|r| r.get(rule));
        if matches!(
            (old.map(String::as_str), new.map(String::as_str)),
            (Some("pass"), Some("fail")) | (Some("fail"), Some("pass"))
        ) {
            flips.push(id);
        }
    }
    let mut failures = Vec::new();
    let boolean = seikika_expr::Expr::compile("false")
        .unwrap()
        .eval(&[])
        .unwrap();
    let false_result = format!("evaluated to {boolean:?}");
    for r in testing::run(root, &s.files, after)
        .unwrap()
        .into_iter()
        .filter(|r| !r.passed)
    {
        let status = if r.error.as_deref() == Some(false_result.as_str()) {
            "false"
        } else {
            "error"
        };
        failures.push(json!([status, r.file, r.name, r.error]));
    }
    json!({"set":s.name,"flips":flips,"failures":failures})
}

fn main() {
    let root = Path::new(".seikika");
    let src = seikika_model::load::load(root).unwrap();
    let (manifest, errors) = seikika_model::validate_source(&src);
    assert!(errors.is_empty(), "{errors:?}");
    let mut m = manifest.unwrap();
    let suites = suites(root, &m);
    let simple = regex::Regex::new(r"^(entity\.\w+\s*)(<=|>=|<|>)(\s*-?\d+(?:\.\d+)?)$").unwrap();
    for (i, c) in m.scorecards.clone().iter().enumerate() {
        for (j, r) in c.rules.iter().enumerate() {
            let mut edits = vec![("true", "true".to_owned()), ("false", "false".to_owned())];
            if let Some(cap) = simple.captures(&r.check) {
                let op = match &cap[2] {
                    "<=" => "<",
                    ">=" => ">",
                    "<" => "<=",
                    _ => ">=",
                };
                edits.push(("edge", format!("{}{op}{}", &cap[1], &cap[3])));
            }
            for (op, check) in edits {
                m.scorecards[i].rules[j].check.clone_from(&check);
                let runs: Vec<_> = suites
                    .iter()
                    .map(|s| observe(root, &m, s, &c.name, &r.name))
                    .collect();
                println!(
                    "{}",
                    json!({"card":c.name,"rule":r.name,"op":op,"check":check,"sets":runs})
                );
            }
            m.scorecards[i].rules[j].check.clone_from(&r.check);
        }
    }
}
