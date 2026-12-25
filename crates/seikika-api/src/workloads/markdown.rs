//! An entity's workloads as Markdown, for the MCP `workloads` tool.

use serde_json::Value;
use std::fmt::Write;

/// Problems written out for one workload; the structured answer has the rest.
const MAX_PROBLEMS: usize = 5;

fn text<'a>(v: &'a Value, field: &str) -> &'a str {
    v[field].as_str().unwrap_or_default()
}

/// The body of `GET /v1/entities/{id}/workloads`, as Markdown.
pub(crate) fn markdown(v: &Value) -> String {
    let mut s = String::new();
    let id = text(v, "entity");
    if let Some(who) = v["items"]["visible_to"].as_str() {
        return format!("The workloads of `{id}` are visible to {who}.\n");
    }
    if let Some(why) = v["problem"].as_str() {
        let _ = writeln!(s, "Cannot show the workloads of `{id}`: {why}.");
        return s;
    }
    if v["selection"].is_null() {
        return format!("`{id}` names no Kubernetes workloads.\n");
    }
    let items = v["items"].as_array().map_or(&[][..], Vec::as_slice);
    let _ = writeln!(
        s,
        "**{}** workload(s) of `{id}`, by label selector `{}`:",
        v["total"],
        text(&v["selection"], "selector")
    );
    for w in items {
        workload(&mut s, w);
    }
    for c in v["clusters"].as_array().into_iter().flatten() {
        let name = c["cluster"].as_str().unwrap_or(text(c, "connector"));
        let _ = match c["last_read"].as_str() {
            Some(at) if c["stale"] == true => writeln!(
                s,
                "\n_Cluster {name} was last read at {at}, longer ago than it should be._"
            ),
            Some(at) => writeln!(s, "\n_Cluster {name} was last read at {at}._"),
            None => writeln!(s, "\n_Cluster {name} has not been read yet._"),
        };
    }
    s
}

fn workload(s: &mut String, w: &Value) {
    let _ = write!(
        s,
        "- {} `{}/{}` in {}: **{}**",
        text(w, "kind"),
        text(w, "namespace"),
        text(w, "name"),
        text(w, "cluster"),
        text(w, "status")
    );
    if let (Some(ready), Some(desired)) = (
        w["replicas"]["ready"].as_u64(),
        w["replicas"]["desired"].as_u64(),
    ) {
        let _ = write!(s, ", {ready} of {desired} ready");
    }
    s.push('\n');
    let problems = w["problems"].as_array().map_or(&[][..], Vec::as_slice);
    for p in problems.iter().take(MAX_PROBLEMS) {
        let _ = writeln!(
            s,
            "  - {} ({}): {}",
            text(p, "object"),
            text(p, "reason"),
            text(p, "message")
        );
    }
    if problems.len() > MAX_PROBLEMS {
        let _ = writeln!(s, "  - … {} more", problems.len() - MAX_PROBLEMS);
    }
}
