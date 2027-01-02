//! Shared SQL subset and evidence JSON semantics for all engines.
use super::Result;
use serde_json::Value;
use sqlparser::{
    ast::{self, BinaryOperator, VisitMut, VisitorMut},
    dialect::GenericDialect,
    parser::Parser,
};
use std::{collections::BTreeSet, ops::ControlFlow};
#[derive(Default)]
struct Guard {
    relations: BTreeSet<String>,
}
impl VisitorMut for Guard {
    type Break = &'static str;
    fn pre_visit_relation(&mut self, name: &mut ast::ObjectName) -> ControlFlow<Self::Break> {
        if let Some(relation) = name.0.last().and_then(|part| part.as_ident()) {
            self.relations.insert(relation.value.to_ascii_lowercase());
        }
        ControlFlow::Continue(())
    }
    fn pre_visit_statement(&mut self, s: &mut ast::Statement) -> ControlFlow<Self::Break> {
        if !matches!(s, ast::Statement::Query(_)) {
            return ControlFlow::Break("only SELECT queries are allowed");
        }
        ControlFlow::Continue(())
    }
    fn pre_visit_query(&mut self, q: &mut ast::Query) -> ControlFlow<Self::Break> {
        if q.with.as_ref().is_some_and(|w| w.recursive) || !q.locks.is_empty() {
            return ControlFlow::Break("locks and recursive queries are disabled");
        }
        ControlFlow::Continue(())
    }
    fn pre_visit_select(&mut self, s: &mut ast::Select) -> ControlFlow<Self::Break> {
        if s.into.is_some() {
            return ControlFlow::Break("SELECT INTO is disabled");
        }
        if let Some(ast::Expr::Value(v)) = &mut s.selection
            && let ast::Value::Number(n, _) = &v.value
            && (n == "0" || n == "1")
        {
            v.value = ast::Value::Boolean(n == "1");
        }
        ControlFlow::Continue(())
    }
    fn pre_visit_table_factor(&mut self, t: &mut ast::TableFactor) -> ControlFlow<Self::Break> {
        match t {
            ast::TableFactor::Table { args: None, .. }
            | ast::TableFactor::Derived { .. }
            | ast::TableFactor::NestedJoin { .. } => ControlFlow::Continue(()),
            _ => ControlFlow::Break("table functions and external scans are disabled"),
        }
    }
    fn pre_visit_expr(&mut self, e: &mut ast::Expr) -> ControlFlow<Self::Break> {
        if let ast::Expr::Function(f) = e
            && !matches!(
                f.name.to_string().to_ascii_lowercase().as_str(),
                "sum"
                    | "count"
                    | "min"
                    | "max"
                    | "avg"
                    | "coalesce"
                    | "nullif"
                    | "lower"
                    | "upper"
                    | "length"
                    | "trim"
                    | "substr"
                    | "substring"
                    | "replace"
                    | "abs"
                    | "round"
                    | "json_extract"
                    | "json_raw"
                    | "row_number"
                    | "rank"
                    | "concat"
                    | "string_agg"
                    | "instr"
            )
        {
            return ControlFlow::Break("function is outside the read-only SQL subset");
        }
        if matches!(e,ast::Expr::Value(v) if matches!(v.value,ast::Value::Placeholder(_))) {
            return ControlFlow::Break("parameters are unsupported");
        }
        ControlFlow::Continue(())
    }
    fn post_visit_expr(&mut self, e: &mut ast::Expr) -> ControlFlow<Self::Break> {
        if let ast::Expr::BinaryOp { op, left, right } = e
            && matches!(op, BinaryOperator::Arrow | BinaryOperator::LongArrow)
        {
            let name = if *op == BinaryOperator::Arrow {
                "json_raw"
            } else {
                "json_extract"
            };
            *e = call(name, [left, right]);
        }
        ControlFlow::Continue(())
    }
}

pub(super) fn call<'a>(
    name: &str,
    operands: impl IntoIterator<Item = &'a mut Box<ast::Expr>>,
) -> ast::Expr {
    let args = operands
        .into_iter()
        .map(|x| {
            ast::FunctionArg::Unnamed(ast::FunctionArgExpr::Expr(*std::mem::replace(
                x,
                Box::new(ast::Expr::Value(ast::Value::Null.into())),
            )))
        })
        .collect();
    ast::Expr::Function(ast::Function {
        name: ast::ObjectName::from(ast::Ident::new(name)),
        uses_odbc_syntax: false,
        parameters: ast::FunctionArguments::None,
        args: ast::FunctionArguments::List(ast::FunctionArgumentList {
            duplicate_treatment: None,
            args,
            clauses: vec![],
        }),
        filter: None,
        null_treatment: None,
        over: None,
        within_group: vec![],
    })
}

pub(super) fn parse(sql: &str) -> Result<(ast::Statement, BTreeSet<String>)> {
    if sql.len() > 65536 {
        return Err("SQL exceeds 64 KiB".into());
    }
    let mut stmts = Parser::new(&GenericDialect {})
        .with_recursion_limit(64)
        .try_with_sql(sql)?
        .parse_statements()?;
    if stmts.len() != 1 {
        return Err("expected exactly one query".into());
    }
    let mut stmt = stmts.remove(0);
    let mut guard = Guard::default();
    if let ControlFlow::Break(why) = stmt.visit(&mut guard) {
        return Err(why.into());
    }
    Ok((stmt, guard.relations))
}

pub(super) fn extract(
    s: &str,
    path: &str,
    raw: bool,
) -> std::result::Result<Option<String>, &'static str> {
    let data: Value = serde_json::from_str(s).map_err(|_| "invalid JSON")?;
    let mut value = &data;
    if path != "$" {
        let keys = path.strip_prefix("$.").unwrap_or(path);
        // A syntax error must not look like a missing field to COALESCE.
        if keys.starts_with('$')
            || keys.contains(['[', ']', '"', '\\'])
            || keys.split('.').any(str::is_empty)
        {
            return Err("expected a simple dotted JSON object path");
        }
        for key in keys.split('.') {
            let Some(next) = value.get(key) else {
                return Ok(None);
            };
            value = next;
        }
    }
    Ok(match value {
        _ if raw => Some(value.to_string()),
        Value::Null => None,
        Value::Bool(b) => Some(i64::from(*b).to_string()),
        Value::String(v) => Some(v.clone()),
        v => Some(v.to_string()),
    })
}
