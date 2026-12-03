//! The entity view as Markdown, for the MCP `entity_view` tool and `-o md`.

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

/// The view as a short Markdown page: what it is, who owns it, where it lives, and what is next.
pub fn markdown(v: &Value) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "**{}** ({}, `{}`)",
        text(&v["name"]),
        text(&v["kind"]["title"]),
        text(&v["id"])
    );
    if let Some(about) = v["kind"]["description"].as_str() {
        let _ = writeln!(s, "\n{about}");
    }
    let _ = writeln!(s, "\n{}", owner_line(v));
    if let Some(url) = v["location"]["url"].as_str() {
        let _ = writeln!(s, "Source: {url}");
    }
    for f in v["facts"].as_array().into_iter().flatten() {
        let label = f["label"]
            .as_str()
            .map_or_else(|| text(&f["field"]), str::to_owned);
        let _ = writeln!(s, "{label}: {} {}", text(&f["value"]), text(&f["unit"]));
    }
    let standings = v["standings"].as_array().cloned().unwrap_or_default();
    if !standings.is_empty() {
        let _ = writeln!(s, "\nStandings:");
    }
    for st in &standings {
        standing(&mut s, st);
    }
    s
}
