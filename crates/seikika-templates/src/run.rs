//! One run of a template, or its preview.
//!
//! An entry of `templates` with a `template` field names a Backstage template file, which stays as it
//! is: `{"repository": "acme/software-templates", "ref": "main", "template": "node/template.yaml"}`.
//! `seikika-scaffold` runs its steps in memory. This module reads what they fetch, and carries out
//! what they publish ([`crate::Host`]).
//!
//! A preview goes through the whole template with predicted outputs, and lists every change. Its plan
//! pins the commits that were read, the clock and the random choices. A run goes through the template
//! once more with those, compares the changes to the confirmed ones, and only then makes them.

use crate::requests::{self, Endpoint};
use crate::step::{Context, Made, blocked};
use crate::{Entry, Host, Listing, Places, only, valid_group, valid_name, valid_path, valid_ref};
use futures_util::stream::{self, StreamExt, TryStreamExt};
use seikika_connect::sdk::{Hidden, Out};
use seikika_scaffold::location::{self, Location};
use seikika_scaffold::run::{self, AnswerHost, Answers, Outputs};
use seikika_scaffold::{File, Need, Operation, Options, Run, Tree};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The limits of one template run.
const MAX_FILES: usize = 1000;
const MAX_BYTES: u64 = 20 * 1024 * 1024;
/// How many files are read from a source host at once.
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
    /// What a password field of its form holds, which nobody is asked for.
    passwords: Map<String, Value>,
    /// Where the web requests of its steps go.
    pub endpoints: Vec<Endpoint>,
}

impl SoftwareTemplate {
    /// Keep the values of the secrets out of what people see.
    fn hide(&self, out: &mut Out) {
        let own = self.secrets.values().chain(self.passwords.values());
        let own = own.filter_map(Value::as_str);
        let carried = self.endpoints.iter().flat_map(Endpoint::secrets);
        own.chain(carried).for_each(|s| out.hide(s));
    }

    /// `value` with `***` for each secret that the template was given.
    pub fn without_secrets(&self, value: &Value) -> Value {
        let mut hidden = Hidden::default();
        let secrets = self.secrets.values().chain(self.passwords.values());
        let secrets = secrets.filter_map(Value::as_str);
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
    /// The step starts a GitLab pipeline with its input.
    Pipeline { project: String, reference: String },
}

impl Stand {
    /// The kind of host that starts it.
    fn kind(&self) -> &'static str {
        match self {
            Stand::Pipeline { .. } => "gitlab",
            Stand::Workflow { .. } | Stand::Skip => "github",
        }
    }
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

/// Read one entry of `templates` in the settings of a connector for this `kind` of host.
pub fn parse(action: &str, entry: &Value, kind: &str) -> Result<SoftwareTemplate, String> {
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
        "passwords",
        "endpoints",
    ];
    only(&at, fields, &known)?;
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
    let nested = |s: &str| s.contains('/') && valid_group(s);
    // Another host comes first, and can have a port.
    let hostless = |s: &str| match s.split_once('/') {
        Some((host, rest)) if host.contains(':') => {
            let port = host
                .rsplit_once(':')
                .map(|(name, port)| (valid_name(name), port));
            let known = port.is_some_and(|(name, port)| name && port.parse::<u16>().is_ok());
            if known {
                rest.to_owned()
            } else {
                String::new()
            }
        }
        _ => s.to_owned(),
    };
    let owner = |s: &str| valid_group(&hostless(s));
    let source = |s: &str| {
        hostless(s)
            .rsplit_once('/')
            .is_some_and(|(owner, name)| valid_group(owner) && (name == "*" || valid_name(name)))
    };
    let (repository, slug): (&dyn Fn(&str) -> bool, _) = match kind {
        "gitlab" => (&nested, "be the path of a project, such as group/name"),
        _ => (&crate::valid_slug, "be owner/name"),
    };
    let actions = object("actions")?
        .iter()
        .map(|(name, stand)| {
            let stand = stand_in(stand).ok_or(format!(
                "{at}.actions.{name} must be \"skip\", {{\"workflow\": \"owner/repository/.github/workflows/file.yml@ref\"}} or {{\"pipeline\": \"group/project@ref\"}}"
            ))?;
            Ok((name.clone(), stand))
        })
        .collect::<Result<_, String>>()?;
    let texts = |key: &str| {
        let found = object(key)?;
        match found.iter().find(|(_, v)| !v.is_string()) {
            Some((name, _)) => Err(format!("{at}.{key}.{name} must be a string")),
            None => Ok(found),
        }
    };
    Ok(SoftwareTemplate {
        repository: text("repository", repository, slug)?,
        reference: text("ref", &valid_ref, "name a branch, tag or commit")?,
        file: text("template", &valid_path, "be the path of a template file")?,
        sources: list("sources", &source, "repositories as owner/name or owner/*")?,
        owners: list("owners", &owner, "organizations or groups")?,
        actions,
        secrets: texts("secrets")?,
        passwords: texts("passwords")?,
        endpoints: requests::endpoints(&format!("{at}.endpoints"), &object("endpoints")?)?,
    })
}

fn stand_in(value: &Value) -> Option<Stand> {
    if value == "skip" {
        return Some(Stand::Skip);
    }
    let fields = value.as_object().filter(|m| m.len() == 1)?;
    if let Some(at) = fields.get("pipeline") {
        let (project, reference) = at.as_str()?.rsplit_once('@')?;
        let ok = project.contains('/') && valid_group(project) && valid_ref(reference);
        return ok.then(|| Stand::Pipeline {
            project: project.into(),
            reference: reference.into(),
        });
    }
    let (path, reference) = fields.get("workflow")?.as_str()?.rsplit_once('@')?;
    let (repository, workflow) = path.split_once("/.github/workflows/")?;
    let ok = crate::valid_slug(repository) && valid_name(workflow) && valid_ref(reference);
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

/// Runs templates that are read from the first of `hosts`. Their steps can also read from and
/// publish to the others.
pub struct Runner<'a> {
    hosts: Vec<&'a dyn Host>,
    places: &'a Places,
}

/// Whether `slug` is one of `allowed`, or in an account or group of it that ends in `/*`.
fn within(allowed: &[&str], slug: &str) -> bool {
    let slug = slug.to_lowercase();
    allowed.iter().any(|one| {
        let one = one.to_lowercase();
        match one.strip_suffix('*') {
            Some(owner) => slug.starts_with(owner),
            None => slug == one,
        }
    })
}

fn too_much() -> String {
    format!(
        "the template reads too much: the limit is {MAX_FILES} files and {} MiB",
        MAX_BYTES / 1024 / 1024
    )
}

impl<'a> Runner<'a> {
    /// A runner of the templates in `home`.
    pub fn new(home: &'a dyn Host, places: &'a Places) -> Runner<'a> {
        Runner {
            hosts: [home].into_iter().chain(places.hosts()).collect(),
            places,
        }
    }

    /// Keep every secret out of what people see.
    fn hide(&self, t: &SoftwareTemplate, out: &mut Out) {
        t.hide(out);
        self.places.secrets().for_each(|s| out.hide(s));
    }

    fn home(&self) -> &dyn Host {
        self.hosts[0]
    }

    fn is_home(&self, host: &dyn Host) -> bool {
        host.kind() == self.home().kind()
    }

    fn host(&self, web: &str) -> Option<&dyn Host> {
        self.hosts.iter().find(|h| h.web() == web).copied()
    }

    fn webs(&self) -> String {
        let webs: Vec<String> = self.hosts.iter().map(|h| h.web()).collect();
        webs.join(" or ")
    }

    /// What an operator writes before the name of a repository in a host that templates are not
    /// read from.
    fn prefix(&self, host: &dyn Host) -> String {
        match self.is_home(host) {
            true => String::new(),
            false => format!("{}/", host.web()),
        }
    }

    /// The entries of a list of repositories that are about `host`.
    fn allowed<'t>(&self, list: &'t [String], host: &dyn Host) -> Vec<&'t str> {
        let prefix = self.prefix(host);
        list.iter()
            .filter_map(|one| one.strip_prefix(prefix.as_str()))
            .collect()
    }

    /// Carry out a step in the host that has its action, or what stands in for it.
    async fn operate(
        &self,
        context: &Context<'_>,
        operation: &Operation,
        made: &mut Made,
        out: Option<&mut Out>,
    ) -> Result<Outputs, Stop> {
        let Operation { step, action, .. } = operation;
        let hosts = self.hosts.iter();
        match context.template.actions.get(action) {
            Some(Stand::Skip) => {
                made.warnings.push(format!(
                    "step {step} does nothing here: {action} is skipped"
                ));
                return Ok(vec![]);
            }
            Some(stand) => {
                let Some(host) = hosts.into_iter().find(|h| h.kind() == stand.kind()) else {
                    return blocked(format!(
                        "{action} is mapped to something in {}, which this connector has no access to",
                        stand.kind()
                    ));
                };
                return host.stand_in(context, operation, stand, made, out).await;
            }
            None => {}
        }
        if action == requests::REQUEST {
            return requests::request(context, operation, made, out).await;
        }
        let named = |stop| match stop {
            Stop::Blocked(why) => {
                let why = why.iter().map(|w| format!("step {step} ({action}): {w}"));
                Stop::Blocked(why.collect())
            }
            failed => failed,
        };
        if Places::runs(action) {
            let done = self.places.operate(context, operation, made, out).await;
            return done.map_err(named);
        }
        let Some(host) = hosts.into_iter().find(|h| h.runs(action)) else {
            return blocked(match Places::setting(action) {
                Some(setting) => format!(
                    "step {step} uses {action}: give the connector access under `{setting}`"
                ),
                None => format!(
                    "step {step} uses {action}, which this connector does not run. Under the template's `actions`, map it to a workflow, or to \"skip\""
                ),
            });
        };
        let done = host.operate(context, operation, made, out).await;
        done.map_err(named)
    }

    async fn pinned(
        &self,
        pins: &mut Pins,
        host: &dyn Host,
        slug: &str,
        at: &str,
    ) -> Result<String, Stop> {
        let key = format!("{}{slug}@{at}", self.prefix(host));
        if let Some(commit) = pins.commits.get(&key) {
            return Ok(commit.clone());
        }
        if pins.fixed {
            return Err(Stop::Failed(format!("{key} was not part of the preview")));
        }
        if !valid_ref(at) {
            return Err(Stop::Blocked(vec![format!("{key} does not name a ref")]));
        }
        let commit = host.commit(slug, at).await?.ok_or_else(|| {
            Stop::Blocked(vec![format!(
                "{key} was not found, or the connector cannot read it"
            )])
        })?;
        pins.commits.insert(key, commit.clone());
        Ok(commit)
    }

    /// The files at an address in a source host: a directory, or the file itself under an empty path.
    async fn fetch(
        &self,
        t: &SoftwareTemplate,
        pins: &mut Pins,
        read: &mut Read,
        address: &str,
        directory: bool,
    ) -> Result<Tree, Stop> {
        let at = Location::parse(address).or_else(blocked)?;
        let slug = at.slug();
        let host = self.host(&at.host).filter(|host| host.names(&slug));
        let Some(host) = host else {
            return blocked(format!(
                "the template reads {address}, which is not in {}",
                self.webs()
            ));
        };
        let home = self.is_home(host);
        let allowed = (home && slug.eq_ignore_ascii_case(&t.repository))
            || within(&self.allowed(&t.sources, host), &slug);
        if !allowed {
            return blocked(format!(
                "the template reads {slug}: add {}{slug} to the template's `sources` to allow that",
                self.prefix(host)
            ));
        }
        let reference = at.reference.as_deref().unwrap_or("HEAD");
        let commit = self.pinned(pins, host, &slug, reference).await?;
        let key = format!("{}{slug}@{commit}", self.prefix(host));
        if !read.listings.contains_key(&key) {
            let listing = host.listing(&slug, &commit).await?;
            read.listings.insert(key.clone(), listing);
        }
        let path = at.path.trim_end_matches('/');
        let inside = format!("{path}/");
        let entries: Vec<(String, Entry)> = read.listings[&key]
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
            .filter_map(|(_, entry)| entry.size)
            .sum::<u64>();
        if read.files > MAX_FILES || read.bytes > MAX_BYTES {
            return blocked(too_much());
        }
        let slug = &slug;
        let left = MAX_BYTES - read.bytes;
        let unknown = AtomicU64::new(0);
        let unknown = &unknown;
        let tree = stream::iter(entries)
            .map(|(path, entry)| async move {
                let content = host.blob(slug, &entry, MAX_BYTES).await?;
                if entry.size.is_none() {
                    let size = content.len() as u64;
                    if unknown.fetch_add(size, Ordering::Relaxed) + size > left {
                        return blocked(too_much());
                    }
                }
                let file = match entry.mode.as_str() {
                    "120000" => File::Link(String::from_utf8_lossy(&content).into_owned()),
                    mode => File::Regular {
                        content,
                        executable: mode == "100755",
                    },
                };
                Ok::<_, Stop>((path, file))
            })
            .buffered(AT_ONCE)
            .try_collect()
            .await?;
        read.bytes += unknown.load(Ordering::Relaxed);
        Ok(tree)
    }

    /// The template file with what it includes, its commit, and the address it was read from.
    async fn software_template(
        &self,
        t: &SoftwareTemplate,
        pins: &mut Pins,
        read: &mut Read,
    ) -> Result<(String, String, String), Stop> {
        let commit = self
            .pinned(pins, self.home(), &t.repository, &t.reference)
            .await?;
        // Everything it reads beside itself is read at the same commit.
        let pin = format!("{}@{commit}", t.repository);
        pins.commits.insert(pin, commit.clone());
        let address = self.home().address(&t.repository, &commit, &t.file);
        let mut text = self.text(t, pins, read, &address).await?;
        let bad = |e: String| Stop::Blocked(vec![format!("{}: {e}", t.file)]);
        let included = run::includes(&text, None).map_err(bad)?;
        if !included.is_empty() {
            let mut files = BTreeMap::new();
            for written in included {
                let at = location::resolve(&written, &address).map_err(bad)?;
                files.insert(written, self.text(t, pins, read, &at).await?);
            }
            text = run::include(&text, None, &files).map_err(bad)?;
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
            _ => blocked(format!("there is no file {address}")),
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
        confirmed: Option<&Made>,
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
                    let context = Context {
                        template: t,
                        command,
                        home: self.home().kind(),
                        marker,
                        confirmed,
                    };
                    let act = out.as_deref_mut();
                    let made = &mut pass.made;
                    let outputs = self.operate(&context, &operation, made, act).await;
                    outputs.map(|outputs| pass.run.done(outputs))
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
        let bad = |e: String| Stop::Blocked(vec![e]);
        let hosts = self.hosts.iter();
        let hosts: Vec<_> = hosts
            .map(|h| AnswerHost {
                host: h.web(),
                kind: h.kind().to_owned(),
                account: h.account().to_owned(),
            })
            .collect();
        let mut given = command["inputs"].clone();
        if let Some(asked) = t.passwords.keys().find(|name| !given[*name].is_null()) {
            return blocked(format!(
                "{asked} is set for the template, and takes no answer"
            ));
        }
        for (name, value) in &t.passwords {
            given[name] = value.clone();
        }
        let answers = run::answers(&text, None, &given, &hosts);
        let answers = answers.map_err(bad)?;
        let mut problems = invalid(&answers).map_err(bad)?;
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
            hosts: self
                .hosts
                .iter()
                .map(|h| (h.web(), h.kind().to_owned()))
                .collect(),
            seed: pins.seed,
            now: pins.now,
        };
        let run = Run::start(&text, None, options).map_err(bad)?;
        Ok(Pass {
            text,
            run,
            made: Made::default(),
            commit,
            // The new repository carries these.
            values: values
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(name, _)| !t.passwords.contains_key(*name))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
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
        self.hosts
            .iter()
            .any(|h| h.fills(&operation.action))
            .then(|| {
                let body = json!({
                    "template": {"name": action, "repository": t.repository, "ref": t.reference,
                                 "path": t.file, "commit": pass.commit},
                    "values": pass.values,
                });
                File::text(format!("{body:#}\n"))
            })
    }

    /// List every change that the template would make, or what stops it.
    pub async fn preview(
        &self,
        action: &str,
        t: &SoftwareTemplate,
        command: &Value,
        out: &mut Out,
    ) -> Result<(), String> {
        self.hide(t, out);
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

    /// Make the changes that a preview showed.
    pub async fn run(
        &self,
        action: &str,
        t: &SoftwareTemplate,
        command: &Value,
        out: &mut Out,
    ) -> Result<(), String> {
        self.hide(t, out);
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
                Some(&before.made),
            )
            .await;
        let pass = pass.map_err(|stop| nothing(stop.message()))?;
        if let Some(repository) = pass.made.repositories.first() {
            out.output("repository", json!(repository.slug));
            out.output("url", json!(repository.url));
            out.output("generatedId", json!(repository.generated_id()));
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
}
