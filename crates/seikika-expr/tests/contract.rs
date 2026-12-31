//! The behavior of an expression that `docs/design/cel-contract.md` promises, one case a line in
//! `contract.ndjson`. A line that has to change is a change for customers' portals: it needs a
//! decision record, not only a new expectation. `since` names the release that first gave the answer.
//! Every case without it had the same answer in 0.20.0, and
//! `experiments/cel-conformance/release` asks a published release again.

use seikika_expr::{Expr, ExprValue, NoAnswer, with_vars};
use serde_json::Value;

#[test]
fn every_promised_answer_is_given() {
    let mut lines = include_str!("contract.ndjson")
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap());
    let entity = ExprValue::from_json(&lines.next().unwrap()["entity"]);
    let mut wrong = Vec::new();
    for case in lines {
        let source = case["expr"].as_str().unwrap();
        let expr = Expr::compile(source).unwrap_or_else(|e| panic!("{source}: {e}"));
        let got = with_vars(&[("entity", &entity)], |scope| {
            match expr.answer_in(scope) {
                Err(NoAnswer::Missing) => Err("missing"),
                Err(NoAnswer::Failed(_)) => Err("failed"),
                // A value that JSON cannot hold has no place to go.
                Ok(value) => value.to_json().map_err(|_| "failed"),
            }
        });
        let want = match case.get("answer") {
            Some(answer) => Ok(answer.clone()),
            None => Err(case["no answer"].as_str().unwrap()),
        };
        if got != want {
            wrong.push(format!("{source}: {got:?}, not {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
