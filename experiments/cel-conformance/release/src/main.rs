//! Runs the promised cases with a published release and prints those that it answers differently.

use seikika_expr::{Expr, ExprValue};
use serde_json::Value;
use std::collections::BTreeSet;

fn main() {
    let path = std::env::args().nth(1).expect("usage: … contract.ndjson");
    let cases = std::fs::read_to_string(path).unwrap();
    let mut lines = cases
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap());
    let entity = ExprValue::from_json(&lines.next().unwrap()["entity"]);
    let (mut same, mut differ) = (0, 0);
    for case in lines {
        let expr = case["expr"].as_str().unwrap();
        // More than once, because an answer could be random.
        let answers: BTreeSet<String> = (0..20)
            .map(|_| {
                Expr::compile(expr)
                    .and_then(|e| e.eval(&[("entity", &entity)]))
                    .and_then(|v| v.to_json())
                    .map_or("no answer".into(), |v| v.to_string())
            })
            .collect();
        let want = case
            .get("answer")
            .map_or("no answer".into(), Value::to_string);
        if answers.len() == 1 && answers.contains(&want) {
            same += 1;
        } else {
            differ += 1;
            println!("{expr}\n  now {want}, then {answers:?}");
        }
    }
    println!("{same} same, {differ} differ");
}
