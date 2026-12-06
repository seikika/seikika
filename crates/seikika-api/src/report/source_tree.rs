//! Keep nested report publications within the wire JSON decoder's nesting budget.
//! Short trees use the original children arrays. A deep tree stores the same child
//! envelopes in a parent-indexed table. Index zero denotes the publishing portal.

use serde_json::{Value, json};

const INLINE_EDGES: usize = 24;

fn rows<'a>(report: &'a Value, field: &str) -> &'a [Value] {
    report[field].as_array().map_or(&[], Vec::as_slice)
}

fn take_rows(report: &mut Value, field: &str) -> Vec<Value> {
    match report.as_object_mut().and_then(|obj| obj.remove(field)) {
        Some(Value::Array(rows)) => rows,
        _ => Vec::new(),
    }
}

fn needs_table(report: &Value) -> bool {
    let mut pending = vec![(report, 0)];
    while let Some((node, depth)) = pending.pop() {
        if depth > INLINE_EDGES || node.get("sourceTree").is_some() {
            return true;
        }
        pending.extend(
            rows(node, "children")
                .iter()
                .map(|child| (&child["report"], depth + 1)),
        );
    }
    false
}

/// Move child envelopes into a shallow table. A nested table's local parent
/// indices are rebased when its publisher is included by another portal.
pub(super) fn compact(report: &mut Value) {
    if !needs_table(report) {
        return;
    }
    let mut table = Vec::new();
    let mut pending: Vec<_> = take_rows(report, "children")
        .into_iter()
        .rev()
        .map(|row| (0, row))
        .collect();
    while let Some((parent, mut child)) = pending.pop() {
        if !child.is_object() {
            continue;
        }
        let index = table.len() + 1;
        let body = &mut child["report"];
        pending.extend(
            take_rows(body, "children")
                .into_iter()
                .rev()
                .map(|row| (index, row)),
        );
        let nested = take_rows(body, "sourceTree");
        child["parent"] = json!(parent);
        table.push(child);
        let offset = table.len();
        for (row, mut entry) in nested.into_iter().enumerate() {
            // Only backward parent references describe a tree. An invalid row
            // remains an unavailable source and cannot introduce a cycle.
            let old = entry["parent"]
                .as_u64()
                .and_then(|p| usize::try_from(p).ok());
            if !entry.is_object() || old.is_none_or(|p| p > row) {
                entry =
                    json!({"key": format!("invalid-{row}"), "error": "Invalid source tree entry."});
            }
            let owner = match old {
                Some(p) if p > 0 && p <= row => offset + p,
                _ => index,
            };
            entry["parent"] = json!(owner);
            table.push(entry);
        }
    }
    report["children"] = json!([]);
    report["sourceTree"] = Value::Array(table);
}

pub(super) fn child_report<'a>(children: &'a [Value], path: &[String]) -> Option<&'a Value> {
    let (first, mut rest) = path.split_first()?;
    let mut report = children
        .iter()
        .find(|c| c["key"].as_str() == Some(first))?
        .get("report")?;
    while let Some((next, tail)) = rest.split_first() {
        if let Some(table) = report["sourceTree"].as_array() {
            let mut parent = 0;
            for (index, row) in table.iter().enumerate() {
                if row["parent"].as_u64() == Some(parent) && row["key"].as_str() == Some(&rest[0]) {
                    report = row.get("report")?;
                    rest = &rest[1..];
                    if rest.is_empty() {
                        return Some(report);
                    }
                    parent = (index + 1) as u64;
                }
            }
            if parent == 0 {
                return None;
            }
        } else {
            report = rows(report, "children")
                .iter()
                .find(|c| c["key"].as_str() == Some(next))?
                .get("report")?;
            rest = tail;
        }
    }
    Some(report)
}
