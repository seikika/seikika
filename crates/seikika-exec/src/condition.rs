//! Evaluate action expressions with the same CEL bindings in native and WebAssembly hosts.
use seikika_expr::{Expr, ExprValue, with_vars};
use serde_json::{Map, Value};

/// Evaluate a CEL expression over `entity`, `inputs`, `policy` and, after a run, `outputs`.
pub fn eval(
    src: &str,
    entity: &Value,
    inputs: &Map<String, Value>,
    policies: &Map<String, Value>,
    outputs: Option<&Value>,
) -> Result<Value, String> {
    let e = Expr::compile(src)?;
    let entity = ExprValue::from_json(entity);
    let inputs = ExprValue::from_json(&Value::Object(inputs.clone()));
    let policy = ExprValue::from_json(&Value::Object(policies.clone()));
    let outputs = ExprValue::from_json(outputs.unwrap_or(&Value::Object(Map::new())));
    with_vars(
        &[
            ("entity", &entity),
            ("inputs", &inputs),
            ("policy", &policy),
            ("outputs", &outputs),
        ],
        |ctx| e.json_in(ctx),
    )
}

/// Evaluate an action postcondition and require its value to be boolean.
pub fn holds(
    condition: &str,
    entity: &Value,
    inputs: &Map<String, Value>,
    policies: &Map<String, Value>,
    outputs: &Value,
) -> Result<bool, String> {
    match eval(condition, entity, inputs, policies, Some(outputs))? {
        Value::Bool(b) => Ok(b),
        other => Err(format!("postcondition is not a boolean: {other}")),
    }
}
