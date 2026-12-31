//! An entity's panels as Markdown, for the MCP `panels` tool.

use serde_json::Value;
use std::fmt::Write;

fn text<'a>(v: &'a Value, field: &str) -> &'a str {
    v[field].as_str().unwrap_or_default()
}

/// `{panels: [the body of GET /v1/entities/{id}/panels/{panel}]}`, as Markdown.
pub(crate) fn markdown(v: &Value) -> String {
    let panels = v["panels"].as_array().map_or(&[][..], Vec::as_slice);
    if panels.is_empty() {
        return "This entity has no tool panels. A portal shows builds, incidents and what else its \
                tools know once an operator adds a `panels` rule to its manifest: \
                https://seikika.com/operators/tool-panels/\n"
            .into();
    }
    let mut s = String::new();
    for p in panels {
        panel(&mut s, p);
    }
    s
}

fn panel(s: &mut String, p: &Value) {
    let _ = write!(s, "## {} (`{}`)", text(p, "title"), text(p, "name"));
    for link in p["links"].as_array().into_iter().flatten() {
        let _ = write!(s, " · {}", text(link, "url"));
    }
    s.push_str("\n\n");
    if let Some(who) = p["items"]["visible_to"].as_str() {
        let _ = writeln!(s, "Visible to {who}.\n");
        return;
    }
    let items = p["items"].as_array().map_or(&[][..], Vec::as_slice);
    for item in items {
        line(s, item);
    }
    let sources = p["sources"].as_array().map_or(&[][..], Vec::as_slice);
    let read = sources.iter().any(|c| c["state"] == "read");
    if let Some(empty) = p["empty"].as_str() {
        let _ = writeln!(s, "{empty}.");
    }
    if p["total"].as_u64() > Some(items.len() as u64) {
        let _ = writeln!(s, "- … {} in total", p["total"]);
    }
    // What a source says is below, with its name.
    let said = |why: &str| sources.iter().any(|c| c["problem"] == why);
    if let Some(why) = p["problem"].as_str().filter(|why| !said(why)) {
        let _ = writeln!(s, "\nProblem: {why}.");
    }
    for c in sources {
        let name = text(c, "connector");
        let _ = match text(c, "state") {
            "failed" => writeln!(s, "\n_{name} could not be read: {}._", text(c, "problem")),
            "unknown" if !read => {
                let (key, why) = (text(c, "key"), text(c, "problem"));
                writeln!(s, "\n_{name} shows nothing for `{key}`: {why}._")
            }
            "unread" => writeln!(s, "\n_{name} has not been read yet._"),
            "read" => writeln!(s, "\n_{name} read at {}._", text(c, "read_at")),
            _ => Ok(()),
        };
    }
    s.push('\n');
}

fn line(s: &mut String, item: &Value) {
    let _ = write!(s, "- ");
    if let Some(status) = item["status"].as_str() {
        let _ = write!(s, "**{status}** ");
    }
    let _ = write!(s, "{}", text(item, "title"));
    if let Some(detail) = item["detail"].as_str() {
        let _ = write!(s, ": {detail}");
    }
    for fact in item["facts"].as_array().into_iter().flatten() {
        let value = match &fact["value"] {
            Value::String(v) => v.clone(),
            v => v.to_string(),
        };
        let _ = write!(s, " · {} {value}", text(fact, "label"));
    }
    for field in ["at", "url"] {
        if let Some(v) = item[field].as_str() {
            let _ = write!(s, " · {v}");
        }
    }
    s.push('\n');
}
