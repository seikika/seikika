//! The entity view as Markdown, for the MCP `entity_view` tool and `seikika display preview -o md`:
//! the same page a person sees, one heading per section question (entity-pages.md principle 7).

use serde_json::Value;
use std::fmt::Write as _;

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn owner_line(v: &Value) -> String {
    let o = &v["owner"];
    if o.get("hidden").is_some() {
        return "Owner: hidden from you".into();
    }
    let status = o["status"]
        .as_str()
        .map(|s| format!(", {s}"))
        .unwrap_or_default();
    format!(
        "Owner: {} (from {}{status})",
        text(&o["owner"]),
        text(&o["source"])
    )
}

fn next_line(st: &Value) -> String {
    let n = &st["next"];
    let rules = n["rules"]
        .as_array()
        .map(|r| r.iter().map(text).collect::<Vec<_>>().join(", "));
    match n["state"].as_str() {
        Some("unrun") => format!(
            "not established: run {} and report again",
            rules.unwrap_or_default()
        ),
        Some("top") => "top level reached".into(),
        Some("blocked") => format!(
            "next {} needs {}",
            text(&n["level"]),
            rules.unwrap_or_default()
        ),
        _ => String::new(),
    }
}

fn standing(s: &mut String, st: &Value) {
    let level = st["level"].as_str().unwrap_or("hidden");
    let next = next_line(st);
    let tail = if next.is_empty() {
        String::new()
    } else {
        format!(" — {next}")
    };
    let _ = writeln!(s, "- **{}**: {level}{tail}", text(&st["title"]));
    for r in st["rules"].as_array().into_iter().flatten() {
        if r["outcome"] != "pass" && !r["fix"].is_null() {
            let _ = writeln!(
                s,
                "  - {} ({}): {}",
                text(&r["name"]),
                text(&r["outcome"]),
                text(&r["fix"])
            );
        }
    }
}

/// How many related entities a relation lists before counting the rest.
const LISTED: usize = 6;

/// The view laid out by its page: who owns it, then one heading per section, each block as text.
/// Blocks the view has no data for are left out, and so are sections left empty, as on the page.
pub fn markdown(v: &Value) -> String {
    let mut s = format!(
        "**{}** ({}, `{}`)\n\n{}\n",
        text(&v["name"]),
        text(&v["kind"]["title"]),
        text(&v["id"]),
        owner_line(v)
    );
    for section in v["page"]["sections"].as_array().into_iter().flatten() {
        let id = section["id"].as_str().unwrap_or_default();
        let body: Vec<String> = section["blocks"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter_map(|(i, b)| {
                let (name, params) = b.as_object()?.iter().next()?;
                let params = match &v["blocks"][format!("{id}/{i}")] {
                    Value::Null => params.clone(),
                    shaped if shaped["hidden"] == true => return None,
                    shaped if shaped.get("error").is_some() => {
                        return Some(format!("> {name}: {}", text(&shaped["error"])));
                    }
                    shaped => shaped["params"].clone(),
                };
                block_text(v, name, &params)
                    .map(|t| t.trim_end().to_owned())
                    .filter(|t| !t.is_empty())
            })
            .collect();
        if body.is_empty() {
            continue;
        }
        let heading = section["question"].as_str().unwrap_or(id);
        let _ = write!(s, "\n## {heading}\n\n{}\n", body.join("\n\n"));
    }
    s
}

/// One block as text, or nothing when the view has no data for it.
fn block_text(v: &Value, name: &str, params: &Value) -> Option<String> {
    match name {
        "about" => about_text(v, params),
        "facts" => Some(facts_text(v)),
        "standings" => {
            let mut s = String::new();
            for st in v["standings"].as_array().into_iter().flatten() {
                standing(&mut s, st);
            }
            Some(s)
        }
        "next-steps" => Some(next_steps_text(v)),
        "relations" => Some(relations_text(v, &params["labels"])),
        "location" => Some(
            v["location"]["url"]
                .as_str()
                .unwrap_or("No source reports where this lives.")
                .to_owned(),
        ),
        "table" => table_text(params),
        "note" => params["text"].as_str().map(str::to_owned),
        // An extension block's text form is its `text` param, which the core evaluates like any other.
        other if other.contains('/') => Some(params["text"].as_str().map_or_else(
            || format!("_{other}: shown on the page, with no text form_"),
            str::to_owned,
        )),
        // The page's list of every field, its context panel and its actions have no short text form.
        _ => None,
    }
}

fn about_text(v: &Value, params: &Value) -> Option<String> {
    let about = params["text"]
        .as_str()
        .or(v["kind"]["description"].as_str())?;
    let mut s = about.trim().to_owned();
    if let Some(link) = params["link"].as_str().filter(|l| web(l)) {
        let _ = write!(s, " ({link})");
    }
    Some(s)
}

fn facts_text(v: &Value) -> String {
    let mut s = String::new();
    for f in v["facts"].as_array().into_iter().flatten() {
        let label = f["label"]
            .as_str()
            .map_or_else(|| text(&f["field"]), str::to_owned);
        let unit = f["unit"]
            .as_str()
            .map(|u| format!(" {u}"))
            .unwrap_or_default();
        let _ = writeln!(s, "- {label}: {}{unit}", text(&f["value"]));
    }
    s
}

fn next_steps_text(v: &Value) -> String {
    let mut s = String::new();
    for st in v["standings"].as_array().into_iter().flatten() {
        if matches!(st["next"]["state"].as_str(), Some("blocked" | "unrun")) {
            let _ = writeln!(s, "- **{}**: {}", text(&st["title"]), next_line(st));
        }
    }
    s
}

/// Related entities grouped by relation, in the words the kind's `relations` labels give.
fn relations_text(v: &Value, labels: &Value) -> String {
    let mut s = String::new();
    for (side, key, far) in [("in", "^", "from"), ("out", "", "to")] {
        let mut groups: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for e in v["relations"][side].as_array().into_iter().flatten() {
            let rel = text(&e["relation"]);
            let label = match &labels[format!("{key}{rel}")] {
                Value::Bool(false) => continue,
                Value::String(l) => l.clone(),
                _ if side == "in" => format!("{rel} (inbound)"),
                _ => rel,
            };
            groups.entry(label).or_default().push(text(&e[far]));
        }
        for (label, ids) in groups {
            let more = ids.len().saturating_sub(LISTED);
            let mut listed: Vec<String> =
                ids.iter().take(LISTED).map(|i| format!("`{i}`")).collect();
            if more > 0 {
                listed.push(format!("and {more} more"));
            }
            let _ = writeln!(s, "- {label} ({}): {}", ids.len(), listed.join(", "));
        }
    }
    s
}

fn web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Text that stays inside one Markdown table cell: no row breaks and no column breaks.
fn cell_text(v: &Value) -> String {
    text(v).replace(['\r', '\n'], " ").replace('|', "\\|")
}

/// An evaluated `table` as a Markdown table, or its `empty` text when no row is left.
fn table_text(params: &Value) -> Option<String> {
    let columns: Vec<String> = params["columns"]
        .as_array()
        .into_iter()
        .flatten()
        .map(cell_text)
        .collect();
    let rows = params["rows"].as_array()?;
    if rows.is_empty() {
        return params["empty"].as_str().map(str::to_owned);
    }
    let cell = |c: &Value| {
        let t = cell_text(&c["text"]);
        match c["link"].as_str().filter(|l| web(l)) {
            Some(l) => format!("[{t}]({l})"),
            None => t,
        }
    };
    let mut s = format!(
        "| {} |\n|{}\n",
        columns.join(" | "),
        " --- |".repeat(columns.len())
    );
    for row in rows {
        let cells: Vec<String> = row.as_array().into_iter().flatten().map(cell).collect();
        let _ = writeln!(s, "| {} |", cells.join(" | "));
    }
    let total = params["total"].as_u64().unwrap_or_default();
    if total > rows.len() as u64 {
        let _ = write!(s, "\n{} of {total} shown.", rows.len());
    }
    Some(s)
}
