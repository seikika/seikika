//! What an expression can never do with values of the types its manifest declares. This is no type
//! checker (cel-rust has none, D53–D58): it says only what holds for every value of the declared
//! types, and stays silent where a type is not known, such as that of a connector's record.
//!
//! Which types a function or an operator takes is asked of the runtime itself, with a sample value
//! of each type, so the two cannot disagree.

use crate::eval::library;
use cel::common::ast::{
    CallExpr, ComprehensionExpr, EntryExpr, Expr, IdedExpr, LiteralValue, MapExpr, operators as op,
};
use cel::{Context, ExecutionError, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The type of a value, as far as it is known.
#[derive(Debug, Clone, PartialEq)]
pub enum Ty {
    /// Any value.
    Any,
    /// The element of a list that has none.
    Never,
    Null,
    Bool,
    Int,
    Uint,
    Double,
    /// A JSON number, which is an `int` or a `double` depending on how it is written.
    Number,
    String,
    /// One of these strings.
    OneOf(BTreeSet<String>),
    Bytes,
    Timestamp,
    Duration,
    List(Box<Ty>),
    /// A map with other fields than these too.
    Map(BTreeMap<String, Ty>),
}

/// What a manifest site needs an expression to answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    Anything,
    Bool,
    Number,
}

impl Ty {
    /// The type of a value that a manifest writes out.
    pub fn of(v: &serde_json::Value) -> Self {
        use serde_json::Value as J;
        match v {
            J::Null => Ty::Null,
            J::Bool(_) => Ty::Bool,
            J::Number(n) if n.is_i64() => Ty::Int,
            J::Number(n) if n.is_u64() => Ty::Uint,
            J::Number(_) => Ty::Double,
            J::String(_) => Ty::String,
            J::Array(items) => Ty::List(Box::new(match items.as_slice() {
                [] => Ty::Any,
                items => items.iter().map(Ty::of).fold(Ty::Never, Ty::or),
            })),
            J::Object(o) => Ty::Map(o.iter().map(|(k, v)| (k.clone(), Ty::of(v))).collect()),
        }
    }

    fn or(self, other: Ty) -> Ty {
        use Ty::*;
        match (self, other) {
            (Never, t) | (t, Never) => t,
            (a, b) if a == b => a,
            (OneOf(mut a), OneOf(b)) => {
                a.extend(b);
                OneOf(a)
            }
            (OneOf(_), String) | (String, OneOf(_)) => String,
            (List(a), List(b)) => List(Box::new(a.or(*b))),
            (Map(_), Map(_)) => Map(BTreeMap::new()),
            (Int | Double | Number, Int | Double | Number) => Number,
            _ => Any,
        }
    }

    /// Values equal only within a family. `None` for a type that says nothing.
    fn family(&self) -> Option<&'static str> {
        Some(match self {
            Ty::Any | Ty::Never | Ty::Null => return None,
            Ty::Bool => "bool",
            Ty::Int | Ty::Uint | Ty::Double | Ty::Number => "number",
            Ty::String | Ty::OneOf(_) => "string",
            Ty::Bytes => "bytes",
            Ty::Timestamp => "timestamp",
            Ty::Duration => "duration",
            Ty::List(_) => "list",
            Ty::Map(_) => "map",
        })
    }

    fn samples(&self) -> Vec<Value> {
        let text = |s: &str| Value::String(Arc::new(s.to_owned()));
        match self {
            Ty::Any | Ty::Never => vec![],
            Ty::Null => vec![Value::Null],
            Ty::Bool => vec![Value::Bool(true)],
            Ty::Int => vec![Value::Int(1)],
            Ty::Uint => vec![Value::UInt(1)],
            Ty::Double => vec![Value::Float(1.5)],
            Ty::Number => vec![Value::Int(1), Value::Float(1.5)],
            Ty::String | Ty::OneOf(_) => ["1", "2026-01-01T00:00:00Z", "1s"].map(text).to_vec(),
            Ty::Bytes => vec![Value::Bytes(Arc::new(vec![b'a']))],
            Ty::Timestamp => vec![Value::Timestamp(Default::default())],
            Ty::Duration => vec![Value::Duration(Default::default())],
            Ty::List(of) => vec![Value::List(Arc::new(
                of.samples().into_iter().take(1).collect(),
            ))],
            Ty::Map(_) => vec![crate::ExprValue::map([]).0],
        }
    }

    fn of_value(v: &Value) -> Ty {
        match v {
            Value::Null => Ty::Null,
            Value::Bool(_) => Ty::Bool,
            Value::Int(_) => Ty::Int,
            Value::UInt(_) => Ty::Uint,
            Value::Float(_) => Ty::Double,
            Value::String(_) => Ty::String,
            Value::Bytes(_) => Ty::Bytes,
            Value::Timestamp(_) => Ty::Timestamp,
            Value::Duration(_) => Ty::Duration,
            Value::List(items) if !items.is_empty() => Ty::List(Box::new(
                items.iter().map(Ty::of_value).fold(Ty::Never, Ty::or),
            )),
            Value::List(_) => Ty::List(Box::new(Ty::Any)),
            Value::Map(_) => Ty::Map(BTreeMap::new()),
            _ => Ty::Any,
        }
    }
}

impl std::fmt::Display for Ty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Ty::Int => "int",
            Ty::Uint => "uint",
            Ty::Double => "double",
            Ty::Null => "null",
            other => other.family().unwrap_or("value"),
        })
    }
}

/// What `expr` can never do, each a sentence without a final stop. `vars` gives the types of the
/// variables it may read. One that is left out may hold anything.
pub fn problems(expr: &str, vars: &[(&str, Ty)], want: Want) -> Vec<String> {
    let Ok(program) = cel::Program::compile(expr) else {
        return Vec::new();
    };
    let mut check = Check {
        vars: vars
            .iter()
            .map(|(n, t)| ((*n).to_owned(), t.clone()))
            .collect(),
        runtime: library(),
        said: Vec::new(),
    };
    let answer = check.infer(program.expression());
    let wanted = match want {
        Want::Anything => None,
        Want::Bool => Some(("bool", "true or false")),
        Want::Number => Some(("number", "a number")),
    };
    if let (Some((family, words)), Some(got)) = (wanted, answer.family())
        && family != got
    {
        check.say(format!("answers a {got}, and this place needs {words}"));
    }
    check.said
}

struct Check {
    vars: BTreeMap<String, Ty>,
    runtime: Context<'static, 'static>,
    said: Vec<String>,
}

impl Check {
    fn say(&mut self, what: String) {
        if !self.said.contains(&what) {
            self.said.push(what);
        }
    }

    fn infer(&mut self, e: &IdedExpr) -> Ty {
        match &e.expr {
            Expr::Unspecified | Expr::Struct(_) => Ty::Any,
            Expr::Ident(name) => self.vars.get(name).cloned().unwrap_or(Ty::Any),
            Expr::Literal(l) => match l {
                LiteralValue::Null => Ty::Null,
                LiteralValue::Boolean(_) => Ty::Bool,
                LiteralValue::Int(_) => Ty::Int,
                LiteralValue::UInt(_) => Ty::Uint,
                LiteralValue::Double(_) => Ty::Double,
                LiteralValue::String(s) => Ty::OneOf([s.inner().to_owned()].into()),
                LiteralValue::Bytes(_) => Ty::Bytes,
            },
            Expr::List(l) => Ty::List(Box::new(
                l.elements
                    .iter()
                    .map(|e| self.infer(e))
                    .fold(Ty::Never, Ty::or),
            )),
            Expr::Map(m) => self.map(m),
            Expr::Select(s) => {
                let of = self.infer(&s.operand);
                let field = self.field(&of, &s.field);
                if s.test { Ty::Bool } else { field }
            }
            Expr::Comprehension(c) => self.comprehension(c),
            Expr::Call(c) => self.call(c),
        }
    }

    fn map(&mut self, m: &MapExpr) -> Ty {
        let mut fields = BTreeMap::new();
        for entry in &m.entries {
            let EntryExpr::MapEntry(entry) = &entry.expr else {
                continue;
            };
            self.infer(&entry.key);
            let value = self.infer(&entry.value);
            if let Expr::Literal(LiteralValue::String(key)) = &entry.key.expr {
                fields.insert(key.inner().to_owned(), value);
            }
        }
        Ty::Map(fields)
    }

    fn comprehension(&mut self, c: &ComprehensionExpr) -> Ty {
        let element = match self.infer(&c.iter_range) {
            Ty::List(of) => *of,
            Ty::Map(_) => Ty::String,
            other => {
                if let Some(family) = other.family() {
                    self.say(format!("loops over a {family}"));
                }
                Ty::Any
            }
        };
        let start = self.infer(&c.accu_init);
        let saved = self.vars.clone();
        self.vars.insert(c.iter_var.clone(), element);
        self.vars.insert(c.accu_var.clone(), start.clone());
        self.infer(&c.loop_cond);
        let step = self.infer(&c.loop_step);
        self.vars.insert(c.accu_var.clone(), start.or(step));
        let result = self.infer(&c.result);
        self.vars = saved;
        result
    }

    fn field(&mut self, of: &Ty, name: &str) -> Ty {
        match of {
            Ty::Map(fields) => fields.get(name).cloned().unwrap_or(Ty::Any),
            other => {
                if let Some(family) = other.family() {
                    self.say(format!(
                        "reads `.{name}` of a {family}, which has no fields"
                    ));
                }
                Ty::Any
            }
        }
    }

    fn call(&mut self, c: &CallExpr) -> Ty {
        let args: Vec<Ty> = c
            .target
            .iter()
            .map(|t| &**t)
            .chain(&c.args)
            .map(|a| self.infer(a))
            .collect();
        match (c.func_name.as_str(), args.as_slice()) {
            (op::LOGICAL_AND | op::LOGICAL_OR | op::LOGICAL_NOT, args) => {
                for arg in args {
                    self.needs_bool(arg, "`&&`, `||` and `!` need true or false");
                }
                Ty::Bool
            }
            (op::CONDITIONAL, [condition, yes, no]) => {
                self.needs_bool(condition, "a condition needs true or false");
                yes.clone().or(no.clone())
            }
            (op::NOT_STRICTLY_FALSE, _) => Ty::Bool,
            (op::EQUALS | op::NOT_EQUALS, [a, b]) => {
                self.can_equal(a, b);
                Ty::Bool
            }
            (op::IN, [a, Ty::List(of)]) => {
                match c.args.get(1).map(|l| &l.expr) {
                    // Each element of a list that is written out has to be possible.
                    // Only literals: a list in a list in a list would be worked out again each time.
                    Some(Expr::List(l)) if l.elements.iter().all(is_literal) => {
                        for e in &l.elements {
                            let element = self.infer(e);
                            self.can_equal(a, &element);
                        }
                    }
                    _ => self.can_equal(a, of),
                }
                Ty::Bool
            }
            (op::INDEX, [Ty::List(of), Ty::Int | Ty::Number | Ty::Any]) => (**of).clone(),
            (op::INDEX, [map @ Ty::Map(_), Ty::OneOf(key)]) if key.len() == 1 => {
                let key = key.first().cloned().unwrap_or_default();
                self.field(map, &key)
            }
            (op::INDEX, [Ty::Map(_), _]) => Ty::Any,
            (op::ADD, [Ty::List(a), Ty::List(b)]) => {
                Ty::List(Box::new((**a).clone().or((**b).clone())))
            }
            (name, args) => self.sampled(name, args, c.target.is_some()),
        }
    }

    fn needs_bool(&mut self, got: &Ty, why: &str) {
        if let Some(family) = got.family().filter(|f| *f != "bool") {
            self.say(format!("{why}, not a {family}"));
        }
    }

    fn can_equal(&mut self, a: &Ty, b: &Ty) {
        if let (Some(x), Some(y)) = (a.family(), b.family())
            && x != y
        {
            self.say(format!("compares a {x} with a {y}, which are never equal"));
        }
        if let (Ty::OneOf(x), Ty::OneOf(y)) = (a, b)
            && x.is_disjoint(y)
        {
            let (one, of) = if x.len() < y.len() { (x, y) } else { (y, x) };
            let words = |s: &BTreeSet<String>| {
                let quoted: Vec<_> = s.iter().map(|v| format!("'{v}'")).collect();
                quoted.join(", ")
            };
            self.say(format!(
                "compares with {}, which is none of the values it can be ({})",
                words(one),
                words(of)
            ));
        }
    }

    /// Call the function with samples of its arguments' types.
    fn sampled(&mut self, name: &str, args: &[Ty], member: bool) -> Ty {
        // The calls to try grow with each argument, and no function has more than three and a target.
        if args.len() > 4 {
            return Ty::Any;
        }
        let mut calls: Vec<Vec<Value>> = vec![vec![]];
        for arg in args {
            let samples = arg.samples();
            calls = calls
                .iter()
                .flat_map(|call| {
                    samples
                        .iter()
                        .map(|s| [&call[..], std::slice::from_ref(s)].concat())
                })
                .collect();
        }
        // An argument that can be anything has no samples, and then nothing is known.
        if calls.is_empty() || args.is_empty() {
            return Ty::Any;
        }
        let mut answer = Ty::Never;
        let mut refused = Vec::new();
        for call in &calls {
            match self.run(name, call, member) {
                Ok(v) => answer = answer.or(Ty::of_value(&v)),
                Err(e) if wrong_types(&e) => {
                    let types: Vec<_> = call.iter().map(|v| Ty::of_value(v).to_string()).collect();
                    refused.push(types.join(" and "));
                }
                Err(_) => {}
            }
        }
        refused.dedup();
        if let Some(types) = refused.first() {
            let called = name.trim_matches(['_', '@']).trim_matches('_');
            let said = if args.contains(&Ty::Number) && refused.len() < calls.len() {
                format!(
                    "`{called}` fails on {types}: a number is an int when it is written without a \
                     fraction, so convert it with double() first"
                )
            } else {
                format!("`{called}` does not take {types}")
            };
            self.say(said);
        }
        if answer == Ty::Never { Ty::Any } else { answer }
    }

    fn run(&self, name: &str, call: &[Value], member: bool) -> Result<Value, ExecutionError> {
        let mut scope = self.runtime.new_inner_scope();
        let mut idents = Vec::new();
        for (i, value) in call.iter().enumerate() {
            let ident = format!("a{i}");
            scope.add_variable_from_value(ident.clone(), value.clone());
            idents.push(IdedExpr {
                id: 0,
                expr: Expr::Ident(ident),
            });
        }
        let target = member.then(|| Box::new(idents.remove(0)));
        scope.resolve(&IdedExpr {
            id: 0,
            expr: Expr::Call(CallExpr {
                func_name: name.to_owned(),
                target,
                args: idents,
            }),
        })
    }
}

fn is_literal(e: &IdedExpr) -> bool {
    matches!(e.expr, Expr::Literal(_))
}

fn wrong_types(e: &ExecutionError) -> bool {
    matches!(
        e,
        ExecutionError::NoSuchOverload(_)
            | ExecutionError::UnsupportedBinaryOperator(..)
            | ExecutionError::UnexpectedType { .. }
            | ExecutionError::ValuesNotComparable(..)
            | ExecutionError::UnsupportedIndex(..)
            | ExecutionError::UnsupportedKeyType(_)
            | ExecutionError::UnsupportedTargetType { .. }
            | ExecutionError::NotSupportedAsMethod { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entity() -> Ty {
        let one_of = |v: &[&str]| Ty::OneOf(v.iter().map(|s| (*s).to_owned()).collect());
        Ty::Map(
            [
                ("name", Ty::String),
                ("archived", Ty::Bool),
                ("count", Ty::Int),
                ("coverage", Ty::Number),
                ("tier", one_of(&["gold", "silver"])),
                ("tags", Ty::List(Box::new(Ty::String))),
                ("rows", Ty::List(Box::new(Ty::Map(BTreeMap::new())))),
                ("extra", Ty::Map(BTreeMap::new())),
            ]
            .map(|(k, t)| (k.to_owned(), t))
            .into(),
        )
    }

    fn said(expr: &str, want: Want) -> Vec<String> {
        let vars = [
            ("entity", entity()),
            (
                "policy",
                Ty::of(
                    &json!({"max": 3, "apps": ["a"], "none": [], "ratio": 0.5, "big": u64::MAX, "nothing": null}),
                ),
            ),
        ];
        problems(expr, &vars, want)
    }

    #[test]
    fn what_can_work_is_left_alone() {
        for expr in [
            "entity.archived == false && entity.count > 2 && entity.coverage >= 80",
            "entity.coverage > 0.8 && double(entity.coverage) * 100.0 > 80.0",
            "entity.count == 1.0 && entity.count < policy.max",
            "entity.tier == 'gold' || entity.tier in ['gold', 'silver']",
            "entity.tags.exists(t, t.startsWith('a')) && 'x' in entity.tags && size(entity.tags) > 0",
            "entity.tags.map(t, t.split(':')[0]).filter(t, t != '').join(',') != ''",
            "entity.rows.all(r, r.n > 1 && r.name == 'x') && entity.extra.anything.at.all",
            "!has(entity.extra.x) && entity.extra['y'] == 3",
            "entity.name.matches('^a') ? entity.count > 1 : entity.unknownField",
            "timestamp(entity.name) > timestamp('2026-01-01T00:00:00Z') - duration('24h')",
            "entity.tags.filter(t, !(t in policy.apps)).size() == 0 && !('x' in policy.none)",
            "entity.rows.exists_one(r, r.x) && entity.extra.exists(k, k == 'a')",
            "anything.goes(1) && inbound.x.size() == 0",
            "entity.name == null",
        ] {
            assert_eq!(said(expr, Want::Bool), [""; 0], "{expr}");
        }
        assert_eq!(said("entity.tags.size()", Want::Number), [""; 0]);
        assert_eq!(said("1 +", Want::Bool), [""; 0]);
    }

    #[test]
    fn what_can_never_work_is_said_once() {
        for (expr, part) in [
            (
                "entity.name",
                "answers a string, and this place needs true or false",
            ),
            ("size(entity.tags)", "answers a number"),
            ("entity.count == '3'", "compares a number with a string"),
            ("entity.tier == 'bronze'", "'bronze', which is none of"),
            (
                "entity.tier in ['gold', 'bronze']",
                "'bronze', which is none of",
            ),
            ("3 in entity.tags", "compares a number with a string"),
            ("entity.count < '3'", "`<` does not take int and string"),
            ("entity.name + 1 == ''", "`+` does not take string and int"),
            ("entity.coverage * 100 > 80", "`*` fails on double and int"),
            (
                "entity.coverage * 100.0 > 80.0",
                "`*` fails on int and double",
            ),
            (
                "entity.count.startsWith('a')",
                "`startsWith` does not take int and string",
            ),
            (
                "entity.tags.reverse() == []",
                "`reverse` does not take list",
            ),
            ("size(entity.count) > 1", "`size` does not take int"),
            ("entity.name && true", "need true or false, not a string"),
            ("!entity.count", "need true or false, not a number"),
            (
                "entity.name ? true : false",
                "a condition needs true or false",
            ),
            ("entity.name.first == 'a'", "reads `.first` of a string"),
            ("has(entity.tags.first)", "reads `.first` of a list"),
            ("entity.name.exists(c, c == 'a')", "loops over a string"),
            ("entity.tags.all(t, t)", "need true or false, not a string"),
            (
                "entity.tags.exists(t, t == 3)",
                "compares a string with a number",
            ),
            ("'a' in entity.name", "`in` does not take string and string"),
        ] {
            let said = said(expr, Want::Bool);
            assert_eq!(said.len(), 1, "{expr}: {said:?}");
            assert!(said[0].contains(part), "{expr}: {said:?}");
        }
        assert_eq!(said("entity.name", Want::Number).len(), 1);
    }

    #[test]
    fn every_kind_of_value_has_a_type() {
        // Each side is right for one type only, so a wrong or a lost type shows.
        for (expr, wrong) in [
            ("bytes('a') == 'a'", "compares a bytes with a string"),
            ("b'a' == 'a'", "compares a bytes with a string"),
            ("duration('1s') == 1", "compares a duration with a number"),
            ("timestamp('2026-01-01T00:00:00Z') == 1", "a timestamp with"),
            (
                "(timestamp('2026-01-01T00:00:00Z') - duration('1h')) == 1",
                "a timestamp with",
            ),
            ("uint('1') == '1'", "compares a number with a string"),
            ("-1u < 0", "`-` does not take uint"),
            ("[1, 2.5][0] == 'a'", "compares a number with a string"),
            (
                "[['a'], ['b']][0][0] == 1",
                "compares a string with a number",
            ),
            ("{'a': 1}.a == 'x'", "compares a number with a string"),
            ("{'a': 1}['a'] == 'x'", "compares a number with a string"),
            (
                "entity.extra.map(k, k)[0] == 1",
                "compares a string with a number",
            ),
            ("entity.count.all(x, x)", "loops over a number"),
            ("entity.name.first == 1", "reads `.first` of a string"),
            (
                "!entity.name",
                "`&&`, `||` and `!` need true or false, not a string",
            ),
            (
                "(entity.name ? 1 : 2) == 1",
                "a condition needs true or false",
            ),
            (
                "(entity.archived ? 'a' : entity.name) == 1",
                "a string with a number",
            ),
            (
                "policy.ratio + 1.0 > 0.0 && policy.big == 'x'",
                "a number with a string",
            ),
            (
                "policy.max + policy.ratio > 1.0",
                "`+` does not take int and double",
            ),
        ] {
            let said = said(expr, Want::Bool);
            assert!(said.iter().any(|s| s.contains(wrong)), "{expr}: {said:?}");
        }
        // What holds anything, or nothing yet, can be right.
        for expr in [
            "[] == entity.tags && policy.none == ['a'] && entity.extra.any == 1",
            "[1, 'a'][0] == 'a' && {'a': 1, 'b': 'x'}[entity.name] == 1",
            "null == entity.name && policy.nothing == 1",
            "entity.archived ? null : entity.count > 1",
        ] {
            assert_eq!(said(expr, Want::Bool), Vec::<String>::new(), "{expr}");
        }
        assert!(said("1 +", Want::Bool).is_empty(), "reported as cel.syntax");
    }

    #[test]
    fn a_call_with_many_arguments_does_not_take_forever() {
        // Each argument has three samples, so trying all of them would never end.
        let long = format!("size({}) > 0", vec!["entity.name"; 40].join(", "));
        assert!(said(&long, Want::Bool).is_empty());
    }
}
