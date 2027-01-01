//! Seikika packages (D89): standards as data, included by a portal with typed parameters.
//!
//! An `include` entry may be `{package: <spec>, with: {param: value}}`. The spec is a directory
//! relative to the portal (`../packages/sdlc`), `github:owner/repo[/subdir]@ref`, which
//! `seikika install` clones into the cache (tag `v<semver>`, branch name, or commit SHA), or
//! `oci://registry/repository:tag` (or `@sha256:…`), which it pulls from an OCI registry with the
//! machine's Docker credentials. Either way it pins the package's content in `seikika.lock` ([`pin`]).
//! Loading never touches the network: it reads the cached copy and checks the pin.
//!
//! A package directory holds `seikika-package.yaml`:
//! `{apiVersion: seikika.com/package/v0, name, version, description?, seikika?: ">=0.22 <1.0",
//! parameters?: {name: {type, default, description?, tighten?: lower|higher}}, fragments?: [glob]}`
//! (default `fragments/*.yaml`). A release outside the `seikika` range refuses the package
//! ([`crate::release`]). Types are `string` (default), `integer`, `number`, `boolean`, `array` and
//! `object`. Fragments are manifest YAML. Every string `${param:name}` is replaced by the
//! parameter's value (keeping its type when it is the whole string; inside a longer string a
//! non-string value is written as JSON, which is also a CEL list or map literal). A parameter with `tighten`
//! may only move in that direction from its default: a portal can make a package stricter, never
//! weaker. A parameter whose default is `null` is optional: left unset, a mapping entry whose whole
//! value is that parameter is dropped (a scorecard's `track:`, for a portal that has tracks).

use crate::diagnostics::Diagnostic;
use crate::release::{self, Range};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};

pub mod pin;

pub(crate) const METADATA: &str = "seikika-package.yaml";

/// The keys of [`METADATA`] that are read, or that describe the package to people and checks.
const KEYS: &[&str] = &[
    "apiVersion",
    "name",
    "version",
    "description",
    "seikika",
    "parameters",
    "fragments",
    "tools",
];
const PARAMETER_KEYS: &[&str] = &["type", "default", "description", "tighten", "deprecated"];

/// A git-hosted package: repository, optional subdirectory, version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitSpec {
    pub owner: String,
    pub repo: String,
    pub subdir: Option<String>,
    /// Cache key and include pin: leading `v` stripped (so `@v0.1.1` and `@0.1.1` share a checkout).
    pub version: String,
}

/// How `seikika install` should fetch [`GitSpec::version`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitRef {
    /// `git clone --branch <name>` (a tag such as `v0.1.1`, or a branch such as `main`).
    Named(String),
    /// Fetch and check out this commit (full or abbreviated SHA).
    Commit(String),
}

/// Classify a parsed include version for clone: semver → `v…` tag, hex SHA → commit, else branch.
pub fn git_ref(version: &str) -> GitRef {
    if (7..=40).contains(&version.len()) && version.bytes().all(|b| b.is_ascii_hexdigit()) {
        return GitRef::Commit(version.to_owned());
    }
    if version.starts_with(|c: char| c.is_ascii_digit()) {
        return GitRef::Named(format!("v{version}"));
    }
    GitRef::Named(version.to_owned())
}

/// Parse `github:owner/repo[/subdir…]@version`.
pub fn parse_git(spec: &str) -> Option<GitSpec> {
    let rest = spec.strip_prefix("github:")?;
    let (path, version) = rest.rsplit_once('@')?;
    let mut parts = path.splitn(3, '/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    if owner.is_empty() || repo.is_empty() || version.is_empty() {
        return None;
    }
    Some(GitSpec {
        owner: owner.into(),
        repo: repo.into(),
        subdir: parts.next().map(str::to_owned),
        version: version.trim_start_matches('v').into(),
    })
}

/// `SEIKIKA_CACHE_DIR`, else `$XDG_CACHE_HOME/seikika`, else `~/.cache/seikika`.
pub fn cache_dir() -> PathBuf {
    cache_dir_from(|key| std::env::var_os(key))
}

fn cache_dir_from(get: impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    if let Some(dir) = get("SEIKIKA_CACHE_DIR") {
        return dir.into();
    }
    if let Some(dir) = get("XDG_CACHE_HOME") {
        return PathBuf::from(dir).join("seikika");
    }
    let home = get("HOME").or_else(|| get("USERPROFILE"));
    PathBuf::from(home.unwrap_or_default()).join(".cache/seikika")
}

impl GitSpec {
    /// The cached checkout of the repository at this version.
    pub fn checkout(&self) -> PathBuf {
        cache_dir()
            .join("packages")
            .join(&self.owner)
            .join(&self.repo)
            .join(&self.version)
    }
}

/// A package in an OCI registry: `oci://REGISTRY/REPOSITORY:TAG` or `…@sha256:HEX`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OciSpec {
    /// Host, with a port if it has one (`europe-docker.pkg.dev`, `localhost:5000`).
    pub registry: String,
    /// The repository path inside the registry (`acme/standards/ci`).
    pub repository: String,
    pub reference: OciRef,
}

/// What an [`OciSpec`] names in its repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OciRef {
    /// A tag such as `1.2.0`. Tags can move; `seikika.lock` pins the content.
    Tag(String),
    /// A manifest digest such as `sha256:…`, which can't.
    Digest(String),
}

/// Parse `oci://REGISTRY/REPOSITORY:TAG` or `oci://REGISTRY/REPOSITORY@sha256:HEX`. `None` when
/// `spec` isn't an `oci://` spec; an error when it is one but malformed. Every part becomes a
/// cache directory name, so only the characters the OCI distribution spec allows are accepted.
pub fn parse_oci(spec: &str) -> Option<Result<OciSpec, String>> {
    let rest = spec.strip_prefix("oci://")?;
    Some(oci_parts(rest).map_err(|why| {
        format!(
            "{spec}: {why} (expected oci://REGISTRY/REPOSITORY:TAG or oci://REGISTRY/REPOSITORY@sha256:DIGEST)"
        )
    }))
}

/// `REGISTRY/REPOSITORY:TAG` or `…@DIGEST`, validated; the error says which part is wrong.
fn oci_parts(rest: &str) -> Result<OciSpec, &'static str> {
    let (registry, path) = rest.split_once('/').ok_or("no repository")?;
    if !oci_host(registry) {
        return Err("the registry is not a host[:port]");
    }
    let (repository, reference) = match path.split_once('@') {
        Some((repo, digest)) => (repo, OciRef::Digest(oci_digest(digest)?)),
        None => {
            let (repo, tag) = path
                .rsplit_once(':')
                .ok_or("no tag or digest: pin a version")?;
            (repo, OciRef::Tag(oci_tag(tag)?))
        }
    };
    if repository.is_empty() || !repository.split('/').all(oci_component) {
        return Err("the repository must be lowercase path components of [a-z0-9._-]");
    }
    Ok(OciSpec {
        registry: registry.to_owned(),
        repository: repository.to_owned(),
        reference,
    })
}

fn oci_host(registry: &str) -> bool {
    registry.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '[')
        && registry
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b))
}

fn oci_digest(digest: &str) -> Result<String, &'static str> {
    let hex = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit());
    match digest.split_once(':') {
        Some(("sha256", h)) if hex(h, 64) => Ok(digest.to_ascii_lowercase()),
        Some(("sha512", h)) if hex(h, 128) => Ok(digest.to_ascii_lowercase()),
        _ => Err("the digest is not sha256:<64 hex> or sha512:<128 hex>"),
    }
}

fn oci_tag(tag: &str) -> Result<String, &'static str> {
    let ok = tag.len() <= 128
        && tag.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b));
    if ok {
        Ok(tag.to_owned())
    } else {
        Err("the tag has characters OCI doesn't allow")
    }
}

fn oci_component(c: &str) -> bool {
    c.starts_with(|ch: char| ch.is_ascii_lowercase() || ch.is_ascii_digit())
        && c.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

impl OciSpec {
    /// The cached package: `<cache>/packages/@oci/REGISTRY/REPOSITORY/TAG` (or `sha256-HEX`).
    /// GitHub owners can't contain `@`, so these never meet a `github:` checkout. A registry's
    /// `:port` and a digest's `:` become `_` and `-`, which every file system accepts.
    pub fn checkout(&self) -> PathBuf {
        let registry: String = self
            .registry
            .chars()
            .map(|c| if matches!(c, ':' | '[' | ']') { '_' } else { c })
            .collect();
        let leaf = match &self.reference {
            OciRef::Tag(t) => t.clone(),
            OciRef::Digest(d) => d.replace(':', "-"),
        };
        let mut dir = cache_dir().join("packages").join("@oci").join(registry);
        for part in self.repository.split('/') {
            dir.push(part);
        }
        dir.join(leaf)
    }
}

/// The package directory for `spec`, relative to the portal `root`.
pub fn locate(root: &Path, spec: &str) -> PathBuf {
    if let Some(oci) = parse_oci(spec) {
        // A malformed spec is reported where it's loaded or installed; it has no cache entry.
        return oci.map_or_else(|_| root.join(spec), |o| o.checkout());
    }
    match parse_git(spec) {
        Some(g) => {
            let dir = g.checkout();
            g.subdir.map_or(dir.clone(), |s| dir.join(s))
        }
        None => root.join(spec),
    }
}

/// The first pin format: SHA-256 over sorted relative paths and contents, run together. Bytes can
/// move between a file's end and the next file's name without changing it, so it only checks pins
/// that older versions wrote. Use [`pin::pin`] to identify a package.
pub fn content_hash(dir: &Path) -> String {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.file_name().is_some_and(|n| n == ".git") {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else {
                files.push(p);
            }
        }
    }
    files.sort();
    let mut h = Sha256::new();
    for f in files {
        h.update(
            f.strip_prefix(dir)
                .unwrap_or(&f)
                .to_string_lossy()
                .as_bytes(),
        );
        h.update([0]);
        h.update(std::fs::read(&f).unwrap_or_default());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// A parameter with `tighten` may only move that way from its default; without a numeric default
/// there is nothing to tighten from, so the declaration is refused rather than ignored.
fn tightened(name: &str, p: &Value, v: &Value, default: &Value) -> Result<(), String> {
    let Some(dir) = p["tighten"].as_str() else {
        return Ok(());
    };
    let Some(b) = default.as_f64() else {
        return Err(format!(
            "parameter `{name}` has `tighten` but no numeric default to tighten from"
        ));
    };
    let weaker = match (dir, v.as_f64()) {
        ("lower", Some(a)) => a > b,
        ("higher", Some(a)) => a < b,
        _ => false,
    };
    if weaker {
        return Err(format!(
            "parameter `{name}` = {v} weakens the package's default {default} (it may only go {dir})"
        ));
    }
    Ok(())
}

/// Check `with` against the declared parameters and return every parameter's value.
fn values(
    params: &Map<String, Value>,
    with: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    if let Some(k) = with.keys().find(|k| !params.contains_key(*k)) {
        return Err(format!("unknown parameter `{k}`"));
    }
    let mut out = Map::new();
    for (name, p) in params {
        let default = p.get("default").cloned().unwrap_or(Value::Null);
        let v = with.get(name).cloned().unwrap_or_else(|| default.clone());
        let optional = v.is_null() && p.get("default").is_some_and(Value::is_null);
        let ok = optional
            || match p["type"].as_str().unwrap_or("string") {
                "integer" => v.is_i64() || v.is_u64(),
                "number" => v.is_number(),
                "boolean" => v.is_boolean(),
                "array" => v.is_array(),
                "object" => v.is_object(),
                _ => v.is_string(),
            };
        if !ok {
            return Err(format!("parameter `{name}` must be {}", p["type"]));
        }
        tightened(name, p, &v, &default)?;
        out.insert(name.clone(), v);
    }
    Ok(out)
}

/// Replace `${param:name}` in a string as text (non-string values written as JSON).
fn substitute_text(v: &mut Value, vals: &Map<String, Value>) -> Result<(), String> {
    let Value::String(s) = v else {
        return Ok(());
    };
    while let Some(i) = s.find("${param:") {
        let end = s[i..].find('}').ok_or("unterminated ${param:…}")? + i;
        let name = &s[i + 8..end];
        let val = vals
            .get(name)
            .ok_or(format!("unknown parameter `{name}` in a fragment"))?;
        let text = val.as_str().map_or_else(|| val.to_string(), str::to_owned);
        s.replace_range(i..=end, &text);
    }
    Ok(())
}

/// Replace `${param:name}` in every string and mapping key; a string that is exactly one
/// reference takes the value's type.
fn substitute(v: &mut Value, vals: &Map<String, Value>) -> Result<(), String> {
    match v {
        Value::String(s) => {
            if let Some(name) = s.strip_prefix("${param:").and_then(|r| r.strip_suffix('}'))
                && !name.contains('}')
            {
                *v = vals
                    .get(name)
                    .cloned()
                    .ok_or(format!("unknown parameter `{name}` in a fragment"))?;
                return Ok(());
            }
            substitute_text(v, vals)
        }
        Value::Array(a) => a.iter_mut().try_for_each(|x| substitute(x, vals)),
        Value::Object(o) => {
            // Keys too (a record kind named from a parameter), always as text.
            let mut out = Map::new();
            for (k, mut x) in std::mem::take(o) {
                let mut key = Value::String(k);
                substitute_text(&mut key, vals)?;
                let whole = x.as_str().is_some_and(|s| s.starts_with("${param:"));
                substitute(&mut x, vals)?;
                if whole && x.is_null() {
                    continue;
                }
                out.insert(key.as_str().unwrap_or_default().to_owned(), x);
            }
            *o = out;
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The token a fragment or a parameter default writes for the including portal's path.
pub const PORTAL: &str = "${seikika:portal}";

/// The token a fragment writes for the package's own directory, so a job can run a file the
/// package ships (`[python3, "${seikika:package}/adapter.py"]`) without the consumer copying
/// it or naming it. The file is pinned with the rest of the package in `seikika.lock`.
pub const PACKAGE: &str = "${seikika:package}";

/// Replace `token` in every string with `value`.
fn substitute_token(v: &mut Value, token: &str, value: &str) {
    match v {
        Value::String(s) if s.contains(token) => *s = s.replace(token, value),
        Value::Array(a) => a.iter_mut().for_each(|x| substitute_token(x, token, value)),
        Value::Object(o) => o
            .values_mut()
            .for_each(|x| substitute_token(x, token, value)),
        _ => {}
    }
}

#[derive(Debug)]
pub(crate) struct Fragment {
    pub label: String,
    pub path: PathBuf,
    pub document: Value,
}

/// The package's fragments, parameters applied, in fragment path order.
/// `portal` is the including portal's path as Seikika was given it, which [`PORTAL`] becomes, so
/// a job a package declares can name the portal from wherever its connector runs. [`PACKAGE`]
/// becomes `dir`, the package directory from the same place, normalized like the portal path.
pub fn fragments(
    dir: &Path,
    with: &Map<String, Value>,
    portal: &str,
) -> Result<Vec<(String, Value)>, String> {
    fragments_with_paths(dir, &metadata(dir)?, with, portal).map(|fragments| {
        fragments
            .into_iter()
            .map(|f| (f.label, f.document))
            .collect()
    })
}

/// The package's `seikika-package.yaml`, if this release can use the package.
pub(crate) fn metadata(dir: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(dir.join(METADATA)).map_err(|e| {
        format!(
            "{}: {e} (run `seikika install` for github: and oci:// packages)",
            dir.join(METADATA).display()
        )
    })?;
    let meta: Value = serde_norway::from_str(&text).map_err(|e| format!("{METADATA}: {e}"))?;
    // Before anything else: a package for a later release may be unreadable for this one.
    if let Some(Ok(range)) = meta["seikika"].as_str().map(Range::parse) {
        range.check("this package", release::RUNNING).map_err(|e| {
            format!("{e}. Use one of those releases, or another version of the package")
        })?;
    }
    if meta["apiVersion"] != "seikika.com/package/v0" {
        return Err(format!(
            "{METADATA}: apiVersion must be seikika.com/package/v0"
        ));
    }
    Ok(meta)
}

/// What `seikika-package.yaml` says that has no effect. These are not errors, because packages that
/// work today would stop loading.
pub(crate) fn without_effect(meta: &Value) -> Vec<Diagnostic> {
    let name = meta["name"].as_str().unwrap_or("package");
    let warning = |path: String, message: String| Diagnostic {
        code: "setting.no-effect",
        file: format!("{name}:{METADATA}"),
        path,
        message,
    };
    let mut out = Vec::new();
    let mut unread = |at: &str, map: &Value, known: &[&str]| {
        for key in map.as_object().into_iter().flat_map(Map::keys) {
            if !known.contains(&key.as_str()) {
                let path = format!("{at}/{}", key.replace('~', "~0").replace('/', "~1"));
                out.push(warning(
                    path,
                    format!("{key} has no effect in this release"),
                ));
            }
        }
    };
    unread("", meta, KEYS);
    for (name, parameter) in meta["parameters"].as_object().into_iter().flatten() {
        unread(&format!("/parameters/{name}"), parameter, PARAMETER_KEYS);
    }
    let why = match meta.get("seikika") {
        None => None,
        Some(Value::String(text)) => Range::parse(text).err(),
        Some(_) => Some("a release must be text, in quotes: \"0.22\"".into()),
    };
    out.extend(why.map(|why| warning("/seikika".into(), format!("seikika has no effect: {why}"))));
    out
}

pub(crate) fn fragments_with_paths(
    dir: &Path,
    meta: &Value,
    with: &Map<String, Value>,
    portal: &str,
) -> Result<Vec<Fragment>, String> {
    let params = meta["parameters"].as_object().cloned().unwrap_or_default();
    let vals = values(&params, with)?;
    let globs: Vec<String> = meta["fragments"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|g| g.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_else(|| vec!["fragments/*.yaml".into()]);
    // Normalized like the portal path: `.seikika/../packages/x` is `packages/x`.
    let package = crate::reserved::normalize(dir).display().to_string();
    let mut out = Vec::new();
    for g in globs {
        for rel in crate::load::expand_in(dir, &g) {
            let t = std::fs::read_to_string(dir.join(&rel)).map_err(|e| format!("{rel}: {e}"))?;
            let mut doc: Value = serde_norway::from_str(&t).map_err(|e| format!("{rel}: {e}"))?;
            substitute(&mut doc, &vals).map_err(|e| format!("{rel}: {e}"))?;
            substitute_token(&mut doc, PORTAL, portal);
            substitute_token(&mut doc, PACKAGE, &package);
            if let Some(cards) = doc.get_mut("scorecards").and_then(Value::as_array_mut) {
                for card in cards {
                    if let Some(guide) = card.get_mut("guidance").and_then(Value::as_object_mut) {
                        resolve_guidance(dir, meta, guide).map_err(|e| format!("{rel}: {e}"))?;
                    }
                }
            }
            out.push(Fragment {
                label: format!("{}:{rel}", meta["name"].as_str().unwrap_or("package")),
                path: dir.join(rel),
                document: doc,
            });
        }
    }
    Ok(out)
}

fn resolve_guidance(
    dir: &Path,
    meta: &Value,
    guide: &mut Map<String, Value>,
) -> Result<(), String> {
    if guide.contains_key("source") {
        return Err("guidance.source is supplied by package resolution".into());
    }
    let Some(file) = guide.remove("file") else {
        return Ok(());
    };
    let file = file
        .as_str()
        .ok_or("guidance.file must be a package-relative Markdown path")?;
    let relative = Path::new(file);
    if relative.extension().and_then(|s| s.to_str()) != Some("md")
        || !relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        || guide.contains_key("procedure")
    {
        return Err(
            "guidance.file must name a package Markdown file and cannot be combined with procedure"
                .into(),
        );
    }
    let root = dir
        .canonicalize()
        .map_err(|e| format!("guidance package: {e}"))?;
    let path = root
        .join(relative)
        .canonicalize()
        .map_err(|e| format!("guidance.file {file}: {e}"))?;
    if !path.starts_with(&root) || !path.is_file() {
        return Err(format!(
            "guidance.file {file} must be a file inside the package"
        ));
    }
    let body = std::fs::read_to_string(path).map_err(|e| format!("guidance.file {file}: {e}"))?;
    let body = if let Some(section) = guide.remove("section") {
        let section = section
            .as_str()
            .ok_or("guidance.section must be a string")?;
        guidance_section(&body, section).map_err(|e| format!("guidance.file {file}: {e}"))?
    } else {
        &body
    };
    if body.trim().is_empty() {
        return Err(format!("guidance.file {file} is empty"));
    }
    guide.insert("procedure".into(), body.into());
    guide.insert(
        "source".into(),
        serde_json::json!({
            "package": meta["name"], "version": meta["version"], "file": file
        }),
    );
    Ok(())
}

fn guidance_section<'a>(body: &'a str, section: &str) -> Result<&'a str, String> {
    if section.is_empty()
        || !section
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(format!("invalid guidance section {section:?}"));
    }
    let start = format!("<!-- seikika:guide {section} -->");
    let end = format!("<!-- /seikika:guide {section} -->");
    let parts: Vec<_> = body.match_indices(&start).collect();
    let ends: Vec<_> = body.match_indices(&end).collect();
    if let ([(start_at, _)], [(end_at, _)]) = (parts.as_slice(), ends.as_slice())
        && let Some(section) = body.get(start_at + start.len()..*end_at)
    {
        return Ok(section.trim());
    }
    Err(format!(
        "expected exactly one ordered pair of guidance markers for {section}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn package_and_connector_cache_precedence_is_independent_of_the_test_host() {
        let vars = [
            ("SEIKIKA_CACHE_DIR", "custom"),
            ("XDG_CACHE_HOME", "xdg"),
            ("HOME", "home"),
            ("USERPROFILE", "profile"),
        ];
        for (start, expected) in [
            (0, "custom"),
            (1, "xdg/seikika"),
            (2, "home/.cache/seikika"),
            (3, "profile/.cache/seikika"),
            (4, ".cache/seikika"),
        ] {
            let dir = cache_dir_from(|key| {
                vars[start..]
                    .iter()
                    .find(|(name, _)| *name == key)
                    .map(|(_, value)| value.into())
            });
            assert_eq!(dir, PathBuf::from(expected));
        }
    }

    #[test]
    fn guidance_uses_stable_markers_and_rejects_ambiguous_sections() {
        let body = "## Heading can change\n<!-- seikika:guide verify -->\nCheck the result.\n<!-- /seikika:guide verify -->\n";
        assert_eq!(
            guidance_section(body, "verify").unwrap(),
            "Check the result."
        );
        assert!(guidance_section(&body.repeat(2), "verify").is_err());
        assert!(guidance_section(body, "missing").is_err());
    }

    #[test]
    fn guidance_rejects_paths_outside_the_package() {
        let root = Path::new(".");
        let mut input = json!({"file": "../private.md"});
        assert!(resolve_guidance(root, &json!({}), input.as_object_mut().unwrap()).is_err());
    }

    #[test]
    fn package_guidance_cannot_declare_its_own_provenance() {
        let root = Path::new(".");
        let mut input = json!({"procedure":"Check it.", "source":{"package":"other"}});
        assert!(resolve_guidance(root, &json!({}), input.as_object_mut().unwrap()).is_err());
    }

    #[test]
    fn list_and_map_parameters_substitute_as_cel_literals() {
        let params =
            json!({"files": {"type": "array"}, "exempt": {"type": "object", "default": {}}});
        let p = params.as_object().unwrap();
        let vals = values(
            p,
            json!({"files": ["src/**/*.rs"], "exempt": {"a.rs": "generated"}})
                .as_object()
                .unwrap(),
        )
        .unwrap();
        let mut doc =
            json!({"files": "${param:files}", "appliesTo": "!(entity.path in ${param:exempt})"});
        substitute(&mut doc, &vals).unwrap();
        assert_eq!(
            doc,
            json!({"files": ["src/**/*.rs"], "appliesTo": "!(entity.path in {\"a.rs\":\"generated\"})"})
        );
        assert!(
            values(p, json!({"files": "src"}).as_object().unwrap())
                .unwrap_err()
                .contains("array")
        );
        assert!(
            values(p, json!({}).as_object().unwrap()).is_err(),
            "a parameter without a default is required"
        );
        let bad = json!({"limit": {"type": "integer", "tighten": "lower"}});
        assert!(
            values(
                bad.as_object().unwrap(),
                json!({"limit": 900}).as_object().unwrap()
            )
            .unwrap_err()
            .contains("no numeric default")
        );
    }

    #[test]
    fn parameters_type_check_and_only_tighten() {
        let params = json!({"max": {"type": "integer", "default": 20, "tighten": "lower"}, "label": {"type": "string", "default": "x"}});
        let p = params.as_object().unwrap();
        let ok = values(p, json!({"max": 10}).as_object().unwrap()).unwrap();
        assert_eq!(ok["max"], 10);
        assert!(
            values(p, json!({"max": 30}).as_object().unwrap())
                .unwrap_err()
                .contains("weakens")
        );
        assert!(values(p, json!({"max": "a"}).as_object().unwrap()).is_err());
        assert!(
            values(p, json!({"nope": 1}).as_object().unwrap())
                .unwrap_err()
                .contains("unknown")
        );
        let mut doc = json!({"check": "entity.n <= ${param:max}", "n": "${param:max}", "l": ["${param:label}-y"]});
        substitute(&mut doc, &ok).unwrap();
        assert_eq!(
            doc,
            json!({"check": "entity.n <= 10", "n": 10, "l": ["x-y"]})
        );
    }

    #[test]
    fn the_portal_token_becomes_the_including_portals_path() {
        let params = json!({"portal": {"type": "string", "default": PORTAL}});
        let p = params.as_object().unwrap();
        let mut doc =
            json!({"command": ["tool", "${param:portal}"], "note": "at ${seikika:portal}/x"});
        substitute(&mut doc, &values(p, &Map::new()).unwrap()).unwrap();
        substitute_token(&mut doc, PORTAL, "repo/.seikika");
        assert_eq!(
            doc,
            json!({"command": ["tool", "repo/.seikika"], "note": "at repo/.seikika/x"})
        );
        // An explicit value still wins.
        let mut doc = json!({"command": ["tool", "${param:portal}"]});
        let set = values(p, json!({"portal": "elsewhere"}).as_object().unwrap()).unwrap();
        substitute(&mut doc, &set).unwrap();
        substitute_token(&mut doc, PORTAL, "repo/.seikika");
        assert_eq!(doc["command"][1], "elsewhere");
    }

    #[test]
    fn the_package_token_becomes_the_package_directory() {
        let root =
            std::env::temp_dir().join(format!("seikika-package-token-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("fragments")).unwrap();
        std::fs::write(
            root.join("seikika-package.yaml"),
            "apiVersion: seikika.com/package/v0\nname: demo\nparameters:\n  root: {type: string, default: .}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("fragments/job.yaml"),
            "command: [python3, \"${seikika:package}/adapter.py\", \"${param:root}\", \"${seikika:portal}\"]\n",
        )
        .unwrap();
        let docs = fragments(&root, &Map::new(), "repo/.seikika").unwrap();
        let adapter = format!("{}/adapter.py", root.display());
        assert_eq!(
            docs[0].1,
            json!({"command": ["python3", adapter, ".", "repo/.seikika"]})
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_unset_optional_parameter_drops_its_entry() {
        let params = json!({"track": {"type": "string", "default": null}});
        let p = params.as_object().unwrap();
        let mut doc = json!({"name": "ci", "track": "${param:track}"});
        substitute(&mut doc, &values(p, &Map::new()).unwrap()).unwrap();
        assert_eq!(doc, json!({"name": "ci"}));
        let set = values(p, json!({"track": "maintainer"}).as_object().unwrap()).unwrap();
        let mut doc = json!({"name": "ci", "track": "${param:track}"});
        substitute(&mut doc, &set).unwrap();
        assert_eq!(doc, json!({"name": "ci", "track": "maintainer"}));
        assert!(values(p, json!({"track": 1}).as_object().unwrap()).is_err());
    }

    #[test]
    fn git_specs() {
        let g = parse_git("github:acme/standards/ci@v1.2.0").unwrap();
        assert_eq!(
            (g.subdir.as_deref(), g.version.as_str()),
            (Some("ci"), "1.2.0")
        );
        assert_eq!(parse_git("github:acme/standards@1").unwrap().subdir, None);
        assert_eq!(parse_git("../packages/x"), None);
    }

    #[test]
    fn oci_specs_and_their_cache_paths() {
        let o = parse_oci("oci://europe-docker.pkg.dev/acme/standards/ci:1.2.0")
            .unwrap()
            .unwrap();
        assert_eq!(o.registry, "europe-docker.pkg.dev");
        assert_eq!(o.repository, "acme/standards/ci");
        assert_eq!(o.reference, OciRef::Tag("1.2.0".into()));
        assert!(
            o.checkout()
                .ends_with("packages/@oci/europe-docker.pkg.dev/acme/standards/ci/1.2.0")
        );
        let d = "sha256:".to_owned() + &"a".repeat(64);
        let o = parse_oci(&format!("oci://localhost:5000/ci@{d}"))
            .unwrap()
            .unwrap();
        assert_eq!(o.reference, OciRef::Digest(d));
        assert!(o.checkout().ends_with(format!(
            "packages/@oci/localhost_5000/ci/sha256-{}",
            "a".repeat(64)
        )));
        assert_eq!(parse_oci("github:acme/x@1"), None);
        assert_eq!(locate(Path::new("p"), "../x"), Path::new("p/../x"));
    }

    #[test]
    fn oci_specs_that_would_leave_the_cache_or_float_are_refused() {
        for bad in [
            "oci://registry.example/ci",            // no tag: pin a version
            "oci://registry.example",               // no repository
            "oci://registry.example/../../etc:1",   // traversal
            "oci://registry.example/acme/./ci:1",   // a dot component
            "oci://registry.example/Acme/ci:1",     // uppercase
            "oci://registry.example/ci:../1",       // a tag with a slash is a path
            "oci://registry.example/ci:.hidden",    // a tag starting with a dot
            "oci://../ci:1",                        // a registry that is a path
            "oci://registry.example/ci@sha256:abc", // a short digest
            "oci://registry.example/ci@md5:0123",   // an unknown algorithm
        ] {
            assert!(parse_oci(bad).unwrap().is_err(), "{bad} should be refused");
        }
    }

    #[test]
    fn git_ref_tag_branch_or_commit() {
        assert_eq!(git_ref("1.2.0"), GitRef::Named("v1.2.0".into()));
        assert_eq!(git_ref("0.1.1"), GitRef::Named("v0.1.1".into()));
        assert_eq!(git_ref("main"), GitRef::Named("main".into()));
        assert_eq!(git_ref("develop"), GitRef::Named("develop".into()));
        let sha = "e213947a1b2c3d4e5f678901234567890abcdef0";
        assert_eq!(git_ref(sha), GitRef::Commit(sha.into()));
        assert_eq!(git_ref("e213947"), GitRef::Commit("e213947".into()));
    }
}
