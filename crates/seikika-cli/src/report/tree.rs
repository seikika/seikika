//! Explicit component edges in a trusted checkout. Plan the whole tree before starting connectors.

use super::{Options, derive_live, inputs};
use crate::Format;
use seikika_derive::Derived;
use seikika_model::{Manifest, load};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub(super) struct Node {
    pub(super) key: String,
    pub(super) source: String,
    pub(super) parent: Option<usize>,
    pub(super) directory: PathBuf,
    file: PathBuf,
    pub(super) manifest: Manifest,
    /// The loaded source: the merged document and the files each part came from.
    pub(super) loaded: load::Source,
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

fn load_node(file: &Path) -> Result<(Manifest, load::Source), String> {
    let source = load::load(file).map_err(|e| e.to_string())?;
    Ok((crate::portal::manifest_from(&source)?, source))
}

pub(super) fn plan(path: &Path, recurse: bool) -> Result<Vec<Node>, String> {
    let file = manifest_file(path)?;
    let portal = file.parent().ok_or("manifest needs a parent directory")?;
    let root = if portal.ends_with(".seikika") {
        portal.parent().unwrap_or(portal)
    } else {
        portal
    };
    let mut seen = BTreeMap::from([(file.clone(), String::from("."))]);
    let (manifest, loaded) = load_node(&file)?;
    let mut nodes = vec![Node {
        key: String::new(),
        source: ".".into(),
        parent: None,
        directory: root.into(),
        manifest,
        loaded,
        file,
    }];
    let mut index = 0;
    while recurse && index < nodes.len() {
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
                let (manifest, loaded) = load_node(&file)?;
                Ok(Node {
                    key: key.clone(),
                    source: source.clone(),
                    parent: Some(index),
                    directory,
                    manifest,
                    loaded,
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
    let result = plan(path, true).and_then(|nodes| {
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
    /// With components: the federation keys the root's pages gain from composing the tree
    /// (`seikika_api::view::federated::federated_overlay`).
    pub federated: Option<Value>,
    pub publications: Option<super::ReportPublications>,
}

/// One portal of the tree, derived from its own inputs.
struct Evaluated {
    derived: Derived,
    inputs: seikika_store::InputSnapshot,
    publications: Option<super::ReportPublications>,
    as_of: Option<String>,
}

// Admit the complete bundle before deriving any node. Keep ordinary live
// collection in its original child-first order, including the root pilot.
fn derive_nodes(
    o: &Options,
    evidence: &super::evidence::Plan,
    nodes: &[Node],
) -> Result<Vec<Evaluated>, String> {
    if o.bundled() {
        let ready = super::bundle::prepare(o, nodes)?;
        return Ok(nodes
            .iter()
            .zip(ready)
            .map(|(n, entry)| evaluate_node(n, entry.inputs, Some(entry.publications)))
            .collect());
    }
    evidence.directory(&o.path)?;
    let batches = evidence.prepare(&nodes[0].manifest, &o.skip, &[])?;
    let mut evaluated = Vec::with_capacity(nodes.len());
    for node in nodes.iter().rev() {
        let store = inputs(
            o.fixtures,
            &o.skip,
            &node.loaded.root,
            &node.manifest,
            Some(&node.directory),
            (node.source == ".").then_some(&batches),
        )
        .map_err(|e| format!("{}: {}", node.source, e.message))?;
        evaluated.push(evaluate_node(node, store.snapshot(), None));
    }
    evaluated.reverse();
    Ok(evaluated)
}

fn evaluate_node(
    node: &Node,
    inputs: seikika_store::InputSnapshot,
    publications: Option<super::ReportPublications>,
) -> Evaluated {
    let as_of = seikika_store::oldest_observation(&inputs);
    let derived = derive_live(&node.manifest, &inputs);
    Evaluated {
        derived,
        inputs,
        as_of,
        publications,
    }
}

pub(super) fn evaluate(
    o: &Options,
    evidence: &super::evidence::Plan,
) -> Result<Evaluation, String> {
    let nodes = plan(&o.path, o.tree)?;
    let mut evaluated = derive_nodes(o, evidence, &nodes)?;
    let mut federated = compose::overlay(&nodes, &mut evaluated);
    let mut children: Vec<Vec<Value>> = (0..nodes.len()).map(|_| Vec::new()).collect();
    for (index, (node, e)) in nodes.into_iter().zip(evaluated).enumerate().rev() {
        let root = node.file.parent().expect("resolved manifest");
        let mut nested = std::mem::take(&mut children[index]);
        nested.reverse();
        let Some(parent) = node.parent else {
            return Ok(Evaluation {
                root: root.to_owned(),
                manifest: node.manifest,
                derived: e.derived,
                children: nested,
                as_of: e.as_of,
                federated: federated.take(),
                publications: e.publications,
            });
        };
        let report = super::publish(
            root,
            &node.manifest,
            &e.derived,
            &Map::new(),
            nested,
            e.as_of.as_deref(),
            e.publications.as_ref(),
        )
        .map_err(|error| format!("{}: {error}", node.source))?;
        let mut child = json!({"key": node.key, "title": report["portal"]});
        child["report"] = report;
        children[parent].push(child);
    }
    Err("component plan has no root".into())
}

/// Compose a real tree with the federation engine (`seikika_derive::compose`), the same code the
/// organization scenarios run, so a parent's pages say what each word means across its
/// components, who reports each entity and whether they agree (entity-pages.md §8).
mod compose {
    use super::{Evaluated, Node};
    use seikika_derive::Derived;
    use seikika_derive::compose::{Alias, Built, Contribution, Place};
    use seikika_model::Manifest;
    use serde_json::{Value, json};
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    /// The root's overlay (`federated_overlay`), when it has components. Only the root's: a
    /// reader of the tree sees it from the top, and every parent's view would repeat the
    /// portals below it once per level.
    pub(super) fn overlay(nodes: &[Node], evaluated: &mut [Evaluated]) -> Option<Value> {
        if nodes.len() < 2 {
            return None;
        }
        let keys = keys(nodes);
        let mut places = BTreeMap::new();
        let mut built = BTreeMap::new();
        for (i, (node, e)) in nodes.iter().zip(evaluated.iter_mut()).enumerate() {
            let (includes, contributions) = packages(&node.loaded);
            places.insert(keys[i].clone(), place(nodes, &keys, i, includes));
            built.insert(
                keys[i].clone(),
                Built {
                    key: keys[i].clone(),
                    document: node.loaded.document.clone(),
                    manifest: Some(node.manifest.clone()),
                    derived: Some(published(&node.manifest, &e.derived)),
                    diagnostics: Vec::new(),
                    // Composing is the inputs' last use; only their count is read.
                    inputs: std::mem::take(&mut e.inputs),
                    contributions,
                },
            );
        }
        // Breadth first, as planned: each parent before its children.
        let result = seikika_derive::compose::compose_view(&keys, &places, &built, &keys[0]);
        result["views"]
            .get(&keys[0])
            .map(|_| seikika_api::view::federated::federated_overlay(&result, &keys[0]))
    }

    /// Each portal's key: the root by its name, a component by its source path (`web/ui`), which
    /// is unique where component keys may repeat under different parents.
    fn keys(nodes: &[Node]) -> Vec<String> {
        let paths: Vec<String> = nodes
            .iter()
            .map(|n| n.source.trim_start_matches("./").to_owned())
            .collect();
        let mut root = nodes[0].manifest.portal.name.clone();
        while paths.iter().skip(1).any(|p| *p == root) {
            root.insert(0, '~');
        }
        std::iter::once(root)
            .chain(paths.into_iter().skip(1))
            .collect()
    }

    fn place(nodes: &[Node], keys: &[String], i: usize, includes: Vec<Value>) -> Place {
        let node = &nodes[i];
        let portal = &node.manifest.portal;
        let federation = node.manifest.federation.clone().unwrap_or_default();
        Place {
            key: keys[i].clone(),
            segment: if i == 0 {
                keys[0].clone()
            } else {
                node.key.clone()
            },
            parent: node.parent.map(|p| keys[p].clone()),
            title: portal.title.clone().unwrap_or_else(|| portal.name.clone()),
            owner: portal.owner.clone(),
            team: portal
                .owner
                .strip_prefix("group:")
                .unwrap_or(&portal.owner)
                .to_owned(),
            includes,
            terms: federation.terms,
            strict_terms: federation.strict_terms,
            aliases: federation
                .catalog_aliases
                .into_iter()
                .map(|a| Alias {
                    source: a.source.join("/"),
                    kind: a.kind,
                    from: a.from,
                    to: a.to,
                })
                .collect(),
        }
    }

    /// The packages a portal includes, and which kinds, extensions and scorecards each brought:
    /// the root manifest's `{package: …}` entries (their fragments are labelled `name:file`), and
    /// any included file below a directory with a `seikika-package.yaml`.
    fn packages(loaded: &seikika_model::load::Source) -> (Vec<Value>, Vec<Contribution>) {
        let mut found: BTreeMap<PathBuf, Value> = BTreeMap::new();
        let mut of_file: BTreeMap<String, String> = BTreeMap::new();
        let mut meta_of = |dir: &Path| -> (String, Value) {
            let key = dir.display().to_string();
            let entry = found.entry(dir.to_owned()).or_insert_with(|| {
                let meta: Value = std::fs::read_to_string(dir.join("seikika-package.yaml"))
                    .ok()
                    .and_then(|t| serde_norway::from_str(&t).ok())
                    .unwrap_or_default();
                json!({"key": key, "name": meta["name"], "version": meta["version"], "owner": meta["owner"]})
            });
            (key, entry.clone())
        };
        let manifest: Value = std::fs::read_to_string(loaded.root.join(&loaded.manifest_file))
            .ok()
            .and_then(|t| serde_norway::from_str(&t).ok())
            .unwrap_or_default();
        let mut by_name: BTreeMap<String, String> = BTreeMap::new();
        for spec in manifest["include"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|i| i["package"].as_str())
        {
            let dir = seikika_model::package::locate(&loaded.root, spec);
            let (key, meta) = meta_of(&dir);
            if let Some(name) = meta["name"].as_str() {
                by_name.insert(name.to_owned(), key);
            }
        }
        for file in &loaded.included {
            let packaged = file
                .split_once(':')
                .and_then(|(name, _)| by_name.get(name).cloned());
            let key = match packaged {
                Some(key) => key,
                None => match package_dir(&loaded.root.join(file)) {
                    Some(dir) => meta_of(&dir).0,
                    None => continue,
                },
            };
            of_file.insert(file.clone(), key);
        }
        let doc = &loaded.document;
        let mut by_package: BTreeMap<String, Contribution> = BTreeMap::new();
        for (list, name) in [
            ("kinds", "name"),
            ("kindExtensions", "namespace"),
            ("scorecards", "name"),
        ] {
            for (i, item) in doc[list].as_array().into_iter().flatten().enumerate() {
                let (file, _) = loaded.locate(&format!("/{list}/{i}"));
                let Some(package) = of_file.get(&file) else {
                    continue;
                };
                let c = by_package
                    .entry(package.clone())
                    .or_insert_with(|| Contribution {
                        package: package.clone(),
                        kinds: Vec::new(),
                        extensions: Vec::new(),
                        scorecards: Vec::new(),
                    });
                let named = item[name].as_str().unwrap_or_default().to_owned();
                match list {
                    "kinds" => c.kinds.push(named),
                    "kindExtensions" => c.extensions.push(named),
                    _ => c.scorecards.push(named),
                }
            }
        }
        (
            found.into_values().collect(),
            by_package.into_values().collect(),
        )
    }

    /// The nearest directory at or above a file's that holds a `seikika-package.yaml`.
    fn package_dir(file: &Path) -> Option<PathBuf> {
        file.ancestors()
            .skip(1)
            .find(|d| d.join("seikika-package.yaml").is_file())
            .map(Path::to_path_buf)
    }

    /// The derived state as an offline report publishes it: without restricted (`facet`) fields
    /// and the report fields a federation source carries, so composing never shows a parent's
    /// reader a value the child's own report withholds.
    fn published(m: &Manifest, d: &Derived) -> Derived {
        let children = m.federation.as_ref().and_then(|f| f.portals.as_deref());
        let mut out = d.clone();
        for e in out.entities.values_mut() {
            let kind = m.kinds.iter().find(|k| k.name == e.kind);
            let child_portal = children == Some(e.kind.as_str());
            e.fields.retain(|name, _| {
                let restricted = kind
                    .and_then(|k| k.fields.get(name))
                    .and_then(|f| f.facet.as_deref())
                    .is_some_and(|f| f != "public");
                // As `entity_fields` withholds them in the offline report.
                let withheld = matches!(name.as_str(), "report" | "reportError")
                    || child_portal
                        && matches!(
                            name.as_str(),
                            "actions" | "runner" | "dir" | "git" | "path" | "error"
                        );
                !restricted && !withheld
            });
        }
        out
    }
}
