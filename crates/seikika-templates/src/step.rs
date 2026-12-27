//! What the steps of a template change, whatever source host they change it in.
//!
//! A host turns a step into a list of [`Act`]s: the effect that a requester confirms, and what causes
//! it. A preview collects the effects and a run also carries them out, so neither can say something
//! else than the other.

use crate::run::{SoftwareTemplate, Stop};
use crate::{Host, generated_id, valid_path};
use seikika_connect::sdk::Out;
use seikika_scaffold::publish::Files;
use seikika_scaffold::run::Outputs;
use seikika_scaffold::{Change, File, Operation, workspace};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;

/// A repository that a step created.
pub struct Repository {
    pub kind: &'static str,
    pub id: Value,
    pub slug: String,
    pub url: String,
    pub default_branch: Option<String>,
}

impl Repository {
    /// The external id of the record of where it came from.
    pub fn generated_id(&self) -> String {
        generated_id(self.kind, &self.id)
    }
}

/// What the steps of one pass have done so far, or would do.
#[derive(Default)]
pub struct Made {
    pub effects: Vec<Value>,
    pub warnings: Vec<String>,
    /// Each repository that was created.
    pub repositories: Vec<Repository>,
    /// The default branch of each repository that this template creates.
    pub branches: BTreeMap<String, String>,
    /// The path of each GitLab project that this template creates, by its number and by the number that
    /// a preview shows for it.
    pub projects: BTreeMap<String, String>,
    /// The GitLab groups that this template creates, in lower case.
    pub groups: BTreeSet<String>,
    /// The branches that pull requests of this pass pushed, as `owner/name branch`.
    pub pushed: BTreeSet<String>,
    /// The Kubernetes objects that this template applies, by the id of their effect.
    pub applied: BTreeSet<String>,
    /// The steps that sent a web request whose answer a preview does not know.
    pub asked: BTreeSet<String>,
    /// What a host answered in place of what the preview predicted, such as a commit.
    answered: Vec<(Value, Value)>,
    /// Whether the change in progress has altered something already.
    pub begun: bool,
}

impl Made {
    /// A change that was made. It is reported at once: a run that is cut off still says so.
    pub fn record(&mut self, effect: Value, out: &mut Out) {
        out.effect(effect.clone());
        self.effects.push(effect);
    }

    /// Keep what a host answered in place of what the preview predicted.
    pub fn learn(&mut self, predicted: &Outputs, outputs: &Outputs) {
        for (name, real) in outputs {
            let shown = predicted.iter().find(|(found, _)| found == name);
            if let Some((_, shown)) = shown.filter(|(_, shown)| shown != real) {
                self.answered.push((real.clone(), shown.clone()));
            }
        }
    }
}

/// What a step's changes depend on besides the step.
pub struct Context<'a> {
    pub template: &'a SoftwareTemplate,
    pub command: &'a Value,
    /// The kind of host that the template is read from. An operator names an owner in it without its
    /// address.
    pub home: &'static str,
    /// The record of origin that a new repository carries.
    pub marker: Option<File>,
    /// The confirmed effects, when the step is to be carried out.
    pub confirmed: Option<&'a [Value]>,
}

impl Context<'_> {
    /// Refuse to change what is not in the host's own account or in the template's `owners`. An
    /// owner that is a group allows the groups in it.
    pub fn may_change(&self, host: &dyn Host, owner: &str, what: &str) -> Result<(), Stop> {
        let prefix = match host.kind() == self.home {
            true => String::new(),
            false => format!("{}/", host.web()),
        };
        let asked = format!("{}/", owner.to_lowercase());
        let own = [host.account()].into_iter();
        let listed = self.template.owners.iter();
        let listed = listed.filter_map(|o| o.strip_prefix(prefix.as_str()));
        let allowed = own
            .chain(listed)
            .filter(|one| !one.is_empty())
            .any(|one| asked.starts_with(&format!("{}/", one.to_lowercase())));
        match allowed {
            true => Ok(()),
            false => blocked(format!(
                "it changes {what}, and only {} is allowed: add {prefix}{owner} to the template's `owners` to allow that",
                host.account()
            )),
        }
    }

    /// Refuse an effect that the requester did not confirm. It may differ from the confirmed one
    /// only where a host's answer took the place of a predicted one.
    pub fn confirm(&self, effect: &Value, files: Option<&Files>, made: &Made) -> Result<(), Stop> {
        let confirmed = self.confirmed.unwrap_or_default();
        // A number such as 7 can also stand in a file by chance, so try without them first.
        let known = [false, true].into_iter().any(|numbers| {
            let predicted = Predicted::of(&made.answered, numbers);
            let mut effect = predicted.value(effect);
            if let Some(files) = files {
                let described = described(&predicted.files(files));
                for (key, value) in described.as_object().into_iter().flatten() {
                    effect["after"][key] = value.clone();
                }
            }
            let same = |c: &Value| {
                ["resource", "operation", "after"]
                    .iter()
                    .all(|key| c[key] == effect[key])
            };
            confirmed.iter().any(same)
        });
        let detail = effect["detail"].as_str().unwrap_or_default();
        known
            .then_some(())
            .ok_or_else(|| Stop::Failed(format!("{detail}: this is not what the preview showed")))
    }
}

/// Text with a host's answers turned back into what the preview predicted.
pub struct Predicted(Vec<(String, String)>);

impl Predicted {
    pub fn of(answered: &[(Value, Value)], numbers: bool) -> Predicted {
        let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
        let mut pairs: Vec<(String, String)> = answered
            .iter()
            .filter(|(real, _)| numbers || real.is_string())
            .map(|(real, predicted)| (text(real), text(predicted)))
            .filter(|(real, _)| !real.is_empty())
            .collect();
        // An address holds the number of what it leads to.
        pairs.sort_by_key(|(real, _)| std::cmp::Reverse(real.len()));
        Predicted(pairs)
    }

    pub fn text(&self, text: &str) -> String {
        let back = |text: String, (real, predicted): &(String, String)| {
            text.replace(real.as_str(), predicted)
        };
        self.0.iter().fold(text.to_owned(), back)
    }

    pub fn value(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => json!(self.text(s)),
            Value::Number(n) => {
                let n = n.to_string();
                let back = self.0.iter().find(|(real, _)| *real == n);
                back.and_then(|(_, predicted)| serde_json::from_str(predicted).ok())
                    .unwrap_or_else(|| value.clone())
            }
            Value::Array(items) => items.iter().map(|i| self.value(i)).collect(),
            Value::Object(fields) => fields
                .iter()
                .map(|(key, item)| (key.clone(), self.value(item)))
                .collect(),
            other => other.clone(),
        }
    }

    pub fn files(&self, files: &Files) -> Files {
        let back = |change: &Change| match change {
            Change::Write(File::Regular {
                content,
                executable,
            }) => match std::str::from_utf8(content) {
                Ok(text) => Change::Write(File::Regular {
                    content: self.text(text).into_bytes(),
                    executable: *executable,
                }),
                Err(_) => change.clone(),
            },
            other => other.clone(),
        };
        files
            .iter()
            .map(|(path, change)| (self.text(path), back(change)))
            .collect()
    }
}

/// One change: what a requester confirms, and what a host does for it.
pub struct Act<T> {
    pub effect: Value,
    /// Backstage goes on when some settings fail, such as branch protection on a free plan.
    pub must: bool,
    pub todo: T,
}

/// Carries out the changes of one step.
pub trait Doer<T>: Sync {
    /// The files that a change sends, which the confirmation compares.
    fn files<'a>(&self, todo: &'a T) -> Option<&'a Files>;

    /// False when there was nothing to change.
    fn act(
        &self,
        todo: T,
        made: &mut Made,
        outputs: &mut Outputs,
        out: &mut Out,
    ) -> impl Future<Output = Result<bool, String>> + Send;
}

/// Collect the changes of a step, and with `out` make them. Returns the step's outputs, which start as
/// the ones that a preview predicts.
pub async fn carry_out<T: Send, D: Doer<T>>(
    doer: &D,
    context: &Context<'_>,
    acts: Vec<Act<T>>,
    mut outputs: Outputs,
    made: &mut Made,
    out: Option<&mut Out>,
) -> Result<Outputs, Stop> {
    let Some(out) = out else {
        made.effects.extend(acts.into_iter().map(|act| act.effect));
        return Ok(outputs);
    };
    let predicted = outputs.clone();
    for act in acts {
        one(doer, context, act, &mut outputs, made, out).await?;
    }
    made.learn(&predicted, &outputs);
    Ok(outputs)
}

/// Make one confirmed change, and record it, also when only a part of it was made.
async fn one<T: Send, D: Doer<T>>(
    doer: &D,
    context: &Context<'_>,
    act: Act<T>,
    outputs: &mut Outputs,
    made: &mut Made,
    out: &mut Out,
) -> Result<(), Stop> {
    context.confirm(&act.effect, doer.files(&act.todo), made)?;
    made.begun = false;
    let e = match doer.act(act.todo, made, outputs, out).await {
        Ok(true) => {
            made.record(act.effect, out);
            return Ok(());
        }
        Ok(false) => return Ok(()),
        Err(e) => e,
    };
    let detail = act.effect["detail"].as_str().unwrap_or_default().to_owned();
    if made.begun {
        let mut effect = act.effect;
        effect["detail"] = json!(format!("{detail} (only a part of it)"));
        made.record(effect, out);
    }
    if act.must {
        return Err(Stop::Failed(e));
    }
    let left = if made.begun { "unfinished" } else { "skipped" };
    out.log("warn", &format!("{left}: {detail}: {e}"));
    Ok(())
}

pub fn blocked<T>(why: String) -> Result<T, Stop> {
    Err(Stop::Blocked(vec![why]))
}

/// The rendered input of a step, with the reading that Backstage's modules do.
pub struct Input<'a>(pub &'a Value);

impl<'a> Input<'a> {
    pub fn text(&self, key: &str) -> Option<&'a str> {
        self.0[key].as_str().filter(|s| !s.is_empty())
    }

    pub fn need(&self, key: &str) -> Result<&'a str, Stop> {
        self.text(key)
            .ok_or_else(|| Stop::Blocked(vec![format!("the step needs {key}")]))
    }

    pub fn flag(&self, key: &str, otherwise: bool) -> bool {
        self.0[key].as_bool().unwrap_or(otherwise)
    }

    pub fn or(&self, key: &str, otherwise: Value) -> Value {
        match &self.0[key] {
            Value::Null => otherwise,
            value => value.clone(),
        }
    }

    pub fn texts(&self, key: &str) -> Vec<&'a str> {
        let items = self.0[key].as_array().into_iter().flatten();
        items.filter_map(Value::as_str).collect()
    }

    pub fn pairs(&self, key: &str) -> impl Iterator<Item = (&'a String, &'a Value)> {
        self.0[key].as_object().into_iter().flatten()
    }

    pub fn author(&self) -> Option<Value> {
        let (name, email) = (self.text("gitAuthorName"), self.text("gitAuthorEmail"));
        (name.is_some() || email.is_some()).then(|| {
            json!({"name": name.unwrap_or("Scaffolder"),
                   "email": email.unwrap_or("scaffolder@backstage.io")})
        })
    }

    /// The branch that a repository's first commit goes to.
    pub fn branch(&self) -> &'a str {
        self.text("defaultBranch").unwrap_or("main")
    }
}

/// An object without its nulls, which a host reads as a value to set.
pub fn body(fields: Value) -> Value {
    match fields {
        Value::Object(m) => m.into_iter().filter(|(_, v)| !v.is_null()).collect(),
        other => other,
    }
}

/// The name in an entity reference or a login.
pub fn short(name: &str) -> &str {
    name.rsplit([':', '/']).next().unwrap_or(name)
}

/// One path segment of a URL.
pub fn segment(text: &str) -> String {
    let safe = |b: u8| b.is_ascii_alphanumeric() || b"-_.~".contains(&b);
    text.bytes()
        .map(|b| match safe(b) {
            true => char::from(b).to_string(),
            false => format!("%{b:02X}"),
        })
        .collect()
}

/// What an effect does: the operations that the connector protocol has.
pub enum Does {
    Create,
    Update,
    Delete,
    Grant,
}

/// One change, as a requester confirms it.
pub fn effect_on(resource: String, operation: Does, after: Value, detail: String) -> Value {
    let operation = match operation {
        Does::Create => "create",
        Does::Update => "update",
        Does::Delete => "delete",
        Does::Grant => "grant",
    };
    json!({"resource": resource, "operation": operation, "after": after, "detail": detail})
}

/// The paths of a change, and a hash of all of it for the comparison with the preview.
pub fn described(files: &Files) -> Value {
    let mut hash = Sha256::new();
    for (path, change) in files {
        hash.update(path);
        match change {
            Change::Write(File::Link(to)) => hash.update(format!("\0link\0{to}\0")),
            Change::Write(File::Regular {
                content,
                executable,
            }) => {
                hash.update(format!("\0{executable}\0{}\0", content.len()));
                hash.update(content);
            }
            Change::Delete => hash.update("\0delete\0"),
        }
    }
    let of = |deleted: bool| {
        let matching = files
            .iter()
            .filter(move |(_, c)| (**c == Change::Delete) == deleted);
        matching.map(|(path, _)| path).collect::<Vec<_>>()
    };
    let hash: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let mut after = json!({"files": of(false), "sha256": hash});
    if !of(true).is_empty() {
        after["deleted"] = json!(of(true));
    }
    after
}

pub fn set(outputs: &mut Outputs, name: &str, value: Value) {
    match outputs.iter_mut().find(|(found, _)| found == name) {
        Some((_, there)) => *there = value,
        None => outputs.push((name.to_owned(), value)),
    }
}

/// The files of a step, if a repository can hold them.
pub fn sendable(operation: &Operation) -> Result<Files, Stop> {
    let files = operation.files.clone().unwrap_or_default();
    match files
        .keys()
        .find(|path| !(valid_path(path) && !workspace::holds_git(path)))
    {
        Some(path) => blocked(format!("{path:?} cannot be a file in a repository")),
        None => Ok(files),
    }
}
