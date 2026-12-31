//! Interactive, offline scaffolding for the first-party connectors and standards packages.

use seikika_serve::manifest::shell_path;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, ErrorKind, StdinLock, StdoutLock, Write};
use std::path::Path;

pub mod catalog_draft;
pub mod catalog_files;
mod ratchet;

const DEFAULT_NAME: &str = "portal";
const DEFAULT_OWNER: &str = "group:maintainers";
const DEFAULT_CONNECTOR: &str = "workspace";
const DEFAULT_PACKAGE: &str = "meta-scoring";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Catalog {
    package_revision: String,
    connectors: Vec<Connector>,
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Choice {
    name: String,
    description: String,
    #[serde(default)]
    inputs: Vec<Input>,
}

#[derive(Deserialize)]
struct Connector {
    binary: Option<String>,
    #[serde(flatten)]
    choice: Choice,
    #[serde(default = "in_image")]
    runtime: String,
    #[serde(default)]
    config: Map<String, Value>,
    records: Vec<String>,
    kinds: Vec<Value>,
    #[serde(default)]
    scorecards: Vec<Value>,
}

impl Connector {
    fn binary(&self) -> &str {
        self.binary.as_deref().unwrap_or(&self.choice.name)
    }
}

fn in_image() -> String {
    "in-image".into()
}

#[derive(Deserialize)]
struct Package {
    #[serde(flatten)]
    choice: Choice,
    revision: Option<String>,
    #[serde(default)]
    uses: Vec<String>,
    job: Option<Value>,
}

#[derive(Deserialize)]
struct Input {
    key: String,
    label: String,
    default: Option<String>,
    #[serde(default, rename = "type")]
    kind: InputType,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum InputType {
    #[default]
    Text,
    Name,
    KindName,
    Owner,
    PositiveInteger,
    Regex,
    StringList,
}

impl InputType {
    fn parse(&self, text: &str) -> Result<Value, &'static str> {
        match self {
            Self::Text if text.is_empty() => Err("Enter a value."),
            Self::Name => matching(text, "^[a-z][a-z0-9-]*$", "Enter a name like my-portal."),
            Self::KindName => {
                matching(text, "^[A-Z][A-Za-z0-9]*$", "Enter a kind like PythonFile.")
            }
            Self::Owner => matching(
                text,
                "^[a-z][a-z0-9]*:[a-z0-9][a-z0-9._/-]*$",
                "Enter an owner like group:platform.",
            ),
            Self::PositiveInteger => text
                .parse::<i64>()
                .ok()
                .filter(|n| *n > 0)
                .map(Value::from)
                .ok_or("Enter a positive whole number."),
            Self::Regex => regex::Regex::new(text)
                .ok()
                .filter(|_| !text.is_empty())
                .map(|_| Value::from(text))
                .ok_or("Enter a valid Rust regular expression."),
            Self::StringList => serde_json::from_str::<Vec<String>>(text)
                .ok()
                .filter(|items| !items.is_empty() && items.iter().all(|s| !s.trim().is_empty()))
                .map(Value::from)
                .ok_or("Enter a JSON array of strings, for example [\"src/**/*.rs\"]."),
            Self::Text => Ok(Value::from(text)),
        }
    }
}

fn matching(text: &str, pattern: &str, hint: &'static str) -> Result<Value, &'static str> {
    regex::Regex::new(pattern)
        .expect("valid prompt pattern")
        .is_match(text)
        .then(|| Value::from(text))
        .ok_or(hint)
}

struct Prompt {
    input: StdinLock<'static>,
    output: StdoutLock<'static>,
}

impl Prompt {
    fn ask(&mut self, label: &str, default: Option<&str>) -> io::Result<String> {
        write!(self.output, "{label}")?;
        if let Some(default) = default {
            write!(self.output, " [{default}]")?;
        }
        write!(self.output, ": ")?;
        self.output.flush()?;
        let mut line = String::new();
        if self.input.read_line(&mut line)? == 0 {
            return Err(io::Error::new(
                ErrorKind::UnexpectedEof,
                "setup canceled at end of input; run `seikika init --yes` to use the defaults",
            ));
        }
        let text = line.trim();
        Ok(if text.is_empty() {
            default.unwrap_or_default().to_owned()
        } else {
            text.to_owned()
        })
    }

    fn value(&mut self, label: &str, default: Option<&str>, kind: &InputType) -> io::Result<Value> {
        loop {
            match kind.parse(&self.ask(label, default)?) {
                Ok(value) => return Ok(value),
                Err(hint) => writeln!(self.output, "{hint}")?,
            }
        }
    }

    fn choose<T>(
        &mut self,
        title: &str,
        entries: &[T],
        choice: impl Fn(&T) -> &Choice,
        default: &str,
    ) -> io::Result<Vec<usize>> {
        writeln!(self.output, "\n{title}")?;
        for (i, entry) in entries.iter().enumerate() {
            let entry = choice(entry);
            writeln!(
                self.output,
                "  {}. {} — {}",
                i + 1,
                entry.name,
                entry.description
            )?;
        }
        loop {
            let text = self.ask(
                "Choose numbers or names, separated by commas, or type none",
                Some(default),
            )?;
            if text.eq_ignore_ascii_case("none") {
                return Ok(Vec::new());
            }
            let selected: Option<Vec<_>> = text
                .split(',')
                .map(|token| {
                    let token = token.trim();
                    entries.iter().enumerate().position(|(i, entry)| {
                        token.eq_ignore_ascii_case(&choice(entry).name)
                            || token.parse::<usize>() == Ok(i + 1)
                    })
                })
                .collect();
            if let Some(mut selected) = selected {
                selected.sort_unstable();
                selected.dedup();
                return Ok(selected);
            }
            writeln!(self.output, "Choose from the options above, or type none.")?;
        }
    }

    fn settings(&mut self, choice: &Choice) -> io::Result<Map<String, Value>> {
        if !choice.inputs.is_empty() {
            writeln!(self.output, "\nConfigure {}", choice.name)?;
        }
        choice
            .inputs
            .iter()
            .map(|input| {
                self.value(&input.label, input.default.as_deref(), &input.kind)
                    .map(|value| (input.key.clone(), value))
            })
            .collect()
    }

    fn choices(&mut self, catalog: &Catalog) -> io::Result<(Draft, Vec<usize>, Vec<usize>)> {
        let name = self.value("Portal name", Some(DEFAULT_NAME), &InputType::Name)?;
        let owner = self.value("Portal owner", Some(DEFAULT_OWNER), &InputType::Owner)?;
        let connectors = self.choose(
            "Connectors collect data",
            &catalog.connectors,
            |c| &c.choice,
            DEFAULT_CONNECTOR,
        )?;
        let packages = self.choose(
            "Standards packages add reusable checks",
            &catalog.packages,
            |p| &p.choice,
            DEFAULT_PACKAGE,
        )?;
        Ok((Draft::new(name, owner), connectors, packages))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Draft {
    api_version: &'static str,
    portal: Value,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    connectors: Vec<Value>,
    kinds: Vec<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    scorecards: Vec<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    include: Vec<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tracks: Vec<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tests: Vec<String>,
}

impl Draft {
    fn new(name: Value, owner: Value) -> Self {
        Self {
            api_version: "seikika.com/v1alpha1",
            portal: json!({"name": name, "owner": owner, "seikika": concat!(env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR"))}),
            connectors: Vec::new(),
            kinds: Vec::new(),
            scorecards: Vec::new(),
            include: Vec::new(),
            tracks: Vec::new(),
            tests: Vec::new(),
        }
    }

    fn add_connector(&mut self, connector: &Connector, settings: Map<String, Value>) {
        let name = &connector.choice.name;
        let mut config = Value::Object(connector.config.clone());
        for (key, value) in settings {
            *config.pointer_mut(&key).expect("catalog config path") = value;
        }
        let mut declaration = json!({
            "name": name, "package": format!("builtin:{}", connector.binary()), "runtime": connector.runtime,
            "records": connector.records,
        });
        if !connector.config.is_empty() {
            declaration["config"] = config;
        }
        if name == DEFAULT_CONNECTOR {
            declaration["refresh"] = json!({"doc":["external_ids"]});
            declaration["freshness"] = json!({"doc":"5m"});
        }
        self.connectors.push(declaration);
        self.kinds.extend(connector.kinds.iter().cloned());
        self.scorecards
            .extend(connector.scorecards.iter().cloned().map(|mut card| {
                card["owner"] = self.portal["owner"].clone();
                card
            }));
    }

    fn add_package(
        &mut self,
        package: &Package,
        default_revision: &str,
        settings: Map<String, Value>,
    ) {
        let name = &package.choice.name;
        let revision = package.revision.as_deref().unwrap_or(default_revision);
        let reference = format!("github:seikika/seikika/packages/{name}@{revision}");
        let mut include = json!({"package": reference});
        if !settings.is_empty() {
            include["with"] = Value::Object(settings);
        }
        if name == "meta-scoring" {
            include["reviews"] = json!(true);
            include["with"]["track"] = json!("standards");
            include["with"]["owner"] = self.portal["owner"].clone();
            self.tracks.push(json!({"name":"standards","title":"Standards that check themselves",
                "owner":self.portal["owner"],"description":"Give every standard a tested example, a counterexample and a review of what passing means.",
                "links":[{"title":"Standards for standards","url":"https://seikika.com/packages/meta-scoring/"}]}));
        }
        self.include.push(include);
    }

    fn complete(&mut self) {
        if self.kinds.is_empty() {
            self.kinds.push(json!({
                "name": "Service", "identityFrom": ["native"],
                "fields": {"title": {"type": "string"}}, "sources": {"default": ["native"]},
            }));
        }

        let starter = self
            .scorecards
            .iter_mut()
            .find(|card| card["name"] == "docs");
        if let Some(card) = starter {
            card["track"] = json!("documentation");
            self.tracks.push(json!({"name":"documentation","title":"Usable documentation",
            "owner":self.portal["owner"],"description":"Readers can follow relative links to the pages they need.",
            "links":[{"title":"Writing links","url":"https://docs.github.com/en/get-started/writing-on-github"}]}));
            self.tests.push("tests/docs.yaml".into());
        }
    }

    fn render(&self, manifest: &Path) -> Result<String, String> {
        // Package fragments are resolved by `install` and validated when the portal is loaded.
        let mut doc = serde_json::to_value(self).map_err(|e| e.to_string())?;
        doc.as_object_mut()
            .expect("manifest object")
            .remove("include");
        // Loading adds the reserved kinds and fills Group and User bindings; check what will load.
        let root = manifest.parent().unwrap_or(Path::new("."));
        let file = manifest
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or("seikika.yaml");
        seikika_model::reserved::inject(root, file, &mut doc);
        let (_, errors) = seikika_model::validate_manifest(&doc, &manifest.display().to_string());
        if !errors.is_empty() {
            return Err(errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"));
        }
        serde_norway::to_string(self).map_err(|e| e.to_string())
    }
}

/// Write a file that did not exist. It decides who has access, so only the operator and their
/// group may change it, also where the umask would let everyone.
fn write_new(path: &Path, manifest: &Path, text: &str) -> io::Result<()> {
    let (mut dir, mut options) = (fs::DirBuilder::new(), OpenOptions::new());
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
        dir.mode(0o775);
        options.mode(0o664);
    }
    dir.recursive(true).create(path)?;
    let mut file = options.write(true).create_new(true).open(manifest)?;
    let result = file.write_all(text.as_bytes());
    drop(file);
    if result.is_err() {
        let _ = fs::remove_file(manifest);
    }
    result
}

fn check_destination(path: &Path) -> Result<(), String> {
    for name in [
        "seikika.yaml",
        "seikika.yml",
        "seikika.json",
        "seikika.config.ts",
    ] {
        let existing = path.join(name);
        match fs::symlink_metadata(&existing) {
            Ok(_) => {
                return Err(format!(
                    "{} already exists; choose a new portal directory",
                    existing.display()
                ));
            }
            Err(e) if e.kind() == ErrorKind::NotFound => (),
            Err(e) => return Err(format!("{}: {e}", existing.display())),
        }
    }
    Ok(())
}

/// Write a new portal manifest from the wizard or accept its defaults.
pub fn run(
    path: &Path,
    yes: bool,
    ratchet_sarif: Option<&str>,
    catalog: &catalog_files::Options,
) -> Result<(), Box<dyn std::error::Error>> {
    check_destination(path)?;
    if catalog_files::create(path, catalog)? {
        return Ok(());
    }
    if let Some(command) = ratchet_sarif {
        return ratchet::create(path, command);
    }
    wizard(path, yes)
}

/// What this starter is, for somebody who came for the other one.
const OTHER: &str = "\
This portal scores one repository against standards.
For a developer portal over many repositories, with their owners, documentation, builds and incidents,
use a directory that holds one checkout each instead:
  seikika init portal --from-catalog DIR
  seikika catalog draft DIR --members teams.csv    (first, if they have no catalog-info.yaml files)
  https://seikika.com/operators/catalog-files/";

fn wizard(path: &Path, yes: bool) -> Result<(), Box<dyn std::error::Error>> {
    let mut prompt = Prompt {
        input: io::stdin().lock(),
        output: io::stdout().lock(),
    };
    writeln!(prompt.output, "{OTHER}")?;
    let catalog: Catalog = serde_norway::from_str(include_str!("init-catalog.yaml"))
        .map_err(|e| format!("could not read the starter catalog: {e}"))?;
    let workspace = catalog
        .connectors
        .iter()
        .position(|c| c.choice.name == DEFAULT_CONNECTOR)
        .expect("Workspace in catalog");
    let (mut draft, mut selected, packages) = if yes {
        let meta_scoring = catalog
            .packages
            .iter()
            .position(|p| p.choice.name == DEFAULT_PACKAGE)
            .expect("meta-scoring in catalog");
        (
            Draft::new(json!(DEFAULT_NAME), json!(DEFAULT_OWNER)),
            vec![workspace],
            vec![meta_scoring],
        )
    } else {
        prompt.choices(&catalog)?
    };

    let mut connectors = catalog.connectors;
    // The core injects these connectors even for a portal without explicit connectors.
    let mut binaries = BTreeSet::from(["assessments", "runner"]);
    let mut package_names = Vec::new();
    for i in packages {
        let package = &catalog.packages[i];
        let name = &package.choice.name;
        if let Some(job) = &package.job {
            if !selected.contains(&workspace) {
                writeln!(prompt.output, "Adding Workspace for {name}.")?;
                selected.push(workspace);
            }
            let source = &mut connectors[workspace];
            let kinds: Vec<String> =
                serde_json::from_value(job["kinds"].clone()).expect("catalog job kinds");
            source.records.extend(kinds);
            source.config["jobs"]
                .as_array_mut()
                .expect("catalog jobs")
                .push(job.clone());
        }
        let settings = prompt.settings(&package.choice)?;
        draft.add_package(package, &catalog.package_revision, settings);
        binaries.extend(package.uses.iter().map(String::as_str));
        package_names.push(name.as_str());
    }
    for i in selected {
        let connector = &connectors[i];
        draft.add_connector(connector, prompt.settings(&connector.choice)?);
        binaries.insert(connector.binary());
    }
    draft.complete();
    let manifest = path.join("seikika.yaml");
    let text = draft.render(&manifest)?;
    check_destination(path)?;
    if !draft.tests.is_empty() {
        write_examples(path)?;
    }
    write_new(path, &manifest, &text).map_err(|e| format!("{}: {e}", manifest.display()))?;
    writeln!(prompt.output, "\nCreated {}", manifest.display())?;
    next_steps(&mut prompt.output, path, &draft, &binaries, &package_names)?;
    Ok(())
}

/// Never follow a pre-existing directory symlink or overwrite an operator's examples.
fn write_examples(path: &Path) -> Result<(), String> {
    let examples = [
        (
            "fixtures",
            "workspace.ndjson",
            r#"{"type":"record","kind":"doc","externalId":"doc:guide.md","data":{"path":"guide.md","title":"Guide","brokenLinks":[]}}
{"type":"record","kind":"doc","externalId":"doc:index.md","data":{"path":"index.md","title":"Index","brokenLinks":["moved.md"]}}
"#,
        ),
        (
            "tests",
            "docs.yaml",
            r#"name: docs
assert:
  - name: reachable links meet the standard
    expect: score('docs', 'doc:guide.md').rules['links-resolve'] == 'pass' && score('docs', 'doc:guide.md').level == 'bronze'
  - name: a moved page names the target to restore
    expect: score('docs', 'doc:index.md').rules['links-resolve'] == 'fail' && score('docs', 'doc:index.md').evidence['links-resolve'] == ['moved.md'] && score('docs', 'doc:index.md').level == 'none'
"#,
        ),
    ];
    for (dir, file, _) in examples {
        let root = path.join(dir);
        if root.symlink_metadata().is_ok_and(|m| !m.is_dir())
            || root.join(file).symlink_metadata().is_ok()
        {
            return Err(format!(
                "cannot create {} safely, choose a new portal directory",
                root.join(file).display()
            ));
        }
    }
    for (dir, file, text) in examples {
        let root = path.join(dir);
        write_new(&root, &root.join(file), text).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn next_steps(
    output: &mut impl Write,
    path: &Path,
    draft: &Draft,
    binaries: &BTreeSet<&str>,
    packages: &[&str],
) -> io::Result<()> {
    if !binaries.is_empty() {
        writeln!(
            output,
            "Install the matching connector binaries and follow their setup guides."
        )?;
        for name in binaries {
            writeln!(
                output,
                "  seikika-connector-{name}  https://seikika.com/connectors/{name}/"
            )?;
        }
    }
    for tool in draft
        .connectors
        .iter()
        .filter(|source| source["name"] == DEFAULT_CONNECTOR)
        .filter_map(|source| source["config"]["jobs"].as_array())
        .flatten()
        .filter_map(|job| job["command"][0].as_str())
        .collect::<BTreeSet<_>>()
    {
        writeln!(output, "Install the matching {tool} beside the runner.")?;
    }
    let arg = shell_path(path);
    if !packages.is_empty() {
        writeln!(
            output,
            "Fetch the selected packages with `seikika install{arg}`."
        )?;
        for name in packages {
            writeln!(output, "  https://seikika.com/packages/{name}/")?;
        }
    }
    if packages.contains(&DEFAULT_PACKAGE) {
        writeln!(
            output,
            "Install the matching seikika-meta-signals beside the runner. Inspect the pinned reviews.json before relying on the package author's judgments."
        )?;
    }
    writeln!(output, "Check the manifest with `seikika validate{arg}`.")?;
    if !draft.connectors.is_empty() || !draft.include.is_empty() {
        writeln!(output, "Check dependencies with `seikika doctor{arg}`.")?;
    }
    if !draft.scorecards.is_empty() || !draft.include.is_empty() {
        writeln!(output, "Score the checkout with `seikika report{arg}`.")?;
    }
    if !draft.tests.is_empty() {
        writeln!(output, "Run both fixture cases with `seikika test{arg}`.")?;
    }
    if packages.contains(&DEFAULT_PACKAGE) {
        writeln!(
            output,
            "Review local standards with `seikika assess check --queue --with-briefs{arg}`. Try a shortcut, pin the failure and test the real repair before publishing."
        )?;
    }
    writeln!(output, "Start the portal with `seikika serve{arg}`.")
}
