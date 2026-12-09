//! Unit discovery: a port of `../units.py`. Two strategies give the same owners for a path:
//!
//! - `Full` lists every tracked file (`git ls-files`) and reads every manifest, as `units.py` does;
//! - `Ancestors` asks git only about the manifests that could own the path (one `git ls-files`
//!   with those paths as pathspecs) and reads only those.
//!
//! Neither computes workspace membership (`member`): no answer field uses it.

use std::path::Path;
use std::process::Command;

use regex::Regex;

#[derive(Debug, Clone)]
pub struct Unit {
    pub ecosystem: String,
    pub path: String,
    pub manifest: String,
    pub name: Option<String>,
    /// A workspace root only (pnpm-workspace.yaml or `workspaces`), not a project.
    pub root: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Strategy {
    Full,
    Ancestors,
}

fn parent(p: &str) -> String {
    match p.rfind('/') {
        Some(i) => p[..i].to_owned(),
        None => ".".to_owned(),
    }
}

fn basename(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

fn join(dir: &str, name: &str) -> String {
    if dir == "." {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

/// `git ls-files -z [-- pathspecs]`, keeping regular files only (no symlinks), like `tracked()`.
fn ls_files(root: &Path, pathspecs: &[String]) -> Vec<String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(root).args(["ls-files", "-z"]);
    if !pathspecs.is_empty() {
        cmd.arg("--").args(pathspecs);
    }
    let out = cmd.output().expect("git ls-files");
    String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|p| !p.is_empty())
        .filter(|p| std::fs::symlink_metadata(root.join(p)).is_ok_and(|m| m.file_type().is_file()))
        .map(str::to_owned)
        .collect()
}

fn read(root: &Path, p: &str) -> Option<String> {
    std::fs::read_to_string(root.join(p)).ok()
}

fn toml_table(root: &Path, p: &str) -> toml::Table {
    read(root, p)
        .and_then(|t| t.parse::<toml::Table>().ok())
        .unwrap_or_default()
}

fn json_object(root: &Path, p: &str) -> serde_json::Map<String, serde_json::Value> {
    read(root, p)
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn unit(eco: &str, path: String, manifest: String, name: Option<String>, root: bool) -> Unit {
    Unit {
        ecosystem: eco.to_owned(),
        path,
        manifest,
        name,
        root,
    }
}

/// Units named by a manifest `depth` directories below the unit (`.seikika/seikika.yaml` is 2).
fn by_manifest(eco: &str, manifests: &[String], depth: usize) -> Vec<Unit> {
    manifests
        .iter()
        .map(|m| {
            let mut u = m.clone();
            for _ in 0..depth {
                u = parent(&u);
            }
            let name = if u == "." {
                None
            } else {
                Some(basename(&u).to_owned())
            };
            unit(eco, u, m.clone(), name, false)
        })
        .collect()
}

/// Every unit in `tracked` (sorted paths), in `units.py`'s discovery order.
fn from_tracked(root: &Path, tracked: &[String], extra: &[(String, String)]) -> Vec<Unit> {
    let named = |pred: &dyn Fn(&str) -> bool| -> Vec<String> {
        let mut v: Vec<String> = tracked
            .iter()
            .filter(|p| pred(basename(p)))
            .cloned()
            .collect();
        v.sort();
        v
    };
    let mut units = vec![];
    for m in named(&|n| n == "Cargo.toml") {
        let doc = toml_table(root, &m);
        if let Some(toml::Value::Table(pkg)) = doc.get("package") {
            let name = pkg.get("name").and_then(|v| v.as_str()).map(str::to_owned);
            units.push(unit("cargo", parent(&m), m, name, false));
        }
    }
    let mut ws_roots: Vec<String> = tracked
        .iter()
        .filter(|p| p.ends_with("pnpm-workspace.yaml"))
        .map(|p| parent(p))
        .collect();
    let npm: Vec<(String, serde_json::Map<String, serde_json::Value>)> =
        named(&|n| n == "package.json")
            .into_iter()
            .map(|m| {
                let d = json_object(root, &m);
                (m, d)
            })
            .collect();
    for (m, d) in &npm {
        let globs = match d.get("workspaces") {
            Some(serde_json::Value::Object(o)) => {
                o.get("packages").cloned().unwrap_or(serde_json::json!([]))
            }
            Some(v) => v.clone(),
            None => serde_json::Value::Null,
        };
        if globs.is_array() {
            ws_roots.push(parent(m));
        }
    }
    for (m, d) in npm {
        let path = parent(&m);
        let root_flag = ws_roots.contains(&path);
        let name = d.get("name").and_then(|v| v.as_str()).map(str::to_owned);
        units.push(unit("npm", path, m, name, root_flag));
    }
    for m in named(&|n| n == "pyproject.toml") {
        let d = toml_table(root, &m);
        let get = |t: &toml::Table, k: &str| t.get(k).and_then(|v| v.as_table()).cloned();
        let name = get(&d, "project")
            .and_then(|p| p.get("name").and_then(|v| v.as_str()).map(str::to_owned))
            .or_else(|| {
                get(&d, "tool")
                    .and_then(|t| get(&t, "poetry"))
                    .and_then(|p| p.get("name").and_then(|v| v.as_str()).map(str::to_owned))
            });
        units.push(unit("python", parent(&m), m, name, false));
    }
    let module = Regex::new(r"(?m)^module\s+(\S+)").unwrap();
    for m in named(&|n| n == "go.mod") {
        let name = read(root, &m).and_then(|t| module.captures(&t).map(|c| c[1].to_owned()));
        units.push(unit("go", parent(&m), m, name, false));
    }
    units.extend(by_manifest(
        "bazel",
        &named(&|n| n == "BUILD" || n == "BUILD.bazel"),
        1,
    ));
    units.extend(by_manifest("helm", &named(&|n| n == "Chart.yaml"), 1));
    let mut tf: Vec<String> = named(&|n| n.ends_with(".tf"))
        .iter()
        .map(|p| parent(p))
        .collect();
    tf.sort();
    tf.dedup();
    for d in tf {
        let name = Some(basename(&d).to_owned());
        units.push(unit("terraform", d.clone(), d, name, false));
    }
    for (eco, manifest) in extra {
        if manifest.contains('/') {
            let mut hits: Vec<String> = tracked
                .iter()
                .filter(|p| *p == manifest || p.ends_with(&format!("/{manifest}")))
                .cloned()
                .collect();
            hits.sort();
            units.extend(by_manifest(eco, &hits, manifest.matches('/').count() + 1));
        } else {
            units.extend(by_manifest(eco, &named(&|n| n == manifest), 1));
        }
    }
    let repo = root
        .canonicalize()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
    units.push(unit("repository", ".".into(), ".".into(), repo, false));
    units
}

/// The directories that could hold a unit owning `path`: ".", each ancestor, and `path` itself.
fn ancestors(path: &str) -> Vec<String> {
    let mut dirs = vec![".".to_owned()];
    let parts: Vec<&str> = path.split('/').collect();
    for i in 1..=parts.len() {
        dirs.push(parts[..i].join("/"));
    }
    dirs
}

pub fn discover(
    root: &Path,
    path: &str,
    extra: &[(String, String)],
    strategy: Strategy,
) -> Vec<Unit> {
    let tracked = match strategy {
        Strategy::Full => ls_files(root, &[]),
        Strategy::Ancestors => {
            let mut specs = vec![];
            for d in ancestors(path) {
                for n in [
                    "Cargo.toml",
                    "package.json",
                    "pnpm-workspace.yaml",
                    "pyproject.toml",
                    "go.mod",
                    "BUILD",
                    "BUILD.bazel",
                    "Chart.yaml",
                ] {
                    specs.push(format!(":(literal){}", join(&d, n)));
                }
                specs.push(format!(":(glob){}", join(&d, "*.tf")));
                for (_, m) in extra {
                    specs.push(format!(":(literal){}", join(&d, m)));
                }
            }
            ls_files(root, &specs)
        }
    };
    from_tracked(root, &tracked, extra)
}

/// The units containing a path, innermost first (`units.owners`).
pub fn owners(path: &str, units: &[Unit]) -> Vec<Unit> {
    let mut found: Vec<Unit> = units
        .iter()
        .filter(|u| u.path == "." || path == u.path || path.starts_with(&format!("{}/", u.path)))
        .cloned()
        .collect();
    found.sort_by_key(|u| {
        if u.path == "." {
            0
        } else {
            -(u.path.split('/').count() as i64)
        }
    });
    found
}
