//! Run a Backstage software template as a previewed and approved action.
//!
//! An entry of `templates` with a `template` field names a Backstage template file, which stays as it
//! is: `{"repository": "acme/software-templates", "ref": "main", "template": "node/template.yaml"}`.
//! `seikika-scaffold` runs its steps in memory. This module reads what they fetch, and carries out
//! what they publish (`steps`).
//!
//! A preview goes through the whole template with predicted outputs, and lists every change. Its plan
//! pins the commits that were read, the clock and the random choices. A run goes through the template
//! once more with those, compares the changes to the confirmed ones, and only then makes them.

use super::GitHub;
use super::requests::{self, Endpoint};
use super::steps::{self, Made};
use super::templates::{self, valid_name, valid_path, valid_ref};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use futures_util::stream::{self, StreamExt, TryStreamExt};
use seikika_connect::sdk::{Hidden, Out};
use seikika_scaffold::location::{self, Location};
use seikika_scaffold::run::{self, Answers};
use seikika_scaffold::{File, Need, Operation, Options, Run, Tree, workspace};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The limits of one template run.
const MAX_FILES: usize = 1000;
const MAX_BYTES: u64 = 20 * 1024 * 1024;
/// How many files are read from GitHub at once.
const AT_ONCE: usize = 8;
/// A run has ten minutes, and needs some of them for its requests.
const MAX_WAIT: Duration = Duration::from_secs(300);

/// One entry of `templates` that names a Backstage template file.
#[derive(Debug, Clone, PartialEq)]
pub struct SoftwareTemplate {
    pub repository: String,
    pub reference: String,
    /// The path of the template file in the repository.
    pub file: String,
    /// The repositories its steps can read besides its own: `owner/name` or `owner/*`.
    sources: Vec<String>,
    /// The accounts its steps can change besides the connector's `org`.
    pub owners: Vec<String>,
    /// What each action that this connector does not know does instead.
    pub actions: BTreeMap<String, Stand>,
    /// What `secrets.NAME` reads in a step.
    secrets: Map<String, Value>,
    /// Where the web requests of its steps go.
    pub endpoints: Vec<Endpoint>,
}

impl SoftwareTemplate {
    /// Keep the values of the secrets out of what people see.
    fn hide(&self, out: &mut Out) {
        let own = self.secrets.values().filter_map(Value::as_str);
        let carried = self.endpoints.iter().flat_map(Endpoint::secrets);
        own.chain(carried).for_each(|s| out.hide(s));
    }

    /// `value` with `***` for each secret that the template was given.
    pub fn without_secrets(&self, value: &Value) -> Value {
        let mut hidden = Hidden::default();
        let secrets = self.secrets.values().filter_map(Value::as_str);
        secrets.for_each(|s| hidden.add(s));
        let mut shown = value.clone();
        hidden.clear_in(&mut shown);
        shown
    }
}

/// What stands in for a template action that this connector does not know.
#[derive(Debug, Clone, PartialEq)]
pub enum Stand {
    /// The step does nothing.
    Skip,
    /// The step starts a GitHub Actions workflow with its input.
    Workflow {
        repository: String,
        workflow: String,
        reference: String,
    },
}

/// Why the template cannot run: something to fix, or a failed request.
pub enum Stop {
    Blocked(Vec<String>),
    Failed(String),
}

impl Stop {
    fn message(self) -> String {
        match self {
            Stop::Failed(why) => why,
            Stop::Blocked(why) => why.join("; "),
        }
    }
}

impl From<String> for Stop {
    fn from(message: String) -> Self {
        Stop::Failed(message)
    }
}

/// Read one entry of `templates` in the settings.
pub fn parse(action: &str, entry: &Value) -> Result<SoftwareTemplate, String> {
    let at = format!("templates.{action}");
    let fields = entry.as_object().ok_or(format!("{at} must be an object"))?;
    let known = [
        "repository",
        "ref",
        "template",
        "sources",
        "owners",
        "actions",
        "secrets",
        "endpoints",
    ];
    templates::only(&at, fields, &known)?;
    let text = |key: &str, valid: &dyn Fn(&str) -> bool, what: &str| {
        let found = entry[key].as_str().filter(|s| valid(s));
        found
            .map(str::to_owned)
            .ok_or(format!("{at}.{key} must {what}"))
    };
    let list = |key: &str, valid: &dyn Fn(&str) -> bool, what: &str| match &entry[key] {
        Value::Null => Ok(vec![]),
        Value::Array(items) => items
            .iter()
            .map(|i| i.as_str().filter(|s| valid(s)).map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .ok_or(format!("{at}.{key} must list {what}")),
        _ => Err(format!("{at}.{key} must list {what}")),
    };
    let object = |key: &str| match &entry[key] {
        Value::Null => Ok(Map::new()),
        Value::Object(m) => Ok(m.clone()),
        _ => Err(format!("{at}.{key} must be an object")),
    };
    let source = |s: &str| {
        s.split_once('/')
            .is_some_and(|(owner, name)| valid_name(owner) && (name == "*" || valid_name(name)))
    };
    let actions = object("actions")?
        .iter()
        .map(|(name, stand)| {
            let stand = stand_in(stand).ok_or(format!(
                "{at}.actions.{name} must be \"skip\" or {{\"workflow\": \"owner/repository/.github/workflows/file.yml@ref\"}}"
            ))?;
            Ok((name.clone(), stand))
        })
        .collect::<Result<_, String>>()?;
    let secrets = object("secrets")?;
    if let Some((name, _)) = secrets.iter().find(|(_, v)| !v.is_string()) {
        return Err(format!("{at}.secrets.{name} must be a string"));
    }
    Ok(SoftwareTemplate {
        repository: text("repository", &templates::valid_slug, "be owner/name")?,
        reference: text("ref", &valid_ref, "name a branch, tag or commit")?,
        file: text("template", &valid_path, "be the path of a template file")?,
        sources: list("sources", &source, "repositories as owner/name or owner/*")?,
        owners: list("owners", &valid_name, "organizations")?,
        actions,
        secrets,
        endpoints: requests::endpoints(&format!("{at}.endpoints"), &object("endpoints")?)?,
    })
}

fn stand_in(value: &Value) -> Option<Stand> {
    if value == "skip" {
        return Some(Stand::Skip);
    }
    let fields = value.as_object().filter(|m| m.len() == 1)?;
    let (path, reference) = fields.get("workflow")?.as_str()?.rsplit_once('@')?;
    let (repository, workflow) = path.split_once("/.github/workflows/")?;
    let ok = templates::valid_slug(repository) && valid_name(workflow) && valid_ref(reference);
    ok.then(|| Stand::Workflow {
        repository: repository.into(),
        workflow: workflow.into(),
        reference: reference.into(),
    })
}

/// What a preview decided, so that the run decides the same.
struct Pins {
    /// The commit that `owner/name@ref` was read at.
    commits: BTreeMap<String, String>,
    seed: u32,
    now: u64,
    /// What a template reads as the id of its task: the request, not the run.
    task: String,
    /// True for a run: it reads nothing that its preview did not read.
    fixed: bool,
}

impl Pins {
    /// The same request previews the same, or its confirmation would not hold: Seikika asks for
    /// the preview again when the request is sent and when it is approved. So the seed comes from
    /// the request, and the clock stands still for the day.
    fn of(action: &str, command: &Value) -> Pins {
        const DAY: u64 = 24 * 60 * 60;
        let request = json!([action, command["inputs"], command["identity"]["principal"]]);
        let hash = Sha256::digest(request.to_string());
        // Zero means no randomness at all.
        let seed = hash.iter().take(4).fold(0, |n, b| (n << 8) | u32::from(*b)) | 1;
        let today = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |now| now.as_secs() / DAY * DAY * 1000);
        Pins {
            commits: BTreeMap::new(),
            seed,
            // Two requests on a day should not share a name that is made from the time.
            now: today + u64::from(seed % 60_000),
            task: hash.iter().take(16).map(|b| format!("{b:02x}")).collect(),
            fixed: false,
        }
    }

    /// The pins of the request that `command` runs, with the commits that its preview read.
    fn previewed(action: &str, command: &Value) -> Option<Pins> {
        let commits = command["plan"]["commits"].as_object()?.iter();
        let commits = commits.map(|(at, commit)| Some((at.clone(), commit.as_str()?.to_owned())));
        Some(Pins {
            commits: commits.collect::<Option<_>>()?,
            fixed: true,
            ..Pins::of(action, command)
        })
    }
}

/// The listing of a repository at a commit.
type Listing = BTreeMap<String, Value>;

/// Reads of the source host that one run repeats.
#[derive(Default)]
struct Read {
    listings: BTreeMap<String, Listing>,
    files: usize,
    bytes: u64,
}

/// One pass through a template.
struct Pass {
    /// The template file.
    text: String,
    run: Run,
    made: Made,
    commit: String,
    values: Map<String, Value>,
}

/// The person's name in the portal, in the form that a template reads.
fn person(principal: &str) -> Value {
    let name = principal.rsplit([':', '/']).next().unwrap_or(principal);
    json!({
        "ref": format!("user:default/{name}"),
        "entity": {
            "apiVersion": "backstage.io/v1alpha1", "kind": "User",
            "metadata": {"name": name, "namespace": "default"},
            "spec": {"profile": {"displayName": name}, "memberOf": []},
        },
    })
}

fn digest(effects: &[Value]) -> String {
    let hash = Sha256::digest(json!(effects).to_string());
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// What the answers break in the template's own form.
fn invalid(answers: &Answers) -> Result<Vec<String>, String> {
    let values: Value = serde_json::from_str(&answers.parameters).map_err(|e| e.to_string())?;
    let mut found = vec![];
    for section in &answers.sections {
        let schema = jsonschema::draft7::new(section)
            .map_err(|e| format!("the template's form is not valid: {e}"))?;
        found.extend(schema.iter_errors(&values).map(|e| {
            let at = e.instance_path().to_string();
            format!("{}: {e}", if at.is_empty() { "the form" } else { &at })
        }));
    }
    Ok(found)
}

impl GitHub {
    /// The host in the addresses that people see.
    pub(super) fn web(&self) -> String {
        match self.api.strip_suffix("/api/v3") {
            Some(origin) => origin.rsplit('/').next().unwrap_or_default().to_owned(),
            None => "github.com".into(),
        }
    }

    async fn pinned(&self, pins: &mut Pins, slug: &str, at: &str) -> Result<String, Stop> {
        let key = format!("{slug}@{at}");
        if let Some(commit) = pins.commits.get(&key) {
            return Ok(commit.clone());
        }
        if pins.fixed {
            return Err(Stop::Failed(format!("{key} was not part of the preview")));
        }
        if !valid_ref(at) {
            return Err(Stop::Blocked(vec![format!("{key} does not name a ref")]));
        }
        let commit = self.commit(slug, at).await?.ok_or_else(|| {
            Stop::Blocked(vec![format!(
                "{key} was not found, or the connector cannot read it"
            )])
        })?;
        pins.commits.insert(key, commit.clone());
        Ok(commit)
    }

    /// The files at an address in this GitHub: a directory, or the file itself under an empty path.
    async fn fetch(
        &self,
        t: &SoftwareTemplate,
        pins: &mut Pins,
        read: &mut Read,
        address: &str,
        directory: bool,
    ) -> Result<Tree, Stop> {
        let blocked = |message: String| Stop::Blocked(vec![message]);
        let at = Location::parse(address).map_err(blocked)?;
        let slug = at.slug();
        if at.host != self.web() || !templates::valid_slug(&slug) {
            return Err(blocked(format!(
                "the template reads {address}, which is not in {}",
                self.web()
            )));
        }
        let allowed = slug.eq_ignore_ascii_case(&t.repository)
            || t.sources.iter().any(|s| match s.strip_suffix("/*") {
                Some(owner) => at.owner.eq_ignore_ascii_case(owner),
                None => slug.eq_ignore_ascii_case(s),
            });
        if !allowed {
            return Err(blocked(format!(
                "the template reads {slug}: add it to the template's `sources` to allow that"
            )));
        }
        let reference = at.reference.as_deref().unwrap_or("HEAD");
        let commit = self.pinned(pins, &slug, reference).await?;
        let key = format!("{slug}@{commit}");
        if !read.listings.contains_key(&key) {
            let listing = self.listing(&slug, &commit).await?;
            read.listings.insert(key.clone(), listing);
        }
        let path = at.path.trim_end_matches('/');
        let inside = format!("{path}/");
        let entries: Vec<(String, Value)> = read.listings[&key]
            .iter()
            .filter_map(|(found, entry)| {
                let inner = match directory {
                    true if path.is_empty() => found.as_str(),
                    true => found.strip_prefix(&inside)?,
                    false => (found == path).then_some("")?,
                };
                Some((inner.to_owned(), entry.clone()))
            })
            .collect();
        read.files += entries.len();
        read.bytes += entries
            .iter()
            .filter_map(|(_, entry)| entry["size"].as_u64())
            .sum::<u64>();
        if read.files > MAX_FILES || read.bytes > MAX_BYTES {
            return Err(blocked(format!(
                "the template reads too much: the limit is {MAX_FILES} files and {} MiB",
                MAX_BYTES / 1024 / 1024
            )));
        }
        let slug = &slug;
        stream::iter(entries)
            .map(|(path, entry)| async move {
                let content = self.blob(slug, entry["sha"].as_str().unwrap_or("")).await?;
                let file = match entry["mode"].as_str() {
                    Some("120000") => File::Link(String::from_utf8_lossy(&content).into_owned()),
                    mode => File::Regular {
                        content,
                        executable: mode == Some("100755"),
                    },
                };
                Ok::<_, Stop>((path, file))
            })
            .buffered(AT_ONCE)
            .try_collect()
            .await
    }

    async fn listing(&self, slug: &str, commit: &str) -> Result<Listing, Stop> {
        let path = format!("/repos/{slug}/git/trees/{commit}?recursive=1");
        let listing = self.get(&path).await?;
        let listing = listing.ok_or_else(|| format!("{slug} has no tree at {commit}"))?;
        if listing["truncated"] == true {
            return Err(Stop::Blocked(vec![format!(
                "{slug} holds too many files to read"
            )]));
        }
        Ok(listing["tree"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|entry| entry["type"] == "blob")
            .filter_map(|entry| Some((entry["path"].as_str()?.to_owned(), entry.clone())))
            .collect())
    }

    async fn blob(&self, slug: &str, sha: &str) -> Result<Vec<u8>, String> {
        let found = self.get(&format!("/repos/{slug}/git/blobs/{sha}")).await?;
        let found = found.ok_or_else(|| format!("{slug} has no file {sha}"))?;
        let encoded = found["content"].as_str().unwrap_or_default();
        let encoded: String = encoded.split_ascii_whitespace().collect();
        BASE64.decode(encoded).map_err(|e| format!("{sha}: {e}"))
    }

    /// The template file with what it includes, its commit, and the address it was read from.
    async fn software_template(
        &self,
        t: &SoftwareTemplate,
        pins: &mut Pins,
        read: &mut Read,
    ) -> Result<(String, String, String), Stop> {
        let commit = self.pinned(pins, &t.repository, &t.reference).await?;
        // Everything it reads beside itself is read at the same commit.
        let pin = format!("{}@{commit}", t.repository);
        pins.commits.insert(pin, commit.clone());
        let address = format!(
            "https://{}/{}/blob/{commit}/{}",
            self.web(),
            t.repository,
            t.file
        );
        let mut text = self.text(t, pins, read, &address).await?;
        let blocked = |e: String| Stop::Blocked(vec![format!("{}: {e}", t.file)]);
        let included = run::includes(&text, None).map_err(blocked)?;
        if !included.is_empty() {
            let mut files = BTreeMap::new();
            for written in included {
                let at = location::resolve(&written, &address).map_err(blocked)?;
                files.insert(written, self.text(t, pins, read, &at).await?);
            }
            text = run::include(&text, None, &files).map_err(blocked)?;
        }
        Ok((text, commit, address))
    }

    async fn text(
        &self,
        t: &SoftwareTemplate,
        pins: &mut Pins,
        read: &mut Read,
        address: &str,
    ) -> Result<String, Stop> {
        match self.fetch(t, pins, read, address, false).await?.remove("") {
            Some(File::Regular { content, .. }) => {
                Ok(String::from_utf8_lossy(&content).into_owned())
            }
            _ => Err(Stop::Blocked(vec![format!("there is no file {address}")])),
        }
    }

    /// Go through the template. With `confirmed`, make the changes that it names; without, only
    /// collect them.
    async fn pass(
        &self,
        action: &str,
        t: &SoftwareTemplate,
        command: &Value,
        pins: &mut Pins,
        mut out: Option<&mut Out>,
        confirmed: Option<&[Value]>,
    ) -> Result<Pass, Stop> {
        let mut read = Read::default();
        let mut pass = self.begin(action, t, command, pins, &mut read).await?;
        let mut logged = 0;
        let mut waited = Duration::ZERO;
        loop {
            // A cancelled command stops here, however much the template computes.
            tokio::task::yield_now().await;
            let need = pass.run.need();
            if let Some(out) = out.as_deref_mut() {
                for line in &pass.run.log[logged..] {
                    out.log("info", line);
                }
                logged = pass.run.log.len();
            }
            let supplied = match need {
                Need::Finished => return Ok(pass),
                Need::Wait(time) => {
                    waited += time;
                    if waited > MAX_WAIT {
                        pass.run.fail(&format!(
                            "the template waits for more than {} minutes in all",
                            MAX_WAIT.as_secs() / 60
                        ));
                    } else if out.is_some() {
                        tokio::time::sleep(time).await;
                    }
                    Ok(())
                }
                Need::Directory(url) => self
                    .fetch(t, pins, &mut read, &url, true)
                    .await
                    .map(|tree| pass.run.tree(tree)),
                Need::File(url) => self
                    .fetch(t, pins, &mut read, &url, false)
                    .await
                    .map(|tree| pass.run.tree(tree)),
                Need::Entities(references) => requests::entities(&t.endpoints, &references)
                    .await
                    .map(|found| pass.run.entities(found)),
                Need::Operation(operation) => {
                    let marker = self.marked(action, t, &pass, &operation);
                    let context = steps::Context {
                        template: t,
                        command,
                        marker,
                        confirmed,
                    };
                    let act = out.as_deref_mut();
                    self.operate(&context, &operation, &mut pass.made, act)
                        .await
                        .map(|outputs| pass.run.done(outputs))
                }
            };
            match supplied {
                Ok(()) => {}
                // A preview ends at the first problem. A run lets the template's own steps see it.
                Err(stop) if out.is_none() => return Err(stop),
                Err(stop) => pass.run.fail(&stop.message()),
            }
        }
    }

    /// Read the template, check the answers and start it.
    async fn begin(
        &self,
        action: &str,
        t: &SoftwareTemplate,
        command: &Value,
        pins: &mut Pins,
        read: &mut Read,
    ) -> Result<Pass, Stop> {
        let (text, commit, address) = self.software_template(t, pins, read).await?;
        let blocked = |e: String| Stop::Blocked(vec![e]);
        let answers = run::answers(&text, None, &command["inputs"], &self.web(), &self.org);
        let answers = answers.map_err(blocked)?;
        let mut problems = invalid(&answers).map_err(blocked)?;
        problems.extend(
            answers
                .secrets
                .iter()
                .filter(|name| !t.secrets.contains_key(*name))
                .map(|name| {
                    format!(
                        "the template reads secrets.{name}: set it in templates.{action}.secrets"
                    )
                }),
        );
        if !problems.is_empty() {
            return Err(Stop::Blocked(problems));
        }
        let values: Value = serde_json::from_str(&answers.parameters).map_err(|e| e.to_string())?;
        let options = Options {
            base: address,
            source: None,
            parameters: answers.parameters,
            user: person(command["identity"]["principal"].as_str().unwrap_or("guest")),
            secrets: Value::Object(t.secrets.clone()),
            environment: None,
            task: pins.task.clone(),
            hosts: BTreeMap::from([(self.web(), "github".to_owned())]),
            seed: pins.seed,
            now: pins.now,
        };
        let run = Run::start(&text, None, options).map_err(blocked)?;
        Ok(Pass {
            text,
            run,
            made: Made::default(),
            commit,
            values: values.as_object().cloned().unwrap_or_default(),
        })
    }

    /// The record that a new repository carries of where it came from.
    fn marked(
        &self,
        action: &str,
        t: &SoftwareTemplate,
        pass: &Pass,
        operation: &Operation,
    ) -> Option<File> {
        matches!(
            operation.action.as_str(),
            "publish:github" | "github:repo:push"
        )
        .then(|| {
            let body = json!({
                "template": {"name": action, "repository": t.repository, "ref": t.reference,
                             "path": t.file, "commit": pass.commit},
                "values": pass.values,
            });
            File::text(format!("{body:#}\n"))
        })
    }

    pub(super) async fn preview_scaffold(
        &self,
        action: &str,
        t: &SoftwareTemplate,
        command: &Value,
        out: &mut Out,
    ) -> Result<(), String> {
        t.hide(out);
        let mut pins = Pins::of(action, command);
        let mut pass = match self.pass(action, t, command, &mut pins, None, None).await {
            Ok(pass) => pass,
            Err(Stop::Failed(e)) => return Err(e),
            Err(Stop::Blocked(problems)) => {
                problems.iter().for_each(|p| out.blocker(p));
                return Ok(());
            }
        };
        if let Err(e) = pass.run.outcome() {
            out.blocker(&format!("the template fails: {e}"));
        }
        pass.made.warnings.append(&mut pass.run.warnings);
        for step in &pass.made.asked {
            let read = [
                format!("steps.{step}.output"),
                format!("steps['{step}']"),
                format!("steps[\"{step}\"]"),
            ];
            if read.iter().any(|r| pass.text.contains(r.as_str())) {
                pass.made.warnings.push(format!(
                    "the answer of step {step} is not known before the run. If a later step would change something else because of it, the run stops there"
                ));
            }
        }
        let warnings: BTreeSet<&String> = pass.made.warnings.iter().collect();
        warnings.iter().for_each(|w| out.warning(w));
        out.plan(json!({
            "commits": pins.commits,
            "effects": digest(&pass.made.effects),
        }));
        for effect in pass.made.effects {
            out.effect(effect);
        }
        Ok(())
    }

    pub(super) async fn run_scaffold(
        &self,
        action: &str,
        t: &SoftwareTemplate,
        command: &Value,
        out: &mut Out,
    ) -> Result<(), String> {
        t.hide(out);
        let plan = &command["plan"];
        let mut pins =
            Pins::previewed(action, command).ok_or("the run carries no previewed template")?;
        let nothing = |why: String| format!("{why}; nothing was changed");
        let before = self.pass(action, t, command, &mut pins, None, None).await;
        let before = before.map_err(|stop| nothing(stop.message()))?;
        if let Err(e) = before.run.outcome() {
            return Err(nothing(format!("the template fails: {e}")));
        }
        if plan["effects"] != json!(digest(&before.made.effects)) {
            return Err(nothing(
                "what the template would do changed after the preview".into(),
            ));
        }
        let pass = self
            .pass(
                action,
                t,
                command,
                &mut pins,
                Some(&mut *out),
                Some(&before.made.effects),
            )
            .await;
        let pass = pass.map_err(|stop| nothing(stop.message()))?;
        if let Some(repository) = pass.made.repositories.first() {
            out.output("repository", repository["full_name"].clone());
            out.output("url", repository["html_url"].clone());
            let id = templates::generated_id(&repository["id"]);
            out.output("generatedId", json!(id));
        }
        out.output("templateCommit", json!(pass.commit));
        match pass.run.outcome() {
            Ok(output) => {
                for (name, value) in output.as_object().into_iter().flatten() {
                    out.output(name, value.clone());
                }
                Ok(())
            }
            Err(e) if pass.made.effects.is_empty() => Err(nothing(e.to_owned())),
            Err(e) => {
                let done = pass
                    .made
                    .effects
                    .iter()
                    .filter_map(|e| e["detail"].as_str());
                let done = done.collect::<Vec<_>>().join("; ");
                Err(format!(
                    "{e}. These changes were already made, and are not undone: {done}"
                ))
            }
        }
    }

    /// Whether a path of the workspace can be a file in a repository.
    pub(super) fn sendable(path: &str) -> bool {
        valid_path(path) && !workspace::holds_git(path)
    }
}
