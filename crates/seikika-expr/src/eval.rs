//! CEL evaluation behind Seikika-owned types: [`ExprValue`] (converted from and to JSON),
//! [`Scope`] (bound variables), [`Env`] (extra functions) and [`Expr`]. Callers never name a
//! `cel` type, so the CEL implementation (cel-rust today, Q10) can be swapped inside this crate.

use cel::objects::{Key, Map};
use cel::{Context, ExecutionError, Program, ResolveResult, Value};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

/// A value an expression reads or returns. Built from JSON; integers become CEL `int`, as in
/// cel-python's `json_to_cel`.
#[derive(Clone, PartialEq)]
pub struct ExprValue(pub(crate) Value);

impl std::fmt::Debug for ExprValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl ExprValue {
    /// Convert JSON into an expression value.
    pub fn from_json(v: &serde_json::Value) -> Self {
        ExprValue(to_cel(v))
    }

    /// Convert back to JSON; values with no JSON form (durations, types) are an error.
    pub fn to_json(&self) -> Result<serde_json::Value, String> {
        from_cel(&self.0)
    }

    /// A list of already converted values, sharing nested maps and lists.
    pub fn list(values: impl IntoIterator<Item = ExprValue>) -> Self {
        Self(Value::List(Arc::new(
            values.into_iter().map(|value| value.0).collect(),
        )))
    }

    /// A map from string keys.
    pub fn map(entries: impl IntoIterator<Item = (String, ExprValue)>) -> Self {
        ExprValue(map_value(entries.into_iter().map(|(k, v)| (k, v.0))))
    }

    /// Whether this is `null`, which a check answers when it cannot tell.
    pub fn is_null(&self) -> bool {
        self.0 == Value::Null
    }

    /// The boolean, if this is one.
    pub fn as_bool(&self) -> Option<bool> {
        match self.0 {
            Value::Bool(b) => Some(b),
            _ => None,
        }
    }
}

fn to_cel(v: &serde_json::Value) -> Value {
    match v {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => match (n.as_i64(), n.as_u64()) {
            (Some(i), _) => Value::Int(i),
            (None, Some(u)) => Value::UInt(u),
            _ => Value::Float(n.as_f64().unwrap_or(f64::NAN)),
        },
        serde_json::Value::String(s) => Value::String(Arc::new(s.clone())),
        serde_json::Value::Array(items) => {
            Value::List(Arc::new(items.iter().map(to_cel).collect()))
        }
        serde_json::Value::Object(map) => {
            map_value(map.iter().map(|(k, v)| (k.clone(), to_cel(v))))
        }
    }
}

fn map_value(entries: impl IntoIterator<Item = (String, Value)>) -> Value {
    let map: HashMap<Key, Value> = entries
        .into_iter()
        .map(|(k, v)| (Key::String(Arc::new(k)), v))
        .collect();
    Value::Map(Map { map: Arc::new(map) })
}

fn from_cel(v: &Value) -> Result<serde_json::Value, String> {
    Ok(match v {
        Value::Null => serde_json::Value::Null,
        Value::Bool(b) => (*b).into(),
        Value::Int(i) => (*i).into(),
        Value::UInt(u) => (*u).into(),
        Value::Float(f) => serde_json::Number::from_f64(*f)
            .map(Into::into)
            .ok_or("non-finite float")?,
        Value::String(s) => s.as_str().into(),
        Value::List(items) => items
            .iter()
            .map(from_cel)
            .collect::<Result<Vec<_>, _>>()?
            .into(),
        Value::Map(m) => {
            let mut out = serde_json::Map::new();
            for (k, v) in m.map.iter() {
                let key = match k {
                    Key::String(s) => s.as_str().to_owned(),
                    Key::Int(i) => i.to_string(),
                    Key::Uint(u) => u.to_string(),
                    Key::Bool(b) => b.to_string(),
                };
                out.insert(key, from_cel(v)?);
            }
            out.into()
        }
        other => return Err(format!("CEL value {other:?} has no JSON form")),
    })
}

/// Variables bound for evaluation, from [`with_vars`], [`with_vals`] or [`Env::scope`].
#[derive(Clone, Copy)]
pub struct Scope<'s>(pub(crate) &'s Context<'s, 's>);

impl Scope<'_> {
    /// Evaluate with local variable bindings while retaining the caller's policy, functions
    /// and other context. A local binding shadows its parent only for this call.
    pub fn with_vars<R>(&self, vars: &[(&str, &ExprValue)], f: impl FnOnce(&Scope<'_>) -> R) -> R {
        let mut ctx = self.0.new_inner_scope();
        for (name, value) in vars {
            ctx.add_variable_from_value(*name, value.0.clone());
        }
        f(&Scope(&ctx))
    }
}

/// A variable whose elements are converted only when an expression visits them (see
/// [`crate::lazy_map`]).
pub struct Lazy(pub(crate) Box<dyn cel::common::value::Val>);

/// The functions that an expression in a manifest or a connector's settings may call: CEL's standard
/// library and its strings extension (`split`, `replace`, `join`). A question that a caller sends has
/// the standard library only ([`crate::question`]), because these functions can make values that grow.
pub(crate) fn library() -> Context<'static, 'static> {
    static LIBRARY: LazyLock<Arc<cel::Env>> = LazyLock::new(|| {
        // It has optional values, whose calls `seikika validate` refuses. Leaving them out made a
        // full recompute 1% slower, because the crate then finds the operators later in its map.
        let mut env = cel::Env::stdlib();
        env.add_extension(cel::extensions::strings)
            .expect("the standard library declares none of its functions");
        crate::ordered::declare(&mut env).expect("no function has that name");
        Arc::new(env)
    });
    Context::with_env(LIBRARY.clone())
}

thread_local! {
    static ROOT: Context<'static, 'static> = library();
}

/// Bind `vars` once (each is converted into CEL's runtime form here) in a child of a per-thread
/// root scope with the standard library, and run `f` with it.
pub fn with_vars<R>(vars: &[(&str, &ExprValue)], f: impl FnOnce(&Scope<'_>) -> R) -> R {
    with_vals(vars, Vec::new(), f)
}

/// Like [`with_vars`], plus lazy variables (e.g. [`crate::lazy_map`]).
pub fn with_vals<R>(
    vars: &[(&str, &ExprValue)],
    vals: Vec<(&str, Lazy)>,
    f: impl FnOnce(&Scope<'_>) -> R,
) -> R {
    ROOT.with(|root| {
        let mut ctx = root.new_inner_scope();
        for (name, value) in vars {
            ctx.add_variable_from_value(*name, value.0.clone());
        }
        for (name, val) in vals {
            ctx.add_variable_as_val(name, val.0);
        }
        f(&Scope(&ctx))
    })
}

/// A standard library plus caller functions over strings that return JSON, such as
/// `seikika test`'s `entity(id)` and `score(card, id)`.
pub struct Env(Context<'static, 'static>);

impl Default for Env {
    fn default() -> Self {
        Self(library())
    }
}

type Fallible = Result<serde_json::Value, String>;

impl Env {
    fn result(name: &'static str, r: Fallible) -> ResolveResult {
        r.map(|v| to_cel(&v))
            .map_err(|m| ExecutionError::function_error(name, m))
    }

    /// Register `name()`. Fails if it would shadow a standard function.
    pub fn function0(
        &mut self,
        name: &'static str,
        f: impl Fn() -> Fallible + Send + Sync + 'static,
    ) -> Result<(), String> {
        self.0
            .add_function(name, move || -> ResolveResult { Self::result(name, f()) })
            .map_err(|e| e.to_string())
    }

    /// Register `name(a)` over a string argument.
    pub fn function1(
        &mut self,
        name: &'static str,
        f: impl Fn(&str) -> Fallible + Send + Sync + 'static,
    ) -> Result<(), String> {
        self.0
            .add_function(name, move |a: Arc<String>| -> ResolveResult {
                Self::result(name, f(&a))
            })
            .map_err(|e| e.to_string())
    }

    /// Register `name(a, b)` over two string arguments.
    pub fn function2(
        &mut self,
        name: &'static str,
        f: impl Fn(&str, &str) -> Fallible + Send + Sync + 'static,
    ) -> Result<(), String> {
        self.0
            .add_function(
                name,
                move |a: Arc<String>, b: Arc<String>| -> ResolveResult {
                    Self::result(name, f(&a, &b))
                },
            )
            .map_err(|e| e.to_string())
    }

    /// Register `name(a)` over any value, which `f` receives as JSON.
    pub fn function1_any(
        &mut self,
        name: &'static str,
        f: impl Fn(&serde_json::Value) -> Fallible + Send + Sync + 'static,
    ) -> Result<(), String> {
        self.0
            .add_function(name, move |a: Value| -> ResolveResult {
                Self::result(name, ExprValue(a).to_json().and_then(|j| f(&j)))
            })
            .map_err(|e| e.to_string())
    }

    /// Bind `vars` in a child of this environment's scope, so its functions stay callable, and run
    /// `f` with it.
    pub fn with_vars<R>(&self, vars: &[(&str, &ExprValue)], f: impl FnOnce(&Scope<'_>) -> R) -> R {
        self.scope().with_vars(vars, f)
    }

    /// The scope to evaluate in.
    pub fn scope(&self) -> Scope<'_> {
        Scope(&self.0)
    }
}

/// Why an expression has no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoAnswer {
    /// It read a field, a key or an element that is not there, or worked with `null`.
    Missing,
    /// It cannot be worked out on these values, such as text compared with a number.
    Failed(String),
}

/// A compiled expression, shareable across threads.
#[derive(Clone)]
pub struct Expr {
    pub source: String,
    program: Arc<Program>,
    /// What runs: the program's expression with its loops in order ([`crate::ordered`]).
    runs: Arc<cel::common::ast::IdedExpr>,
}

impl std::fmt::Debug for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Expr({:?})", self.source)
    }
}

impl Expr {
    /// Parse `source` once; the error is the parser's first line, for a diagnostic.
    pub fn compile(source: &str) -> Result<Expr, String> {
        Program::compile(source)
            .map(|p| {
                let mut runs = p.expression().clone();
                crate::ordered::fix(&mut runs);
                Expr {
                    source: source.to_owned(),
                    program: Arc::new(p),
                    runs: Arc::new(runs),
                }
            })
            .map_err(|e| e.to_string().lines().next().unwrap_or_default().to_owned())
    }

    pub(crate) fn ast(&self) -> &cel::common::ast::IdedExpr {
        self.program.expression()
    }

    /// Required literal score comparisons, for test coverage reporting.
    pub fn score_assertions(&self) -> Vec<crate::analysis::ScoreAssertion> {
        crate::analysis::score_assertions(self.program.expression())
    }

    /// Whether a projected map can supply `field`. Only a literal set of other keys can
    /// prove the field is absent. Dynamic keys and non-literal projections may supply it.
    pub fn may_project_field(&self, field: &str) -> bool {
        use cel::common::ast::{EntryExpr, Expr as Ast, LiteralValue};
        let Ast::Map(map) = &self.program.expression().expr else {
            return true;
        };
        map.entries.iter().any(|entry| {
            !matches!(&entry.expr, EntryExpr::MapEntry(item)
                if matches!(&item.key.expr, Ast::Literal(LiteralValue::String(key)) if key.inner() != field))
        })
    }

    /// Whether a projection can synthesize `field` instead of copying it from `source`.
    /// Unknown map keys or expressions are treated as possible rewrites.
    pub fn may_rewrite_field(&self, field: &str, source: &str) -> bool {
        use cel::common::ast::{EntryExpr, Expr as Ast, LiteralValue};
        match &self.program.expression().expr {
            Ast::Ident(name) if name == source => false,
            Ast::Map(map) => map.entries.iter().any(|entry| {
                let EntryExpr::MapEntry(item) = &entry.expr else { return true };
                let Ast::Literal(LiteralValue::String(key)) = &item.key.expr else { return true };
                key.inner() == field && !matches!(&item.value.expr, Ast::Select(select)
                    if select.field == field && matches!(&select.operand.expr, Ast::Ident(name) if name == source))
            }),
            _ => true,
        }
    }

    /// Evaluate with the given variables. Binding converts values into CEL's runtime form, so when
    /// several expressions share variables, bind once with [`with_vars`] and call [`Expr::eval_in`].
    pub fn eval(&self, vars: &[(&str, &ExprValue)]) -> Result<ExprValue, String> {
        with_vars(vars, |ctx| self.eval_in(ctx))
    }

    /// As [`Expr::eval`], with errors that quote no value. For data that whoever reads the error
    /// may not see, such as what another tool answered.
    pub fn eval_discreet(&self, vars: &[(&str, &ExprValue)]) -> Result<ExprValue, String> {
        with_vars(vars, |ctx| ctx.0.resolve(&self.runs))
            .map(ExprValue)
            .map_err(|e| self.discreet(&e))
    }

    fn discreet(&self, error: &cel::ExecutionError) -> String {
        use cel::ExecutionError as E;
        match error {
            // The key may come from the data: only one the expression spells out is repeated.
            E::NoSuchKey(key) if !self.source.contains(key.as_str()) => "No such key".into(),
            E::NoSuchKey(_)
            | E::NoSuchOverload(_)
            | E::UnexpectedType { .. }
            | E::UndeclaredReference(_)
            | E::InvalidArgumentCount { .. } => error.to_string(),
            E::UnsupportedBinaryOperator(operator, ..) | E::Overflow(operator, ..) => {
                format!("'{operator}' cannot be used on these values")
            }
            E::FunctionError { function, .. } => format!("'{function}' failed on its argument"),
            E::DivisionByZero(_) | E::RemainderByZero(_) => "Division by zero".into(),
            E::IndexOutOfBounds(_) => "No such element".into(),
            _ => "a value has the wrong type".into(),
        }
    }

    /// Evaluate in a caller-provided scope (e.g. one with test functions registered).
    pub fn eval_in(&self, scope: &Scope<'_>) -> Result<ExprValue, String> {
        scope
            .0
            .resolve(&self.runs)
            .map(ExprValue)
            .map_err(|e| e.to_string())
    }

    /// As [`Expr::eval_in`], and says why there is no answer: missing data or a mistake. The
    /// reason quotes no value.
    pub fn answer_in(&self, scope: &Scope<'_>) -> Result<ExprValue, NoAnswer> {
        scope
            .0
            .resolve(&self.runs)
            .map(ExprValue)
            .map_err(|e| match &e {
                // A list with fewer elements is data that is not there, like a field that is not set.
                cel::ExecutionError::NoSuchKey(_) | cel::ExecutionError::IndexOutOfBounds(_) => {
                    NoAnswer::Missing
                }
                // So is `null`, which also says "cannot tell" in `a || (known ? b : null)`. This
                // error names the types of the operands, and no values.
                cel::ExecutionError::NoSuchOverload(_) if e.to_string().contains("null_type") => {
                    NoAnswer::Missing
                }
                _ => NoAnswer::Failed(self.discreet(&e)),
            })
    }

    /// Evaluate and convert the result to JSON.
    pub fn json_in(&self, scope: &Scope<'_>) -> Result<serde_json::Value, String> {
        self.eval_in(scope)?.to_json()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn projections_only_exclude_provably_absent_or_copied_fields() {
        for (source, projects, rewrites) in [
            ("record", true, false),
            ("{'count': record.count}", false, false),
            ("{'path': record.path}", true, false),
            ("{'path': record.filename}", true, true),
            ("{record.key: record.path}", true, true),
            (
                "record.rename ? {'path': record.filename} : record",
                true,
                true,
            ),
        ] {
            let expr = Expr::compile(source).unwrap();
            assert_eq!(expr.may_project_field("path"), projects, "{source}");
            assert_eq!(
                expr.may_rewrite_field("path", "record"),
                rewrites,
                "{source}"
            );
        }
    }

    #[test]
    fn lazy_lists_size_and_iterate() {
        let items = Arc::new(vec![
            ExprValue::from_json(&json!({"app": "a"})),
            ExprValue::from_json(&json!({"app": "b"})),
        ]);
        let e = Expr::compile("inbound.r.size() == 2 && inbound.r.map(i, i.app) == ['a', 'b'] && inbound.r.exists(i, i.app == 'b') && inbound.r[1].app == 'b'").unwrap();
        let out = with_vals(
            &[],
            vec![("inbound", crate::lazy_map([("r".to_string(), items)]))],
            |ctx| e.eval_in(ctx),
        );
        assert_eq!(out.map(|v| v.as_bool()), Ok(Some(true)));
        let e = Expr::compile("inbound.r[2]").unwrap();
        let out = with_vals(
            &[],
            vec![(
                "inbound",
                crate::lazy_map([("r".to_string(), Default::default())]),
            )],
            |ctx| e.eval_in(ctx),
        );
        assert!(out.is_err(), "out of bounds: {out:?}");
        for idx in ["'a'", "-1"] {
            let e = Expr::compile(&format!("inbound.r[{idx}]")).unwrap();
            let items = Arc::new(vec![ExprValue::from_json(&json!(1))]);
            let out = with_vals(
                &[],
                vec![("inbound", crate::lazy_map([("r".to_string(), items)]))],
                |ctx| e.eval_in(ctx),
            );
            assert!(out.is_err(), "inbound.r[{idx}]: {out:?}");
        }
    }

    #[test]
    fn map_keys_that_are_not_strings_become_json_strings() {
        let m = Expr::compile("{1: 'i', 2u: 'u', true: 'b'}")
            .unwrap()
            .eval(&[])
            .unwrap();
        assert_eq!(m.to_json(), Ok(json!({"1": "i", "2": "u", "true": "b"})));
    }

    #[test]
    fn traversal_lists_are_scoped_and_preserve_order() {
        let paths = ExprValue::list(
            ["b", "a", "b"].map(|id| ExprValue::list([ExprValue::from_json(&json!({"id":id}))])),
        );
        let source = "paths.map(p, p[0].id)";
        assert!(crate::check(source, crate::Site::Computed).is_err());
        assert!(crate::check(source, crate::Site::Traversal).is_ok());
        let result = Expr::compile(source)
            .unwrap()
            .eval(&[("paths", &paths)])
            .unwrap();
        assert_eq!(result.to_json(), Ok(json!(["b", "a", "b"])));
    }

    #[test]
    fn round_trip_and_eval() {
        let record = ExprValue::from_json(
            &json!({"id": 1001, "name": "x", "tags": ["a"], "m": {"k": true}}),
        );
        let e = Expr::compile(
            "{'id': string(record.id), 'n': record.name, 'missing': has(record.z) ? 1 : null}",
        )
        .unwrap();
        let out = e.eval(&[("record", &record)]).unwrap().to_json().unwrap();
        assert_eq!(out, json!({"id": "1001", "n": "x", "missing": null}));
        let e = Expr::compile("record.m == {'k': true} && 'a' in record.tags").unwrap();
        assert_eq!(
            e.eval(&[("record", &record)]).unwrap().as_bool(),
            Some(true)
        );
        let m = ExprValue::map([("k".to_string(), ExprValue::from_json(&json!(1)))]);
        assert_eq!(m.to_json(), Ok(json!({"k": 1})));
        assert!(ExprValue::from_json(&json!(1)).as_bool().is_none());
    }

    #[test]
    fn env_functions_over_any_value_see_bound_variables() {
        let mut env = Env::default();
        env.function1_any("kind", |v| {
            Ok(json!(match v {
                serde_json::Value::Number(_) => "number",
                serde_json::Value::Array(_) => "list",
                _ => "other",
            }))
        })
        .unwrap();
        let row = ExprValue::from_json(&json!({"n": 3, "xs": [1]}));
        let expr = Expr::compile("kind(row.n) + ',' + kind(row.xs) + ',' + kind('a')").unwrap();
        let got = env.with_vars(&[("row", &row)], |scope| expr.json_in(scope));
        assert_eq!(got, Ok(json!("number,list,other")));
    }

    #[test]
    fn env_functions_return_json_and_name_their_errors() {
        let mut env = Env::default();
        env.function1("twice", |s| Ok(json!(format!("{s}{s}"))))
            .unwrap();
        env.function2("pick", |a, b| {
            if a == "x" {
                Ok(json!(b))
            } else {
                Err(format!("no {a}"))
            }
        })
        .unwrap();
        env.function0("zero", || Ok(json!(0))).unwrap();
        let e =
            Expr::compile("twice('a') == 'aa' && pick('x', 'y') == 'y' && zero() == 0").unwrap();
        assert_eq!(e.eval_in(&env.scope()).unwrap().as_bool(), Some(true));
        let err = Expr::compile("pick('q', 'y')")
            .unwrap()
            .eval_in(&env.scope())
            .unwrap_err();
        assert!(err.contains("no q"), "{err}");
    }

    #[test]
    fn numbers_keep_their_kind_and_values_without_json_fail() {
        let big = json!(u64::MAX);
        assert_eq!(ExprValue::from_json(&big).to_json(), Ok(big.clone()));
        let e = Expr::compile("x == 18446744073709551615u && type(x) == uint").unwrap();
        let x = ExprValue::from_json(&big);
        assert_eq!(e.eval(&[("x", &x)]).unwrap().as_bool(), Some(true));
        let half = ExprValue::from_json(&json!(0.5));
        assert_eq!(half.to_json(), Ok(json!(0.5)));
        let e = Expr::compile("h + h == 1.0").unwrap();
        assert_eq!(e.eval(&[("h", &half)]).unwrap().as_bool(), Some(true));
        // Numbers of different types compare by value, as cel-spec defines. JSON numbers rely on it:
        // a rule compares an integer field with `0.5`.
        let one = ExprValue::from_json(&json!(1));
        let e = Expr::compile("i == 1.0 && i < 1.5").unwrap();
        assert_eq!(e.eval(&[("i", &one)]).unwrap().as_bool(), Some(true));
        let inf = Expr::compile("1.0 / 0.0").unwrap().eval(&[]).unwrap();
        assert_eq!(inf.to_json(), Err("non-finite float".into()));
        let ty = Expr::compile("duration('1s')").unwrap().eval(&[]).unwrap();
        assert!(ty.to_json().unwrap_err().contains("has no JSON form"));
        let bad = Expr::compile("1 +").unwrap_err();
        assert!(!bad.is_empty() && !bad.contains('\n'), "{bad}");
    }
}
