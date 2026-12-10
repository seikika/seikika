//! The `tokei` connector (in-image, stdio): lines of code, comments and blanks per language,
//! counted by the [tokei](https://github.com/XAMPPRocky/tokei) library linked into this binary.
//! No `tokei` executable is needed, and the counts match `tokei <root>` with the same options.
//!
//! `SEIKIKA_CONNECTOR_CONFIG` (every key optional):
//! - `root` (default `.`): the directory to count, relative to the connector's working directory.
//! - `exclude`: `.gitignore`-style patterns, relative to `root`, skipped on top of the
//!   `.gitignore`, `.ignore` and `.tokeignore` files tokei already honours.
//! - `hidden`, `noIgnore`, `treatDocStringsAsComments`: tokei's options of the same names.
//! - `types`: tokei language names to count, such as `["Rust", "TypeScript"]`; all by default.
//! - `units`: directories to break the counts down by, as `[{"group": "cargo", "globs":
//!   ["crates/*"]}]`. Globs match directories relative to `root` (`*` stays in one path segment,
//!   `**` crosses them, `.` is `root` itself). A file counts toward every unit that contains it.
//!   The languages package lands each unit on the core's `unit:<group>/<path>`, so a group names
//!   the ecosystem of the projects in its directories.
//!   `code-unit` records are offered only when `units` is set.
//! - `files` (default `false`): also offer `source-file` records.
//!
//! The connector advertises only the kinds its configuration offers, so a manifest declares only
//! the kinds it maps. It still answers a command for any of the three.
//!
//! Records:
//! - `language`: `language:<id>` for each language tokei found, where `<id>` is tokei's language
//!   key in lower case (`rust`, `cplusplus`, `tsx`). Data: `id`, `name`, `literate`, `files`,
//!   `code`, `comments`, `blanks`, `lines`, `codeShare` (percent of all counted code),
//!   `embedded` (the same counts for blocks of this language inside other files, such as Rust
//!   in Markdown), `inaccurate` (a file could not be read) and `units`, the per-unit counts.
//! - `code-unit`: `code-unit:<group>/<path>` for each unit directory with counted files. Data:
//!   `group`, `name` (the directory's own name), `path`, the counts, `primary` (the language
//!   with the most code) and `languages`, the per-language counts, most code first. Without
//!   `units` its snapshot is empty.
//! - `source-file`: `source-file:<path>` for each counted file, the path relative to `root` with
//!   `/` separators, as `tokei --files` lists it. Data: `path`, `language` (its id), `name` (the
//!   language's display name), `slug` (the Linguist slug its counts belong to, as on `language`
//!   records) and the file's own `code`, `comments`, `blanks` and `lines`.

use globset::{GlobSet, GlobSetBuilder};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use seikika_connect::sdk::{Out, Source, run_stdio};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use tokei::{CodeStats, Config as TokeiConfig, LanguageType, Languages};

const LANGUAGE: &str = "language";
const UNIT: &str = "code-unit";
const FILE: &str = "source-file";

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Config {
    root: Option<PathBuf>,
    #[serde(default)]
    exclude: Vec<String>,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    no_ignore: bool,
    #[serde(default)]
    treat_doc_strings_as_comments: bool,
    types: Option<Vec<String>>,
    #[serde(default)]
    units: Vec<UnitGroup>,
    #[serde(default)]
    files: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnitGroup {
    group: String,
    globs: Vec<String>,
}

/// Lines counted by tokei for a set of files.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Counts {
    files: u64,
    code: u64,
    comments: u64,
    blanks: u64,
}

impl Counts {
    fn add(&mut self, stats: &CodeStats) {
        self.files += 1;
        self.code += stats.code as u64;
        self.comments += stats.comments as u64;
        self.blanks += stats.blanks as u64;
    }

    /// Add another set of counts to these.
    fn merge(&mut self, other: &Counts) {
        self.files += other.files;
        self.code += other.code;
        self.comments += other.comments;
        self.blanks += other.blanks;
    }

    fn lines(&self) -> u64 {
        self.code + self.comments + self.blanks
    }

    fn json(&self) -> Value {
        json!({"files": self.files, "code": self.code, "comments": self.comments,
               "blanks": self.blanks, "lines": self.lines()})
    }
}

/// One language's totals across the root.
#[derive(Default)]
struct Language {
    name: &'static str,
    literate: bool,
    own: Counts,
    embedded: Counts,
    inaccurate: bool,
}

/// A unit directory: its group and path relative to the root (`.` for the root).
type UnitKey = (String, String);

/// Everything one count produces; records are rendered from it.
#[derive(Default)]
struct Snapshot {
    root_name: String,
    languages: BTreeMap<String, Language>,
    units: BTreeMap<UnitKey, BTreeMap<String, Counts>>,
    /// Each counted file's language id and its own counts.
    files: BTreeMap<String, (String, Counts)>,
}

/// The counting options, checked once at startup.
struct Counter {
    root: PathBuf,
    exclude: Vec<String>,
    excluded: Gitignore,
    tokei: TokeiConfig,
    groups: Vec<(String, GlobSet)>,
    files: bool,
}

fn language_id(ty: LanguageType) -> String {
    format!("{ty:?}").to_ascii_lowercase()
}

/// The id slug Seikika gives a language name (D01M9CRSW2S96VQCG91H9CDSGZN).
fn slug(name: &str) -> String {
    seikika_model::languages::slug(name)
}

/// tokei names that differ from Linguist's beyond letter case, for the languages a portal is
/// likely to hold. A tokei language with no Linguist name keeps its own slug, which no reserved
/// `Language` has, so its counts reach no entity.
const LINGUIST_NAMES: [(&str, &str); 23] = [
    ("JSX", "JavaScript"),
    ("Plain Text", "Text"),
    ("BASH", "Shell"),
    ("Zsh", "Shell"),
    ("Korn shell", "Shell"),
    ("C Shell", "Tcsh"),
    ("C Header", "C"),
    ("C++ Header", "C++"),
    ("C++ Module", "C++"),
    ("Protocol Buffers", "Protocol Buffer"),
    ("Jupyter Notebooks", "Jupyter Notebook"),
    ("Batch", "Batchfile"),
    ("Bazel", "Starlark"),
    ("Standard ML (SML)", "Standard ML"),
    ("Apache Velocity", "Velocity Template Language"),
    ("Razor", "HTML+Razor"),
    ("Ruby HTML", "HTML+ERB"),
    ("Rakefile", "Ruby"),
    ("Scons", "Python"),
    ("Jinja2", "Jinja"),
    ("PO File", "Gettext Catalog"),
    ("RPM Specfile", "RPM Spec"),
    ("Visual Basic", "Visual Basic .NET"),
];

/// The Linguist name of a tokei language: the same name, the same name in another letter case,
/// or [`LINGUIST_NAMES`]'s.
fn linguist_name(tokei: &str) -> Option<&'static str> {
    use seikika_model::languages::linguist_names;
    if let Some((_, l)) = LINGUIST_NAMES.iter().find(|(t, _)| *t == tokei) {
        return linguist_names().find(|n| n == l);
    }
    linguist_names()
        .find(|n| *n == tokei)
        .or_else(|| linguist_names().find(|n| n.eq_ignore_ascii_case(tokei)))
}

fn is_slug(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn relative_glob(pattern: &str) -> bool {
    !pattern.is_empty()
        && !Path::new(pattern).is_absolute()
        && !pattern.split('/').any(|part| part == "..")
}

fn group_set(group: &UnitGroup) -> Result<GlobSet, String> {
    if !is_slug(&group.group) || group.globs.is_empty() {
        return Err("each unit needs a lowercase `group` slug and at least one glob".into());
    }
    let mut set = GlobSetBuilder::new();
    for pattern in &group.globs {
        let pattern = pattern.trim_end_matches('/');
        if !relative_glob(pattern) {
            return Err(format!("unit glob {pattern:?} must be relative to root"));
        }
        let glob = globset::GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()
            .map_err(|e| format!("unit glob {pattern:?}: {e}"))?;
        set.add(glob);
    }
    set.build().map_err(|e| e.to_string())
}

fn language_types(names: &[String]) -> Result<Vec<LanguageType>, String> {
    names
        .iter()
        .map(|name| {
            LanguageType::from_name(name)
                .or_else(|| name.parse().ok())
                .ok_or_else(|| format!("unknown tokei language {name:?}"))
        })
        .collect()
}

fn exclusions(root: &Path, patterns: &[String]) -> Result<Gitignore, String> {
    let mut builder = GitignoreBuilder::new(root);
    for pattern in patterns {
        builder
            .add_line(None, pattern)
            .map_err(|e| format!("exclude {pattern:?}: {e}"))?;
    }
    builder.build().map_err(|e| e.to_string())
}

impl Counter {
    fn new(config: Config) -> Result<Self, String> {
        let root = config.root.unwrap_or_else(|| PathBuf::from("."));
        let groups = config
            .units
            .iter()
            .map(|g| Ok((g.group.clone(), group_set(g)?)))
            .collect::<Result<Vec<_>, String>>()?;
        let tokei = TokeiConfig {
            hidden: Some(config.hidden),
            no_ignore: Some(config.no_ignore),
            treat_doc_strings_as_comments: Some(config.treat_doc_strings_as_comments),
            types: config.types.as_deref().map(language_types).transpose()?,
            ..TokeiConfig::default()
        };
        Ok(Counter {
            excluded: exclusions(&root, &config.exclude)?,
            exclude: config.exclude,
            root,
            tokei,
            groups,
            files: config.files,
        })
    }

    /// Run tokei over the root and group its per-file reports by language and unit.
    fn count(&self) -> Result<Snapshot, String> {
        if !self.root.is_dir() {
            return Err(format!("root {} is not a directory", self.root.display()));
        }
        let mut languages = Languages::new();
        // tokei's own excludes prune the walk; `excluded` applies them anchored at the root.
        let ignored: Vec<&str> = self.exclude.iter().map(String::as_str).collect();
        languages.get_statistics(&[&self.root], &ignored, &self.tokei);
        let mut snapshot = Snapshot {
            root_name: root_name(&self.root),
            ..Snapshot::default()
        };
        let mut cache = HashMap::new();
        for (ty, language) in &languages {
            let entry = snapshot.language(*ty);
            entry.inaccurate |= language.inaccurate;
            for report in &language.reports {
                let Some(path) = self.relative(&report.name) else {
                    continue;
                };
                snapshot.add_file(*ty, &report.stats);
                let mut counts = Counts::default();
                counts.add(&report.stats);
                snapshot
                    .files
                    .insert(path.clone(), (language_id(*ty), counts));
                for unit in self.units_of(&path, &mut cache) {
                    let counts = snapshot.units.entry(unit).or_default();
                    counts
                        .entry(language_id(*ty))
                        .or_default()
                        .add(&report.stats);
                }
            }
        }
        snapshot
            .languages
            .retain(|_, l| l.own.files + l.embedded.files > 0);
        Ok(snapshot)
    }

    /// The file's path relative to the root with `/` separators, or `None` when excluded.
    fn relative(&self, file: &Path) -> Option<String> {
        let path = file.strip_prefix(&self.root).unwrap_or(file);
        if self
            .excluded
            .matched_path_or_any_parents(path, false)
            .is_ignore()
        {
            return None;
        }
        let parts: Vec<_> = path
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect();
        Some(parts.join("/"))
    }

    /// The units that contain a file: each ancestor directory matched by a group's globs.
    fn units_of(&self, path: &str, cache: &mut HashMap<String, Vec<usize>>) -> Vec<UnitKey> {
        let mut dirs = vec![".".to_owned()];
        let mut prefix = String::new();
        let segments: Vec<&str> = path.split('/').collect();
        for segment in &segments[..segments.len().saturating_sub(1)] {
            prefix = if prefix.is_empty() {
                (*segment).to_owned()
            } else {
                format!("{prefix}/{segment}")
            };
            dirs.push(prefix.clone());
        }
        let mut units = Vec::new();
        for dir in dirs {
            let groups = cache.entry(dir.clone()).or_insert_with(|| {
                (0..self.groups.len())
                    .filter(|&i| self.groups[i].1.is_match(&dir))
                    .collect()
            });
            units.extend(
                groups
                    .iter()
                    .map(|&i| (self.groups[i].0.clone(), dir.clone())),
            );
        }
        units
    }

    /// The record kinds this configuration offers: `code-unit` only with `units` and
    /// `source-file` only with `files`, so a manifest declares only what it maps.
    fn kinds(&self) -> Vec<&'static str> {
        let mut kinds = vec![LANGUAGE];
        if !self.groups.is_empty() {
            kinds.push(UNIT);
        }
        if self.files {
            kinds.push(FILE);
        }
        kinds
    }

    fn capabilities(&self) -> Value {
        // A kind it does not offer still answers commands; the portal just never resyncs it.
        let kinds = self.kinds();
        let refresh: serde_json::Map<String, Value> = kinds
            .iter()
            .map(|k| (k.to_string(), json!(["external_ids"])))
            .collect();
        json!({"refresh": refresh, "resync": kinds, "max_concurrency": 1})
    }
}

fn root_name(root: &Path) -> String {
    root.canonicalize()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| ".".into())
}

fn share(part: u64, total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    (part as f64 * 1000.0 / total as f64).round() / 10.0
}

impl Snapshot {
    fn language(&mut self, ty: LanguageType) -> &mut Language {
        self.languages
            .entry(language_id(ty))
            .or_insert_with(|| Language {
                name: ty.name(),
                literate: ty.is_literate(),
                ..Language::default()
            })
    }

    /// Count one file: its own lines, and each block of another language embedded in it.
    fn add_file(&mut self, ty: LanguageType, stats: &CodeStats) {
        self.language(ty).own.add(stats);
        for (child, blob) in &stats.blobs {
            self.language(*child).embedded.add(&blob.summarise());
        }
    }

    fn total_code(&self) -> u64 {
        self.languages.values().map(|l| l.own.code).sum()
    }

    fn unit_name(&self, path: &str) -> String {
        if path == "." {
            return self.root_name.clone();
        }
        path.rsplit('/').next().unwrap_or(path).to_owned()
    }

    /// The Linguist slug a tokei language's counts belong to.
    fn slug_of(&self, id: &str) -> String {
        let name = self.languages.get(id).map_or(id, |l| l.name);
        slug(linguist_name(name).unwrap_or(name))
    }

    /// The counts of every tokei language that shares `id`'s Linguist language, summed: C and
    /// C Header both count toward C. Each record in the group carries the same totals, so the
    /// portal gets them whichever record it reads last (D01M9CRSW2S96VQCG91H9CDSGZN).
    fn linguist_totals(&self, id: &str) -> Value {
        let wanted = self.slug_of(id);
        let group: Vec<(&String, &Language)> = self
            .languages
            .iter()
            .filter(|(other, _)| self.slug_of(other) == wanted)
            .collect();
        let (mut own, mut embedded) = (Counts::default(), Counts::default());
        for (_, l) in &group {
            own.merge(&l.own);
            embedded.merge(&l.embedded);
        }
        let units: Vec<Value> = self
            .units
            .iter()
            .filter_map(|((unit_group, path), by)| {
                let mut counts = Counts::default();
                let mut found = false;
                for (gid, _) in &group {
                    if let Some(c) = by.get(*gid) {
                        counts.merge(c);
                        found = true;
                    }
                }
                found.then(|| {
                    let mut unit = counts.json();
                    unit["group"] = json!(unit_group);
                    unit["path"] = json!(path);
                    unit["name"] = json!(self.unit_name(path));
                    unit
                })
            })
            .collect();
        let names: Vec<&str> = group.iter().map(|(_, l)| l.name).collect();
        let mut data = own.json();
        data["name"] = json!(names.join(", "));
        data["literate"] = json!(group.iter().any(|(_, l)| l.literate));
        data["codeShare"] = json!(share(own.code, self.total_code()));
        data["embedded"] = embedded.json();
        data["inaccurate"] = json!(group.iter().any(|(_, l)| l.inaccurate));
        data["unitCount"] = json!(units.len());
        data["units"] = json!(units);
        data
    }

    fn language_record(&self, id: &str) -> Option<Value> {
        let language = self.languages.get(id)?;
        let units: Vec<Value> = self
            .units
            .iter()
            .filter_map(|((group, path), counts)| {
                let mut unit = counts.get(id)?.json();
                unit["group"] = json!(group);
                unit["path"] = json!(path);
                unit["name"] = json!(self.unit_name(path));
                Some(unit)
            })
            .collect();
        let mut data = language.own.json();
        data["id"] = json!(id);
        data["name"] = json!(language.name);
        let linguist = linguist_name(language.name);
        data["slug"] = json!(slug(linguist.unwrap_or(language.name)));
        data["linguist"] = json!(linguist);
        data["literate"] = json!(language.literate);
        data["codeShare"] = json!(share(language.own.code, self.total_code()));
        data["embedded"] = language.embedded.json();
        data["inaccurate"] = json!(language.inaccurate);
        data["units"] = json!(units);
        data["linguistTotals"] = self.linguist_totals(id);
        Some(data)
    }

    fn unit_record(&self, key: &UnitKey) -> Option<Value> {
        let by_language = self.units.get(key)?;
        let mut total = Counts::default();
        let mut languages: Vec<(&String, &Counts)> = by_language.iter().collect();
        languages.sort_by(|a, b| b.1.code.cmp(&a.1.code).then(a.0.cmp(b.0)));
        for (_, counts) in &languages {
            total.files += counts.files;
            total.code += counts.code;
            total.comments += counts.comments;
            total.blanks += counts.blanks;
        }
        let rows: Vec<Value> = languages
            .iter()
            .map(|(id, counts)| {
                let mut row = counts.json();
                row["id"] = json!(id);
                let name = self.languages.get(*id).map_or("", |l| l.name);
                row["name"] = json!(name);
                row["slug"] = json!(slug(linguist_name(name).unwrap_or(name)));
                row["codeShare"] = json!(share(counts.code, total.code));
                row
            })
            .collect();
        let primary = languages
            .first()
            .filter(|(_, c)| c.code > 0)
            .map(|(id, _)| *id);
        let mut data = total.json();
        data["group"] = json!(key.0);
        data["path"] = json!(key.1);
        data["name"] = json!(self.unit_name(&key.1));
        data["primary"] = json!(primary);
        data["languages"] = json!(rows);
        data["linguistLanguages"] = json!(self.linguist_rows(by_language, total.code));
        Some(data)
    }

    /// A unit's counts by Linguist language, most code first: the tokei languages that share a
    /// slug (Shell, BASH and Zsh) are summed into one row.
    fn linguist_rows(&self, by_language: &BTreeMap<String, Counts>, total: u64) -> Vec<Value> {
        let mut by_slug: BTreeMap<String, Counts> = BTreeMap::new();
        for (id, counts) in by_language {
            by_slug.entry(self.slug_of(id)).or_default().merge(counts);
        }
        let mut rows: Vec<(String, Counts)> = by_slug.into_iter().collect();
        rows.sort_by(|a, b| b.1.code.cmp(&a.1.code).then(a.0.cmp(&b.0)));
        rows.into_iter()
            .map(|(slug, counts)| {
                let mut row = counts.json();
                row["slug"] = json!(slug);
                row["codeShare"] = json!(share(counts.code, total));
                row
            })
            .collect()
    }

    fn file_record(&self, path: &str) -> Option<Value> {
        let (id, counts) = self.files.get(path)?;
        let mut data = counts.json();
        if let Some(map) = data.as_object_mut() {
            map.remove("files");
        }
        data["path"] = json!(path);
        data["language"] = json!(id);
        data["name"] = json!(self.languages.get(id).map_or("", |l| l.name));
        data["slug"] = json!(self.slug_of(id));
        Some(data)
    }

    fn record(&self, kind: &str, external_id: &str) -> Option<Value> {
        let suffix = external_id.strip_prefix(kind)?.strip_prefix(':')?;
        match kind {
            LANGUAGE => self.language_record(suffix),
            FILE => self.file_record(suffix),
            UNIT => {
                let (group, path) = suffix.split_once('/')?;
                self.unit_record(&(group.to_owned(), path.to_owned()))
            }
            _ => None,
        }
    }

    fn external_ids(&self, kind: &str) -> Vec<String> {
        match kind {
            LANGUAGE => self
                .languages
                .keys()
                .map(|id| format!("{LANGUAGE}:{id}"))
                .collect(),
            UNIT => self
                .units
                .keys()
                .map(|(g, p)| format!("{UNIT}:{g}/{p}"))
                .collect(),
            FILE => self.files.keys().map(|p| format!("{FILE}:{p}")).collect(),
            _ => Vec::new(),
        }
    }
}

impl Source for Counter {
    fn name(&self) -> &str {
        "tokei"
    }
    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }
    fn capabilities(&self) -> Value {
        Counter::capabilities(self)
    }

    async fn handle(&mut self, command: &Value, out: &mut Out) -> Result<(), String> {
        let supported = |kind: &str| [LANGUAGE, UNIT, FILE].contains(&kind);
        match command["command"].as_str() {
            Some("resync") => {
                let kinds: Vec<&str> = command["kinds"]
                    .as_array()
                    .ok_or("kinds required")?
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                if kinds.iter().any(|k| !supported(k)) {
                    return Err("unsupported record kind".into());
                }
                let snapshot = self.count()?;
                for kind in kinds {
                    for id in snapshot.external_ids(kind) {
                        if let Some(data) = snapshot.record(kind, &id) {
                            out.record(kind, &id, data);
                        }
                    }
                    out.snapshot_complete(kind);
                }
            }
            Some("refresh") if command["kind"].as_str().is_some_and(supported) => {
                let kind = command["kind"].as_str().unwrap_or_default();
                let ids = command["external_ids"]
                    .as_array()
                    .ok_or("external_ids required")?;
                let snapshot = self.count()?;
                for id in ids {
                    let id = id.as_str().ok_or("expected a string external ID")?;
                    match snapshot.record(kind, id) {
                        Some(data) => out.record(kind, id, data),
                        None => out.not_found(kind, id),
                    }
                }
            }
            _ => return Err("unsupported command or record kind".into()),
        }
        Ok(())
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let config = std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into());
    let result = serde_json::from_str::<Config>(&config)
        .map_err(|e| format!("invalid SEIKIKA_CONNECTOR_CONFIG: {e}"))
        .and_then(Counter::new);
    match result {
        Ok(source) => run_stdio(source).await,
        Err(error) => {
            eprintln!("seikika-connector-tokei: {error}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests;
