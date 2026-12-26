//! Collect the records that can identify a saved path, then load their catalog dependencies.
use super::{matches, path_records, shell_arg, standards};
use crate::report;
use seikika_derive::{Derived, DerivedState, FullRecompute};
use seikika_expr::{Expr, ExprValue};
use seikika_model::{
    Manifest,
    manifest::{Connector, Kind, MapRule},
};
use seikika_store::{MemStore, Record};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

struct PathSource {
    relative: String,
    builtin: bool,
    records: BTreeSet<String>,
}

#[derive(Default)]
struct Definitions {
    records: BTreeSet<(String, String)>,
    ids: BTreeMap<String, String>,
}

pub(super) struct PathScope {
    pub relative: String,
    pub root: std::path::PathBuf,
    pub config: Value,
    pub records: Vec<String>,
}

/// Each command starts in the runner's directory and applies its own path selectors.
pub(super) fn path_scopes(c: &Connector, cwd: &Path, path: &Path) -> Vec<PathScope> {
    let cfg =
        seikika_api::connectors::resolve_config(&c.name, c.config.as_ref().unwrap_or(&Value::Null));
    let base = cwd.join(cfg["root"].as_str().unwrap_or("."));
    let scope = |root: std::path::PathBuf, config, records| {
        let root = root.canonicalize().unwrap_or(root);
        let relative = cwd
            .join(path)
            .strip_prefix(&root)
            .ok()?
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        Some(PathScope {
            relative,
            root,
            config,
            records,
        })
    };
    if c.is_local_measurement()
        && let Some(jobs) = cfg["jobs"].as_array()
    {
        return jobs
            .iter()
            .filter_map(|job| {
                let options = &job["jsonArg"];
                let root = base.join(options["root"].as_str().unwrap_or("."));
                let records = c
                    .records
                    .iter()
                    .filter(|record| {
                        job["kinds"]
                            .as_array()
                            .is_none_or(|kinds| kinds.iter().any(|k| k == *record))
                    })
                    .cloned()
                    .collect();
                scope(root, options.clone(), records)
            })
            .collect();
    }
    scope(base, cfg, c.records.clone()).into_iter().collect()
}

#[test]
fn job_selectors_are_relative_to_the_runner_and_isolated_from_each_other() {
    let c = serde_json::from_value(serde_json::json!({
        "name":"local", "package":"builtin:runner", "runtime":"in-image",
        "records":["doc","file"], "config":{"root":"app","localOnly":true,"jobs":[
            {"kinds":["doc"],"jsonArg":{"root":"docs","docs":["*.md"]}},
            {"kinds":["file"],"jsonArg":{"files":["**"],"exclude":["docs/**"]}}
        ]}
    }))
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().canonicalize().unwrap();
    std::fs::create_dir_all(cwd.join("app/docs")).unwrap();
    for name in ["app/docs/README.md", "app/docs/NEW.md"] {
        let scopes = path_scopes(&c, &cwd, Path::new(name));
        assert_eq!(scopes.len(), 2);
        assert_eq!(scopes[0].records, ["doc"]);
        assert!(!scopes[0].relative.contains('/'));
        assert!(scopes[0].config["exclude"].is_null());
        assert_eq!(scopes[1].records, ["file"]);
        assert!(scopes[1].relative.starts_with("docs/"));
    }
    assert!(path_scopes(&c, &cwd, Path::new("NEW.md")).is_empty());
}

fn path_projection(kind: &Kind, map: &MapRule) -> Option<Expr> {
    let field = kind.fields.get("path")?;
    let connector = map.from_parts().0;
    if field.computed.is_some()
        || field.authority.is_some()
        || map.namespace.is_some()
        || map.source_label() != format!("connector:{connector}")
    {
        return None;
    }
    // The manifest has already validated its CEL. Dynamic projections stay in scope.
    Expr::compile(&map.set)
        .ok()
        .filter(|expr| expr.may_project_field("path"))
}

fn direct_sources<'a>(
    m: &'a Manifest,
    cwd: &Path,
    path: &Path,
    skip: &[String],
) -> BTreeMap<&'a str, Vec<PathSource>> {
    let mut sources = BTreeMap::<_, Vec<_>>::new();
    for c in &m.connectors {
        let builtin = path_records(c).is_some();
        if c.runtime != "in-image"
            || skip.contains(&c.name)
            || (!builtin && c.package != "builtin:runner")
        {
            continue;
        }
        for scope in path_scopes(c, cwd, path) {
            let records = scope
                .records
                .into_iter()
                .filter(|record| {
                    if builtin {
                        return builtin_record_can_claim(
                            m,
                            c,
                            record,
                            &scope.relative,
                            &scope.config,
                        );
                    }
                    m.kinds.iter().any(|kind| {
                        kind.map.iter().any(|map| {
                            map.from_parts() == (c.name.as_str(), record.as_str())
                                && path_projection(kind, map).is_some()
                        })
                    })
                })
                .collect::<BTreeSet<_>>();
            if !records.is_empty() {
                sources
                    .entry(c.name.as_str())
                    .or_default()
                    .push(PathSource {
                        relative: scope.relative,
                        builtin,
                        records,
                    });
            }
        }
    }
    sources
}

fn builtin_record_can_claim(
    m: &Manifest,
    c: &Connector,
    record: &str,
    path: &str,
    cfg: &Value,
) -> bool {
    let mut mappings = m.kinds.iter().flat_map(|kind| {
        kind.map.iter().filter_map(move |map| {
            (map.from_parts() == (c.name.as_str(), record)).then_some((kind, map))
        })
    });
    if let Some((key, _)) = path_records(c)
        .into_iter()
        .flatten()
        .find(|(_, kind)| *kind == record)
        // Commands can also take selectors in argv. Collect their observed records
        // when no declarative glob is available to rule them out.
        && let Some(patterns) = cfg.get(*key)
    {
        // These built-ins assign both record.path and their ID from the matched file.
        // A custom mapping can still turn another file's record into this path.
        // The connector normalizes absolute globs relative to its root. Keep those
        // requests in scope even if the literal pattern cannot match a relative path.
        let has_absolute = patterns
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|glob| Path::new(glob).is_absolute());
        let selected = has_absolute || matches(patterns, path).unwrap_or(true);
        return selected
            || mappings
                .filter_map(|(kind, map)| path_projection(kind, map))
                .any(|expr| expr.may_rewrite_field("path", "record"));
    }
    match (c.is_local_measurement(), record) {
        // Cargo crate paths are directories, and crate external IDs contain a bare name.
        (true, "crate") if path.contains('/') => mappings
            .filter_map(|(kind, map)| path_projection(kind, map))
            .any(|expr| expr.may_rewrite_field("path", "record")),
        // A dependency's external ID is dependency:<ecosystem>:<name>.
        (true, "dependency") if !path.contains(':') => {
            mappings.any(|(kind, map)| path_projection(kind, map).is_some())
        }
        _ => mappings.next().is_some(),
    }
}

/// A record that can claim the path, even if a different connector supplies its entity's
/// identity. Check raw records before deriving so an incomplete first pass cannot hide it.
fn claims_path(
    kind: &Kind,
    map: &MapRule,
    source: &PathSource,
    rows: &[&Record],
    policy: &ExprValue,
) -> bool {
    let (_, record_kind) = map.from_parts();
    let external = format!("{record_kind}:{}", source.relative);
    if source.builtin && rows.iter().any(|r| r.external_id == external) {
        return true;
    }
    let Some(project) = path_projection(kind, map) else {
        return false;
    };
    rows.iter().any(|r| {
        let record = ExprValue::from_json(&r.data);
        let observed =
            ExprValue::from_json(&r.observed_at.as_deref().map_or(Value::Null, Value::from));
        let connector = ExprValue::from_json(&Value::from(r.connector.as_str()));
        project
            .eval(&[
                ("record", &record),
                ("observedAt", &observed),
                ("connector", &connector),
                ("policy", policy),
            ])
            .and_then(|value| value.to_json())
            .is_ok_and(|value| value["path"] == source.relative)
    })
}

fn matching_kinds<'a>(
    m: &'a Manifest,
    paths: &BTreeMap<&str, Vec<PathSource>>,
    definitions: &Definitions,
    records: &[Record],
) -> BTreeSet<&'a str> {
    let mut inputs = BTreeMap::<_, Vec<_>>::new();
    for record in records {
        inputs
            .entry((record.connector.as_str(), record.kind.as_str()))
            .or_default()
            .push(record);
    }
    let policy = ExprValue::from_json(&Value::Object(m.policies.clone()));
    m.kinds
        .iter()
        .filter(|kind| {
            kind.map.iter().any(|map| {
                let Some(rows) = inputs.get(&map.from_parts()) else {
                    return false;
                };
                let (name, record) = map.from_parts();
                let is_definition = definitions.records.contains(&(name.into(), record.into()))
                    && rows
                        .iter()
                        .any(|r| definitions.ids.contains_key(&r.external_id));
                is_definition
                    || paths.get(name).into_iter().flatten().any(|source| {
                        source.records.contains(record)
                            && claims_path(kind, map, source, rows, &policy)
                    })
            })
        })
        .map(|kind| kind.name.as_str())
        .collect()
}

fn related_kinds<'a>(m: &'a Manifest, direct: BTreeSet<&'a str>) -> BTreeSet<&'a str> {
    let mut related = BTreeSet::new();
    for kind in &m.kinds {
        let name = kind.name.as_str();
        if direct.contains(name) {
            related.extend(
                kind.relations
                    .values()
                    .flat_map(|relation| relation.to.iter()),
            );
            if kind.fields.values().any(|field| field.authority.is_some()) {
                related.insert("Group");
            }
        }
        if kind
            .relations
            .values()
            .flat_map(|relation| relation.to.iter())
            .any(|target| direct.contains(target))
        {
            related.insert(name);
        }
    }
    // Follow edges of the requested subjects. A kind shared by many unrelated subjects
    // (such as assessments) must not expand this lookup to all of its other subjects.
    related.extend(direct);
    related
}

fn dependencies<'a>(m: &'a Manifest, kinds: BTreeSet<&'a str>) -> BTreeSet<(&'a str, &'a str)> {
    let kinds = related_kinds(m, kinds);
    let maps = m
        .kinds
        .iter()
        .filter(|kind| kinds.contains(kind.name.as_str()))
        .flat_map(|kind| kind.map.iter().map(MapRule::from_parts));
    let evidence = m
        .scorecards
        .iter()
        .filter(|card| {
            m.kinds
                .iter()
                .any(|k| kinds.contains(k.name.as_str()) && card.targets_kind(k))
        })
        .flat_map(|card| {
            card.rules
                .iter()
                .filter_map(|rule| rule.data_from.as_deref())
        });
    let evidence: BTreeSet<_> = evidence.collect();
    let evidence_records = m
        .connectors
        .iter()
        .filter(|c| evidence.contains(c.name.as_str()))
        .flat_map(|c| {
            c.records
                .iter()
                .map(|record| (c.name.as_str(), record.as_str()))
        });
    maps.chain(evidence_records).collect()
}

fn definition_records(
    m: &Manifest,
    portal: &Path,
    path: &Path,
    skip: &[String],
) -> Result<Definitions, String> {
    if matches!(
        path.extension().and_then(|s| s.to_str()),
        Some("yaml" | "yml" | "json")
    ) && let Some(seikika_model::load::DefinitionFile::Saved(doc)) =
        seikika_model::load::local_definition_file(portal, path).map_err(|e| e.to_string())?
    {
        return Ok(Definitions {
            records: standards::catalog_sources(m, portal, skip),
            ids: standards::definitions(&doc, &m.portal.name),
        });
    }
    Ok(Definitions::default())
}

fn selected_connectors(
    m: &Manifest,
    skip: &[String],
    include: impl Fn(&str, &str) -> bool,
) -> Vec<Connector> {
    m.connectors
        .iter()
        .filter_map(|c| {
            // Preflight resolves the path itself (`resolution`), so it never runs the core's
            // whole-checkout resolver.
            if c.runtime != "in-image"
                || skip.contains(&c.name)
                || c.name == seikika_model::reserved::LANGUAGES
            {
                return None;
            }
            let records: Vec<_> = c
                .records
                .iter()
                .filter(|r| include(&c.name, r))
                .cloned()
                .collect();
            (!records.is_empty()).then(|| Connector {
                records,
                ..c.clone()
            })
        })
        .collect()
}

fn collection_error(error: report::EvaluationError, skip: &[String]) -> String {
    let Some(connector) = error.connector else {
        return error.message;
    };
    let mut retry = skip.to_vec();
    retry.push(connector);
    format!(
        "{}\nFor partial evidence, rerun with --skip {} in place of any earlier --skip option.",
        error.message,
        shell_arg(&retry.join(","))
    )
}

pub(super) fn saved_path(
    m: &Manifest,
    root: &Path,
    portal: &Path,
    path: &Path,
    skip: &[String],
) -> Result<(Derived, BTreeSet<String>), String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let paths = direct_sources(m, &cwd, path, skip);
    let definitions = definition_records(m, portal, path, skip)?;
    let first = selected_connectors(m, skip, |c, r| {
        paths
            .get(c)
            .into_iter()
            .flatten()
            .any(|path| path.records.contains(r))
            || definitions.records.contains(&(c.into(), r.into()))
    });
    let mut store = MemStore::new();
    report::collect_connectors(&mut store, &first.iter().collect::<Vec<_>>(), root, None)
        .map_err(|e| collection_error(e, skip))?;
    let snapshot = store.snapshot();
    let needed = dependencies(
        m,
        matching_kinds(m, &paths, &definitions, &snapshot.records),
    );
    let already: BTreeSet<_> = first
        .iter()
        .flat_map(|c| c.records.iter().map(|r| (c.name.as_str(), r.as_str())))
        .collect();
    let extra = selected_connectors(m, skip, |c, r| {
        needed.contains(&(c, r)) && !already.contains(&(c, r))
    });
    let snapshot = if extra.is_empty() {
        snapshot
    } else {
        report::collect_connectors(&mut store, &extra.iter().collect::<Vec<_>>(), root, None)
            .map_err(|e| collection_error(e, skip))?;
        store.snapshot()
    };
    // The inputs intentionally omit unrelated entities; their absence isn't a report diagnostic.
    Ok((
        FullRecompute.recompute(m, &snapshot),
        first.into_iter().chain(extra).map(|c| c.name).collect(),
    ))
}
