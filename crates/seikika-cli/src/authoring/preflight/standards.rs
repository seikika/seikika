//! Resolve definitions in the selected portal's local source against describe-portal records.
use super::{Lookup, Rows, Subject};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const RECORDS: [&str; 6] = ["scorecard", "rule", "kind", "field", "connector", "rubric"];

pub(crate) fn definitions(doc: &Value, portal: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for (section, record) in [
        ("scorecards", "scorecard"),
        ("kinds", "kind"),
        ("rubrics", "rubric"),
        ("connectors", "connector"),
    ] {
        for (i, item) in doc[section].as_array().into_iter().flatten().enumerate() {
            let Some(name) = item["name"].as_str() else {
                continue;
            };
            let pointer = format!("/{section}/{i}");
            found.insert(format!("{record}:{portal}/{name}"), pointer.clone());
            if record == "scorecard" {
                for (j, rule) in item["rules"].as_array().into_iter().flatten().enumerate() {
                    if let Some(rule) = rule["name"].as_str() {
                        found.insert(
                            format!("rule:{portal}/{name}/{rule}"),
                            format!("{pointer}/rules/{j}"),
                        );
                    }
                }
            }
            if record == "kind" {
                for key in item["fields"]
                    .as_object()
                    .into_iter()
                    .flat_map(|m| m.keys())
                {
                    let escaped = key.replace('~', "~0").replace('/', "~1");
                    found.insert(
                        format!("field:{portal}/{name}.{key}"),
                        format!("{pointer}/fields/{escaped}"),
                    );
                }
            }
        }
    }
    found
}

fn manifest(path: &Path) -> Option<std::path::PathBuf> {
    let (dir, file) = seikika_model::load::resolve(path).ok()?;
    dir.join(file).canonicalize().ok()
}

fn describes(job: &Value, root: &Path, selected: &Path) -> bool {
    if job["parse"].as_str().unwrap_or("ndjson") != "ndjson" {
        return false;
    }
    let Some(args) = job["command"].as_array() else {
        return false;
    };
    let mut args = args.iter().filter_map(Value::as_str);
    if !args.by_ref().take(3).eq(["seikika", "describe", "portal"]) {
        return false;
    }
    args.take_while(|s| !s.starts_with('-'))
        .any(|p| manifest(&root.join(p)).as_deref() == Some(selected))
}

/// The `(connector, record)` pairs that describe the selected portal's own definitions.
pub(super) fn catalog_sources(
    m: &seikika_model::Manifest,
    portal: &Path,
    skip: &[String],
) -> BTreeSet<(String, String)> {
    let Some(selected) = manifest(portal) else {
        return BTreeSet::new();
    };
    let mut sources = BTreeSet::new();
    for c in &m.connectors {
        if c.package != "builtin:runner" || c.runtime != "in-image" || skip.contains(&c.name) {
            continue;
        }
        let cfg = c.config.as_ref().unwrap_or(&Value::Null);
        let root = Path::new(cfg["root"].as_str().unwrap_or("."));
        for job in cfg["jobs"].as_array().into_iter().flatten() {
            if !describes(job, root, &selected) {
                continue;
            }
            for record in job["kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if RECORDS.contains(&record) && c.records.iter().any(|r| r == record) {
                    sources.insert((c.name.clone(), record.to_owned()));
                }
            }
        }
    }
    sources
}

/// Whether `path` can hold portal definitions (YAML or JSON).
pub(super) fn definition_path(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|s| s.to_str()),
        Some("yaml" | "yml" | "json")
    )
}

pub(super) fn resolve(
    lookup: &Lookup<'_>,
    rows: &mut Rows,
    path: &Path,
    portal: &Path,
    skip: &[String],
) -> Result<Option<Value>, String> {
    if !definition_path(path) {
        return Ok(None);
    }
    let Some(document) =
        seikika_model::load::local_definition_file(portal, path).map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    let sources = catalog_sources(lookup.m, portal, skip);
    let proposed = matches!(document, seikika_model::load::DefinitionFile::Proposed);
    let declarations = match document {
        seikika_model::load::DefinitionFile::Saved(doc) => definitions(&doc, &lookup.m.portal.name),
        seikika_model::load::DefinitionFile::Proposed => BTreeMap::new(),
    };
    let observed = collect_entities(lookup, rows, &sources, &declarations);
    let candidates = candidates(lookup, rows, &sources, proposed);
    let definitions: Vec<_> = declarations
        .into_iter()
        .map(|(record, pointer)| {
            let entities = observed.get(&record).cloned().unwrap_or_default();
            json!({"record":record,"pointer":pointer,"entities":entities})
        })
        .collect();
    Ok(Some(
        json!({"definitions":definitions,"possibleNewDefinitions":candidates,
        "next":"Save the definitions, run seikika validate and seikika test on the portal, then rerun preflight. An empty entities list means there is no observed catalog assignment for that declaration."}),
    ))
}

fn collect_entities(
    lookup: &Lookup<'_>,
    rows: &mut Rows,
    sources: &BTreeSet<(String, String)>,
    declarations: &BTreeMap<String, String>,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut observed = BTreeMap::<String, BTreeSet<String>>::new();
    for (id, e) in &lookup.d.entities {
        for (connector, record, external) in &e.records {
            if declarations.contains_key(external)
                && sources.contains(&(connector.clone(), record.clone()))
            {
                observed
                    .entry(external.clone())
                    .or_default()
                    .insert(id.clone());
                lookup.subject(
                    rows,
                    Subject {
                        kind: &e.kind,
                        id: Some(id.clone()),
                        observed: Some(e),
                        known_fields: Value::Null,
                    },
                );
            }
        }
    }
    observed
}

fn candidates(
    lookup: &Lookup<'_>,
    rows: &mut Rows,
    sources: &BTreeSet<(String, String)>,
    proposed: bool,
) -> Vec<Value> {
    let mut candidates = Vec::new();
    for kind in &lookup.m.kinds {
        if kind.map.iter().any(|map| {
            let (c, r) = map.from_parts();
            sources.contains(&(c.to_owned(), r.to_owned()))
        }) {
            if proposed {
                lookup.subject(
                    rows,
                    Subject {
                        kind: &kind.name,
                        id: None,
                        observed: None,
                        known_fields: Value::Null,
                    },
                );
            }
            candidates.push(json!({"kind":kind.name,"scorecards":lookup.m.scorecards.iter().filter(|c|c.kind==kind.name).map(|c|&c.name).collect::<Vec<_>>(),"rubrics":lookup.m.rubrics.iter().filter(|r|r.kind==kind.name).map(|r|&r.name).collect::<Vec<_>>()}));
        }
    }
    candidates
}
