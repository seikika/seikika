//! The values an expression in the settings may read: `key`, `response`, `item` and `with`.

use seikika_expr::{Expr, ExprValue};
use serde_json::Value;

#[derive(Default, Clone)]
pub struct Scope(Vec<(&'static str, ExprValue)>);

impl Scope {
    pub fn with(&self, name: &'static str, value: &Value) -> Self {
        let mut vars = self.0.clone();
        vars.push((name, ExprValue::from_json(value)));
        Scope(vars)
    }

    /// Its errors quote nothing the tool said, because they reach the portal's log and pages.
    pub fn eval(&self, expr: &Expr) -> Result<Value, String> {
        let vars: Vec<(&str, &ExprValue)> = self.0.iter().map(|(n, v)| (*n, v)).collect();
        expr.eval_discreet(&vars)?.to_json()
    }
}
