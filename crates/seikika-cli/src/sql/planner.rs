//! Validate SQL before resolving sources. Attach live reads to expressions
//! over keys, so joins and filters can eliminate keys before hydration.
use super::{Result, live::Reads};
use datafusion::{
    arrow::{
        array::{Array, Int64Array, StringArray, StringBuilder},
        datatypes::DataType,
    },
    common::{
        Column, DataFusionError, Result as DfResult,
        tree_node::{Transformed, TreeNode},
    },
    logical_expr::{ColumnarValue, Expr, LogicalPlan, ScalarUDF, Union, Volatility, create_udf},
    prelude::SessionContext,
    sql::{
        parser::Statement,
        sqlparser::{
            ast::{self, BinaryOperator, VisitMut, VisitorMut},
            dialect::GenericDialect,
            parser::Parser,
        },
    },
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::ControlFlow,
    sync::{Arc, Mutex},
};

pub(super) type Lookups = Arc<Mutex<Option<(Reads, BTreeMap<String, Value>)>>>;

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
            let args = [left, right]
                .into_iter()
                .map(|x| {
                    ast::FunctionArg::Unnamed(ast::FunctionArgExpr::Expr(*std::mem::replace(
                        x,
                        Box::new(ast::Expr::Value(ast::Value::Null.into())),
                    )))
                })
                .collect();
            *e = ast::Expr::Function(ast::Function {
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
            });
        }
        ControlFlow::Continue(())
    }
}

pub(super) fn parse(sql: &str) -> Result<(Statement, BTreeSet<String>)> {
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
    Ok((Statement::Statement(Box::new(stmt)), guard.relations))
}

fn text_array(value: &dyn Array) -> DfResult<&StringArray> {
    value
        .as_any()
        .downcast_ref::<StringArray>()
        .ok_or_else(|| DataFusionError::Execution("expected text".into()))
}

fn extract(s: &str, path: &str, raw: bool) -> DfResult<Option<String>> {
    let data: Value =
        serde_json::from_str(s).map_err(|_| DataFusionError::Execution("invalid JSON".into()))?;
    let mut value = &data;
    if path != "$" {
        let keys = path.strip_prefix("$.").unwrap_or(path);
        // A syntax error must not look like a missing field to COALESCE.
        if keys.starts_with('$')
            || keys.contains(['[', ']', '"', '\\'])
            || keys.split('.').any(str::is_empty)
        {
            return Err(DataFusionError::Execution(
                "expected a simple dotted JSON object path".into(),
            ));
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

pub(super) fn register_json(ctx: &SessionContext) {
    for (name, raw) in [("json_extract", false), ("json_raw", true)] {
        ctx.register_udf(create_udf(
            name,
            vec![DataType::Utf8; 2],
            DataType::Utf8,
            Volatility::Immutable,
            Arc::new(move |args| {
                let arrays = ColumnarValue::values_to_arrays(args)?;
                let strings = text_array(arrays[0].as_ref())?;
                let paths = text_array(arrays[1].as_ref())?;
                let mut result = StringBuilder::with_capacity(strings.len(), 0);
                for (input, key) in strings.iter().zip(paths.iter()) {
                    match (input, key) {
                        (Some(v), Some(k)) => result.append_option(extract(v, k, raw)?),
                        _ => result.append_null(),
                    }
                }
                Ok(ColumnarValue::Array(Arc::new(result.finish())))
            }),
        ));
    }
}

fn lookup(live: Lookups, source: &'static str, field: String, ty: DataType) -> ScalarUDF {
    create_udf(
        &format!("{source}_{field}"),
        vec![DataType::Utf8],
        ty.clone(),
        Volatility::Volatile,
        Arc::new(move |args| {
            let arrays = ColumnarValue::values_to_arrays(args)?;
            let keys = text_array(arrays[0].as_ref())?;
            // Never nest a provider's blocking runtime in a DataFusion worker.
            tokio::task::block_in_place(|| {
                let mut state = live
                    .lock()
                    .map_err(|_| DataFusionError::Execution("lookup state unavailable".into()))?;
                let (client, cache) = state
                    .as_mut()
                    .ok_or_else(|| DataFusionError::Execution("lookup before execution".into()))?;
                let mut numbers = Int64Array::builder(keys.len());
                let mut strings = StringBuilder::with_capacity(keys.len(), 0);
                for key in keys {
                    let data = if let Some(key) = key {
                        &client
                            .observe(source, key, cache)
                            .map_err(|e| DataFusionError::Execution(e.to_string()))?[&field]
                    } else {
                        &Value::Null
                    };
                    if ty == DataType::Int64 {
                        numbers
                            .append_option(data.as_i64().or_else(|| data.as_bool().map(i64::from)));
                    } else {
                        strings.append_option(data.as_str())
                    }
                }
                Ok(ColumnarValue::Array(if ty == DataType::Int64 {
                    Arc::new(numbers.finish())
                } else {
                    Arc::new(strings.finish())
                }))
            })
        }),
    )
}

fn expand(expr: Expr, inputs: &[&LogicalPlan], live: &Lookups) -> DfResult<Transformed<Expr>> {
    let Expr::Column(ref col) = expr else {
        return Ok(Transformed::no(expr));
    };
    for input in inputs {
        let Ok((qualifier, field)) = input.schema().qualified_field_from_column(col) else {
            continue;
        };
        let Some(name) = field.metadata().get("seikika.source") else {
            continue;
        };
        let (source, key) = match name.as_str() {
            "github.repositories" => ("repository", "full_name"),
            "github.branch_protection" => ("protection", "full_name"),
            "argocd.applications" => ("application", "name"),
            _ => return Err(DataFusionError::Plan("unknown live table".into())),
        };
        let udf = lookup(
            live.clone(),
            source,
            col.name.clone(),
            field.data_type().clone(),
        );
        let key = Expr::Column(Column::new(qualifier.cloned(), key));
        return Ok(Transformed::yes(udf.call(vec![key])));
    }
    Ok(Transformed::no(expr))
}

pub(super) fn hydrate(plan: LogicalPlan, live: &Lookups) -> DfResult<LogicalPlan> {
    let result = plan.transform_up_with_subqueries(|node| {
        let original = node.clone();
        let inputs = original.inputs();
        let project = matches!(
            node,
            LogicalPlan::Projection(_) | LogicalPlan::Aggregate(_) | LogicalPlan::Window(_)
        );
        node.map_expressions(|expr| {
            let (relation, name) = expr.qualified_name();
            let mut updated = expr.transform_up(|e| expand(e, &inputs, live))?;
            if project && updated.transformed && !matches!(updated.data, Expr::Alias(_)) {
                updated.data = updated.data.alias_qualified(relation, name);
            }
            Ok(updated)
        })?
        .map_data(refresh_live_schema)
    })?;
    Ok(result.data)
}

// A lookup produces an ordinary value. Cached parent schemas can still mark
// it as a live field, causing a second lookup under the user's column alias.
fn refresh_live_schema(node: LogicalPlan) -> DfResult<LogicalPlan> {
    if !node
        .schema()
        .fields()
        .iter()
        .any(|field| field.metadata().contains_key("seikika.source"))
    {
        return Ok(node);
    }
    match node {
        // recompute_schema keeps a union's old schema when its width is unchanged.
        LogicalPlan::Union(union) => {
            Union::try_new_with_loose_types(union.inputs).map(LogicalPlan::Union)
        }
        _ => node.recompute_schema(),
    }
}
