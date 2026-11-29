//! Explicit component edges in a trusted checkout. Plan the whole tree before starting connectors.

use super::{Options, ReportPublications, derive_live, html_page, inputs, write_web_parts};
use crate::Format;
use seikika_api::report::component_snapshot;
use seikika_model::{Manifest, load};
use serde_json::{Value, json};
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

pub(crate) fn validate(path: &Path, format: Format) -> ExitCode {
    let result = plan(path).and_then(|nodes| {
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
    let ok = rows.iter().all(|(_, report)| report.ok());
    match format {
        Format::Json => println!(
            "{}",
            json!({"ok": ok, "portals": rows.into_iter().map(|(source, report)|
            json!({"source": source, "validation": report})).collect::<Vec<_>>() })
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
        }
    }
    ExitCode::from(u8::from(!ok))
}

pub(super) fn report(o: &Options) -> Result<ExitCode, String> {
    let format = o.output.as_deref().unwrap_or("snapshot");
    if !matches!(format, "snapshot" | "web" | "html") {
        return Err("--tree supports -o snapshot, html or web".into());
    }
    if format == "web" && o.out.is_none() {
        return Err("-o web needs --out DIR".into());
    }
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
        let derived = derive_live(&node.manifest, &store.snapshot());
        let publications = ReportPublications::load(root, &node.manifest);
        let mut nested = std::mem::take(&mut children[index]);
        nested.reverse();
        let report = component_snapshot(&node.manifest, &derived, &publications, nested);
        if let Some(parent) = node.parent {
            let mut child = json!({"key": node.key, "title": report["portal"]});
            child["report"] = report;
            children[parent].push(child);
        } else {
            let data = report.to_string();
            if let Some(path) = &o.html {
                std::fs::write(path, html_page(&data))
                    .map_err(|e| format!("{}: {e}", path.display()))?;
            }
            if format == "web" {
                write_web_parts(o.out.as_ref().expect("checked web output"), &data)?;
            } else {
                let body = if format == "html" {
                    html_page(&data)
                } else {
                    data
                };
                match &o.out {
                    Some(path) => std::fs::write(path, body)
                        .map_err(|e| format!("{}: {e}", path.display()))?,
                    None => println!("{body}"),
                }
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
