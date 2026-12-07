//! Assessment briefs (docs/design/scorecards-for-scorecards.md §6): everything a coding agent needs
//! to judge one entity against one of the portal's rubrics and write the result down. Seikika never
//! calls a model: the agent the developer already runs reads the brief (from `seikika assess brief`
//! or the `assessment_brief` MCP tool), assesses, and writes an assessment file or pushes it.

pub use seikika_connect::assessment::{criterion_input, problems, rubric_hash};
use seikika_model::Manifest;
use seikika_model::manifest::Rubric;
use serde_json::{Map, Value, json};
use std::fmt::Write as _;

/// Where an assessment of `entity` against `rubric` lives, relative to the portal directory.
pub fn file_for(rubric: &str, entity: &str) -> String {
    format!("assessments/{rubric}/{}.yaml", entity_path(entity))
}

/// The output path for a rubric in this portal, including shared assessment directories.
pub fn assessment_path(m: &Manifest, rubric: &str, entity: &str) -> String {
    match m.portal.assessment_directories.get(rubric) {
        Some(dir) => format!("{}/{}.yaml", dir.trim_end_matches('/'), entity_path(entity)),
        None => file_for(rubric, entity),
    }
}

/// An entity id as a relative file path: each `:` or `/` starts a directory, and anything a shell
/// would expand or a file system rejects is percent-encoded (`review-rule:**/*.rs` becomes
/// `review-rule/%2A%2A/%2A.rs`), as are `.` and `..` segments, so the path stays inside the
/// assessment directory (#426). Seikika reads the entity id from the file, never from its path.
fn entity_path(entity: &str) -> String {
    entity
        .split([':', '/'])
        .map(|segment| match segment {
            "" => "%".to_string(),
            "." | ".." => segment.replace('.', "%2E"),
            _ => segment.chars().fold(String::new(), |mut out, c| {
                if c.is_control() || "%*?[]{}<>|\"\\".contains(c) {
                    let mut utf8 = [0; 4];
                    for byte in c.encode_utf8(&mut utf8).bytes() {
                        let _ = write!(out, "%{byte:02X}");
                    }
                } else {
                    out.push(c);
                }
                out
            }),
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// The rubric named `name`, or the only rubric for `kind`.
pub fn rubric<'a>(m: &'a Manifest, kind: &str, name: Option<&str>) -> Result<&'a Rubric, String> {
    if let Some(n) = name.filter(|n| !n.is_empty()) {
        return m
            .rubrics
            .iter()
            .find(|r| r.name == n && r.kind == kind)
            .ok_or_else(|| format!("no rubric {n} for kind {kind}"));
    }
    let mut for_kind = m.rubrics.iter().filter(|r| r.kind == kind);
    match (for_kind.next(), for_kind.next()) {
        (Some(r), None) => Ok(r),
        (None, _) => Err(format!("the portal has no rubric for kind {kind}")),
        (Some(_), Some(_)) => Err(format!(
            "several rubrics assess {kind}: name one ({})",
            m.rubrics
                .iter()
                .filter(|r| r.kind == kind)
                .map(|r| r.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// A rubric's scope field on an entity, which may be namespaced (`meta.inReview`).
fn scope(fields: &Map<String, Value>, key: &str) -> Option<bool> {
    seikika_model::extend::get(fields, key).and_then(Value::as_bool)
}

/// Whether `r` judges an entity with these fields. A rubric never judges an assessment made with
/// itself, so reviews stop at one level (docs/design/scorecards-for-scorecards.md §1, §6.1).
pub fn applies(r: &Rubric, fields: &Map<String, Value>) -> bool {
    fields.get("rubric").and_then(Value::as_str) != Some(r.name.as_str())
        && r.scope_field.as_ref().is_none_or(|key| {
            seikika_model::extend::get(fields, key).and_then(Value::as_bool) == Some(true)
        })
}

/// The brief for `entity` (a `GET /v1/entities/{id}` body: `{id, kind, fields}`).
pub fn brief(m: &Manifest, entity: &Value, rubric_name: Option<&str>) -> Result<Value, String> {
    let id = entity["id"].as_str().unwrap_or_default();
    let kind = entity["kind"].as_str().unwrap_or_default();
    let r = rubric(m, kind, rubric_name)?;
    let fields = entity["fields"].as_object();
    if let Some(field) = &r.scope_field
        && fields.and_then(|f| scope(f, field)) != Some(true)
    {
        return Err(format!(
            "rubric {} does not apply to {id} ({field} is not true)",
            r.name
        ));
    }
    if fields.is_some_and(|f| !applies(r, f)) {
        return Err(format!(
            "{id} was made with rubric {}, which does not review its own assessments",
            r.name
        ));
    }
    let subject = &entity["fields"][r.subject()];
    let hash = subject.as_str().map(str::to_owned).ok_or_else(|| {
        format!(
            "{id} has no `{}` to version the assessment by (rubric {})",
            r.subject(),
            r.name
        )
    })?;
    let fields = entity["fields"]
        .as_object()
        .ok_or("missing entity fields")?;
    let input_for = |c: &seikika_model::manifest::Criterion| {
        (!r.lifecycle.is_empty())
            .then(|| criterion_input(r, c, id, fields))
            .flatten()
    };
    let verdicts = verdict_rows(r, &input_for);
    let criteria: Vec<_> = r
        .criteria
        .iter()
        .map(|c| {
            let mut row = json!({"name": c.name, "question": c.question, "guidance": c.guidance, "examples": c.examples});
            if let Some(revision) = c.revision {
                row["revision"] = json!(revision);
            }
            if !r.lifecycle.is_empty() {
                row["inputHash"] = json!(input_for(c));
                row["evidenceFields"] = if c.evidence_fields.is_empty() {
                    json!([r.subject()])
                } else {
                    json!(c.evidence_fields)
                };
            }
            row
        })
        .collect();
    let rubric_hash = rubric_hash(r);
    let template = format!(
        "apiVersion: seikika.com/assessment/v1\nentity: {id}\nrubric: {}\nsubjectHash: \"{hash}\"\nrubricHash: \"{rubric_hash}\"\n\
         assessor: {{kind: agent, name: \"\", model: \"\"}}\nat: \"\"\nverdicts:\n{verdicts}summary: \"\"\n",
        r.name
    );
    Ok(json!({
        "entity": id, "kind": kind,
        "rubric": {"name": r.name, "description": r.description, "subject": r.subject(), "links": r.links,
                   "criteria": criteria, "requireQuotes": r.require_quotes},
        "subjectHash": hash,
        "rubricHash": rubric_hash,
        "file": assessment_path(m, &r.name, id),
        "template": template,
        "facts": entity["fields"],
    }))
}

/// Carry the open findings of `previous`, the assessment the brief's will replace, into the brief:
/// each criterion it failed or was unsure of gets `since:` in the template, the day the finding was
/// first raised, so a re-assessment that still fails keeps it (D01M92BWVJ8GY2QDM4CWQ0H5RMR). The
/// brief lists them as `openFindings`.
pub fn carry_findings(m: &Manifest, b: &mut Value, previous: &Value) {
    let previous = match m
        .rubrics
        .iter()
        .find(|r| b["rubric"]["name"] == r.name.as_str())
    {
        Some(r) => seikika_connect::assessment::canonical(r, previous),
        None => return,
    };
    let open = seikika_connect::finding::carried(&previous);
    let mut template = b["template"].as_str().unwrap_or_default().to_owned();
    for (criterion, since) in &open {
        let row = format!("  - criterion: {criterion}\n");
        template = template.replace(
            &row,
            &format!("{row}    since: \"{since}\"   # open since; drop it if this now passes\n"),
        );
    }
    b["template"] = json!(template);
    b["openFindings"] = json!(open);
}

/// The template's verdict rows, one per criterion, each with its pin when the rubric has one. A
/// rubric that requires quotes gets a quote row to fill; otherwise the row is a commented hint.
fn verdict_rows(
    r: &seikika_model::manifest::Rubric,
    input_for: &dyn Fn(&seikika_model::manifest::Criterion) -> Option<String>,
) -> String {
    let quotes = if r.require_quotes {
        "    quotes:\n      - {path: \"\", line: 1, text: \"\"}   # copied verbatim from the file\n"
    } else {
        "    # quotes: [{path: \"\", line: 1, text: \"\"}]   # optional: text copied verbatim\n"
    };
    r.criteria
        .iter()
        .map(|c| {
            let pin = input_for(c).map(|hash| format!("    inputHash: {hash}\n")).unwrap_or_default();
            let revision = c.revision.map(|n| format!("    revision: {n}\n")).unwrap_or_default();
            format!(
                "  - criterion: {}\n{revision}{pin}    verdict: pass   # pass | fail | unsure\n    reason: \"\"\n{quotes}",
                c.name
            )
        })
        .collect()
}

/// The brief as instructions an agent can follow.
pub fn markdown(b: &Value) -> String {
    let mut s = String::new();
    let r = &b["rubric"];
    let _ = writeln!(
        s,
        "# Assess `{}` against `{}`\n",
        b["entity"].as_str().unwrap_or(""),
        r["name"].as_str().unwrap_or("")
    );
    if let Some(d) = r["description"].as_str() {
        let _ = writeln!(s, "{d}\n");
    }
    let lifecycle = r["criteria"]
        .as_array()
        .is_some_and(|rows| rows.iter().any(|row| row.get("inputHash").is_some()));
    let instruction = if lifecycle {
        "Review each due criterion"
    } else {
        "Answer each question"
    };
    let quotes = if r["requireQuotes"] == true {
        "This rubric requires quotes: under each verdict, copy"
    } else {
        "Where you can, under each verdict, copy"
    };
    let _ = writeln!(
        s,
        "{instruction} from the facts below and the sources they point to. Say `unsure` rather \
         than guess, give a reason that cites what you read, and a suggestion for anything that fails. \
         {quotes} the text it rests on into `quotes` with its repository path and line: \
         `seikika assess check` looks for each quote there.\n\n## Criteria\n"
    );
    for c in r["criteria"].as_array().into_iter().flatten() {
        let _ = writeln!(
            s,
            "- **{}**: {}",
            c["name"].as_str().unwrap_or(""),
            c["question"].as_str().unwrap_or("")
        );
        if let Some(fields) = c["evidenceFields"].as_array() {
            let names = fields
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(s, "  Evidence fields: {names}");
        }
        if let Some(g) = c["guidance"].as_str() {
            let _ = writeln!(s, "  {g}");
        }
        for line in example_lines(&c["examples"]) {
            let _ = writeln!(s, "  {line}");
        }
    }
    let facts = serde_json::to_string_pretty(&b["facts"]).unwrap_or_default();
    let _ = writeln!(s, "\n## Facts\n\n```json\n{facts}\n```\n");
    let freshness = if lifecycle {
        "Keep unchanged verdict rows. After reviewing a due criterion, use its new inputHash from the template.".to_owned()
    } else {
        format!(
            "When the entity's `{}` changes, the assessment is stale.",
            r["subject"].as_str().unwrap_or("hash")
        )
    };
    open_findings(b, &mut s);
    let _ = writeln!(
        s,
        "## Write it down\n\nSave as `{}` in the portal directory (or push it with `seikika assess submit`). {freshness}\n\n```yaml\n{}```\n\nThen run `seikika assess check` to validate it.",
        b["file"].as_str().unwrap_or(""),
        b["template"].as_str().unwrap_or("")
    );
    s
}

/// The brief's open findings, when the assessment it replaces left any: they keep their `since`.
fn open_findings(b: &Value, s: &mut String) {
    let Some(open) = b["openFindings"].as_object().filter(|o| !o.is_empty()) else {
        return;
    };
    let names = open
        .keys()
        .map(|k| format!("`{k}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let _ = writeln!(
        s,
        "## Open findings\n\nThe assessment this one replaces left {names} open. The template \
         keeps the day each was raised in `since`: keep it while the criterion still fails or \
         is unsure, and drop it when it passes. Only a pass closes the finding.\n"
    );
}

/// A criterion's calibration examples as brief lines: `Passes: <case> (<reason>)`.
fn example_lines(examples: &Value) -> Vec<String> {
    examples
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|example| {
            let outcome = match example["verdict"].as_str()? {
                "pass" => "Passes",
                "fail" => "Fails",
                _ => return None,
            };
            let case = example["case"].as_str()?;
            Some(match example["reason"].as_str() {
                Some(reason) => format!("{outcome}: {case} ({reason})"),
                None => format!("{outcome}: {case}"),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::file_for;

    #[test]
    fn an_entity_id_becomes_directories() {
        assert_eq!(
            file_for("doc-review", "file:docs/design/a.md"),
            "assessments/doc-review/file/docs/design/a.md.yaml"
        );
    }

    #[test]
    fn glob_and_reserved_characters_are_percent_encoded() {
        assert_eq!(
            file_for("rule-review", "review-rule:**/*.rs"),
            "assessments/rule-review/review-rule/%2A%2A/%2A.rs.yaml"
        );
        assert_eq!(
            file_for("r", "k:a?b[c]{d}<e>|f\"g\\h%i"),
            "assessments/r/k/a%3Fb%5Bc%5D%7Bd%7D%3Ce%3E%7Cf%22g%5Ch%25i.yaml"
        );
    }

    #[test]
    fn a_path_never_leaves_the_assessment_directory() {
        assert_eq!(
            file_for("r", "k:../../etc/passwd"),
            "assessments/r/k/%2E%2E/%2E%2E/etc/passwd.yaml"
        );
        assert_eq!(file_for("r", "k:/a//b"), "assessments/r/k/%/a/%/b.yaml");
    }
}
