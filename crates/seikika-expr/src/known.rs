//! Conservative CEL evaluation for file facts available before collection.
use cel::common::ast::{EntryExpr, Expr, IdedExpr};
/// Evaluate a projection or selector only when every field it can access is already known.
/// In particular, an absent input to `has` on a proposed file is unknown, not false.
pub fn known_value(
    source: &str,
    root: &str,
    fields: &serde_json::Value,
) -> Option<serde_json::Value> {
    let expression = cel::Program::compile(source).ok()?;
    evaluate_known(expression.expression(), root, fields)
}

/// Recover individually known fields of a literal mapping without inventing values for the rest.
pub fn known_projection(
    source: &str,
    root: &str,
    fields: &serde_json::Value,
) -> serde_json::Map<String, serde_json::Value> {
    let mut out = serde_json::Map::new();
    let Ok(program) = cel::Program::compile(source) else {
        return out;
    };
    let Expr::Map(map) = &program.expression().expr else {
        return out;
    };
    for entry in &map.entries {
        let EntryExpr::MapEntry(row) = &entry.expr else {
            continue;
        };
        let Expr::Literal(cel::common::ast::LiteralValue::String(key)) = &row.key.expr else {
            return Default::default();
        };
        if let Some(value) = evaluate_known(&row.value, root, fields) {
            out.insert(key.inner().to_owned(), value);
        }
    }
    out
}

fn evaluate_known(
    node: &IdedExpr,
    root: &str,
    fields: &serde_json::Value,
) -> Option<serde_json::Value> {
    if !reads_known(node, root, fields) {
        return None;
    }
    let value = crate::ExprValue::from_json(fields);
    crate::with_vars(&[(root, &value)], |ctx| {
        // Subexpressions retain their parsed AST and node IDs.
        ctx.0
            .resolve(node)
            .map_err(|e| e.to_string())
            .and_then(|v| crate::ExprValue(v).to_json())
    })
    .ok()
}

fn reads_known(node: &IdedExpr, root: &str, fields: &serde_json::Value) -> bool {
    match &node.expr {
        Expr::Literal(_) => true,
        Expr::Select(s) => matches!(&s.operand.expr,Expr::Ident(id) if id==root) && fields.get(&s.field).is_some(),
        Expr::Call(c) => c.target.iter().map(|v|v.as_ref()).chain(c.args.iter()).all(|e|reads_known(e,root,fields)),
        Expr::Map(m) => m.entries.iter().all(|e|matches!(&e.expr,EntryExpr::MapEntry(row) if reads_known(&row.key,root,fields) && reads_known(&row.value,root,fields))),
        Expr::List(l) => l.elements.iter().all(|e|reads_known(e,root,fields)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn partial_records_do_not_turn_missing_inputs_into_exemptions() {
        let facts = json!({"path":"src/lib.rs"});
        assert_eq!(known_value("has(record.lines)", "record", &facts), None);
        assert_eq!(known_value("record['lines']", "record", &facts), None);
        assert_eq!(
            known_value("record.path == 'src/lib.rs'", "record", &facts),
            Some(json!(true))
        );
        let fields = known_projection(
            "{'id': 'file:' + record.path, 'large': record.lines > 2}",
            "record",
            &facts,
        );
        assert_eq!(json!(fields), json!({"id":"file:src/lib.rs"}));
    }
}
