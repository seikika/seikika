//! Validate SQL before resolving sources. Attach live reads to expressions
//! over keys, so joins and filters can eliminate keys before hydration.
use super::live::Reads;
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
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

pub(super) type Lookups = Arc<Mutex<Option<(Reads, BTreeMap<String, Value>)>>>;

fn text_array(value: &dyn Array) -> DfResult<&StringArray> {
    value
        .as_any()
        .downcast_ref::<StringArray>()
        .ok_or_else(|| DataFusionError::Execution("expected text".into()))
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
                        (Some(v), Some(k)) => result.append_option(
                            super::grammar::extract(v, k, raw)
                                .map_err(|e| DataFusionError::Execution(e.into()))?,
                        ),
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
