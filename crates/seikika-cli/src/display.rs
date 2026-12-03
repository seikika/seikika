//! `seikika display`: how a kind's entities are shown, and which file set each part
//! (entity-pages.md §6).

use clap::{Args, Subcommand, ValueEnum};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Args)]
pub(crate) struct Options {
    #[command(subcommand)]
    what: What,
}

#[derive(Subcommand)]
enum What {
    /// Print a kind's display keys, or with --resolved the page its entities get: the template
    /// with those keys applied, each key marked with the file that set it.
    Show {
        /// The kind, e.g. Crate.
        kind: String,
        /// Print the effective page spec instead of the keys as written.
        #[arg(long)]
        resolved: bool,
        /// A portal directory (containing seikika.yaml) or a manifest file.
        #[arg(long, default_value = ".")]
        portal: PathBuf,
        /// Output: text (YAML with each key's origin) or json.
        #[arg(short = 'o', long, value_enum, default_value_t = Format::Text)]
        output: Format,
    },

    /// Render one entity's page from the portal's own data: as Markdown (what MCP `entity_view`
    /// returns), as the view model with each display expression evaluated (json), or as the
    /// offline report opened on that page (html).
    Preview {
        /// The kind, e.g. Crate.
        kind: String,
        /// The entity to show; the kind's first entity when left out.
        #[arg(long)]
        entity: Option<String>,
        /// A portal directory (containing seikika.yaml) or a manifest file.
        #[arg(long, default_value = ".")]
        portal: PathBuf,
        /// Read each connector's recorded fixtures instead of running it.
        #[arg(long)]
        fixtures: bool,
        /// Connectors to leave out, comma-separated.
        #[arg(long, value_delimiter = ',')]
        skip: Vec<String>,
        /// Output: md, json (the view model) or html (one offline page).
        #[arg(short = 'o', long, value_enum, default_value_t = PreviewFormat::Md)]
        output: PreviewFormat,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

#[derive(Clone, Copy, ValueEnum)]
enum PreviewFormat {
    Md,
    Json,
    Html,
}

pub(crate) fn run(o: &Options) -> ExitCode {
    let out = match &o.what {
        What::Show {
            kind,
            resolved,
            portal,
            output,
        } => show(kind, *resolved, portal, *output),
        What::Preview {
            kind,
            entity,
            portal,
            fixtures,
            skip,
            output,
        } => preview(kind, entity.as_deref(), portal, *fixtures, skip, *output),
    };
    match out {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => crate::install::fail(e),
    }
}

/// One entity's page, from the same derived state `seikika report` builds.
fn preview(
    kind: &str,
    entity: Option<&str>,
    portal: &Path,
    fixtures: bool,
    skip: &[String],
    output: PreviewFormat,
) -> Result<String, String> {
    let (root, m, d) = crate::report::live(portal, fixtures, skip)?;
    if !m.kinds.iter().any(|k| k.name == kind) {
        let names: Vec<&str> = m.kinds.iter().map(|k| k.name.as_str()).collect();
        return Err(format!("no kind {kind} (kinds: {})", names.join(", ")));
    }
    let id = match entity {
        Some(id) => match d.entities.get(id) {
            Some(e) if e.kind == kind => id.to_owned(),
            Some(e) => return Err(format!("{id} is a {}, not a {kind}", e.kind)),
            None => return Err(format!("no entity {id}")),
        },
        None => d
            .entities
            .iter()
            .find(|(_, e)| e.kind == kind)
            .map(|(id, _)| id.clone())
            .ok_or_else(|| format!("no {kind} entities to preview"))?,
    };
    let view = seikika_api::view::local_view(&m, &d, &id).ok_or(format!("no entity {id}"))?;
    Ok(match output {
        PreviewFormat::Md => seikika_api::view::markdown(&view),
        PreviewFormat::Json => json_line(&view),
        PreviewFormat::Html => {
            let snapshot =
                crate::report::offline_snapshot(&root, &m, &d, &Default::default(), vec![], None)?;
            crate::report::html_page_at(&snapshot.to_string(), &format!("#entity/{id}"))
        }
    })
}

fn show(name: &str, resolved: bool, portal: &Path, output: Format) -> Result<String, String> {
    let src = seikika_model::load::load(portal).map_err(|e| e.to_string())?;
    let m = crate::portal::manifest_from(&src)?;
    let Some(kind) = m.kinds.iter().find(|k| k.name == name) else {
        let names: Vec<&str> = m.kinds.iter().map(|k| k.name.as_str()).collect();
        return Err(format!("no kind {name} (kinds: {})", names.join(", ")));
    };
    let at = src.document["kinds"]
        .as_array()
        .and_then(|ks| ks.iter().position(|k| k["name"] == name))
        .map(|i| format!("/kinds/{i}/display"));
    // Where a display key was written: its file and the pointer inside that file.
    let origin = |key: &str| match &at {
        Some(at) => {
            let (file, pointer) = src.locate(&format!("{at}/{key}"));
            format!("{file}#{pointer}")
        }
        None => format!("display/{key}"),
    };
    if !resolved {
        let display = kind.display.clone().unwrap_or_default();
        return Ok(match output {
            Format::Json => json_line(
                &json!({"kind": name, "display": display, "at": at.as_deref().map(|_| origin(""))}),
            ),
            Format::Text => {
                let body = serde_norway::to_string(&display).map_err(|e| e.to_string())?;
                let from = at.as_deref().map_or_else(String::new, |_| {
                    format!(" ({})", origin("").trim_end_matches('/'))
                });
                format!("# {name} display{from}\n{body}")
            }
        });
    }
    let r = seikika_model::page::resolve(kind);
    let set_by: serde_json::Map<String, Value> = r
        .set_by
        .iter()
        .map(|(ptr, key)| (ptr.clone(), json!(origin(key))))
        .collect();
    let hidden: Vec<Value> = r
        .hidden
        .iter()
        .map(|(id, key)| json!({"id": id, "by": origin(key)}))
        .collect();
    Ok(match output {
        Format::Json => {
            json_line(&json!({"kind": name, "page": r.page, "setBy": set_by, "hidden": hidden}))
        }
        Format::Text => text(name, &r.page, &set_by, &hidden),
    })
}

fn json_line(v: &Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(v).unwrap_or_default())
}

/// The resolved page as YAML, each line a display key set marked with where it was written.
/// Unmarked lines come from the template.
fn text(
    name: &str,
    page: &Value,
    set_by: &serde_json::Map<String, Value>,
    hidden: &[Value],
) -> String {
    let template = page["template"].as_str().unwrap_or_default();
    let mut lines: Vec<(String, Option<String>)> = Vec::new();
    let by = |ptr: &str| set_by.get(ptr).and_then(Value::as_str).map(str::to_owned);
    lines.push((
        format!("template: {template}"),
        Some(by("/template").unwrap_or_else(|| "default".to_owned())),
    ));
    lines.push(("sections:".to_owned(), None));
    for (si, s) in page["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let at = format!("/sections/{si}");
        lines.push((
            format!("  - id: {}", s["id"].as_str().unwrap_or_default()),
            None,
        ));
        if let Some(q) = s["question"].as_str() {
            lines.push((format!("    question: {q}"), by(&format!("{at}/question"))));
        }
        lines.push(("    blocks:".to_owned(), None));
        for (bi, b) in s["blocks"].as_array().into_iter().flatten().enumerate() {
            let Some((block, params)) = b.as_object().and_then(|b| b.iter().next()) else {
                continue;
            };
            lines.push((
                format!("      - {block}: {params}"),
                by(&format!("{at}/blocks/{bi}/{block}")),
            ));
        }
    }
    if !hidden.is_empty() {
        lines.push(("hidden:".to_owned(), None));
        for h in hidden {
            lines.push((
                format!("  - {}", h["id"].as_str().unwrap_or_default()),
                h["by"].as_str().map(str::to_owned),
            ));
        }
    }
    let width = lines
        .iter()
        .map(|(l, _)| l.len())
        .max()
        .unwrap_or(0)
        .min(60);
    let mut out = format!(
        "# {name}: the page from template {template}. A marked line was set by a display key in the file named; the rest is the template's.\n"
    );
    for (line, from) in lines {
        match from {
            Some(f) => out.push_str(&format!("{line:<width$}  # {f}\n")),
            None => out.push_str(&format!("{line}\n")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_keys_by_file_and_leaves_template_lines_bare() {
        let page = json!({"template": "guide", "sections": [
            {"id": "what", "question": "What does it do?", "blocks": [{"about": {"text": "A crate."}}, {"facts": {}}]}
        ]});
        let set_by = serde_json::Map::from_iter([
            (
                "/sections/0/question".to_owned(),
                json!("a.yaml#/kinds/0/display/questions/what"),
            ),
            (
                "/sections/0/blocks/0/about".to_owned(),
                json!("a.yaml#/kinds/0/display/about"),
            ),
        ]);
        let hidden = [json!({"id": "fields", "by": "a.yaml#/kinds/0/display/hide/0"})];
        let out = text("Crate", &page, &set_by, &hidden);
        assert!(out.contains("template: guide"), "{out}");
        assert!(out.contains("# default"), "{out}");
        assert!(
            out.lines()
                .any(|l| l.starts_with("    question: What does it do?")
                    && l.ends_with("# a.yaml#/kinds/0/display/questions/what")),
            "{out}"
        );
        assert!(
            out.lines()
                .any(|l| l.starts_with("      - facts: {}") && !l.contains('#')),
            "{out}"
        );
        assert!(
            out.lines()
                .any(|l| l.starts_with("  - fields") && l.ends_with("hide/0")),
            "{out}"
        );
    }
}
