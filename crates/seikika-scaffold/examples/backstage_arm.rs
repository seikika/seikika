//! The Seikika arm of `experiments/backstage-templates`: run each template that Backstage ran, with the
//! same answers, and write what it did in the same form for `compare.mjs`.
//!
//! `backstage_arm --backstage DIR --src DIR --corpus FILE --half dev --out DIR [--id ID] [--engine-only]`
//!
//! Actions outside the workspace are recorded, as in the Backstage arm. One that no Seikika connector
//! runs makes the case `unsupported`, and so does a step that `seikika template import` calls that.
//! An operator is taken to have given the connector access to the services that the steps change.
//! `--engine-only` answers for those too, to compare the rest.

use seikika_scaffold::run::Outputs;
use seikika_scaffold::{Change, File, Need, Options, Run, State, Tree, publish, run, workspace};
use serde::Deserialize;
use serde_json::value::RawValue;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const TASK: &str = "00000000-0000-4000-8000-000000000001";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Case {
    id: String,
    set: String,
    half: String,
    repo: String,
    #[serde(rename = "ref")]
    reference: String,
    path: String,
    doc: usize,
    status: String,
    inputs: Option<Box<RawValue>>,
    #[serde(default)]
    secrets: Value,
    integrations: Vec<Integration>,
    template_info: Option<TemplateInfo>,
}

#[derive(Deserialize)]
struct Integration {
    host: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplateInfo {
    entity_ref: String,
    base_url: String,
}

struct Arm {
    backstage: PathBuf,
    sources: BTreeMap<String, PathBuf>,
    out: PathBuf,
    engine_only: bool,
}

fn git(directory: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("git")
        .args(["-c", "safe.directory=*", "-c", "protocol.allow=never", "-C"])
        .arg(directory)
        .args(args)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", "/nonexistent")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

/// A read from another host than GitHub, which the connector does not serve.
/// Whether a connector carries out this action itself.
fn runs(action: &str) -> bool {
    let known: [&[&str]; 5] = [
        &publish::GITHUB,
        &publish::GITLAB,
        &publish::GITEA,
        &publish::ARGO_CD,
        &publish::KUBERNETES,
    ];
    known.iter().any(|actions| actions.contains(&action))
}

/// The steps that the import calls unsupported, and why.
fn refused(text: &str, case: &Case) -> Vec<(String, String)> {
    let import = run::Import {
        repository: case.repo.clone(),
        reference: "main".into(),
        host: "github.com".into(),
        kind: "github".into(),
        org: case.repo.split('/').next().unwrap_or_default().to_owned(),
        connector: "github".into(),
        template_kind: "SoftwareTemplate".into(),
        kinds: vec![],
        portal: Value::Null,
    };
    // Picks the document of a file that holds several.
    let text = run::include(text, Some(case.doc), &BTreeMap::new());
    let text = text.unwrap_or_default();
    let Ok(imported) = run::import(&[(case.path.clone(), text)], &import) else {
        return vec![];
    };
    let notes = imported.templates.into_iter().flat_map(|t| t.notes);
    let notes = notes.filter(|note| note.level == "unsupported");
    notes.map(|note| (note.at, note.message)).collect()
}

fn elsewhere(url: &str) -> Option<String> {
    let host = url.split('/').nth(2).unwrap_or_default();
    (host != "github.com").then(|| format!("fetch from {host}"))
}

/// Files of `git archive`, by path.
fn untar(archive: &[u8]) -> Result<Tree, String> {
    let mut tree = Tree::new();
    let mut archive = tar::Archive::new(archive);
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        let kind = entry.header().entry_type();
        if kind.is_symlink() {
            let to = entry.link_name_bytes().unwrap_or_default();
            tree.insert(path, File::Link(String::from_utf8_lossy(&to).into_owned()));
        } else if kind.is_file() {
            let executable = entry.header().mode().is_ok_and(|mode| mode & 0o111 != 0);
            let mut content = vec![];
            std::io::Read::read_to_end(&mut entry, &mut content).map_err(|e| e.to_string())?;
            tree.insert(
                path,
                File::Regular {
                    content,
                    executable,
                },
            );
        }
    }
    Ok(tree)
}

impl Arm {
    fn source(&self, address: &str) -> Result<(&Path, String), String> {
        let at = seikika_scaffold::location::Location::parse(address)?;
        let name = format!("{}__{}", at.owner, at.repository).to_lowercase();
        let directory = self.sources.get(&name).filter(|_| at.host == "github.com");
        let directory = directory.ok_or_else(|| format!("needs-source: {address}"))?;
        Ok((directory, at.path.trim_end_matches('/').to_owned()))
    }

    fn directory(&self, address: &str) -> Result<Tree, String> {
        let (directory, path) = self.source(address)?;
        if path.is_empty() {
            return untar(&git(directory, &["archive", "--format=tar", "HEAD"])?);
        }
        let of = format!("HEAD:{path}");
        match git(directory, &["cat-file", "-t", &of]) {
            Ok(kind) if kind.starts_with(b"tree") => {}
            _ => return Ok(Tree::new()),
        }
        let only = format!(":(literal){path}");
        let whole = git(directory, &["archive", "--format=tar", "HEAD", "--", &only]);
        match whole {
            Ok(archive) => Ok(workspace::under(&untar(&archive)?, &path)),
            Err(_) => untar(&git(directory, &["archive", "--format=tar", &of])?),
        }
    }

    fn file(&self, address: &str) -> Result<Tree, String> {
        let (directory, path) = self.source(address)?;
        let content = git(directory, &["cat-file", "blob", &format!("HEAD:{path}")])?;
        let file = File::Regular {
            content,
            executable: false,
        };
        Ok(Tree::from([(String::new(), file)]))
    }

    fn entry(&self, path: &str, file: &File) -> Value {
        match file {
            File::Link(to) => json!({"path": path, "link": to}),
            File::Regular {
                content,
                executable,
            } => {
                let hash = Sha256::digest(content);
                let hash: String = hash.iter().map(|b| format!("{b:02x}")).collect();
                let to = self.out.join("contents").join(&hash);
                if !to.exists() {
                    std::fs::write(to, content).expect("write a content");
                }
                let mode = if *executable { "755" } else { "644" };
                json!({"path": path, "mode": mode, "sha256": hash, "bytes": content.len()})
            }
        }
    }

    fn change(&self, path: &str, change: &Change) -> Value {
        match change {
            Change::Write(file) => self.entry(path, file),
            Change::Delete => json!({"path": path, "deleted": true}),
        }
    }

    fn run(&self, case: &Case) -> Result<Value, String> {
        let base = json!({"id": case.id, "set": case.set, "half": case.half, "repo": case.repo});
        let failed = |status: &str, error: &str| {
            let mut result = base.clone();
            result["status"] = json!(status);
            result["error"] = json!(error);
            result
        };
        let Some(inputs) = &case.inputs else {
            return Ok(failed("not-run", "Backstage was given no answers"));
        };
        let address = format!(
            "https://github.com/{}/blob/{}/{}",
            case.repo, case.reference, case.path
        );
        let text = match self.file(&address)?.remove("") {
            Some(File::Regular { content, .. }) => String::from_utf8_lossy(&content).into_owned(),
            _ => return Err("the template is not a file".into()),
        };
        let mut files = BTreeMap::new();
        let included = seikika_scaffold::run::includes(&text, Some(case.doc));
        for written in included.unwrap_or_default() {
            let at = seikika_scaffold::location::resolve(&written, &address)?;
            if let Some(File::Regular { content, .. }) = self.file(&at)?.remove("") {
                files.insert(written, String::from_utf8_lossy(&content).into_owned());
            }
        }
        let text = if files.is_empty() {
            text
        } else {
            seikika_scaffold::run::include(&text, Some(case.doc), &files)?
        };
        let refused = match self.engine_only {
            true => vec![],
            false => refused(&text, case),
        };
        let info = case.template_info.as_ref();
        let options = Options {
            base: info.map_or(address, |i| i.base_url.clone()),
            source: info.map(|i| i.entity_ref.clone()),
            parameters: inputs.get().to_owned(),
            user: json!({"entity": person(), "ref": "user:default/ann"}),
            secrets: case.secrets.clone(),
            environment: None,
            task: TASK.into(),
            hosts: case
                .integrations
                .iter()
                .map(|i| (i.host.clone(), i.kind.clone()))
                .collect(),
            seed: 0,
            // `NOW` in `world.mjs`.
            now: 1_768_478_400_000,
        };
        let mut run = match Run::start(&text, Some(case.doc), options) {
            Ok(run) => run,
            Err(e) => return Ok(failed("refused", &e)),
        };
        let mut sent = vec![];
        let mut unsupported = std::collections::BTreeSet::new();
        loop {
            match run.need() {
                Need::Finished => break,
                Need::Wait(_) => {}
                Need::Directory(url) => {
                    unsupported.extend(elsewhere(&url));
                    match self.directory(&url) {
                        Ok(tree) => run.tree(tree),
                        Err(e) => run.fail(&e),
                    }
                }
                Need::File(url) => {
                    unsupported.extend(elsewhere(&url));
                    match self.file(&url) {
                        Ok(tree) => run.tree(tree),
                        Err(e) => run.fail(&e),
                    }
                }
                Need::Entities(references) => {
                    // It needs a catalog in the connector's settings.
                    unsupported.insert("catalog:fetch".into());
                    run.entities(references.iter().map(|r| entity(r)).collect());
                }
                Need::Operation(operation) => {
                    if !runs(&operation.action) {
                        unsupported.insert(operation.action.clone());
                    }
                    let at = |step: &String| *step == operation.step || *step == operation.action;
                    let steps = refused.iter().filter(|(step, _)| at(step));
                    unsupported.extend(steps.map(|(step, why)| format!("{step} {why}")));
                    match outputs(&operation.action, &operation.input, case) {
                        Ok(found) => run.done(found),
                        Err(e) => run.fail(&e),
                    }
                    sent.push(operation);
                }
            }
        }
        if !self.engine_only && !unsupported.is_empty() {
            let mut result = failed("unsupported", "");
            result["reasons"] = json!(unsupported);
            return Ok(result);
        }
        let mut sent = sent.into_iter().peekable();
        let mut operations = vec![];
        for step in &run.steps {
            for input in &step.inputs {
                let mut operation = json!({"step": step.id, "action": step.action, "input": input});
                if let Some(o) = sent.next_if(|o| o.step == step.id && o.input == *input) {
                    if let Some(files) = &o.files {
                        let files = files.iter().map(|(path, c)| self.change(path, c));
                        operation["files"] = files.collect();
                    }
                } else if !step.action.starts_with("catalog:") || step.action == "catalog:write" {
                    continue;
                }
                operations.push(operation);
            }
        }
        let steps: Value = run
            .steps
            .iter()
            .map(|s| {
                let state = match s.state {
                    State::Run => "run",
                    State::Skipped => "skipped",
                    State::Failed => "failed",
                    State::NotReached => "not-reached",
                };
                json!({"id": s.id, "action": s.action, "status": state, "input": s.inputs})
            })
            .collect();
        let mut result = match run.outcome() {
            Ok(output) => {
                let mut result = failed("ok", "");
                result["output"] = output.clone();
                result
            }
            Err(e) => failed("failed", e),
        };
        result["steps"] = steps;
        result["operations"] = json!(operations);
        result["warnings"] = json!(run.warnings);
        let result = result.to_string();
        let result = result.replace(seikika_scaffold::run::ROOT, "<workspace>");
        let mut result: Value = serde_json::from_str(&result).map_err(|e| e.to_string())?;
        let files = run
            .workspace
            .iter()
            .filter(|(p, _)| !workspace::holds_git(p));
        result["workspace"] = files.map(|(path, file)| self.entry(path, file)).collect();
        Ok(result)
    }

    fn case(&self, name: &str) -> Result<(), String> {
        let text = std::fs::read_to_string(self.backstage.join("cases").join(name))
            .map_err(|e| e.to_string())?;
        let case: Case = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        if ["needs-source", "inputs-failed", "harness", "not-run"].contains(&case.status.as_str()) {
            return Ok(());
        }
        let result = self.run(&case)?;
        std::fs::write(self.out.join("cases").join(name), format!("{result:#}\n"))
            .map_err(|e| e.to_string())
    }
}

/// `USER` in `world.mjs`.
fn person() -> Value {
    json!({
        "apiVersion": "backstage.io/v1alpha1", "kind": "User",
        "metadata": {"name": "ann", "namespace": "default"},
        "spec": {"profile": {"displayName": "Ann Lee", "email": "ann@acme.example"},
                 "memberOf": ["group:default/platform"]},
    })
}

/// `entityByRef` in `world.mjs`.
fn entity(reference: &str) -> Value {
    if reference == "user:default/ann" {
        return person();
    }
    let (kind, rest) = reference.split_once(':').unwrap_or_default();
    let (namespace, name) = rest.split_once('/').unwrap_or_default();
    let profile = json!({"displayName": name, "email": format!("{name}@acme.example")});
    let spec = match kind {
        "user" => json!({"memberOf": ["group:default/platform"], "profile": profile}),
        "group" => json!({"type": "team", "children": [], "profile": profile}),
        _ => json!({"type": "service", "lifecycle": "production",
                    "owner": "group:default/platform", "system": "sample"}),
    };
    let mut proper = kind.to_owned();
    if kind == "api" {
        proper = "API".into();
    } else if let Some(first) = proper.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    json!({
        "apiVersion": "backstage.io/v1alpha1", "kind": proper,
        "metadata": {
            "name": name, "namespace": namespace, "title": name,
            "description": format!("The {name} {kind}"), "tags": ["java"],
            "annotations": {
                "github.com/project-slug": format!("acme/{name}"),
                "backstage.io/source-location": format!("url:https://github.com/acme/{name}/"),
            },
        },
        "spec": spec,
    })
}

/// What each action returns after a first successful run. Those that Seikika runs answer from the
/// product's own prediction, and the others as in `outside.mjs`.
fn outputs(action: &str, input: &Value, case: &Case) -> Result<Outputs, String> {
    if publish::GITHUB.contains(&action) {
        return publish::predict(action, input);
    }
    let target = || {
        let url = format!("https://{}", input["repoUrl"].as_str().unwrap_or_default());
        let url = url::Url::parse(&url).map_err(|e| e.to_string())?;
        let host = url[url::Position::BeforeHost..url::Position::AfterPort].to_owned();
        if !case.integrations.iter().any(|i| i.host == host) {
            return Err(format!("no integration for host {host}"));
        }
        let parts: BTreeMap<String, String> = url.query_pairs().into_owned().collect();
        Ok((host, move |k: &str| {
            parts.get(k).cloned().unwrap_or_default()
        }))
    };
    let commit = publish::UNKNOWN_COMMIT;
    let branch = |otherwise| input["defaultBranch"].as_str().unwrap_or(otherwise);
    let project = || {
        let (host, part) = target()?;
        let id = match part("project") {
            p if p.is_empty() => format!("{}/{}", part("owner"), part("repo")),
            p => p,
        };
        Ok::<_, String>((format!("https://{host}/{id}"), id))
    };
    let found = match action {
        "http:backstage:request" => {
            let found = [
                ("code", json!(200)),
                ("headers", json!({})),
                ("body", json!({})),
            ];
            return Ok(found.map(|(k, v)| (k.to_owned(), v)).into());
        }
        "publish:gitlab" => {
            let (web, _) = project()?;
            let contents = format!("{web}/-/blob/{}", branch("master"));
            let mut out = json!({"remoteUrl": web, "repoContentsUrl": contents, "projectId": 1, "created": true});
            if input["sourcePath"] != false {
                out["commitHash"] = json!(commit);
            }
            out
        }
        "publish:gitlab:merge-request" => {
            let (web, id) = project()?;
            let into = input["targetBranchName"].as_str().filter(|b| !b.is_empty());
            json!({"projectid": id, "projectPath": id, "targetBranchName": into.unwrap_or("main"),
                   "mergeRequestUrl": format!("{web}/-/merge_requests/1")})
        }
        "gitlab:repo:push" => {
            let (_, id) = project()?;
            json!({"projectid": id, "projectPath": id, "commitHash": commit})
        }
        "publish:gitea" => {
            let (host, part) = target()?;
            // The real action writes a missing owner like this.
            let owner = Some(part("owner")).filter(|o| !o.is_empty());
            let web = format!(
                "https://{host}/{}/{}",
                owner.as_deref().unwrap_or("undefined"),
                part("repo")
            );
            json!({"remoteUrl": format!("{web}.git"), "commitHash": commit,
                   "repoContentsUrl": format!("{web}/src/branch/{}/", branch("main"))})
        }
        "publish:azure" => {
            let (host, part) = target()?;
            let web = format!(
                "https://{host}/{}/{}/_git/{}",
                part("organization"),
                part("project").replace(' ', "%20"),
                part("repo")
            );
            json!({"remoteUrl": web, "commitHash": commit, "repoContentsUrl": web,
                   "repositoryId": "00000000-0000-4000-8000-000000000002"})
        }
        "publish:bitbucketCloud" => {
            let (host, part) = target()?;
            let web = format!("https://{host}/{}/{}", part("workspace"), part("repo"));
            json!({"remoteUrl": format!("{web}.git"), "commitHash": commit,
                   "repoContentsUrl": format!("{web}/src/{}", branch("master"))})
        }
        "publish:bitbucketServer" => {
            let (host, part) = target()?;
            let (project, repo) = (part("project"), part("repo"));
            json!({"remoteUrl": format!("https://{host}/scm/{project}/{repo}.git"), "commitHash": commit,
                   "repoContentsUrl": format!("https://{host}/projects/{project}/repos/{repo}/browse")})
        }
        _ => json!({}),
    };
    Ok(found
        .as_object()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .collect())
}

fn main() {
    let mut options = BTreeMap::new();
    let mut args = std::env::args().skip(1);
    while let Some(name) = args.next() {
        if name == "--engine-only" {
            options.insert(name, String::new());
        } else {
            let value = args
                .next()
                .unwrap_or_else(|| panic!("{name} needs a value"));
            options.insert(name, value);
        }
    }
    let option = |name: &str| {
        options
            .get(name)
            .unwrap_or_else(|| panic!("{name} is missing"))
    };
    let sources = std::fs::read_dir(option("--src")).expect("--src is a directory");
    let arm = Arm {
        backstage: option("--backstage").into(),
        out: option("--out").into(),
        engine_only: options.contains_key("--engine-only"),
        sources: sources
            .flatten()
            .map(|e| (e.file_name().to_string_lossy().to_lowercase(), e.path()))
            .collect(),
    };
    std::fs::create_dir_all(arm.out.join("cases")).expect("create the results");
    std::fs::create_dir_all(arm.out.join("contents")).expect("create the contents");
    let corpus = std::fs::read_to_string(option("--corpus")).expect("read the corpus");
    let corpus: Vec<Value> = serde_json::from_str(&corpus).expect("the corpus is a list");
    let half = option("--half");
    let names: Vec<String> = corpus
        .iter()
        .filter(|t| t["half"] == **half && options.get("--id").is_none_or(|id| t["id"] == **id))
        .filter_map(|t| t["id"].as_str())
        .flat_map(|id| ["minimal", "full"].map(|set| format!("{id}.{set}.json")))
        .collect();
    let next = AtomicUsize::new(0);
    let failures = Mutex::new(vec![]);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, usize::from) {
            scope.spawn(|| {
                while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(e) = arm.case(name) {
                        failures
                            .lock()
                            .expect("no thread panicked")
                            .push(format!("{name}: {e}"));
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().expect("no thread panicked");
    println!("{} cases, {} not written", names.len(), failures.len());
    failures.iter().for_each(|f| println!("  {f}"));
}
