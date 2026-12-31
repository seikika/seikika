//! A template run, one step at a time. The run computes and never reaches out: when a step needs a
//! file from a source host, or changes something outside, [`Run::need`] returns what it needs and the
//! caller answers. A preview answers with predictions, and the confirmed run with what happened, so
//! both follow the same steps.

use crate::js::Engine;
use crate::publish;
use crate::workspace::{self, File, Tree};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// What one run may hold and do. A template's loops are the author's.
const MAX_FILES: usize = 5000;
const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_ITERATIONS: usize = 1000;
/// Each one keeps its files, for a later `catalog:register`.
const MAX_COMMITS: usize = 100;

/// The actions that [`Run`] carries out itself.
pub const LOCAL: [&str; 29] = [
    "fetch:template",
    "fetch:template:file",
    "fetch:plain",
    "fetch:plain:file",
    "workspace:template",
    "workspace:template:file",
    "debug:log",
    "debug:wait",
    "catalog:write",
    "catalog:register",
    "catalog:register-multiple",
    "fs:delete",
    "fs:rename",
    "fs:readdir",
    "fs:read",
    "fs:exists",
    "fs:append",
    "roadiehq:utils:sleep",
    "roadiehq:utils:fs:write",
    "roadiehq:utils:fs:append",
    "roadiehq:utils:fs:parse",
    "roadiehq:utils:fs:replace",
    "roadiehq:utils:serialize:yaml",
    "roadiehq:utils:serialize:json",
    "roadiehq:utils:jsonata",
    "roadiehq:utils:jsonata:yaml:transform",
    "roadiehq:utils:jsonata:json:transform",
    "roadiehq:utils:json:merge",
    "roadiehq:utils:merge",
];

/// Where the workspace seems to be, for the actions that return an absolute path.
pub const ROOT: &str = "/scaffold-workspace";

/// What a run needs besides the template.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// The address the template file was read from. Relative addresses in it start here.
    pub base: String,
    /// `template:default/<name>` unless the template lives in another catalog namespace.
    pub source: Option<String>,
    /// The answers to the template's form, as a JSON object.
    pub parameters: String,
    /// `{"ref", "entity"}` of the person who asked.
    pub user: Value,
    pub secrets: Value,
    pub environment: Option<Value>,
    /// The identifier that `context.task.id` reads.
    pub task: String,
    /// Each source host the operator configured, and its kind (`github`, `gitlab`, ...).
    pub hosts: BTreeMap<String, String>,
    pub seed: u32,
    /// The time that expressions see, in milliseconds since 1970.
    pub now: u64,
}

/// The addresses of the files that a template includes with `$yaml`, `$json` or `$text`, as it
/// writes them. Read them and call [`include`] before [`Run::start`].
pub fn includes(text: &str, doc: Option<usize>) -> Result<Vec<String>, String> {
    engine()?.call("includes", &json!({"text": text, "doc": doc}))
}

/// The template with the included files in place, as JSON.
pub fn include(
    text: &str,
    doc: Option<usize>,
    files: &BTreeMap<String, String>,
) -> Result<String, String> {
    engine()?.call(
        "include",
        &json!({"text": text, "doc": doc, "files": files}),
    )
}

/// Which templates to bring to Seikika, and where they will run.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Import {
    /// `owner/name` of the repository that holds the templates, and the ref to run them from.
    pub repository: String,
    #[serde(rename = "ref")]
    pub reference: String,
    /// The source host, such as `github.com`.
    pub host: String,
    /// `github` or `gitlab`.
    pub kind: String,
    /// The organization or group that new repositories go to.
    pub org: String,
    pub connector: String,
    /// The kind of the action's target.
    pub template_kind: String,
    /// The portal's kinds, for the inputs that pick an entity.
    pub kinds: Vec<String>,
    /// `{"templateKind", "names"}` of the portal that the result is for, or null for a new portal.
    /// `names` are those of its actions and templates.
    pub portal: Value,
}

/// What came of [`import`].
#[derive(Debug, Deserialize, serde::Serialize)]
pub struct Imported {
    /// YAML: a portal manifest, or the parts that an existing portal needs.
    pub manifest: String,
    pub templates: Vec<ImportedTemplate>,
    /// Each template that could not be read, as its path and why.
    pub refused: Vec<String>,
}

#[derive(Debug, Deserialize, serde::Serialize)]
pub struct ImportedTemplate {
    pub name: String,
    pub path: String,
    /// `unchanged`, `edit` or `unsupported`: the worst level among the notes.
    pub status: String,
    pub notes: Vec<Note>,
}

/// Something that a person should look at.
#[derive(Debug, Deserialize, serde::Serialize)]
pub struct Note {
    /// `unsupported`, `edit` or `note`.
    pub level: String,
    pub at: String,
    pub message: String,
}

/// The name of each template in a file. Only the first one runs.
pub fn names(text: &str) -> Result<Vec<String>, String> {
    engine()?.call("names", &json!({"text": text}))
}

/// The documents of a YAML text, such as a Kubernetes manifest.
pub fn documents(text: &str) -> Result<Vec<Value>, String> {
    engine()?.call("documents", &json!({"text": text}))
}

/// Write the actions and connector settings for templates, given as their paths and texts.
pub fn import(templates: &[(String, String)], options: &Import) -> Result<Imported, String> {
    let mut options = json!(options);
    options["local"] = json!(LOCAL);
    options["github"] = json!(publish::GITHUB);
    options["gitlab"] = json!(publish::GITLAB);
    options["gitea"] = json!(publish::GITEA);
    options["argocd"] = json!(publish::ARGO_CD);
    options["kubernetes"] = json!(publish::KUBERNETES);
    let templates: Vec<Value> = templates
        .iter()
        .map(|(path, text)| json!({"path": path, "text": text}))
        .collect();
    engine()?.call(
        "import",
        &json!({"templates": templates, "options": options}),
    )
}

/// A host that a repository picker can lead to.
#[derive(Debug, serde::Serialize)]
pub struct AnswerHost {
    pub host: String,
    /// `github` or `gitlab`.
    pub kind: String,
    /// The owner that a bare repository name gets.
    pub account: String,
}

/// The answers to a template's form, as Backstage's own page would send them.
#[derive(Debug, Deserialize)]
pub struct Answers {
    /// The JSON Schema of each page of the form.
    pub sections: Vec<Value>,
    /// JSON for [`Options::parameters`], in the order of the form and with its defaults.
    pub parameters: String,
    /// The names that the steps read from `secrets`.
    pub secrets: Vec<String>,
}

/// Complete `values`. A repository picker takes a bare name, which the first of `hosts` that the
/// picker allows completes with its address and owner. An entity picker takes a reference without
/// its namespace.
pub fn answers(
    text: &str,
    doc: Option<usize>,
    values: &Value,
    hosts: &[AnswerHost],
) -> Result<Answers, String> {
    let asked = json!({"text": text, "doc": doc, "values": values, "hosts": hosts});
    engine()?.call("answers", &asked)
}

fn engine() -> Result<Engine, String> {
    Engine::new(&BTreeMap::new(), 0, 0)
}

/// What a step returned, in order: an expression can print all of it.
pub type Outputs = Vec<(String, Value)>;

/// What the run needs next.
#[derive(Debug, Clone, PartialEq)]
pub enum Need {
    /// The files of a directory in a source host: answer with [`Run::tree`].
    Directory(String),
    /// One file: answer with [`Run::tree`], under the empty path.
    File(String),
    /// Entities by reference, for `catalog:fetch`: answer with [`Run::entities`].
    Entities(Vec<String>),
    /// A change outside the workspace: answer with [`Run::done`].
    Operation(Operation),
    /// Wait this long, then call `next` again.
    Wait(std::time::Duration),
    /// The run has ended: see [`Run::outcome`].
    Finished,
}

/// A file that an operation publishes, or a path that it deletes.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Write(File),
    Delete,
}

/// A step that changes something outside the workspace.
#[derive(Debug, Clone, PartialEq)]
pub struct Operation {
    pub step: String,
    pub action: String,
    pub input: Value,
    /// What the step publishes, by path in the repository. `None` when it publishes no files.
    pub files: Option<BTreeMap<String, Change>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Run,
    Skipped,
    Failed,
    NotReached,
}

#[derive(Debug, Clone)]
pub struct Step {
    pub id: String,
    pub action: String,
    pub name: String,
    pub state: State,
    /// The input of each iteration that ran. A step without `each` has one.
    pub inputs: Vec<Value>,
}

#[derive(Deserialize)]
struct Started {
    metadata: Value,
    steps: Vec<StepSpec>,
}

#[derive(Deserialize)]
struct StepSpec {
    id: String,
    action: String,
    name: String,
}

#[derive(Deserialize, Default)]
struct Plan {
    #[serde(default)]
    skipped: bool,
    #[serde(default)]
    iterations: Vec<Iteration>,
}

#[derive(Deserialize, Clone)]
struct Iteration {
    run: bool,
    #[serde(default)]
    input: Value,
}

enum Supplied {
    Tree(Tree),
    Entities(Vec<Value>),
    Outputs(Outputs),
    Waited,
}

/// What one iteration came to: finished, or waiting for the caller.
enum Progress {
    Done,
    Needs(Need),
}

pub struct Run {
    engine: Engine,
    options: Options,
    source: String,
    pub steps: Vec<Step>,
    pub workspace: Tree,
    /// Lines that `debug:log` and similar steps wrote.
    pub log: Vec<String>,
    /// Inputs that an action does not know, and other things a reader should hear about.
    pub warnings: Vec<String>,
    published: Vec<publish::Published>,
    at: usize,
    iterations: Option<Vec<Iteration>>,
    iteration: usize,
    supplied: Option<Supplied>,
    error: Option<String>,
    output: Option<Value>,
    /// The bytes put in the workspace since it was last counted.
    held: usize,
    repeated: usize,
    commits: usize,
}

impl Run {
    /// Start the template in `text`, its document number `doc` when the file holds several.
    pub fn start(text: &str, doc: Option<usize>, options: Options) -> Result<Run, String> {
        let engine = Engine::new(&options.hosts, options.seed, options.now)?;
        let quoted = |v: &Value| v.to_string();
        // The parameters go in as the text they came as, which keeps the order of their keys.
        let input = format!(
            r#"{{"text":{},"doc":{},"parameters":{},"user":{},"secrets":{},"environment":{},"task":{}}}"#,
            quoted(&json!(text)),
            quoted(&json!(doc)),
            options.parameters,
            quoted(&options.user),
            quoted(&if options.secrets.is_null() {
                json!({})
            } else {
                options.secrets.clone()
            }),
            quoted(&json!(options.environment)),
            quoted(&json!(options.task)),
        );
        let started: Started = engine.call_text("start", &input)?;
        let source = options.source.clone().unwrap_or_else(|| {
            let part = |key: &str| started.metadata[key].as_str().unwrap_or("default");
            format!("template:{}/{}", part("namespace"), part("name")).to_lowercase()
        });
        let steps = started
            .steps
            .into_iter()
            .map(|s| Step {
                id: s.id,
                action: s.action,
                name: s.name,
                state: State::NotReached,
                inputs: vec![],
            })
            .collect();
        Ok(Run {
            engine,
            options,
            source,
            steps,
            workspace: Tree::new(),
            log: vec![],
            warnings: vec![],
            published: vec![],
            at: 0,
            iterations: None,
            iteration: 0,
            supplied: None,
            error: None,
            output: None,
            held: 0,
            repeated: 0,
            commits: 0,
        })
    }

    /// Continue until something is needed from outside, or the run has ended.
    pub fn need(&mut self) -> Need {
        while self.at < self.steps.len() {
            match self.advance() {
                Ok(Some(need)) => return need,
                Ok(None) => {}
                Err(e) => {
                    let step = &mut self.steps[self.at];
                    step.state = State::Failed;
                    let message = format!("step {}: {e}", step.id);
                    self.error.get_or_insert(message);
                    self.next_step();
                }
            }
        }
        if self.error.is_none() && self.output.is_none() {
            match self.engine.call("finish", &json!({})) {
                Ok(output) => self.output = Some(output),
                Err(e) => self.error = Some(format!("output: {e}")),
            }
        }
        Need::Finished
    }

    /// The output that the template declares, or why the run failed.
    pub fn outcome(&self) -> Result<&Value, &str> {
        match (&self.error, &self.output) {
            (Some(error), _) => Err(error),
            (None, Some(output)) => Ok(output),
            (None, None) => Err("the run has not ended"),
        }
    }

    /// Answer [`Need::Directory`] or [`Need::File`].
    pub fn tree(&mut self, tree: Tree) {
        self.supplied = Some(Supplied::Tree(tree));
    }

    /// Answer [`Need::Entities`], in order, with null for one that does not exist.
    pub fn entities(&mut self, entities: Vec<Value>) {
        self.supplied = Some(Supplied::Entities(entities));
    }

    /// Answer [`Need::Operation`] with the outputs that later steps can read.
    pub fn done(&mut self, outputs: Outputs) {
        self.supplied = Some(Supplied::Outputs(outputs));
    }

    /// The running step could not get what it needs. Later steps are skipped, except those that ask
    /// for it with `always()` or `failure()`.
    pub fn fail(&mut self, error: &str) {
        let step = &mut self.steps[self.at];
        step.state = State::Failed;
        let message = format!("step {}: {error}", step.id);
        self.error.get_or_insert(message);
        self.next_step();
    }

    /// Put a file in the workspace, which a loop could otherwise grow without end.
    fn put(&mut self, path: String, file: File) -> Result<(), String> {
        self.held += file.size();
        self.workspace.insert(path, file);
        if self.held > MAX_BYTES {
            // Files that were replaced or removed are still in the count.
            self.held = self.workspace.values().map(File::size).sum();
        }
        if self.held > MAX_BYTES || self.workspace.len() > MAX_FILES {
            return Err(format!(
                "the workspace is too large: the limit is {MAX_FILES} files and {} MiB",
                MAX_BYTES / 1024 / 1024
            ));
        }
        Ok(())
    }

    fn next_step(&mut self) {
        self.at += 1;
        self.iterations = None;
        self.iteration = 0;
        self.supplied = None;
    }

    fn advance(&mut self) -> Result<Option<Need>, String> {
        let Some(iterations) = &self.iterations else {
            let asked = json!({"index": self.at, "hasFailed": self.error.is_some()});
            let plan: Plan = self.engine.call("plan", &asked)?;
            if plan.skipped {
                self.steps[self.at].state = State::Skipped;
                self.next_step();
            } else {
                self.repeated += plan.iterations.len();
                if self.repeated > MAX_ITERATIONS {
                    return Err(format!(
                        "the template repeats its steps more than {MAX_ITERATIONS} times"
                    ));
                }
                self.iterations = Some(plan.iterations);
            }
            return Ok(None);
        };
        let Some(iteration) = iterations.get(self.iteration).cloned() else {
            self.engine
                .call::<Value>("endStep", &json!({"index": self.at}))?;
            self.steps[self.at].state = State::Run;
            self.next_step();
            return Ok(None);
        };
        if iteration.run {
            if self.supplied.is_none() {
                self.engine
                    .call::<Value>("select", &json!({"iteration": self.iteration}))?;
                self.steps[self.at].inputs.push(iteration.input.clone());
            }
            let action = self.steps[self.at].action.clone();
            if let Progress::Needs(need) = self.execute(&action, &iteration.input)? {
                return Ok(Some(need));
            }
        }
        self.supplied = None;
        self.iteration += 1;
        Ok(None)
    }

    fn emit(&self, name: &str, value: &Value) -> Result<(), String> {
        self.engine
            .call::<Value>("emit", &json!({"name": name, "value": value}))
            .map(|_| ())
    }

    fn execute(&mut self, action: &str, input: &Value) -> Result<Progress, String> {
        let input = Input { action, input };
        match action {
            "fetch:template" => return self.fetch(&input, true),
            "fetch:plain" => return self.fetch(&input, false),
            "fetch:template:file" => return self.fetch_file(&input, true),
            "fetch:plain:file" => return self.fetch_file(&input, false),
            "workspace:template" => {
                let from = workspace::inside(input.need("sourcePath")?)?;
                let files = workspace::under(&self.workspace, &from);
                self.render_tree(&input, &files)?;
            }
            "workspace:template:file" => {
                let content = self.read(input.need("sourcePath")?)?;
                let target = writable(input.need("targetPath")?)?;
                self.render_file(&input, &target, &content)?;
            }
            "debug:log" => self.debug(&input),
            "debug:wait" | "roadiehq:utils:sleep" => {
                if !matches!(self.supplied, Some(Supplied::Waited)) {
                    self.supplied = Some(Supplied::Waited);
                    return Ok(Progress::Needs(Need::Wait(input.wait()?)));
                }
            }
            "catalog:write" => {
                let path = writable(input.text("filePath")?.unwrap_or("catalog-info.yaml"))?;
                if !input.input["entity"].is_object() {
                    return Err("catalog:write needs an entity".into());
                }
                let text: String = self
                    .engine
                    .call("catalogFile", &json!({"source": self.source}))?;
                self.write(path, text)?;
            }
            "catalog:register" | "catalog:register-multiple" => self.register(&input)?,
            "catalog:fetch" => return self.catalog(&input),
            "fs:delete" => self.delete(&input)?,
            "fs:rename" => self.rename(&input)?,
            "fs:readdir" => self.list(&input)?,
            "fs:read" => {
                let content = self.read(input.need("path")?)?;
                self.emit("content", &json!(text(&content)))?;
            }
            "fs:exists" => {
                let path = workspace::inside(input.need("file")?)?;
                self.emit("exists", &json!(workspace::exists(&self.workspace, &path)))?;
            }
            "fs:append" => self.append(input.need("file")?, input.need("text")?)?,
            _ => {
                if let Some(kind) = action.strip_prefix("roadiehq:utils:")
                    && self.roadie(kind, &input)?
                {
                    return Ok(Progress::Done);
                }
                return self.operate(&input);
            }
        }
        Ok(Progress::Done)
    }

    /// Roadie's file and data actions, which many templates use. False for one that is not here.
    fn roadie(&mut self, kind: &str, input: &Input<'_>) -> Result<bool, String> {
        match kind {
            "fs:write" => {
                input.need("content")?;
                let path = writable(input.need("path")?)?;
                let content: String = self.engine.call("written", &json!({}))?;
                self.emit("path", &json!(format!("{ROOT}/{path}")))?;
                self.write(path, content)?;
            }
            "fs:append" => {
                let path = input.need("path")?;
                self.append(path, input.need("content")?)?;
                self.emit(
                    "path",
                    &json!(format!("{ROOT}/{}", workspace::inside(path)?)),
                )?;
            }
            "fs:parse" => {
                let content = self.read(input.need("path")?)?;
                self.engine
                    .call::<Value>("parse", &json!({"text": text(&content)}))?;
            }
            "fs:replace" => self.replace(input)?,
            "serialize:yaml" | "serialize:json" => {
                let format = &kind["serialize:".len()..];
                self.engine
                    .call::<Value>("serialize", &json!({"format": format}))?;
            }
            "jsonata" => {
                self.engine
                    .call::<Value>("jsonata", &json!({}))
                    .map_err(|e| format!("JSONata failed to evaluate the expression: {e}"))?;
            }
            "jsonata:yaml:transform" | "jsonata:json:transform" => {
                let content = self.read(input.need("path")?)?;
                let format = &kind["jsonata:".len()..kind.len() - ":transform".len()];
                self.engine.call::<Value>(
                    "jsonata",
                    &json!({"text": text(&content), "format": format}),
                )?;
            }
            "json:merge" | "merge" => self.merge(kind == "merge", input)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn write(&mut self, path: String, content: String) -> Result<(), String> {
        let executable = matches!(
            self.workspace.get(&path),
            Some(File::Regular {
                executable: true,
                ..
            })
        );
        self.put(
            path,
            File::Regular {
                content: content.into_bytes(),
                executable,
            },
        )
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let inner = workspace::inside(path)?;
        match self.workspace.get(&inner) {
            Some(File::Regular { content, .. }) => Ok(content.clone()),
            Some(File::Link(_)) => Err(format!("{path} is a link, which is not followed")),
            None => Err(format!("the workspace has no file {path}")),
        }
    }

    fn append(&mut self, path: &str, more: &str) -> Result<(), String> {
        let inner = writable(path)?;
        let mut content = match self.workspace.get(&inner) {
            Some(File::Regular { content, .. }) => content.clone(),
            Some(File::Link(_)) => return Err(format!("{path} is a link, which is not followed")),
            None => match inner.rsplit_once('/') {
                Some((parent, _)) if !workspace::is_directory(&self.workspace, parent) => {
                    return Err(format!("the workspace has no directory {parent}"));
                }
                _ => vec![],
            },
        };
        content.extend_from_slice(more.as_bytes());
        self.write(inner, String::from_utf8_lossy(&content).into_owned())
    }

    fn debug(&mut self, input: &Input<'_>) {
        if let Some(message) = input.input["message"].as_str() {
            self.log.push(message.to_owned());
        }
        if !matches!(
            input.input["listWorkspace"],
            Value::Null | Value::Bool(false)
        ) {
            let paths = self.workspace.keys().map(String::as_str);
            self.log.push(format!(
                "Workspace: {}",
                paths.collect::<Vec<_>>().join(", ")
            ));
        }
    }

    /// The address of a `url` input, resolved against the template's own.
    fn address(&self, input: &Input<'_>) -> Result<String, String> {
        crate::location::resolve(input.need("url")?, &self.options.base)
    }

    fn fetch(&mut self, input: &Input<'_>, render: bool) -> Result<Progress, String> {
        let target = writable(input.text("targetPath")?.unwrap_or("./"))?;
        let Some(Supplied::Tree(files)) = self.supplied.take() else {
            return Ok(Progress::Needs(Need::Directory(self.address(input)?)));
        };
        if render {
            self.render_tree(input, &files)?;
        } else {
            for (path, file) in files {
                self.put(under_target(&target, &path), file)?;
            }
        }
        Ok(Progress::Done)
    }

    fn fetch_file(&mut self, input: &Input<'_>, render: bool) -> Result<Progress, String> {
        let target = writable(input.need("targetPath")?)?;
        if render && self.kept(input, &target) {
            return Ok(Progress::Done);
        }
        let Some(Supplied::Tree(mut files)) = self.supplied.take() else {
            return Ok(Progress::Needs(Need::File(self.address(input)?)));
        };
        let Some(File::Regular { content, .. }) = files.remove("") else {
            return Err(format!("{} is not a file", input.need("url")?));
        };
        if render {
            self.render_file(input, &target, &content)?;
        } else {
            let file = File::Regular {
                content,
                executable: false,
            };
            self.put(target, file)?;
        }
        Ok(Progress::Done)
    }

    /// A file that is there already stays, unless the step says `replace`.
    fn kept(&self, input: &Input<'_>, target: &str) -> bool {
        input.input["replace"] != true && workspace::exists(&self.workspace, target)
    }

    fn render_file(
        &mut self,
        input: &Input<'_>,
        target: &str,
        content: &[u8],
    ) -> Result<(), String> {
        if self.kept(input, target) {
            return Ok(());
        }
        self.engine.call::<Value>("files", &json!({}))?;
        let rendered = self.render(&text(content))?;
        self.write(target.to_owned(), rendered)
    }

    fn render(&self, text: &str) -> Result<String, String> {
        // Most files hold no expression, and the engine would return them as they are.
        if !text.contains('{') {
            return Ok(text.to_owned());
        }
        self.engine.call("text", &json!({"text": text}))
    }

    fn render_tree(&mut self, input: &Input<'_>, files: &Tree) -> Result<(), String> {
        let target = writable(input.text("targetPath")?.unwrap_or("./"))?;
        let extension = match &input.input["templateFileExtension"] {
            Value::Null | Value::Bool(false) => None,
            Value::Bool(true) => Some(".njk".to_owned()),
            Value::String(s) if s.is_empty() => None,
            Value::String(s) if s.starts_with('.') => Some(s.clone()),
            Value::String(s) => Some(format!(".{s}")),
            _ => return Err("templateFileExtension must be text or a flag".into()),
        };
        let raw = input.list("copyWithoutTemplating")?;
        if !input.input["copyWithoutRender"].is_null() && raw.is_none() {
            self.warnings.push(format!(
                "step {}: copyWithoutRender does nothing since Backstage removed it, so every file is treated as a template: rename it to copyWithoutTemplating",
                self.steps[self.at].id
            ));
        }
        if extension.is_some() && (raw.is_some() || input.input["cookiecutterCompat"] == true) {
            return Err("templateFileExtension cannot be used with copyWithoutTemplating or cookiecutterCompat".into());
        }
        let raw = self.matching(files, raw.unwrap_or_default(), true)?;
        self.engine.call::<Value>("files", &json!({}))?;
        for (path, file) in files {
            let at = |e: String| format!("template file {path}: {e}");
            let (path, render) = match &extension {
                Some(extension) => match path.strip_suffix(extension.as_str()) {
                    Some(bare) if !bare.is_empty() && !bare.ends_with('/') => (bare, true),
                    _ => (path.as_str(), false),
                },
                None => (path.as_str(), !raw.contains(path)),
            };
            let out = self.render(path).map_err(at)?;
            // A name that renders to nothing is how a template leaves a file out.
            if out.is_empty() || out.ends_with('/') || out.starts_with('/') || out.contains("//") {
                continue;
            }
            let out = workspace::join(&target, &out)
                .filter(|out| target.is_empty() || out.starts_with(&format!("{target}/")))
                .ok_or_else(|| at(format!("its path becomes {out:?}, outside the target")))?;
            if workspace::holds_git(&out) || self.kept(input, &out) {
                continue;
            }
            let written = match file {
                File::Regular {
                    content,
                    executable,
                } if !workspace::is_binary(content) => {
                    let content = text(content);
                    File::Regular {
                        content: if render {
                            self.render(&content).map_err(at)?.into_bytes()
                        } else {
                            content.into_bytes()
                        },
                        executable: *executable,
                    }
                }
                other => other.clone(),
            };
            self.put(out, written)?;
        }
        Ok(())
    }

    /// The files that glob patterns match.
    fn matching(
        &self,
        files: &Tree,
        patterns: Vec<String>,
        dot: bool,
    ) -> Result<Vec<String>, String> {
        if patterns.is_empty() {
            return Ok(vec![]);
        }
        let mut entries: Vec<String> = files.keys().cloned().collect();
        entries.extend(
            workspace::directories(files.keys())
                .iter()
                .map(|d| format!("{d}/")),
        );
        let found: Vec<String> = self.engine.call(
            "glob",
            &json!({"patterns": patterns, "entries": entries, "dot": dot}),
        )?;
        Ok(found.into_iter().filter(|f| !f.ends_with('/')).collect())
    }

    fn delete(&mut self, input: &Input<'_>) -> Result<(), String> {
        for pattern in input.list("files")?.ok_or("files must be a list")? {
            let pattern = workspace::inside(&pattern)?;
            for path in self.matching(&self.workspace, vec![pattern], true)? {
                self.workspace.remove(&path);
            }
        }
        Ok(())
    }

    fn rename(&mut self, input: &Input<'_>) -> Result<(), String> {
        let entries = input.input["files"]
            .as_array()
            .ok_or("files must be a list")?;
        for entry in entries {
            let (Some(from), Some(to)) = (entry["from"].as_str(), entry["to"].as_str()) else {
                return Err("each file must have a from and to property".into());
            };
            let (source, target) = (workspace::inside(from)?, writable(to)?);
            if !workspace::exists(&self.workspace, &source) {
                return Err(format!("the workspace has no {from} to rename"));
            }
            if source == target {
                continue;
            }
            if target.is_empty() || target.starts_with(&format!("{source}/")) || source.is_empty() {
                return Err(format!(
                    "{from} cannot move to {to}, which holds it or is inside it"
                ));
            }
            if workspace::exists(&self.workspace, &target) {
                if entry["overwrite"] != true {
                    return Err(format!("{to} already exists, and overwrite is not set"));
                }
                if source.starts_with(&format!("{target}/")) {
                    return Err(format!("{from} cannot replace the directory that holds it"));
                }
                let inside = format!("{target}/");
                self.workspace
                    .retain(|path, _| *path != target && !path.starts_with(&inside));
            }
            if let Some(file) = self.workspace.remove(&source) {
                self.put(target, file)?;
            } else {
                for (path, file) in workspace::under(&self.workspace, &source) {
                    self.workspace.remove(&format!("{source}/{path}"));
                    self.put(format!("{target}/{path}"), file)?;
                }
            }
        }
        Ok(())
    }

    fn list(&self, input: &Input<'_>) -> Result<(), String> {
        let (mut files, mut folders) = (vec![], vec![]);
        for path in input.list("paths")?.ok_or("paths must be a list")? {
            let inner = workspace::inside(&path)?;
            if !workspace::is_directory(&self.workspace, &inner) {
                return Err(format!("the workspace has no directory {path}"));
            }
            let tree = workspace::under(&self.workspace, &inner);
            let entry = |found: &String| {
                let path = under_target(&inner, found);
                json!({"name": found.rsplit('/').next(), "path": path, "fullPath": format!("{ROOT}/{path}")})
            };
            let wanted = |found: &&String| input.input["recursive"] == true || !found.contains('/');
            files.extend(tree.keys().filter(wanted).map(entry));
            let directories = workspace::directories(tree.keys());
            folders.extend(directories.iter().filter(wanted).map(entry));
        }
        self.emit("files", &json!(files))?;
        self.emit("folders", &json!(folders))
    }

    fn replace(&mut self, input: &Input<'_>) -> Result<(), String> {
        for entry in input.input["files"]
            .as_array()
            .ok_or("files must be a list")?
        {
            let part = |key: &str| entry[key].as_str().filter(|s| !s.is_empty());
            let file = part("file").ok_or("Path to file needs to be defined")?;
            let (Some(find), Some(by)) = (part("find"), part("replaceWith")) else {
                return Err("each file must have a find and replaceWith property".into());
            };
            let pattern = workspace::inside(file)?;
            if workspace::is_directory(&self.workspace, &pattern) {
                continue;
            }
            let dot = entry["includeDotFiles"] == true;
            for path in self.matching(&self.workspace, vec![pattern], dot)? {
                let content = text(&self.read(&path)?);
                let regex = entry["matchRegex"] == true;
                let asked = json!({"text": content, "find": find, "regex": regex, "by": by});
                let replaced: String = self.engine.call("replace", &asked)?;
                self.write(path, replaced)?;
            }
        }
        Ok(())
    }

    /// Merge an object into a JSON file, or with `any` into the YAML or JSON file that is there.
    fn merge(&mut self, any: bool, input: &Input<'_>) -> Result<(), String> {
        for option in ["preserveYamlComments", "matchFileIndent"] {
            if input.input[option] == true {
                return Err(format!("{option} is not supported"));
            }
        }
        let path = writable(input.need("path")?)?;
        let present = self.workspace.contains_key(&path);
        if any && !present {
            return Err(format!("The file {path} does not exist."));
        }
        let mut asked = json!({"space": 2});
        if present {
            asked["text"] = json!(text(&self.read(&path)?));
        }
        let merger = match path.rsplit_once('.').map(|(_, extension)| extension) {
            Some("yaml" | "yml") if any => "mergeYaml",
            Some("json") => "mergeJson",
            _ if any => return Ok(()),
            _ => "mergeJson",
        };
        let merged: String = self.engine.call(merger, &asked)?;
        self.emit("path", &json!(format!("{ROOT}/{path}")))?;
        self.write(path, merged)
    }

    fn catalog(&mut self, input: &Input<'_>) -> Result<Progress, String> {
        let one = input.text("entityRef")?.filter(|r| !r.is_empty());
        let many = input.list("entityRefs")?;
        let optional = input.input["optional"] == true;
        if one.is_none() && many.is_none() {
            return if optional {
                Ok(Progress::Done)
            } else {
                Err("Missing entity reference or references".into())
            };
        }
        let asked: Vec<String> = one
            .map(str::to_owned)
            .into_iter()
            .chain(many.clone().into_iter().flatten())
            .collect();
        let kind = input.text("defaultKind")?;
        let namespace = input.text("defaultNamespace")?;
        let references = asked
            .iter()
            .map(|r| publish::entity_ref(r, kind, namespace))
            .collect::<Result<Vec<_>, _>>()?;
        let Some(Supplied::Entities(found)) = self.supplied.take() else {
            return Ok(Progress::Needs(Need::Entities(references)));
        };
        if found.len() != asked.len() {
            return Err("the catalog did not answer for every entity".into());
        }
        if let Some((name, _)) = asked.iter().zip(&found).find(|(_, e)| e.is_null())
            && !optional
        {
            return Err(format!("Entity {name} not found"));
        }
        let mut found = found.into_iter();
        if one.is_some() {
            self.emit("entity", &found.next().unwrap_or_default())?;
        }
        if many.is_some() {
            self.emit("entities", &found.collect::<Vec<_>>().into())?;
        }
        Ok(Progress::Done)
    }

    /// Say where the catalog file is, and which entity it declares when this run published it. The
    /// portal's own connectors read the file, so nothing is registered.
    fn register(&mut self, input: &Input<'_>) -> Result<(), String> {
        let address = match input.text("catalogInfoUrl")? {
            Some(url) => url.to_owned(),
            None => {
                let base = input.need("repoContentsUrl")?;
                let host = url::Url::parse(base)
                    .ok()
                    .map(|u| u[url::Position::BeforeHost..url::Position::AfterPort].to_owned());
                let kind = host.and_then(|h| self.options.hosts.get(&h));
                let kind = kind.ok_or(format!("No integration found for host {base}"))?;
                let path = input
                    .text("catalogInfoPath")?
                    .unwrap_or("/catalog-info.yaml");
                let address = crate::location::resolve(path, base)?;
                match kind.as_str() {
                    "github" => address.replacen("/blob/", "/tree/", 1),
                    _ => address,
                }
            }
        };
        let found = publish::entities(&self.engine, &self.published, &address)?;
        let every = input.action.ends_with("multiple");
        if every && !found.is_empty() {
            let references: Vec<String> = found.iter().map(publish::Declared::reference).collect();
            self.emit("entityRefs", &json!(references))?;
        }
        if let Some(entity) = publish::primary(&found) {
            self.emit("entityRef", &json!(entity.reference()))?;
        }
        self.emit("catalogInfoUrl", &json!(address))
    }

    /// A step that changes something outside: hand it over, then keep its outputs.
    fn operate(&mut self, input: &Input<'_>) -> Result<Progress, String> {
        let files = publish::files(&self.workspace, input.action, input.input)?;
        let Some(Supplied::Outputs(outputs)) = self.supplied.take() else {
            self.commits += usize::from(files.is_some());
            if self.commits > MAX_COMMITS {
                return Err(format!(
                    "the template publishes files more than {MAX_COMMITS} times"
                ));
            }
            return Ok(Progress::Needs(Need::Operation(Operation {
                step: self.steps[self.at].id.clone(),
                action: input.action.to_owned(),
                input: input.input.clone(),
                files,
            })));
        };
        for (name, value) in &outputs {
            self.emit(name, value)?;
        }
        if let Some(files) = files {
            self.published
                .extend(publish::Published::new(input.input, &outputs, files));
        }
        Ok(Progress::Done)
    }
}

fn text(content: &[u8]) -> String {
    String::from_utf8_lossy(content).into_owned()
}

fn under_target(target: &str, path: &str) -> String {
    if target.is_empty() {
        path.to_owned()
    } else {
        format!("{target}/{path}")
    }
}

/// A path that a step writes to.
fn writable(path: &str) -> Result<String, String> {
    let inner = workspace::inside(path)?;
    if workspace::holds_git(&inner) {
        return Err(format!("{path} is in a .git directory"));
    }
    Ok(inner)
}

/// The rendered input of one step.
struct Input<'a> {
    action: &'a str,
    input: &'a Value,
}

impl<'a> Input<'a> {
    fn text(&self, key: &str) -> Result<Option<&'a str>, String> {
        match &self.input[key] {
            Value::Null => Ok(None),
            Value::String(s) => Ok(Some(s)),
            other => Err(format!("{} needs text in {key}, got {other}", self.action)),
        }
    }

    fn need(&self, key: &str) -> Result<&'a str, String> {
        self.text(key)?
            .ok_or_else(|| format!("{} needs {key}", self.action))
    }

    fn list(&self, key: &str) -> Result<Option<Vec<String>>, String> {
        let bad = || format!("{} needs a list of texts in {key}", self.action);
        match &self.input[key] {
            Value::Null => Ok(None),
            Value::Array(items) => items
                .iter()
                .map(|i| i.as_str().map(str::to_owned).ok_or_else(bad))
                .collect::<Result<_, _>>()
                .map(Some),
            _ => Err(bad()),
        }
    }

    /// How long `debug:wait` or Roadie's sleep waits.
    fn wait(&self) -> Result<std::time::Duration, String> {
        const LONGEST: f64 = 600.0;
        let units = [
            ("minutes", 60.0),
            ("seconds", 1.0),
            ("milliseconds", 0.001),
            ("amount", 1.0),
        ];
        let seconds: f64 = units
            .iter()
            .map(|(unit, factor)| self.input[unit].as_f64().unwrap_or(0.0) * factor)
            .sum();
        if !(0.0..=LONGEST).contains(&seconds) {
            return Err("a step can wait at most 10 minutes".into());
        }
        Ok(std::time::Duration::from_secs_f64(seconds))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bare(workspace: Tree) -> Run {
        Run {
            engine: Engine::new(&BTreeMap::new(), 0, 0).unwrap(),
            options: Options::default(),
            source: String::new(),
            steps: vec![],
            workspace,
            log: vec![],
            warnings: vec![],
            published: vec![],
            at: 0,
            iterations: None,
            iteration: 0,
            supplied: None,
            error: None,
            output: None,
            held: 0,
            repeated: 0,
            commits: 0,
        }
    }

    fn rename(run: &mut Run, files: Value) -> Result<(), String> {
        let input = json!({ "files": files });
        run.rename(&Input {
            action: "fs:rename",
            input: &input,
        })
    }

    #[test]
    fn a_rename_over_an_existing_file_needs_overwrite() {
        let mut ws = Tree::new();
        ws.insert("from.txt".into(), File::text("AAA")); // 3 bytes
        ws.insert("to.txt".into(), File::text("BB")); // 2 bytes
        let mut run = bare(ws);

        // Without overwrite the rename is refused and nothing moves.
        let refused = rename(&mut run, json!([{"from": "from.txt", "to": "to.txt"}]));
        assert!(
            refused.unwrap_err().contains("already exists"),
            "a rename onto an existing file must be refused without overwrite"
        );
        assert_eq!(run.workspace["from.txt"].size(), 3);
        assert_eq!(run.workspace["to.txt"].size(), 2);

        // With overwrite the source replaces the target and the source is gone.
        rename(
            &mut run,
            json!([{"from": "from.txt", "to": "to.txt", "overwrite": true}]),
        )
        .unwrap();
        assert!(!run.workspace.contains_key("from.txt"));
        assert_eq!(run.workspace["to.txt"].size(), 3);
    }

    #[test]
    fn a_step_cannot_write_into_a_git_directory_or_out_of_the_workspace() {
        // The target folder of any write stays inside the workspace and never touches .git,
        // so a template cannot plant a hook or escape the checkout.
        assert!(
            writable("project/.git/hooks/pre-commit")
                .unwrap_err()
                .contains(".git")
        );
        assert!(writable("../outside").is_err());
        assert_eq!(writable("app/src/main.rs").unwrap(), "app/src/main.rs");
    }
}
