//! Explicit component edges in a trusted checkout. Plan the whole tree before starting connectors.

use super::{Options, derive_live, inputs};
use crate::Format;
use seikika_derive::Derived;
use seikika_model::{Manifest, load};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

struct Node {
    key: String,
    source: String,
    parent: Option<usize>,
    directory: PathBuf,
    file: PathBuf,
    manifest: Manifest,
}

fn canonical(path: &Path) -> Result<PathBuf, String> {
    path.canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn inside(base: &Path, path: &Path) -> Result<PathBuf, String> {
    let resolved = canonical(&base.join(path))?;
    if !resolved.starts_with(base) {
        return Err(format!(
            "{} resolves outside {}",
            path.display(),
            base.display()
        ));
    }
    Ok(resolved)
}

fn manifest_file(path: &Path) -> Result<PathBuf, String> {
    let (directory, filename) = load::resolve(path).map_err(|e| e.to_string())?;
    canonical(&directory.join(filename))
}

fn load_node(file: &Path) -> Result<Manifest, String> {
    let source = load::load(file).map_err(|e| e.to_string())?;
    crate::portal::manifest_from(&source)
}

fn plan(path: &Path) -> Result<Vec<Node>, String> {
    let file = manifest_file(path)?;
    let portal = file.parent().ok_or("manifest needs a parent directory")?;
    let root = if portal.ends_with(".seikika") {
        portal.parent().unwrap_or(portal)
    } else {
        portal
    };
    let mut seen = BTreeMap::from([(file.clone(), String::from("."))]);
    let mut nodes = vec![Node {
        key: String::new(),
        source: ".".into(),
        parent: None,
        directory: root.into(),
        manifest: load_node(&file)?,
        file,
    }];
    let mut index = 0;
    while index < nodes.len() {
        let parent = &nodes[index];
        let mut children = Vec::new();
        for (key, component) in parent
            .manifest
            .federation
            .iter()
            .flat_map(|f| &f.components)
        {
            let source = format!("{}/{key}", parent.source);
            let mut child = || -> Result<Node, String> {
                let directory = inside(&parent.directory, Path::new(&component.directory))?;
                if !directory.is_dir() {
                    return Err(format!(
                        "{} is not a working directory",
                        directory.display()
                    ));
                }
                let path = inside(
                    &directory,
                    Path::new(component.portal.as_deref().unwrap_or(".seikika")),
                )?;
                let file = manifest_file(&path)?;
                if !file.starts_with(&directory) {
                    return Err(format!(
                        "manifest {} is outside the component",
                        file.display()
                    ));
                }
                if let Some(previous) = seen.insert(file.clone(), source.clone()) {
                    return Err(format!(
                        "manifest {} already belongs to {previous}",
                        file.display()
                    ));
                }
                Ok(Node {
                    key: key.clone(),
                    source: source.clone(),
                    parent: Some(index),
                    directory,
                    manifest: load_node(&file)?,
                    file,
                })
            };
            children.push(child().map_err(|e| format!("{source}: {e}"))?);
        }
        nodes.extend(children);
        index += 1;
    }
    Ok(nodes)
}

/// The vocabulary each portal with components sees below it, under its own `federation.terms`.
fn vocabularies(nodes: &[Node]) -> Vec<(String, seikika_model::vocabulary::Vocabulary)> {
    use seikika_model::vocabulary::{Participant, TermDecl, compose};
    let mut out = Vec::new();
    for node in nodes {
        let below: Vec<Participant> = nodes
            .iter()
            .filter(|n| {
                n.source == node.source || n.source.starts_with(&format!("{}/", node.source))
            })
            .map(|n| Participant {
                source: n.source[node.source.len()..]
                    .trim_start_matches('/')
                    .to_owned(),
                manifest: &n.manifest,
            })
            .collect();
        let federation = node.manifest.federation.clone().unwrap_or_default();
        let decided: Vec<(String, &BTreeMap<String, TermDecl>)> = below
            .iter()
            .filter(|p| !p.source.is_empty())
            .filter_map(|p| {
                p.manifest
                    .federation
                    .as_ref()
                    .map(|f| (p.source.clone(), &f.terms))
            })
            .collect();
        let v = compose(
            &below,
            &federation.terms,
            &decided,
            federation.strict_terms,
            node.parent.is_some(),
        );
        if !v.findings.is_empty() {
            out.push((node.source.clone(), v));
        }
    }
    out
}

pub(crate) fn validate(path: &Path, format: Format) -> ExitCode {
    let mut vocab = Vec::new();
    let result = plan(path).and_then(|nodes| {
        vocab = vocabularies(&nodes);
        nodes
            .into_iter()
            .map(|node| {
                let report = seikika_model::validate_portal(&node.file)
                    .map_err(|e| format!("{}: {e}", node.source))?;
                Ok((node.source, report))
            })
            .collect::<Result<Vec<_>, String>>()
    });
    let rows = match result {
        Ok(rows) => rows,
        Err(error) => {
            match format {
                Format::Json => println!("{}", json!({"ok": false, "error": error})),
                Format::Text => eprintln!("error: {error}"),
            }
            return ExitCode::from(2);
        }
    };
    let ok = rows.iter().all(|(_, report)| report.ok())
        && vocab.iter().all(|(_, v)| v.errors().next().is_none());
    match format {
        Format::Json => println!(
            "{}",
            json!({"ok": ok, "portals": rows.into_iter().map(|(source, report)|
            json!({"source": source, "validation": report})).collect::<Vec<_>>(),
            "vocabulary": vocab.iter().map(|(source, v)|
            json!({"source": source, "findings": v.findings})).collect::<Vec<_>>() })
        ),
        Format::Text => {
            for (source, report) in rows {
                println!(
                    "{source}: {} fixture messages, {} errors",
                    report.messages,
                    report.errors.len()
                );
                for error in report.errors {
                    println!("ERROR {source}: {error}");
                }
            }
            for (source, v) in &vocab {
                for f in &v.findings {
                    let level = format!("{:?}", f.severity).to_uppercase();
                    println!(
                        "{level} {source} terms.{} [{}]: {}",
                        f.term, f.code, f.message
                    );
                }
            }
        }
    }
    ExitCode::from(u8::from(!ok))
}

pub(super) struct Evaluation {
    pub root: PathBuf,
    pub manifest: Manifest,
    pub derived: Derived,
    pub children: Vec<Value>,
    /// The oldest observation among the root's own inputs.
    pub as_of: Option<String>,
}

pub(super) fn evaluate(o: &Options) -> Result<Evaluation, String> {
    let nodes = plan(&o.path)?;
    let mut children: Vec<Vec<Value>> = (0..nodes.len()).map(|_| Vec::new()).collect();
    for (index, node) in nodes.into_iter().enumerate().rev() {
        let root = node.file.parent().expect("resolved manifest");
        let store = inputs(
            o.fixtures,
            &o.skip,
            root,
            &node.manifest,
            Some(&node.directory),
        )
        .map_err(|e| format!("{}: {}", node.source, e.message))?;
        let inputs = store.snapshot();
        let as_of = seikika_store::oldest_observation(&inputs);
        let derived = derive_live(&node.manifest, &inputs);
        let mut nested = std::mem::take(&mut children[index]);
        nested.reverse();
        let Some(parent) = node.parent else {
            return Ok(Evaluation {
                root: root.to_owned(),
                manifest: node.manifest,
                derived,
                children: nested,
                as_of,
            });
        };
        let report = super::offline_snapshot(
            root,
            &node.manifest,
            &derived,
            &Map::new(),
            nested,
            as_of.as_deref(),
        )
        .map_err(|error| format!("{}: {error}", node.source))?;
        let mut child = json!({"key": node.key, "title": report["portal"]});
        child["report"] = report;
        children[parent].push(child);
    }
    Err("component plan has no root".into())
}
