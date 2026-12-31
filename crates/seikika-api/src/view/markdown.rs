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
    // As on the page: the team is named only when it isn't the owner.
    let team = o["team"]
        .as_str()
        .filter(|t| o["owner"].as_str() != Some(&format!("group:{t}")))
        .map(|t| format!("; reported by team {t}"))
        .unwrap_or_default();
    format!(
        "Owner: {} (from {}{status}{team})",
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
            s.push_str(&agreement_text(&v["results"]));
            Some(s)
        }
        "next-steps" => Some(next_steps_text(v)),
        "relations" => Some(relations_text(v, &params["labels"])),
        // As on the page: a link, else the path with no link, else nothing (the section drops).
        "location" => v["location"]["url"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| {
                v["fields"]["path"]
                    .as_str()
                    .map(|p| format!("`{p}` (the portal's `repository` policy would link it)"))
            }),
        "table" => table_text(params),
        "note" => params["text"].as_str().map(str::to_owned),
        // An extension block's text form is its `text` param, which the core evaluates like any other.
        other if other.contains('/') => Some(params["text"].as_str().map_or_else(
            || format!("_{other}: shown on the page, with no text form_"),
            str::to_owned,
        )),
        // The page's list of every field, its context panel and its actions have no short text form.
        _ => federation_text(v, name),
    }
}

/// A federation block as text, from the federated view's v2 keys; nothing for a lone portal's view.
fn federation_text(v: &Value, name: &str) -> Option<String> {
    match name {
        "term-note" => term_text(&v["term"]),
        "namespaces" => listed(&v["namespaces"], namespace_text),
        "facet" => listed(&v["foreign"], facet_text),
        "sources" => {
            listed(&v["sources"], source_text).map(|s| s + &conflicts_text(&v["reported"]))
        }
        "findings" => listed(&v["findings"], |f| {
            format!(
                "- {} `{}`: {}",
                text(&f["severity"]),
                text(&f["code"]),
                text(&f["message"])
            )
        }),
        _ => None,
    }
}

/// One line or card per item of a federated view's list, or nothing when the view has none.
fn listed(items: &Value, line: impl Fn(&Value) -> String) -> Option<String> {
    let lines: Vec<String> = items.as_array()?.iter().map(line).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// What the kind's word means in a federated view, as the `term-note` block says it.
fn term_text(t: &Value) -> Option<String> {
    let name = text(&t["name"]);
    let whose = t["qualifier"]
        .as_str()
        .map_or_else(|| "this portal's".to_owned(), |q| format!("{q}'s"));
    let mut s = match t["meaning"].as_str()? {
        "shared" => match t["steward"].as_str() {
            Some(steward) => format!("{name} is a shared term, stewarded by {steward}."),
            None => format!("{name} is a shared term."),
        },
        "inherited" => {
            format!("{name} is inherited: each portal here uses its parent's definition.")
        }
        "distinct" => format!(
            "This is {whose} {name}. Other portals define a {name} of their own, and this view keeps them apart."
        ),
        "collision" => format!(
            "More than one portal declares {name} with a different owner or definition. This is {whose} {name}, kept separate from the others."
        ),
        _ => return None,
    };
    for u in t["uses"].as_array().into_iter().flatten() {
        if u["kind"] != t["name"] {
            let _ = write!(
                s,
                " {} calls it a {}.",
                text(&u["portal"]),
                text(&u["kind"])
            );
        }
    }
    Some(s)
}

fn namespace_text(n: &Value) -> String {
    let mut s = format!("- **{}** (`{}`", text(&n["label"]), text(&n["namespace"]));
    if let Some(owner) = n["owner"].as_str() {
        let _ = write!(s, ", owned by {owner}");
    }
    s.push(')');
    let facts: Vec<String> = n["facts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            let unit = f["unit"]
                .as_str()
                .map(|u| format!(" {u}"))
                .unwrap_or_default();
            format!("{}: {}{unit}", text(&f["label"]), text(&f["value"]))
        })
        .collect();
    if !facts.is_empty() {
        let _ = write!(s, ": {}", facts.join("; "));
    }
    s
}

fn facet_text(f: &Value) -> String {
    let fields: Vec<String> = f["fields"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| format!("{k}: {}", text(v)))
        .collect();
    format!(
        "- As {}'s {}: {}",
        text(&f["portal"]),
        text(&f["kind"]),
        fields.join("; ")
    )
}

/// Where more than one source measured a scorecard, whether they agree, as `standings` says it.
fn agreement_text(results: &Value) -> String {
    let mut s = String::new();
    for (card, r) in results.as_object().into_iter().flatten() {
        let sources = r["sources"].as_array().map_or(&[][..], Vec::as_slice);
        if sources.len() < 2 {
            continue;
        }
        let levels: Vec<String> = sources
            .iter()
            .map(|x| format!("{} says {}", text(&x["portal"]), text(&x["level"])))
            .collect();
        let verdict = if r["agreement"] == true {
            "agree"
        } else {
            "disagree"
        };
        let _ = writeln!(s, "- {card}: sources {verdict} ({})", levels.join("; "));
    }
    s
}

/// Fields the sources disagree on, as the `sources` block lists them under the sources.
fn conflicts_text(reported: &Value) -> String {
    let mut s = String::new();
    for (field, r) in reported.as_object().into_iter().flatten() {
        if r["conflict"] == true {
            let says: Vec<String> = r["values"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(portal, v)| format!("{portal} says {}", text(v)))
                .collect();
            let _ = write!(s, "\n- Sources disagree on `{field}`: {}", says.join("; "));
        }
    }
    s
}

fn source_text(src: &Value) -> String {
    let title = src["title"]
        .as_str()
        .map_or_else(|| text(&src["portal"]), str::to_owned);
    let primary = if src["primary"] == true {
        " (primary)"
    } else {
        ""
    };
    let team = src["team"]
        .as_str()
        .map(|t| format!(", team {t}"))
        .unwrap_or_default();
    format!(
        "- {title}{primary}{team}: reports it as a {}",
        text(&src["kind"])
    )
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

/// A field name in words, as the page labels it: `testsPerKloc` reads "Tests per kloc".
pub(crate) fn words(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| chars[j]);
        let next = chars.get(i + 1);
        match c {
            '.' | '_' | '-' => {
                if !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            c if c.is_uppercase()
                && prev.is_some_and(|p| {
                    p.is_lowercase()
                        || p.is_ascii_digit()
                        || (p.is_uppercase() && next.is_some_and(|n| n.is_lowercase()))
                }) =>
            {
                out.push(' ');
                out.extend(c.to_lowercase());
            }
            c => out.extend(c.to_lowercase()),
        }
    }
    let mut chars = out.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The featured facts, then the ones this entity has no value for, named once as the page does.
fn facts_text(v: &Value) -> String {
    let mut s = String::new();
    let mut missing = Vec::new();
    for f in v["facts"].as_array().into_iter().flatten() {
        let label = f["label"]
            .as_str()
            .map_or_else(|| words(&text(&f["field"])), str::to_owned);
        if f["value"].is_null() || f["value"].as_str() == Some("") {
            missing.push(label);
            continue;
        }
        let unit = f["unit"]
            .as_str()
            .map(|u| format!(" {u}"))
            .unwrap_or_default();
        // A list reads as its count, as the page shows it.
        let value = f["value"]
            .as_array()
            .map_or_else(|| text(&f["value"]), |l| l.len().to_string());
        let _ = writeln!(s, "- {label}: {value}{unit}");
    }
    if !missing.is_empty() {
        let _ = writeln!(
            s,
            "\nNot recorded in this snapshot: {}.",
            missing.join(", ")
        );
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

/// One line of related entities, the first few by id.
fn related_line(s: &mut String, label: &str, ids: &[String]) {
    let more = ids.len().saturating_sub(LISTED);
    let mut listed: Vec<String> = ids.iter().take(LISTED).map(|i| format!("`{i}`")).collect();
    if more > 0 {
        listed.push(format!("and {more} more"));
    }
    let _ = writeln!(s, "- {label} ({}): {}", ids.len(), listed.join(", "));
}

/// Related entities grouped by relation, in the words the kind's `relations` labels give.
fn relations_text(v: &Value, labels: &Value) -> String {
    let mut s = String::new();
    for (side, key, far) in [("in", "^", "from"), ("out", "", "to")] {
        let mut groups: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for e in v["relations"][side].as_array().into_iter().flatten() {
            let rel = text(&e["relation"]);
            // Without a label the relation reads in words, with its field name for a query.
            let label = match &labels[format!("{key}{rel}")] {
                Value::Bool(false) => continue,
                Value::String(l) => l.clone(),
                _ if side == "in" => format!("{}, inbound (`{rel}`)", words(&rel)),
                _ => format!("{} (`{rel}`)", words(&rel)),
            };
            groups.entry(label).or_default().push(text(&e[far]));
        }
        for (label, ids) in groups {
            related_line(&mut s, &label, &ids);
        }
    }
    for t in v["relations"]["through"].as_array().into_iter().flatten() {
        let ids: Vec<String> = t["entities"]
            .as_array()
            .into_iter()
            .flatten()
            .map(text)
            .collect();
        related_line(&mut s, &text(&t["label"]), &ids);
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
