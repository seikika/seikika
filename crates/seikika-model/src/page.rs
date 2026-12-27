//! Page specs: the sections and blocks an entity page shows (entity-pages.md §4).
//!
//! Templates are written in the same YAML operators write and ship with Seikika. The report
//! carries them as `pageTemplates`, so every reader lays out the page the same way.

use crate::extend::Conflict;
use crate::manifest::{Kind, KindDisplay};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The templates that ship with Seikika, by name, as YAML.
const TEMPLATES: &[(&str, &str)] = &[
    ("guide", include_str!("../pages/guide.yaml")),
    ("improve", include_str!("../pages/improve.yaml")),
    ("map", include_str!("../pages/map.yaml")),
    ("model", include_str!("../pages/model.yaml")),
];

/// The blocks the built-in pages use. A page spec may name only these, or an extension block
/// (a name containing `/`).
pub const BLOCKS: &[&str] = &[
    "about",
    "facts",
    "standings",
    "next-steps",
    "relations",
    "context",
    "location",
    "actions",
    "fields",
    "table",
    "note",
    "term-note",
    "namespaces",
    "facet",
    "sources",
    "findings",
    "own",
];

/// The template every kind uses until its display chooses another.
pub const DEFAULT_TEMPLATE: &str = "guide";

/// The template the reserved kinds use until their display chooses another.
pub const MODEL_TEMPLATE: &str = "model";

/// The template `kind` uses when its display names none: `model` for a reserved kind, else `guide`.
pub fn default_template(kind: &Kind) -> &'static str {
    if kind.reserved {
        MODEL_TEMPLATE
    } else {
        DEFAULT_TEMPLATE
    }
}

/// The question each reserved kind's own section answers (docs/design/reserved-kinds.md §5).
const OWN_QUESTIONS: [(&str, &str); 15] = [
    ("Portal", "What does it hold?"),
    ("Scorecard", "How do the entities it rates do?"),
    ("Rule", "Which entities fail it?"),
    ("Kind", "What's in it?"),
    ("Field", "What values does it take?"),
    ("PortalConnector", "What does it bring in?"),
    ("Rubric", "What does it ask, and how do assessments go?"),
    ("Track", "What does it hold?"),
    ("Campaign", "How far along is it?"),
    ("Assessment", "What did it find?"),
    ("Action", "What does it do, and to what?"),
    ("Language", "How much is written in it, and what checks it?"),
    ("Unit", "What is in it, and what is it written in?"),
    ("User", "What do they belong to and own?"),
    ("Group", "What does it own, and how is it doing?"),
];

/// The question `kind`'s own section answers, if it is a reserved kind with one.
pub fn own_question(kind: &str) -> Option<&'static str> {
    OWN_QUESTIONS
        .iter()
        .find(|(name, _)| *name == kind)
        .map(|(_, question)| *question)
}

/// Every template, parsed.
pub fn templates() -> Map<String, Value> {
    TEMPLATES
        .iter()
        .map(|(name, yaml)| {
            let spec: Value =
                serde_norway::from_str(yaml).expect("built-in page templates are valid YAML");
            ((*name).to_owned(), spec)
        })
        .collect()
}

/// The block names a page spec uses, in order.
pub fn block_names(spec: &Value) -> Vec<String> {
    spec["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|s| s["blocks"].as_array().into_iter().flatten())
        .filter_map(|b| b.as_object()?.keys().next().cloned())
        .collect()
}

/// Per section id, each `(key, page entry)` that set part of it; an empty key set the whole section.
type Origins = BTreeMap<String, Vec<(String, String)>>;

/// Apply a tier 2 `page` to a template's sections. An entry whose `id` exists replaces the keys it
/// sets; a new `id` goes `after:` the named section, or last; `remove: true` drops the section.
/// Returns, per section id, which `page` entry set it (`page/sections/N`) or each key (`…/key`).
fn patch(mut sections: Vec<Value>, page: &Value) -> (Vec<Value>, Origins, Vec<(String, String)>) {
    let mut origins = Origins::new();
    let mut removed = Vec::new();
    for (pi, entry) in page["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let Some(id) = entry["id"].as_str() else {
            continue;
        };
        let from = format!("page/sections/{pi}");
        let at = sections.iter().position(|s| s["id"] == id);
        if entry["remove"] == true {
            if let Some(i) = at {
                sections.remove(i);
                origins.remove(id);
                removed.push((id.to_owned(), format!("{from}/remove")));
            }
            continue;
        }
        let mut fresh = entry.clone();
        if let Some(o) = fresh.as_object_mut() {
            o.remove("after");
            o.remove("remove");
        }
        match at {
            Some(i) => {
                for (key, value) in fresh.as_object().into_iter().flatten() {
                    if key == "id" {
                        continue;
                    }
                    sections[i][key] = value.clone();
                    origins
                        .entry(id.to_owned())
                        .or_default()
                        .push((key.clone(), format!("{from}/{key}")));
                }
            }
            None => {
                let after = entry["after"]
                    .as_str()
                    .and_then(|a| sections.iter().position(|s| s["id"] == a));
                let i = after.map_or(sections.len(), |a| a + 1);
                sections.insert(i, fresh);
                origins
                    .entry(id.to_owned())
                    .or_default()
                    .push((String::new(), from));
            }
        }
    }
    (sections, origins, removed)
}

/// Append `display.pages` to the page of each kind it names. A package can define the kind, and its
/// file is not the operator's to edit. What the operator writes applies after what the package wrote.
pub(crate) fn arrange(doc: &mut Value) -> Vec<Conflict> {
    let Some(pages) = doc["display"]["pages"].as_object().cloned() else {
        return Vec::new();
    };
    let mut conflicts = Vec::new();
    for (name, own) in pages {
        let mut kinds = doc["kinds"].as_array_mut().into_iter().flatten();
        let Some(kind) = kinds.find(|k| k["name"] == *name) else {
            conflicts.push(Conflict {
                code: "xref.display",
                path: format!("/display/pages/{name}"),
                message: format!(
                    "display.pages names kind {name}, which this portal does not have"
                ),
            });
            continue;
        };
        if !kind["display"].is_object() {
            kind["display"] = json!({});
        }
        let page = &mut kind["display"]["page"];
        if !page.is_object() {
            *page = json!({});
        }
        if own["extends"].is_string() {
            page["extends"] = own["extends"].clone();
        }
        let added = own["sections"].as_array().cloned().unwrap_or_default();
        match page["sections"].as_array_mut() {
            Some(sections) => sections.extend(added),
            None => page["sections"] = added.into(),
        }
    }
    conflicts
}

/// Whether a block's parameters hold an expression the core evaluates.
pub fn is_dynamic(name: &str, params: &Value) -> bool {
    name == "table" || params.get("when").is_some() || has_template(params)
}

fn has_template(v: &Value) -> bool {
    match v {
        Value::String(s) => s.contains("${"),
        Value::Array(a) => a.iter().any(has_template),
        Value::Object(o) => o.values().any(has_template),
        _ => false,
    }
}

/// The blocks of a page whose parameters hold expressions, as (`section/index`, name, params).
pub fn dynamic_blocks(page: &Value) -> Vec<(String, String, Value)> {
    let mut out = Vec::new();
    for s in page["sections"].as_array().into_iter().flatten() {
        let id = s["id"].as_str().unwrap_or_default();
        for (i, b) in s["blocks"].as_array().into_iter().flatten().enumerate() {
            let Some((name, params)) = b.as_object().and_then(|b| b.iter().next()) else {
                continue;
            };
            if is_dynamic(name, params) {
                out.push((format!("{id}/{i}"), name.clone(), params.clone()));
            }
        }
    }
    out
}

/// The expressions in one block's parameters, with the pointer each sits at inside the params,
/// for validation: `when`, `${…}` templates, and the table's `rows`, `filter`, `sort` and columns.
pub fn expressions(name: &str, params: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(w) = params["when"].as_str() {
        out.push(("when".to_owned(), w.to_owned()));
    }
    if name == "table" {
        for key in ["rows", "filter", "sort"] {
            if let Some(e) = params[key].as_str() {
                out.push((key.to_owned(), e.to_owned()));
            }
        }
        for (ci, c) in params["columns"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            for key in ["value", "link"] {
                if let Some(e) = c[key].as_str() {
                    out.push((format!("columns/{ci}/{key}"), e.to_owned()));
                }
            }
        }
        return out;
    }
    text_expressions(params, String::new(), &mut out);
    out
}

fn text_expressions(v: &Value, at: String, out: &mut Vec<(String, String)>) {
    match v {
        Value::String(s) => {
            for e in split(s).into_iter().filter_map(|p| p.err()) {
                out.push((at.clone(), e.to_owned()));
            }
        }
        Value::Array(a) => a
            .iter()
            .enumerate()
            .for_each(|(i, x)| text_expressions(x, format!("{at}/{i}"), out)),
        Value::Object(o) => o
            .iter()
            .filter(|(k, _)| k.as_str() != "when")
            .for_each(|(k, x)| text_expressions(x, format!("{at}/{k}"), out)),
        _ => {}
    }
}

/// A text split into literal parts (`Ok`) and `${…}` expressions (`Err`). Braces inside an
/// expression nest, and quoted strings may hold any brace.
pub fn split(text: &str) -> Vec<Result<&str, &str>> {
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        let body = &rest[start + 2..];
        let Some(end) = closing(body) else { break };
        if start > 0 {
            parts.push(Ok(&rest[..start]));
        }
        parts.push(Err(body[..end].trim()));
        rest = &body[end + 1..];
    }
    if !rest.is_empty() {
        parts.push(Ok(rest));
    }
    parts
}

fn closing(body: &str) -> Option<usize> {
    let (mut depth, mut quote) = (0usize, None::<char>);
    let mut chars = body.char_indices();
    while let Some((i, c)) = chars.next() {
        match (quote, c) {
            (Some(_), '\\') => {
                chars.next();
            }
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '{') => depth += 1,
            (None, '}') if depth == 0 => return Some(i),
            (None, '}') => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The section ids a page spec has, in order.
pub fn section_ids(spec: &Value) -> Vec<String> {
    spec["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| Some(s["id"].as_str()?.to_owned()))
        .collect()
}

/// A kind's page with its display keys applied, and which key set each part.
#[derive(Debug, Clone)]
pub struct Resolved {
    /// The page spec readers lay out: `template` and `sections`, each block with its parameters.
    pub page: Value,
    /// For each JSON pointer into `page` that a display key set, the key's pointer inside the
    /// kind's `display` (`questions/what`). Everything else comes from the template.
    pub set_by: BTreeMap<String, String>,
    /// Sections the kind hides, with the `hide` entry that hid each.
    pub hidden: Vec<(String, String)>,
}

/// Apply a kind's light display keys to its template: `questions` reword sections, `hide` drops
/// them, `about` and `relations` become the parameters of the blocks that show them. An unknown
/// template falls back to the default (`seikika validate` rejects it).
pub fn resolve(kind: &Kind) -> Resolved {
    let display = kind.display.clone().unwrap_or_default();
    let page = display.page.clone().unwrap_or(Value::Null);
    let (chosen, spec) = template_for(kind, &display, &page);
    let mut set_by = BTreeMap::new();
    if page["extends"].is_string() {
        set_by.insert("/template".to_owned(), "page/extends".to_owned());
    } else if display.template.is_some() {
        set_by.insert("/template".to_owned(), "template".to_owned());
    }
    let base = spec["sections"].as_array().cloned().unwrap_or_default();
    let (patched, origins, mut hidden) = patch(base, &page);
    let mut sections = Vec::new();
    for section in &patched {
        let id = section["id"].as_str().unwrap_or_default();
        if let Some(i) = display.hide.iter().position(|h| h == id) {
            hidden.push((id.to_owned(), format!("hide/{i}")));
            continue;
        }
        let at = format!("/sections/{}", sections.len());
        for (key, from) in origins.get(id).into_iter().flatten() {
            let ptr = if key.is_empty() {
                at.clone()
            } else {
                format!("{at}/{key}")
            };
            set_by.insert(ptr, from.clone());
        }
        let mut section = section.clone();
        if let Some(q) = display.questions.get(id) {
            section["question"] = json!(q);
            set_by.insert(format!("{at}/question"), format!("questions/{id}"));
        }
        apply_block_keys(&mut section, &display, &at, &mut set_by);
        sections.push(section);
    }
    Resolved {
        page: json!({"template": chosen, "sections": sections}),
        set_by,
        hidden,
    }
}

/// The template a kind's page starts from, by name and spec: `page.extends`, else `template`, else
/// the default; an unknown name falls back. The `own` section asks the kind's own question.
fn template_for(kind: &Kind, display: &KindDisplay, page: &Value) -> (String, Value) {
    let mut templates = templates();
    let chosen = display
        .template
        .clone()
        .filter(|t| templates.contains_key(t))
        .unwrap_or_else(|| default_template(kind).to_owned());
    let chosen = page["extends"]
        .as_str()
        .filter(|t| templates.contains_key(*t))
        .map_or(chosen, str::to_owned);
    let mut spec = templates.remove(&chosen).unwrap_or(Value::Null);
    if let Some(q) = own_question(&kind.name) {
        for section in spec["sections"].as_array_mut().into_iter().flatten() {
            if section["id"] == "own" {
                section["question"] = json!(q);
            }
        }
    }
    (chosen, spec)
}

/// Give the section's `about` and `relations` blocks the parameters the display keys set, and
/// record which key set each, under the section's pointer `at`.
fn apply_block_keys(
    section: &mut Value,
    display: &KindDisplay,
    at: &str,
    set_by: &mut BTreeMap<String, String>,
) {
    for (bi, block) in section["blocks"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let Some((name, params)) = block.as_object_mut().and_then(|b| b.iter_mut().next()) else {
            continue;
        };
        let set = match name.as_str() {
            "about" => display.about.as_ref().map(|a| ("about", json!(a))),
            "relations" if !display.relations.is_empty() => {
                Some(("relations", json!({"labels": display.relations})))
            }
            _ => None,
        };
        if let Some((key, value)) = set {
            if let (Some(p), Some(v)) = (params.as_object_mut(), value.as_object()) {
                for (k, v) in v {
                    p.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
            set_by.insert(format!("{at}/blocks/{bi}/{name}"), key.to_owned());
        }
    }
}

/// How many facts a kind's page features when its display names none.
const INFERRED_FACTS: usize = 4;

/// The facts a kind's entities feature when its `display` names none (tier 0, entity-pages.md
/// §1): the fields its scorecards' rules read, at most four. Rules are taken in the order a climb
/// meets them (lowest level first, a rule's `measure` before its `check`); the fields one
/// expression reads come in name order. Only fields that read
/// as one value are featured: numbers, yes/no, lists (shown as a count) and strings with fixed
/// `values`. Identity fields, the summary and restricted (`facet`) fields are left out.
pub fn inferred_facts(m: &crate::Manifest, kind: &Kind) -> Vec<String> {
    let display = kind.display.as_ref();
    if display.is_some_and(|d| !d.facts.is_empty()) {
        return Vec::new();
    }
    let summary = display
        .and_then(|d| d.summary.as_deref())
        .unwrap_or("description");
    let shown = |name: &str| {
        kind.fields.get(name).is_some_and(|f| {
            f.facet.is_none()
                && match f.ty.as_str() {
                    "integer" | "number" | "boolean" | "list" => true,
                    "string" => f.values.is_some(),
                    _ => false,
                }
        }) && !["id", "name", "title", "path", summary].contains(&name)
    };
    let mut out: Vec<String> = Vec::new();
    for card in m.scorecards.iter().filter(|s| s.targets_kind(kind)) {
        let rank = |level: &str| card.levels.iter().position(|l| l == level);
        let mut rules: Vec<_> = card.rules.iter().collect();
        rules.sort_by_key(|r| rank(&r.level));
        for rule in rules {
            let expressions = [rule.measure.as_deref(), Some(rule.check.as_str())];
            for expr in expressions.into_iter().flatten() {
                let Ok(a) = seikika_expr::analysis::analyse(expr) else {
                    continue;
                };
                let nested = a.entity_paths.iter().map(|(ns, f)| format!("{ns}.{f}"));
                for name in a.fields.iter().cloned().chain(nested) {
                    if out.len() == INFERRED_FACTS {
                        return out;
                    }
                    if shown(&name) && !out.contains(&name) {
                        out.push(name);
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_parse_and_use_known_blocks() {
        let all = templates();
        assert!(all.contains_key(DEFAULT_TEMPLATE));
        for (name, spec) in &all {
            let blocks = block_names(spec);
            assert!(!blocks.is_empty(), "{name} has no blocks");
            for b in blocks {
                assert!(
                    BLOCKS.contains(&b.as_str()),
                    "{name} uses unknown block {b}"
                );
            }
        }
    }

    #[test]
    fn templates_match_the_page_schema() {
        use crate::schema;
        for (name, spec) in templates() {
            assert_eq!(
                schema::errors(schema::page_spec(), &spec),
                Vec::<(String, String)>::new(),
                "{name}"
            );
        }
        let bad = serde_json::json!({"sections": [{"id": "x", "blocks": [{"a": {}, "b": {}}]}]});
        assert!(
            !schema::page_spec().is_valid(&bad),
            "a block is a one-key map"
        );
    }
}
