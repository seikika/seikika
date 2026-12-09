//! Units: the projects that own files, found from their ecosystems' manifests.
//!
//! A unit is a directory that a manifest makes a project: a Cargo package, an npm package, a
//! Python project, a Go module, a Bazel package, a Helm chart or a Terraform module. The portal can
//! add ecosystems of its own (`units.manifests`) and directories with no manifest
//! (`units.globs`), and the checkout itself is always `unit:repository/.`. Units stack: one
//! directory holds one unit per ecosystem that claims it.

use seikika_connect::files::glob;
use seikika_model::languages::{ECOSYSTEMS, REPOSITORY, Units, fill};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// One unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub ecosystem: String,
    /// The directory, relative to the checkout; `.` for the root.
    pub path: String,
    /// The file that makes it a unit; the directory itself for a glob unit.
    pub manifest: String,
    pub name: Option<String>,
    /// A manifest that only declares a workspace, not a project of its own.
    pub workspace_root: bool,
}

impl Unit {
    /// Its entity id, `unit:<ecosystem>/<path>`.
    pub fn id(&self) -> String {
        seikika_model::languages::unit_id(&self.ecosystem, &self.path)
    }

    /// Whether `path`, a checkout-relative file, is inside it.
    pub fn contains(&self, path: &str) -> bool {
        self.path == "." || path == self.path || path.starts_with(&format!("{}/", self.path))
    }

    fn depth(&self) -> usize {
        if self.path == "." {
            0
        } else {
            self.path.split('/').count()
        }
    }

    /// The kind of the portal entity it is, from `units.attach`.
    pub fn subject_kind<'a>(&self, cfg: &'a Units) -> Option<&'a str> {
        (!self.workspace_root)
            .then(|| cfg.attach.get(&self.ecosystem).map(|a| a.kind.as_str()))
            .flatten()
    }

    /// The id of the portal entity it is, from `units.attach`. A workspace root is no project, so
    /// it is never a subject.
    pub fn subject(&self, cfg: &Units) -> Option<String> {
        if self.workspace_root {
            return None;
        }
        let template = &cfg.attach.get(&self.ecosystem)?.id;
        fill(template, |key| match key {
            "name" => self.name.clone(),
            "path" => Some(self.path.clone()),
            "manifest" => Some(self.manifest.clone()),
            "ecosystem" => Some(self.ecosystem.clone()),
            _ => None,
        })
        .ok()
        .flatten()
    }
}

/// The directory of a checkout-relative file, `.` at the root.
pub fn parent(path: &str) -> &str {
    path.rfind('/').map_or(".", |i| &path[..i])
}

fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn join(dir: &str, name: &str) -> String {
    if dir == "." {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

/// The units in a checkout, from its list of files. `files` are checkout-relative paths, such as
/// [`seikika_connect::files::walk`] gives. Sorted by path, then ecosystem.
pub fn discover(root: &Path, files: &[String], cfg: &Units) -> Result<Vec<Unit>, String> {
    let rules = Rules::new(cfg)?;
    let mut units = Vec::new();
    for file in files {
        let dir = parent(file);
        units.extend(rules.claim(root, dir, base(file), file));
    }
    units.extend(suffix_units(root, files, cfg)?);
    for g in &rules.globs {
        let mut dirs: Vec<&str> = files
            .iter()
            .flat_map(|f| ancestors(f))
            .filter(|d| g.1.iter().any(|re| re.is_match(d)))
            .collect();
        dirs.sort_unstable();
        dirs.dedup();
        for d in dirs {
            units.push(glob_unit(&g.0, d));
        }
    }
    // A Terraform module is a directory with .tf files: one unit, however many files.
    units.sort_by(|a, b| (&a.path, &a.ecosystem).cmp(&(&b.path, &b.ecosystem)));
    units.dedup_by(|a, b| a.path == b.path && a.ecosystem == b.ecosystem);
    units.push(repository(root));
    sort(&mut units);
    Ok(units)
}

/// The units that could own `path` alone: only the manifests in its directory and the
/// directories above it are read, so a single lookup stays fast in a large checkout. It reads the
/// directories on disk, where [`discover`] reads the checkout's file list, so a manifest git
/// ignores makes a unit here and not there; otherwise the answer for `path` is the same.
pub fn discover_for(root: &Path, path: &str, cfg: &Units) -> Result<Vec<Unit>, String> {
    let rules = Rules::new(cfg)?;
    let mut units = Vec::new();
    for dir in ancestors(path) {
        let Ok(entries) = std::fs::read_dir(root.join(dir)) else {
            continue;
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        names.sort();
        for name in names {
            units.extend(rules.claim(root, dir, &name, &join(dir, &name)));
        }
        for (eco, res) in &rules.globs {
            if res.iter().any(|re| re.is_match(dir)) {
                units.push(glob_unit(eco, dir));
            }
        }
    }
    // A manifest named by a path suffix (`.seikika/seikika.yaml`) sits below its unit's directory.
    for (eco, suffix) in &rules.suffixes {
        for dir in ancestors(path) {
            let manifest = join(dir, suffix);
            if root.join(&manifest).is_file() && !rules.excluded(&manifest) {
                units.push(Unit {
                    ecosystem: eco.clone(),
                    path: dir.to_owned(),
                    name: Some(dir_name(root, dir)),
                    manifest,
                    workspace_root: false,
                });
            }
        }
    }
    units.sort_by(|a, b| (&a.path, &a.ecosystem).cmp(&(&b.path, &b.ecosystem)));
    units.dedup_by(|a, b| a.path == b.path && a.ecosystem == b.ecosystem);
    units.push(repository(root));
    sort(&mut units);
    Ok(units)
}

/// The units containing `path`, innermost first; stacked units at one directory by ecosystem.
pub fn owners<'a>(path: &str, units: &'a [Unit]) -> Vec<&'a Unit> {
    let mut found: Vec<&Unit> = units.iter().filter(|u| u.contains(path)).collect();
    found.sort_by(|a, b| {
        b.depth()
            .cmp(&a.depth())
            .then((a.ecosystem == REPOSITORY).cmp(&(b.ecosystem == REPOSITORY)))
            .then(a.ecosystem.cmp(&b.ecosystem))
    });
    found
}

/// The nearest unit strictly above `unit`'s directory, or the checkout's unit for one at the root.
pub fn parent_of<'a>(unit: &Unit, units: &'a [Unit]) -> Option<&'a Unit> {
    if unit.ecosystem == REPOSITORY {
        return None;
    }
    units
        .iter()
        .filter(|u| {
            u.depth() < unit.depth() && u.contains(&unit.path)
                || (unit.path == "." && u.ecosystem == REPOSITORY)
        })
        .max_by_key(|u| (u.depth(), u.ecosystem != REPOSITORY))
}

/// `a/b/c.rs` → `["a/b", "a", "."]`: the directories that could hold its unit, innermost first.
fn ancestors(path: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut dir = parent(path);
    loop {
        out.push(dir);
        if dir == "." {
            return out;
        }
        dir = parent(dir);
    }
}

fn sort(units: &mut [Unit]) {
    units.sort_by(|a, b| (&a.path, &a.ecosystem).cmp(&(&b.path, &b.ecosystem)));
}

fn dir_name(root: &Path, dir: &str) -> String {
    if dir == "." {
        root.canonicalize()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| ".".to_owned())
    } else {
        base(dir).to_owned()
    }
}

fn repository(root: &Path) -> Unit {
    Unit {
        ecosystem: REPOSITORY.to_owned(),
        path: ".".to_owned(),
        manifest: ".".to_owned(),
        name: Some(dir_name(root, ".")),
        workspace_root: false,
    }
}

fn glob_unit(ecosystem: &str, dir: &str) -> Unit {
    Unit {
        ecosystem: ecosystem.to_owned(),
        path: dir.to_owned(),
        manifest: dir.to_owned(),
        name: Some(base(dir).to_owned()),
        workspace_root: false,
    }
}

/// The adapters a portal's `units` turns on, compiled once.
struct Rules {
    ecosystems: Vec<String>,
    /// Operator ecosystems whose manifest is a plain file name.
    names: BTreeMap<String, String>,
    /// Operator ecosystems whose manifest is a path suffix, such as `.seikika/seikika.yaml`.
    suffixes: Vec<(String, String)>,
    globs: Vec<(String, Vec<regex::Regex>)>,
    exclude: Vec<regex::Regex>,
}

impl Rules {
    fn new(cfg: &Units) -> Result<Self, String> {
        let compile = |list: &[String]| list.iter().map(|g| glob(g)).collect::<Result<Vec<_>, _>>();
        let mut names = BTreeMap::new();
        let mut suffixes = Vec::new();
        for (eco, manifest) in &cfg.manifests {
            if manifest.contains('/') {
                suffixes.push((eco.clone(), manifest.clone()));
            } else {
                names.insert(manifest.clone(), eco.clone());
            }
        }
        Ok(Rules {
            ecosystems: cfg
                .ecosystems
                .clone()
                .unwrap_or_else(|| ECOSYSTEMS.iter().map(|e| (*e).to_owned()).collect()),
            names,
            suffixes,
            globs: cfg
                .globs
                .iter()
                .map(|g| Ok((g.ecosystem.clone(), compile(&g.paths)?)))
                .collect::<Result<_, String>>()?,
            exclude: compile(&cfg.exclude)?,
        })
    }

    fn excluded(&self, manifest: &str) -> bool {
        self.exclude.iter().any(|re| re.is_match(manifest))
    }

    fn on(&self, eco: &str) -> bool {
        self.ecosystems.iter().any(|e| e == eco)
    }

    /// The units the file `name` in `dir` makes, if it is a manifest.
    fn claim(&self, root: &Path, dir: &str, name: &str, file: &str) -> Vec<Unit> {
        if self.excluded(file) {
            return Vec::new();
        }
        let unit = |eco: &str, name: Option<String>, workspace_root: bool| Unit {
            ecosystem: eco.to_owned(),
            path: dir.to_owned(),
            manifest: file.to_owned(),
            name: name.or_else(|| Some(dir_name(root, dir))),
            workspace_root,
        };
        let mut out = Vec::new();
        match name {
            "Cargo.toml" if self.on("cargo") => {
                let doc = read_toml(&root.join(file));
                let package = doc.get("package").and_then(|p| p.get("name"));
                if let Some(n) = package.and_then(Value::as_str) {
                    out.push(unit("cargo", Some(n.to_owned()), false));
                } else if doc.get("workspace").is_some() {
                    out.push(unit("cargo", None, true));
                }
            }
            "package.json" if self.on("npm") => {
                let doc = read_json(&root.join(file));
                let workspace = doc.get("workspaces").is_some()
                    || root.join(dir).join("pnpm-workspace.yaml").is_file();
                let n = doc.get("name").and_then(Value::as_str).map(str::to_owned);
                out.push(unit("npm", n, workspace));
            }
            "pyproject.toml" if self.on("python") => {
                let doc = read_toml(&root.join(file));
                let n = doc
                    .pointer("/project/name")
                    .or_else(|| doc.pointer("/tool/poetry/name"))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let workspace = n.is_none() && doc.pointer("/tool/uv/workspace").is_some();
                // A pyproject.toml that only configures tools (ruff, black) is no project.
                if n.is_some() || workspace {
                    out.push(unit("python", n, workspace));
                }
            }
            "go.mod" if self.on("go") => {
                let text = std::fs::read_to_string(root.join(file)).unwrap_or_default();
                let module = text
                    .lines()
                    .find_map(|l| l.trim().strip_prefix("module "))
                    .map(|m| m.trim().trim_matches('"').to_owned());
                out.push(unit("go", module, false));
            }
            "BUILD" | "BUILD.bazel" if self.on("bazel") => out.push(unit("bazel", None, false)),
            "Chart.yaml" if self.on("helm") => {
                let doc: Value = std::fs::read_to_string(root.join(file))
                    .ok()
                    .and_then(|t| serde_norway::from_str(&t).ok())
                    .unwrap_or(Value::Null);
                let n = doc.get("name").and_then(Value::as_str).map(str::to_owned);
                out.push(unit("helm", n, false));
            }
            n if n.ends_with(".tf") && self.on("terraform") => {
                let mut u = unit("terraform", None, false);
                u.manifest = dir.to_owned();
                out.push(u);
            }
            _ => {}
        }
        if let Some(eco) = self.names.get(name) {
            out.push(unit(eco, None, false));
        }
        out
    }
}

fn read_toml(path: &Path) -> Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| toml::from_str::<toml::Value>(&t).ok())
        .and_then(|v| serde_json::to_value(v).ok())
        .unwrap_or(Value::Null)
}

fn read_json(path: &Path) -> Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

/// Units named by a path-suffix manifest, from a full file list.
pub(crate) fn suffix_units(
    root: &Path,
    files: &[String],
    cfg: &Units,
) -> Result<Vec<Unit>, String> {
    let rules = Rules::new(cfg)?;
    let mut out = Vec::new();
    for (eco, suffix) in &rules.suffixes {
        for f in files {
            let Some(dir) = (if f == suffix {
                Some(".")
            } else {
                f.strip_suffix(&format!("/{suffix}"))
            }) else {
                continue;
            };
            if !rules.excluded(f) {
                out.push(Unit {
                    ecosystem: eco.clone(),
                    path: dir.to_owned(),
                    manifest: f.clone(),
                    name: Some(dir_name(root, dir)),
                    workspace_root: false,
                });
            }
        }
    }
    Ok(out)
}
