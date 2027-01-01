//! Loading portal sources: one YAML/JSON manifest, plus files merged through `include` (D54).
//!
//! Merge rules for `include`: objects merge key by key, arrays concatenate (root file first, then
//! included files in sorted path order), and two different scalars at the same path are an error.
//! `include` itself never reaches the canonical manifest (D53).

use crate::diagnostics::Diagnostic;
use crate::manifest::FieldOrigin;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// An error loading, parsing, or merging portal configuration sources.
#[derive(Debug, Error)]
pub enum LoadError {
    #[error("{path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("{path}: not valid YAML or JSON: {message}")]
    Parse { path: String, message: String },
    #[error("{path}: scorecards[{index}].guidance.source is supplied by package resolution")]
    GuidanceSource { path: String, index: usize },
    #[error("{path}: package {spec}: {message}")]
    Package {
        path: String,
        spec: String,
        message: String,
    },
    #[error("{path}: `include` must be a list of file paths, globs or {{package, with}} entries")]
    BadInclude { path: String },
    #[error("{path}: include pattern `{pattern}` matched no files")]
    NoMatch { path: String, pattern: String },
    #[error("{a} and {b} both set {pointer} to different values")]
    Conflict {
        a: String,
        b: String,
        pointer: String,
    },
    #[error(
        "{path}: TypeScript sources need the builder, which `seikika validate` doesn't run yet; print the manifest with it and validate that file"
    )]
    Builder { path: String },
}

/// A loaded portal source.
#[derive(Debug, Clone)]
pub struct Source {
    /// Directory the manifest lives in; relative paths in the manifest resolve against it.
    pub root: PathBuf,
    /// The root manifest file, relative to `root`.
    pub manifest_file: String,
    /// Included files, relative to `root`, in merge order.
    pub included: Vec<String>,
    /// The merged document, without `include`.
    pub document: Value,
    /// Where each included value landed: merged pointers that came from another file.
    pub origins: Vec<Origin>,
    /// The directory of each included package, in include order, so readers can find the evidence
    /// a package ships with it, such as its own test portal (D01M99N8QYMHMHDV1N7H97AV9EZ).
    pub packages: Vec<PathBuf>,
    /// What the included packages say that has no effect.
    pub warnings: Vec<Diagnostic>,
}

impl Source {
    /// The document without what the core adds, except its permission tuples, and without the
    /// directory a parent keeps its children's clones in. The same files give the same value
    /// however their path is spelled, whichever machine reads them, and whichever release.
    pub fn declared(&self) -> Value {
        let mut doc = self.document.clone();
        crate::reserved::remove_kinds(&mut doc);
        crate::reserved::remove_connectors(&self.root, &self.manifest_file, &mut doc);
        crate::federation::remove_clones_dir(&self.root, &mut doc);
        doc
    }

    /// The document as 0.19 and earlier loaded it from the same path. Their policy digest covered
    /// all of it, so this is how a database they wrote names this portal's policy.
    pub fn as_loaded_by_0_19(&self) -> Value {
        let mut doc = self.document.clone();
        crate::reserved::as_in_0_19(&mut doc);
        doc
    }
}

/// One value merged from an included file: its pointer in the merged document, the file, and its
/// pointer in that file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub merged: String,
    pub file: String,
    pub local: String,
    // Package fragment labels name the package, while this path locates its installed file.
    package_file: Option<PathBuf>,
    review_root: Option<PathBuf>,
    /// The package's own directory.
    package_root: Option<PathBuf>,
    /// A downloaded package without a current pin in `seikika.lock`.
    unpinned: bool,
}

impl Source {
    /// Keep source authority outside the canonical manifest.
    pub(crate) fn review_sources(&self) -> BTreeMap<(String, String), PathBuf> {
        self.review_paths(|o| o.review_root.as_ref())
    }

    pub(crate) fn review_files(&self) -> BTreeMap<(String, String), PathBuf> {
        self.review_paths(|o| o.review_root.as_ref().and(o.package_file.as_ref()))
    }

    fn review_paths(
        &self,
        path: fn(&Origin) -> Option<&PathBuf>,
    ) -> BTreeMap<(String, String), PathBuf> {
        let mut sources = BTreeMap::new();
        for (list, kind) in [("scorecards", "Scorecard"), ("rubrics", "Rubric")] {
            for (i, definition) in self.document[list]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                if let Some(root) = self.origin(&format!("/{list}/{i}")).and_then(path)
                    && let Some(name) = definition["name"].as_str()
                {
                    sources.insert((kind.to_owned(), name.to_owned()), root.clone());
                }
            }
        }
        sources
    }

    /// Attribute field definitions before extensions are folded into their base kind.
    pub(crate) fn field_origins(&self) -> BTreeMap<(String, String), FieldOrigin> {
        let mut versions: BTreeMap<String, BTreeSet<Option<String>>> = BTreeMap::new();
        for dir in &self.packages {
            let meta: Value = std::fs::read_to_string(dir.join("seikika-package.yaml"))
                .ok()
                .and_then(|text| serde_norway::from_str(&text).ok())
                .unwrap_or_default();
            if let Some(name) = meta["name"].as_str() {
                versions
                    .entry(name.to_owned())
                    .or_default()
                    .insert(meta["version"].as_str().map(str::to_owned));
            }
        }
        let mut fields = BTreeMap::new();
        for (list, kind_key) in [("kinds", "name"), ("kindExtensions", "kind")] {
            for (i, item) in self.document[list]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                let (Some(kind), Some(declarations)) =
                    (item[kind_key].as_str(), item["fields"].as_object())
                else {
                    continue;
                };
                for name in declarations.keys() {
                    let pointer = name.replace('~', "~0").replace('/', "~1");
                    let (location, _) = self.locate(&format!("/{list}/{i}/fields/{pointer}"));
                    let (file, package, version) = location
                        .split_once(':')
                        .and_then(|(name, file)| {
                            versions.get(name).map(|found| (name, file, found))
                        })
                        .map_or_else(
                            || (location.clone(), None, None),
                            |(name, file, found)| {
                                let version = (found.len() == 1)
                                    .then(|| found.first().cloned().flatten())
                                    .flatten();
                                (file.to_owned(), Some(name.to_owned()), version)
                            },
                        );
                    if Path::new(&file).is_absolute() {
                        continue;
                    }
                    let field = item["namespace"]
                        .as_str()
                        .filter(|_| list == "kindExtensions")
                        .map_or_else(|| name.clone(), |ns| format!("{ns}.{name}"));
                    fields.insert(
                        (kind.to_owned(), field),
                        FieldOrigin {
                            file,
                            package,
                            version,
                        },
                    );
                }
            }
        }
        fields
    }

    /// Installed fragment that supplied a value, independently of review opt-in.
    pub fn package_file(&self, pointer: &str) -> Option<&Path> {
        self.origin(pointer)?.package_file.as_deref()
    }

    /// The file and file-local pointer for a pointer into the merged document: the included file
    /// the value came from, else the root manifest.
    pub fn locate(&self, pointer: &str) -> (String, String) {
        match self.origin(pointer) {
            Some(o) => (
                o.file.clone(),
                format!("{}{}", o.local, &pointer[o.merged.len()..]),
            ),
            None => (self.manifest_file.clone(), pointer.to_owned()),
        }
    }

    fn origin(&self, pointer: &str) -> Option<&Origin> {
        let within = |o: &&Origin| {
            pointer == o.merged
                || pointer
                    .strip_prefix(o.merged.as_str())
                    .is_some_and(|r| r.starts_with('/'))
        };
        self.origins
            .iter()
            .filter(within)
            .max_by_key(|o| o.merged.len())
    }

    /// Resolve the relative program paths of connectors and surfaces against the file that
    /// declares them.
    pub(crate) fn resolve_program_paths(&self, manifest: &mut crate::Manifest) {
        for (i, connector) in manifest.connectors.iter_mut().enumerate() {
            connector.resolved_package =
                self.program_path(&connector.package, &format!("/connectors/{i}/package"));
        }
        for (i, surface) in manifest.surfaces.iter_mut().enumerate() {
            // Up to 0.20 these started at the working directory, so one that is only there counts.
            surface.resolved_package = self
                .program_path(&surface.package, &format!("/surfaces/{i}/package"))
                .filter(|p| Path::new(p).exists() || !Path::new(&surface.package).exists());
        }
        for (i, bundle) in manifest
            .ui
            .iter_mut()
            .flat_map(|ui| ui.bundles.iter_mut().enumerate())
        {
            let at = format!("/ui/bundles/{i}/path");
            bundle.resolved_path = self.path_from(&bundle.path, &at);
            bundle.package_root = self.origin(&at).and_then(|o| o.package_root.clone());
            bundle.unpinned = self.origin(&at).is_some_and(|o| o.unpinned);
        }
    }

    /// The absolute path of a program that `package` names by a relative one, declared at `at`.
    fn program_path(&self, package: &str, at: &str) -> Option<String> {
        let path = Path::new(package);
        if path.has_root()
            || package.starts_with("builtin:")
            || package.starts_with("github:")
            || !package.contains(std::path::is_separator)
        {
            return None;
        }
        self.path_from(package, at)
    }

    /// The absolute path of `path`, relative to the file that has it at `at`.
    fn path_from(&self, path: &str, at: &str) -> Option<String> {
        let file = match self.origin(at) {
            Some(origin) => origin
                .package_file
                .clone()
                .unwrap_or_else(|| self.root.join(&origin.file)),
            None => self.root.join(&self.manifest_file),
        };
        let absolute = std::path::absolute(file.parent()?.join(path)).ok()?;
        Some(absolute.display().to_string())
    }

    /// Point each diagnostic labelled with the root manifest at the file its value came from.
    pub fn relocate(&self, diagnostics: &mut [crate::Diagnostic]) {
        for d in diagnostics
            .iter_mut()
            .filter(|d| d.file == self.manifest_file)
        {
            (d.file, d.path) = self.locate(&d.path);
        }
    }
}

/// Find the manifest for `path`: a file, or a directory containing `seikika.yaml`, `seikika.yml` or
/// `seikika.json`.
pub fn resolve(path: &Path) -> Result<(PathBuf, String), LoadError> {
    if path.is_dir() {
        for name in ["seikika.yaml", "seikika.yml", "seikika.json"] {
            if path.join(name).is_file() {
                return Ok((path.to_path_buf(), name.to_string()));
            }
        }
        if path.join("seikika.config.ts").is_file() {
            return Err(LoadError::Builder {
                path: path.join("seikika.config.ts").display().to_string(),
            });
        }
        return Err(LoadError::Io {
            path: path.display().to_string(),
            source: std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no seikika.yaml, seikika.yml or seikika.json here",
            ),
        });
    }
    if path.extension().is_some_and(|e| e == "ts") {
        return Err(LoadError::Builder {
            path: path.display().to_string(),
        });
    }
    let root = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let root = if root.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        root
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok((root, name))
}

fn read_doc(root: &Path, rel: &str) -> Result<Value, LoadError> {
    let full = root.join(rel);
    let text = std::fs::read_to_string(&full).map_err(|source| LoadError::Io {
        path: rel.to_string(),
        source,
    })?;
    let document: Value = if rel.ends_with(".json") {
        serde_json::from_str(&text).map_err(|e| LoadError::Parse {
            path: rel.to_string(),
            message: e.to_string(),
        })
    } else {
        serde_norway::from_str(&text).map_err(|e| LoadError::Parse {
            path: rel.to_string(),
            message: e.to_string(),
        })
    }?;
    if let Some(index) = document["scorecards"].as_array().and_then(|cards| {
        cards
            .iter()
            .position(|card| card["guidance"].get("source").is_some())
    }) {
        return Err(LoadError::GuidanceSource {
            path: rel.to_owned(),
            index,
        });
    }
    Ok(document)
}

/// A file that defines the portal, or a proposed path selected by a local include.
pub enum DefinitionFile {
    Saved(Value),
    Proposed,
}

fn matches_local_include(root: &Path, path: &Path, pattern: &str) -> bool {
    let (dir, file) = pattern.rsplit_once('/').unwrap_or(("", pattern));
    let Some(parent) = path.parent() else {
        return false;
    };
    // Resolve directory aliases without following a file symlink past its include name.
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    let Ok(parent) = parent.canonicalize() else {
        return false;
    };
    if root.join(dir).canonicalize().ok().as_ref() != Some(&parent) {
        return false;
    }
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| {
            if file.contains('*') {
                glob_match(&file.split('*').collect::<Vec<_>>(), name)
            } else {
                name == file
            }
        })
}

/// Read the root manifest or a directly included file. Use the loader's filename glob semantics.
pub fn local_definition_file(
    portal: &Path,
    path: &Path,
) -> Result<Option<DefinitionFile>, LoadError> {
    let (root, name) = resolve(portal)?;
    let manifest = read_doc(&root, &name)?;
    if matches_local_include(&root, path, &name) {
        return Ok(Some(DefinitionFile::Saved(manifest)));
    }
    let included = manifest["include"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(|pattern| matches_local_include(&root, path, pattern));
    if !included {
        return Ok(None);
    }
    if !path.is_file() {
        return Ok(Some(DefinitionFile::Proposed));
    }
    let document = read_doc(Path::new("."), &path.to_string_lossy())?;
    Ok(Some(DefinitionFile::Saved(document)))
}

/// Expand an include pattern relative to `root`. Supports literal paths and `*` within the final
/// path segment (e.g. `policies/*.yaml`).
/// [`expand`] for other directories (package fragments).
pub(crate) fn expand_in(root: &Path, pattern: &str) -> Vec<String> {
    expand(root, pattern)
}

fn expand(root: &Path, pattern: &str) -> Vec<String> {
    let (dir, file_pat) = match pattern.rsplit_once('/') {
        Some((d, f)) => (d.to_string(), f.to_string()),
        None => (String::new(), pattern.to_string()),
    };
    if !file_pat.contains('*') {
        return if root.join(pattern).is_file() {
            vec![pattern.to_string()]
        } else {
            vec![]
        };
    }
    let parts: Vec<&str> = file_pat.split('*').collect();
    let mut out: Vec<String> = std::fs::read_dir(root.join(&dir))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| glob_match(&parts, name))
        .map(|name| {
            if dir.is_empty() {
                name
            } else {
                format!("{dir}/{name}")
            }
        })
        .collect();
    out.sort();
    out
}

fn glob_match(parts: &[&str], name: &str) -> bool {
    let (first, rest) = (parts[0], &parts[1..]);
    let Some(mut tail) = name.strip_prefix(first) else {
        return false;
    };
    for (i, part) in rest.iter().enumerate() {
        if i == rest.len() - 1 {
            return tail.ends_with(part);
        }
        match tail.find(part) {
            Some(pos) => tail = &tail[pos + part.len()..],
            None => return false,
        }
    }
    true
}

/// Where a merge reads from and records to: the included file, its pointer, and the origins list.
struct Incoming<'a> {
    file: &'a str,
    local: String,
    origins: &'a mut Vec<Origin>,
}

impl Incoming<'_> {
    fn record(&mut self, merged: String, local: String) {
        self.origins.push(Origin {
            merged,
            file: self.file.to_owned(),
            local,
            package_file: None,
            review_root: None,
            package_root: None,
            unpinned: false,
        });
    }
}

fn merge(
    into: &mut Value,
    from: Value,
    pointer: &str,
    a: &str,
    src: &mut Incoming,
) -> Result<(), LoadError> {
    match (into, from) {
        (Value::Object(x), Value::Object(y)) => {
            let base = src.local.clone();
            for (k, v) in y {
                let p = format!("{pointer}/{k}");
                let l = format!("{base}/{k}");
                match x.get_mut(&k) {
                    Some(existing) => {
                        src.local = l;
                        merge(existing, v, &p, a, src)?
                    }
                    None => {
                        src.record(p, l);
                        x.insert(k, v);
                    }
                }
            }
            src.local = base;
            Ok(())
        }
        // Top-level lists (connectors, kinds, scorecards, ...) concatenate, and so do the bundles in
        // `ui`, which several packages can add to. Another list nested inside a
        // merged object, such as tools.<name>.versionArgs from two includes of one kit, must be
        // equal: concatenating it ran `semgrep --version --version`.
        (Value::Array(x), Value::Array(y))
            if pointer.matches('/').count() <= 1 || pointer == "/ui/bundles" =>
        {
            for (j, v) in y.into_iter().enumerate() {
                src.record(
                    format!("{pointer}/{}", x.len()),
                    format!("{}/{j}", src.local),
                );
                x.push(v);
            }
            Ok(())
        }
        (x, y) if *x == y => Ok(()),
        _ => Err(LoadError::Conflict {
            a: a.to_string(),
            b: src.file.to_string(),
            pointer: pointer.to_string(),
        }),
    }
}

/// Merge `doc` into `document` with the `include` rules, for sources held in memory (the org
/// scenario harness and the browser playground). `a` and `file` label the two sides of a conflict.
pub fn merge_document(
    document: &mut Value,
    doc: Value,
    a: &str,
    file: &str,
) -> Result<Vec<Origin>, LoadError> {
    let mut origins = Vec::new();
    merge_file(document, doc, a, file, &mut origins)?;
    Ok(origins)
}

/// Merge one included document into `document`, recording where its values landed.
fn merge_file(
    document: &mut Value,
    mut doc: Value,
    manifest_file: &str,
    file: &str,
    origins: &mut Vec<Origin>,
) -> Result<(), LoadError> {
    if let Some(o) = doc.as_object_mut() {
        o.remove("include"); // includes don't nest
    }
    let mut src = Incoming {
        file,
        local: String::new(),
        origins,
    };
    merge(document, doc, "", manifest_file, &mut src)
}

fn include_files(
    root: &Path,
    manifest_file: &str,
    pattern: &str,
    document: &mut Value,
    included: &mut Vec<String>,
    origins: &mut Vec<Origin>,
) -> Result<(), LoadError> {
    let files = expand(root, pattern);
    if files.is_empty() {
        return Err(LoadError::NoMatch {
            path: manifest_file.to_owned(),
            pattern: pattern.to_owned(),
        });
    }
    for file in files {
        let doc = read_doc(root, &file)?;
        merge_file(document, doc, manifest_file, &file, origins)?;
        included.push(file);
    }
    Ok(())
}

/// A package (D89): its fragments with `with` applied, after checking its pin in seikika.lock.
fn include_package(
    root: &Path,
    manifest_file: &str,
    entry: &serde_json::Map<String, Value>,
    document: &mut Value,
    included: &mut Vec<String>,
    origins: &mut Vec<Origin>,
    packages: &mut Vec<PathBuf>,
) -> Result<Vec<Diagnostic>, LoadError> {
    let spec = entry["package"].as_str().unwrap_or_default();
    let err = |message: String| LoadError::Package {
        path: manifest_file.to_owned(),
        spec: spec.to_owned(),
        message,
    };
    let reviews = match entry.get("reviews") {
        None => false,
        Some(Value::Bool(enabled)) => *enabled,
        _ => return Err(err("reviews must be a boolean".into())),
    };
    if let Some(Err(e)) = crate::package::parse_oci(spec) {
        return Err(err(e));
    }
    let dir = crate::package::locate(root, spec);
    // A damaged file is not the same as none: its pins would go unchecked.
    let lock: Value = match std::fs::read_to_string(root.join("seikika.lock")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Value::Null,
        text => text
            .map_err(|e| e.to_string())
            .and_then(|text| crate::package::pin::parse_lock(&text))
            .map_err(|e| err(format!("seikika.lock cannot be read: {e}")))?,
    };
    let pin = match lock["packages"][spec].as_str() {
        Some(pinned) => Some(crate::package::pin::check(&dir, pinned).map_err(err)?),
        None => None,
    };
    let downloaded = ["github:", "oci://"].iter().any(|s| spec.starts_with(s));
    let unpinned = downloaded && !matches!(pin, Some(crate::package::pin::Format::Current));
    let with = entry
        .get("with")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let portal = crate::reserved::portal_path(root, manifest_file);
    let portal = portal.display().to_string();
    let meta = crate::package::metadata(&dir).map_err(err)?;
    for fragment in
        crate::package::fragments_with_paths(&dir, &meta, &with, &portal).map_err(err)?
    {
        let first = origins.len();
        merge_file(
            document,
            fragment.document,
            manifest_file,
            &fragment.label,
            origins,
        )?;
        for origin in &mut origins[first..] {
            let collection = origin.merged.split('/').nth(1);
            if matches!(
                collection,
                Some("connectors" | "scorecards" | "rubrics" | "ui")
            ) {
                origin.package_file = Some(fragment.path.clone());
                origin.package_root = Some(dir.clone());
                origin.unpinned = unpinned;
            }
            if reviews && matches!(collection, Some("scorecards" | "rubrics")) {
                origin.review_root = Some(dir.clone());
            }
        }
        included.push(fragment.label);
    }
    packages.push(dir);
    Ok(crate::package::without_effect(&meta))
}

/// Preserve source names, mappings and stored keys when reading older portals and packages.
/// Never reinterpret a legacy configuration as an executable command job.
fn migrate_inspections(doc: &mut Value, path: &str) -> Result<(), LoadError> {
    for c in doc
        .get_mut("connectors")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if c["package"] != "builtin:workspace" || c["runtime"] != "in-image" {
            continue;
        }
        let cfg = &mut c["config"];
        if cfg.is_null() {
            *cfg = serde_json::json!({});
        }
        if !cfg.is_object() || cfg.get("jobs").is_some() {
            return Err(LoadError::Parse {
                path: path.to_owned(),
                message: "builtin:workspace requires an inspection config without jobs".into(),
            });
        }
        cfg["inspect"] = Value::Bool(true);
        c["package"] = Value::from("builtin:runner");
    }
    Ok(())
}

#[test]
fn migrate_only_the_implementation_of_a_legacy_source() {
    let mut doc = serde_json::json!({"connectors":[
        {"name":"files","package":"builtin:workspace","runtime":"in-image","config":{"docs":["*.md"]}},
        {"name":"other","package":"builtin:runner","runtime":"in-image","config":{"jobs":[]}}
    ]});
    migrate_inspections(&mut doc, "portal").unwrap();
    let sources = &doc["connectors"];
    assert_eq!(sources[0]["name"], "files");
    assert_eq!(sources[0]["package"], "builtin:runner");
    assert_eq!(
        sources[0]["config"],
        serde_json::json!({"docs":["*.md"],"inspect":true})
    );
    assert!(sources[1]["config"].get("inspect").is_none());
    let mut empty = serde_json::json!({"connectors":[
        {"name":"empty","package":"builtin:workspace","runtime":"in-image","records":[]}
    ]});
    let inspection = |item: &Value| {
        serde_json::from_value::<crate::manifest::Connector>(item.clone())
            .unwrap()
            .is_local_measurement()
    };
    assert!(inspection(&empty["connectors"][0]));
    migrate_inspections(&mut empty, "portal").unwrap();
    let source = &mut empty["connectors"][0];
    assert!(inspection(source));
    source["config"] = serde_json::json!({"jobs":[]});
    assert!(!inspection(source));
    source["config"] = serde_json::json!({"jobs":[{"name":"project","parse":"ndjson","jsonArg":{"files":["*.txt"]}}]});
    assert!(!inspection(source));
    source["config"]["localOnly"] = Value::Bool(true);
    assert!(inspection(source));
    source["config"] = serde_json::json!({"localOnly":true,"jobs":[{"command":["tool"]}]});
    assert!(inspection(source));
    source["config"] = Value::Null;
    assert!(!inspection(source));
    doc["connectors"][1]["package"] = Value::from("builtin:workspace");
    assert!(migrate_inspections(&mut doc, "portal").is_err());
}

/// Load the portal at `path` (a manifest file or a portal directory).
pub fn load(path: &Path) -> Result<Source, LoadError> {
    let (root, manifest_file) = resolve(path)?;
    let mut document = read_doc(&root, &manifest_file)?;
    let mut included = Vec::new();
    let mut origins = Vec::new();
    let mut packages = Vec::new();
    let mut warnings = Vec::new();
    if let Some(inc) = document.as_object_mut().and_then(|o| o.remove("include")) {
        let Value::Array(items) = inc else {
            return Err(LoadError::BadInclude {
                path: manifest_file.clone(),
            });
        };
        for item in items {
            match item {
                Value::String(pattern) => include_files(
                    &root,
                    &manifest_file,
                    &pattern,
                    &mut document,
                    &mut included,
                    &mut origins,
                )?,
                Value::Object(o) if o.get("package").is_some_and(Value::is_string) => {
                    warnings.extend(include_package(
                        &root,
                        &manifest_file,
                        &o,
                        &mut document,
                        &mut included,
                        &mut origins,
                        &mut packages,
                    )?);
                }
                _ => {
                    return Err(LoadError::BadInclude {
                        path: manifest_file.clone(),
                    });
                }
            }
        }
    }
    for (merged, local) in crate::reserved::inject(&root, &manifest_file, &mut document) {
        origins.push(Origin {
            merged,
            file: crate::reserved::FILE.to_owned(),
            local,
            package_file: None,
            review_root: None,
            package_root: None,
            unpinned: false,
        });
    }
    crate::federation::expand(&root, &mut document);
    migrate_inspections(&mut document, &manifest_file)?;
    Ok(Source {
        root,
        manifest_file,
        included,
        document,
        origins,
        packages,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn children_are_resolved_as_their_connector_reads_them_and_stay_out_of_the_document() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("seikika.json"),
            json!({
                "apiVersion": "seikika.com/v1alpha1",
                "portal": {"name": "org", "owner": "group:maintainers", "seikika": "0.1"},
                "federation": {"children": [
                    {"git": "../alpha.git"},
                    {"git": "https://example.com/b.git", "key": "beta", "branch": "trunk"},
                ]},
            })
            .to_string(),
        )
        .unwrap();
        let source = load(dir.path()).unwrap();
        let (manifest, errors) = crate::validate_source(&source);
        assert!(errors.is_empty(), "{errors:?}");
        let fed = manifest.unwrap().federation.unwrap();
        assert_eq!(fed.root.as_deref().map(Path::new), Some(&*source.root));
        assert_eq!(fed.resolved_children[1].branch, "trunk");
        let connectors = source.document["connectors"].as_array().unwrap();
        let connector = connectors.iter().find(|c| c["name"] == "federation");
        let config = &connector.unwrap()["config"]["git"];
        assert_eq!(&json!(fed.resolved_children), config);
        assert_eq!(fed.resolved_children.len(), 2);
        let saved = serde_json::to_value(&fed).unwrap();
        assert!(saved.get("resolvedChildren").is_none() && saved.get("root").is_none());
    }

    #[test]
    fn connector_paths_are_runtime_metadata_from_the_declaration() {
        let root =
            std::env::temp_dir().join(format!("seikika-connector-paths-{}", std::process::id()));
        let fragments = root.join("pkg/fragments");
        let includes = root.join("includes");
        for dir in [&fragments, &includes] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let connector = |name, package| json!({"name": name, "package": package, "runtime": "in-image", "records": ["thing"]});
        let absolute = root.join("bin/absolute");
        let unchanged = [
            ("absolute", absolute.to_str().unwrap()),
            ("bare", "from-path"),
            ("builtin", "builtin:runner"),
            ("released", "github:example/connectors/thing@1.0.0"),
        ];
        let mut declared = vec![connector("root", "./root-connector")];
        declared.extend(
            unchanged
                .into_iter()
                .map(|(name, path)| connector(name, path)),
        );
        std::fs::write(
            root.join("seikika.json"),
            json!({
                "apiVersion": "seikika.com/v1alpha1",
                "portal": {"name": "demo", "owner": "group:maintainers", "seikika": "0.1"},
                "include": ["includes/tools.json", {"package": "pkg"}],
                "connectors": declared,
            })
            .to_string(),
        )
        .unwrap();
        std::fs::write(
            includes.join("tools.json"),
            json!({"connectors": [connector("included", "bin/tool")]}).to_string(),
        )
        .unwrap();
        std::fs::write(
            root.join("pkg/seikika-package.yaml"),
            "apiVersion: seikika.com/package/v0\nname: pkg\n",
        )
        .unwrap();
        std::fs::write(fragments.join("tools.yaml"), "connectors:\n  - {name: packaged, package: ./tool, runtime: in-image, records: [thing]}\n").unwrap();

        let source = load(&root).unwrap();
        let (manifest, errors) = crate::validate_source(&source);
        assert!(errors.is_empty(), "{errors:?}");
        let manifest = manifest.unwrap();
        let find = |name: &str| manifest.connectors.iter().find(|c| c.name == name).unwrap();
        for (name, dir, declaration) in [
            ("root", root.as_path(), "./root-connector"),
            ("included", includes.as_path(), "bin/tool"),
            ("packaged", fragments.as_path(), "./tool"),
        ] {
            let connector = find(name);
            assert_eq!(
                connector.resolved_package.as_deref().map(Path::new),
                Some(dir.join(declaration).as_path())
            );
            let canonical = serde_json::to_value(connector).unwrap();
            assert_eq!(canonical["package"], declaration);
            assert!(canonical.get("resolved_package").is_none());
        }
        for (name, declaration) in unchanged {
            assert_eq!(find(name).package, declaration);
            assert!(find(name).resolved_package.is_none());
        }
        std::fs::write(
            root.join("seikika.json"),
            r#"{"include":[{"package":"pkg"}],"connectors":"conflicting shape"}"#,
        )
        .unwrap();
        let conflict = load(&root).unwrap_err().to_string();
        assert!(conflict.contains("pkg:fragments/tools.yaml") && conflict.contains("/connectors"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn bundles_of_several_files_add_up_and_start_where_they_are_declared() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("costs/ui")).unwrap();
        std::fs::create_dir(root.join("ui")).unwrap();
        let ui = |name: &str| json!({"bundles": [{"name": name, "path": "ui", "entry": "all.js"}]});
        std::fs::write(
            root.join("seikika.json"),
            json!({
                "apiVersion": "seikika.com/v1alpha1",
                "portal": {"name": "demo", "owner": "group:maintainers", "seikika": "0.1"},
                "include": ["costs/costs.json", {"package": "pkg"}],
                "ui": ui("own"),
            })
            .to_string(),
        )
        .unwrap();
        std::fs::write(
            root.join("costs/costs.json"),
            json!({"ui": ui("costs")}).to_string(),
        )
        .unwrap();
        std::fs::create_dir_all(root.join("pkg/fragments/ui")).unwrap();
        std::fs::write(
            root.join("pkg/seikika-package.yaml"),
            "apiVersion: seikika.com/package/v0\nname: pkg\n",
        )
        .unwrap();
        std::fs::write(
            root.join("pkg/fragments/all.yaml"),
            json!({"ui": ui("packaged")}).to_string(),
        )
        .unwrap();
        let (manifest, errors) = crate::validate_source(&load(root).unwrap());
        assert!(errors.is_empty(), "{errors:?}");
        let bundles = manifest.unwrap().ui.unwrap().bundles;
        let files: Vec<_> = bundles.iter().map(|b| b.entry_file()).collect();
        assert_eq!(
            files,
            [
                root.join("ui/all.js"),
                root.join("costs/ui/all.js"),
                root.join("pkg/fragments/ui/all.js")
            ]
        );
    }

    #[test]
    fn a_package_publishes_no_files_of_the_portal_or_the_machine() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("pkg/fragments")).unwrap();
        std::fs::create_dir_all(root.join("pkg/ui")).unwrap();
        std::fs::create_dir_all(root.join("private")).unwrap();
        std::fs::create_dir_all(root.join("pkg/.git/ui")).unwrap();
        for file in ["pkg/ui/all.js", "pkg/.git/ui/all.js", "private/all.js"] {
            std::fs::write(root.join(file), "export default [];").unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("private"), root.join("pkg/linked")).unwrap();
        let bundle =
            |name: &str, path: &str| json!({"name": name, "path": path, "entry": "all.js"});
        let mut bundles = vec![
            bundle("inside", "../ui"),
            bundle("beside", "../../private"),
            bundle("hidden", "../.git/ui"),
            // Not built yet: that is another problem, with its own message.
            bundle("missing", "../dist"),
            bundle("absolute", root.join("private").to_str().unwrap()),
        ];
        if cfg!(unix) {
            bundles.push(bundle("linked", "../linked"));
        }
        std::fs::write(
            root.join("pkg/seikika-package.yaml"),
            "apiVersion: seikika.com/package/v0\nname: pkg\n",
        )
        .unwrap();
        std::fs::write(
            root.join("pkg/fragments/all.yaml"),
            json!({"ui": {"bundles": bundles}}).to_string(),
        )
        .unwrap();
        // The portal's own file may name any directory: whoever writes it runs the portal.
        std::fs::write(
            root.join("seikika.json"),
            json!({
                "apiVersion": "seikika.com/v1alpha1",
                "portal": {"name": "demo", "owner": "group:maintainers", "seikika": "0.1"},
                "include": [{"package": "pkg"}],
                "ui": {"bundles": [bundle("own", root.join("private").to_str().unwrap())]},
            })
            .to_string(),
        )
        .unwrap();
        let (manifest, errors) = crate::validate_source(&load(root).unwrap());
        assert!(errors.is_empty(), "{errors:?}");
        let manifest = manifest.unwrap();
        for bundle in &manifest.ui.as_ref().unwrap().bundles {
            let mine = ["own", "inside", "missing"].contains(&bundle.name.as_str());
            assert_eq!(bundle.left_out().is_some(), !mine, "{}", bundle.name);
        }
        let warned = crate::validate::left_out_of_the_ui(&manifest, "seikika.json");
        assert_eq!(warned.len(), bundles.len() - 2, "{warned:?}");
    }

    #[test]
    fn a_downloaded_bundle_needs_a_current_pin() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let spec = "github:acme/pages@v1";
        let package = crate::package::locate(root, spec);
        std::fs::create_dir_all(package.join("fragments")).unwrap();
        let files = [
            (
                "seikika-package.yaml",
                "apiVersion: seikika.com/package/v0\nname: pages\n",
            ),
            ("all.js", "export default [];"),
            (
                "fragments/ui.yaml",
                "ui: {bundles: [{name: pages, path: .., entry: all.js}]}\n",
            ),
        ];
        for (file, text) in files {
            std::fs::write(package.join(file), text).unwrap();
        }
        std::fs::write(
            root.join("seikika.json"),
            json!({
                "apiVersion": "seikika.com/v1alpha1",
                "portal": {"name": "demo", "owner": "group:maintainers", "seikika": "0.1"},
                "include": [{"package": spec}],
            })
            .to_string(),
        )
        .unwrap();
        let left_out = || {
            let (manifest, errors) = crate::validate_source(&load(root).unwrap());
            assert!(errors.is_empty(), "{errors:?}");
            manifest.unwrap().ui.unwrap().bundles[0].left_out()
        };
        assert!(left_out().is_some(), "no lock");
        for (pin, served) in [
            (crate::package::content_hash(&package), false),
            (crate::package::pin::pin(&package).unwrap(), true),
        ] {
            let lock = json!({"packages": {spec: pin}}).to_string();
            std::fs::write(root.join("seikika.lock"), lock).unwrap();
            assert_eq!(left_out().is_none(), served, "{pin}");
        }
    }

    #[test]
    fn a_surface_starts_at_the_file_that_declares_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("surfaces")).unwrap();
        let surface = |name, package| json!({"name": name, "package": package});
        std::fs::write(
            root.join("seikika.json"),
            json!({
                "apiVersion": "seikika.com/v1alpha1",
                "portal": {"name": "demo", "owner": "group:maintainers", "seikika": "0.1"},
                "include": ["surfaces/own.json"],
                // The tests run in the crate's directory, which has this file and the portal does
                // not: up to 0.20 a surface started there.
                "surfaces": [surface("earlier", "src/lib.rs"), surface("shipped", "builtin:backstage")],
            })
            .to_string(),
        )
        .unwrap();
        std::fs::write(
            root.join("surfaces/own.json"),
            json!({"surfaces": [surface("own", "./serve")]}).to_string(),
        )
        .unwrap();
        let (manifest, errors) = crate::validate_source(&load(root).unwrap());
        assert!(errors.is_empty(), "{errors:?}");
        let manifest = manifest.unwrap();
        let resolved = |name: &str| {
            let surface = manifest.surfaces.iter().find(|s| s.name == name).unwrap();
            surface
                .resolved_package
                .clone()
                .map(std::path::PathBuf::from)
        };
        assert_eq!(resolved("own"), Some(root.join("surfaces/serve")));
        assert_eq!(resolved("earlier"), None);
        assert_eq!(resolved("shipped"), None);
    }

    #[test]
    fn a_portal_declares_the_same_however_its_path_is_spelled() {
        let dir = tempfile::tempdir().unwrap();
        for copy in ["one", "two"] {
            let root = dir.path().join(copy);
            std::fs::create_dir(&root).unwrap();
            std::fs::write(
                root.join("seikika.json"),
                json!({
                    "apiVersion": "seikika.com/v1alpha1",
                    "portal": {"name": "demo", "owner": "group:maintainers", "seikika": "0.1"},
                    "federation": {"children": [{"git": "https://example.com/child.git"}]},
                    "connectors": [{"name": "files", "package": "builtin:git-files",
                        "runtime": "in-image", "config": {"root": "/srv"}, "records": ["thing"]}],
                })
                .to_string(),
            )
            .unwrap();
        }
        let at = |path: &str| load(&dir.path().join(path)).unwrap();
        let one = at("one");
        assert_ne!(one.document, at("one/../two").document);
        assert_eq!(one.declared(), at("one/../two").declared());

        // What the portal declares still counts, under a name of the core's too.
        for (field, value) in [
            ("/connectors/0/config/root", json!("/elsewhere")),
            ("/connectors/0/reserved", json!(true)),
        ] {
            let mut changed = at("one");
            match changed.document.pointer_mut(field) {
                Some(found) => *found = value,
                None => changed.document["connectors"][0]["reserved"] = value,
            }
            assert_ne!(one.declared(), changed.declared(), "{field}");
        }
        let core = one.document["connectors"].as_array().unwrap();
        let ours = core.iter().position(|c| c["reserved"] == true).unwrap();
        let mut changed = at("one");
        changed.document["connectors"][ours]["config"]["root"] = json!("/etc");
        assert_ne!(one.declared(), changed.declared());
    }

    #[test]
    fn a_portal_declares_none_of_the_kinds_a_release_brings() {
        let dir = tempfile::tempdir().unwrap();
        let portal = |kinds: Value| {
            let doc = json!({
                "apiVersion": "seikika.com/v1alpha1",
                "portal": {"name": "demo", "owner": "group:maintainers", "seikika": "0.1"},
                "connectors": [{"name": "idp", "package": "builtin:scim", "runtime": "remote",
                    "records": ["group"]}],
                "kinds": kinds,
            });
            std::fs::write(dir.path().join("seikika.json"), doc.to_string()).unwrap();
            load(dir.path()).unwrap()
        };
        let own = json!({"name": "Service", "fields": {"title": {"type": "string"}}});
        let group = json!({"name": "Group", "identityFrom": ["connector:idp"],
            "sources": {"default": ["connector:idp"]}});
        let loaded = portal(json!([group, own]));
        assert!(loaded.document["kinds"].as_array().unwrap().len() > 2);
        assert_eq!(loaded.declared()["kinds"], json!([group, own]));

        // What the portal says about a kind it binds still counts.
        let mut titled = group.clone();
        titled["title"] = json!("Squads");
        let declared = portal(json!([titled, own])).declared();
        assert_eq!(declared["kinds"], json!([titled, own]));
    }

    #[test]
    fn field_origins_follow_package_and_portal_declarations() {
        let root =
            std::env::temp_dir().join(format!("seikika-field-origins-{}", std::process::id()));
        let package = root.join("metrics");
        let absolute_include = root.join("local.json");
        std::fs::create_dir_all(package.join("fragments")).unwrap();
        std::fs::write(
            root.join("seikika.json"),
            json!({
                "include": [{"package": "metrics"}, absolute_include],
                "kinds": [
                    {"name": "Crate", "fields": {"name": {"type": "string"}}},
                    {"name": "Unconfigured"}
                ],
            })
            .to_string(),
        )
        .unwrap();
        std::fs::write(
            &absolute_include,
            r#"{"kinds":[{"name":"Local","fields":{"name":{"type":"string"}}}]}"#,
        )
        .unwrap();
        std::fs::write(
            package.join("seikika-package.yaml"),
            "apiVersion: seikika.com/package/v0\nname: metrics\nversion: 1.4.0\n",
        )
        .unwrap();
        std::fs::write(
            package.join("fragments/code.yaml"),
            "kindExtensions:\n  - kind: Crate\n    namespace: code\n    fields:\n      lines: {type: integer}\n",
        ).unwrap();

        let source = load(&root).unwrap();
        let fields = source.field_origins();
        assert_eq!(
            json!(fields[&("Crate".into(), "name".into())]),
            json!({"file": "seikika.json"})
        );
        assert_eq!(
            json!(fields[&("Crate".into(), "code.lines".into())]),
            json!({
                "file": "fragments/code.yaml", "package": "metrics", "version": "1.4.0"
            })
        );
        assert_eq!(source.document["kinds"][2]["name"], "Local");
        assert!(!fields.contains_key(&("Local".into(), "name".into())));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn raw_portal_files_cannot_claim_package_guidance_provenance() {
        let root =
            std::env::temp_dir().join(format!("seikika-guidance-source-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let authored = r#"{"scorecards":[{"guidance":{"source":{"package":"other","version":"1","file":"README.md"}}}]}"#;
        std::fs::write(root.join("seikika.json"), authored).unwrap();
        assert!(matches!(load(&root), Err(LoadError::GuidanceSource { .. })));
        std::fs::write(
            root.join("seikika.json"),
            r#"{"include":["fragment.json"]}"#,
        )
        .unwrap();
        std::fs::write(root.join("fragment.json"), authored).unwrap();
        assert!(matches!(load(&root), Err(LoadError::GuidanceSource { .. })));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn glob_matching() {
        let parts: Vec<&str> = "*.yaml".split('*').collect();
        assert!(glob_match(&parts, "approved-apps.yaml"));
        assert!(!glob_match(&parts, "approved-apps.yml"));
        let parts: Vec<&str> = "apps*.yaml".split('*').collect();
        assert!(!glob_match(&parts, "approved-apps.yaml"));
        assert!(glob_match(&parts, "apps-security.yaml"));
    }

    #[test]
    fn merge_rules() {
        let mut a = json!({"policies": {"x": 1}, "kinds": [{"name": "A"}]});
        let mut origins = Vec::new();
        let b = json!({"policies": {"y": 2}, "kinds": [{"name": "B", "fields": {}}]});
        merge_file(&mut a, b, "a", "b", &mut origins).unwrap();
        assert_eq!(
            a,
            json!({"policies": {"x": 1, "y": 2}, "kinds": [{"name": "A"}, {"name": "B", "fields": {}}]})
        );
        let err = merge_file(
            &mut a,
            json!({"policies": {"x": 3}}),
            "a",
            "b",
            &mut origins,
        );
        assert!(err.unwrap_err().to_string().contains("/policies/x"));
        // Diagnostics on included values name the file they came from, at their pointer there.
        let src = Source {
            root: PathBuf::from("."),
            manifest_file: "a".into(),
            included: vec!["b".into()],
            document: a,
            origins,
            packages: Vec::new(),
            warnings: Vec::new(),
        };
        assert_eq!(
            src.locate("/kinds/1/fields"),
            ("b".into(), "/kinds/0/fields".into())
        );
        assert_eq!(
            src.locate("/policies/y"),
            ("b".into(), "/policies/y".into())
        );
        assert_eq!(
            src.locate("/kinds/0/name"),
            ("a".into(), "/kinds/0/name".into())
        );
        assert_eq!(src.locate("/kinds/10"), ("a".into(), "/kinds/10".into()));
    }

    #[test]
    fn nested_lists_from_two_includes_are_equal_or_conflict() {
        // Two includes of one kit that both declare the tool (a second semgrep rule set).
        let tool =
            || json!({"tools": {"semgrep": {"version": "1.163.0", "versionArgs": ["--version"]}}});
        let mut a = tool();
        let mut origins = Vec::new();
        merge_file(&mut a, tool(), "a", "b", &mut origins).unwrap();
        assert_eq!(a, tool());
        let other = json!({"tools": {"semgrep": {"versionArgs": ["-V"]}}});
        let err = merge_file(&mut a, other, "a", "c", &mut origins).unwrap_err();
        assert!(
            err.to_string().contains("/tools/semgrep/versionArgs"),
            "{err}"
        );
    }
    #[test]
    fn only_definitions_from_explicitly_trusted_includes_have_review_sources() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let pkg = root.join("pkg");
        std::fs::create_dir_all(pkg.join("fragments")).unwrap();
        std::fs::write(
            pkg.join("seikika-package.yaml"),
            "apiVersion: seikika.com/package/v0\nname: pkg\n",
        )
        .unwrap();
        std::fs::write(
            pkg.join("fragments/review.yaml"),
            "scorecards: [{name: remote}]\nrubrics: [{name: rating}]\n",
        )
        .unwrap();
        let portal = |value: Value| {
            std::fs::write(root.join("seikika.json"),json!({"include":[{"package":"pkg","reviews":value}],"scorecards":[{"name":"local"}]}).to_string()).unwrap();
            load(root)
        };
        let untrusted = portal(json!(false)).unwrap();
        assert!(untrusted.review_sources().is_empty());
        assert!(untrusted.review_files().is_empty());
        let fragment = pkg.join("fragments/review.yaml");
        assert_eq!(untrusted.package_file("/scorecards/0"), None);
        assert_eq!(
            untrusted.package_file("/scorecards/1"),
            Some(fragment.as_path())
        );
        assert_eq!(
            untrusted.package_file("/rubrics/0/name"),
            Some(fragment.as_path())
        );
        assert_eq!(untrusted.locate("/scorecards/1").1, "/scorecards/0");
        assert!(
            portal(json!("true"))
                .unwrap_err()
                .to_string()
                .contains("boolean")
        );
        let trusted = portal(json!(true)).unwrap();
        let files = trusted.review_files();
        assert_eq!(files.len(), 2);
        assert!(files.values().all(|path| *path == fragment));
        let sources = trusted.review_sources();
        assert_eq!(sources.len(), 2);
        assert_eq!(sources[&("Scorecard".into(), "remote".into())], pkg);
        assert_eq!(sources[&("Rubric".into(), "rating".into())], pkg);
    }
}
