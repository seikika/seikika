//! Loops that make a list from a map visit its keys in one order. The specification leaves the order
//! open and the `cel` crate picks a new one for each evaluation, so `m.map(k, k)` would give a field
//! another value each time a portal is derived.
//!
//! [`fix`] wraps what `map` and `filter` loop over in a call that no expression can name. It gives
//! the keys of a map as a sorted list, and any other value back as it is. The answers of `all`,
//! `exists` and `exists_one` do not depend on the order.

use cel::common::ast::{CallExpr, EntryExpr, Expr, IdedExpr};
use cel::common::types::{CelBool, CelInt, CelList, CelMap, CelString, CelUInt, DYN_TYPE};
use cel::common::value::{CowVal, Val};
use cel::{DeclarationError, Env, ExecutionError};

/// The space keeps it out of reach of expressions.
const ORDERED: &str = "~ in order";

/// Booleans, then numbers, then strings: each by value, strings by code point.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Rank<'k> {
    Bool(bool),
    Number(i128),
    Text(&'k str),
}

fn rank<'k>(key: &'k (dyn Val + '_)) -> Option<Rank<'k>> {
    if let Some(s) = key.downcast_ref::<CelString>() {
        Some(Rank::Text(s.inner()))
    } else if let Some(i) = key.downcast_ref::<CelInt>() {
        Some(Rank::Number((*i.inner()).into()))
    } else if let Some(u) = key.downcast_ref::<CelUInt>() {
        Some(Rank::Number((*u.inner()).into()))
    } else {
        key.downcast_ref::<CelBool>()
            .map(|b| Rank::Bool(*b.inner()))
    }
}

fn keys_in_order<'b, 'v>(mut args: Vec<CowVal<'b, 'v>>) -> Result<CowVal<'b, 'v>, ExecutionError> {
    let given = args
        .pop()
        .ok_or_else(ExecutionError::missing_argument_or_target)?;
    let Some(map) = given.downcast_ref::<CelMap>() else {
        return Ok(given);
    };
    let mut keys: Vec<&dyn Val> = map.keys().map(|k| k.inner()).collect();
    keys.sort_by(|a, b| rank(*a).cmp(&rank(*b)));
    let keys: Vec<Box<dyn Val>> = keys.into_iter().map(Val::clone_as_boxed).collect();
    Ok(CowVal::owned(CelList::from(keys)))
}

/// Make the call that [`fix`] writes known to `env`.
pub(crate) fn declare(env: &mut Env) -> Result<(), DeclarationError> {
    env.add_overload_with(ORDERED, ORDERED, vec![DYN_TYPE], keys_in_order)
}

/// Wrap the range of each loop in `e` that makes a list.
pub(crate) fn fix(e: &mut IdedExpr) {
    match &mut e.expr {
        Expr::Comprehension(c) => {
            fix(&mut c.iter_range);
            for part in [
                &mut c.accu_init,
                &mut c.loop_cond,
                &mut c.loop_step,
                &mut c.result,
            ] {
                fix(part);
            }
            if matches!(c.accu_init.expr, Expr::List(_)) && !is_list(&c.iter_range) {
                let range = std::mem::take(&mut c.iter_range);
                c.iter_range = IdedExpr {
                    id: range.id,
                    expr: Expr::Call(CallExpr {
                        func_name: ORDERED.into(),
                        target: None,
                        args: vec![range],
                    }),
                };
            }
        }
        Expr::Call(c) => c
            .target
            .iter_mut()
            .map(|t| &mut **t)
            .chain(&mut c.args)
            .for_each(fix),
        Expr::List(l) => l.elements.iter_mut().for_each(fix),
        Expr::Map(m) => entries(&mut m.entries),
        Expr::Struct(s) => entries(&mut s.entries),
        Expr::Select(s) => fix(&mut s.operand),
        Expr::Ident(_) | Expr::Literal(_) | Expr::Unspecified => {}
    }
}

/// Whether `e` is a list whatever the data: one written out, or made by `map` or `filter`.
fn is_list(e: &IdedExpr) -> bool {
    match &e.expr {
        Expr::List(_) => true,
        Expr::Comprehension(c) => matches!(c.accu_init.expr, Expr::List(_)),
        _ => false,
    }
}

fn entries(entries: &mut [cel::common::ast::IdedEntryExpr]) {
    for entry in entries {
        match &mut entry.expr {
            EntryExpr::MapEntry(e) => {
                fix(&mut e.key);
                fix(&mut e.value);
            }
            EntryExpr::StructField(f) => fix(&mut f.value),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::question::Question;
    use crate::{Expr, ExprValue};
    use serde_json::json;

    #[test]
    fn a_list_made_from_a_map_is_in_the_order_of_its_keys() {
        let entity = ExprValue::from_json(&json!({
            "m": {"e": 5, "B": 2, "a": 1, "é": 6, "d": 4, "c": {"z": 1, "y": 2, "x": 3}},
            "tags": ["b", "a"],
        }));
        for (source, answer) in [
            ("entity.m.map(k, k)", json!(["B", "a", "c", "d", "e", "é"])),
            (
                "entity.m.filter(k, k != 'a')",
                json!(["B", "c", "d", "e", "é"]),
            ),
            (
                "entity.m.map(k, k == 'c', entity.m[k].map(i, i))",
                json!([["x", "y", "z"]]),
            ),
            ("[entity.m].map(m, m.map(k, k).size())", json!([6])),
            ("entity.tags.map(t, t)", json!(["b", "a"])),
            (
                "entity.tags.map(t, entity.m.filter(k, k < 'a'))",
                json!([["B"], ["B"]]),
            ),
        ] {
            for _ in 0..20 {
                let expr = Expr::compile(source).unwrap();
                let got = expr.eval(&[("entity", &entity)]).unwrap().to_json();
                assert_eq!(got, Ok(answer.clone()), "{source}");
                let asked = Question::compile(source).unwrap();
                let got = asked.eval(&[("entity", &entity)]).unwrap().to_json();
                assert_eq!(got, Ok(answer.clone()), "asked: {source}");
            }
        }
        let mixed = Expr::compile("{'a': 0, 10: 0, 9u: 0, true: 0, -1: 0}.map(k, k)").unwrap();
        for _ in 0..20 {
            let got = mixed.eval(&[]).unwrap().to_json();
            assert_eq!(got, Ok(json!([true, -1, 9, 10, "a"])));
        }
    }

    #[test]
    fn an_error_names_what_the_expression_says() {
        let expr = Expr::compile("entity.n.map(k, k)").unwrap();
        let entity = ExprValue::from_json(&json!({"n": 1}));
        let said = expr.eval(&[("entity", &entity)]).unwrap_err();
        assert!(!said.contains("in order"), "{said}");
    }
}
