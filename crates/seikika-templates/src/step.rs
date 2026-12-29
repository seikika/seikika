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
    /// The files that a predicted text may stand in, by the index of their effect.
    files: BTreeMap<usize, Files>,
    /// How many bytes `files` holds.
    held: usize,
    /// Whether a step gave an output that a preview predicts.
    predicts: bool,
    pub warnings: Vec<String>,
    /// Each repository that was created.
    pub repositories: Vec<Repository>,
    /// The default branch of each repository that this template creates, by [`place`].
    pub branches: BTreeMap<String, String>,
    /// The path of each GitLab project that this template creates, by its number and by the number that
    /// a preview shows for it.
    pub projects: BTreeMap<String, String>,
    /// The GitLab groups that this template creates, in lower case, and the id of each.
    pub groups: BTreeMap<String, Value>,
    /// The Argo CD projects and applications that this template creates.
    pub argocd: BTreeMap<String, Value>,
    /// The Kubernetes namespaces that this template creates, as `cluster/name`.
    pub namespaces: BTreeSet<String>,
    /// The branches that this pass pushed to, as [`place`], a space and the branch.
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

    /// A change that a preview found.
    fn expect(&mut self, effect: Value, files: Option<&Files>) {
        /// What one pass keeps for the comparison. A larger change must match as it is.
        const MOST: usize = 64 * 1024 * 1024;
        if let Some(files) = files.filter(|_| self.predicts) {
            let size: usize = files
                .iter()
                .map(|(path, change)| match change {
                    Change::Write(File::Regular { content, .. }) => path.len() + content.len(),
                    _ => path.len(),
                })
                .sum();
            if self.held + size <= MOST {
                self.held += size;
                self.files.insert(self.effects.len(), files.clone());
            }
        }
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

/// One repository of one kind of host: two hosts can each have an `acme/ledger`.
pub fn place(kind: &str, slug: &str) -> String {
    format!("{kind}:{}", slug.to_lowercase())
}

const LOST: &str = "so the change may have been made";

/// The message of a write whose answer did not arrive, or came from something before the host.
pub fn lost(why: &str) -> String {
    format!("{why}. There was no clear answer, {LOST}")
}

/// Whether a write with this status may have been carried out.
pub fn unclear(status: u16) -> bool {
    matches!(status, 0 | 500 | 502..=504)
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
    pub confirmed: Option<&'a Made>,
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
        let answered: Vec<Answered> = made
            .answered
            .iter()
            .map(|(real, shown)| (text_of(shown), text_of(real)))
            .filter(|(shown, _)| !shown.is_empty())
            .collect();
        let known = self.confirmed.is_some_and(|confirmed| {
            let mut effects = confirmed.effects.iter().enumerate();
            effects.any(|(at, shown)| {
                if shown["operation"] != effect["operation"]
                    || !value_derives(&shown["resource"], &effect["resource"], &answered)
                {
                    return false;
                }
                if value_derives(&shown["after"], &effect["after"], &answered) {
                    return true;
                }
                // Another hash: look at the files themselves.
                let files = confirmed.files.get(&at).zip(files);
                files.is_some_and(|(before, now)| {
                    let (a, b) = (unhashed(&shown["after"]), unhashed(&effect["after"]));
                    value_derives(&a, &b, &answered) && files_derive(before, now, &answered)
                })
            })
        });
        let detail = effect["detail"].as_str().unwrap_or_default();
        known
            .then_some(())
            .ok_or_else(|| Stop::Failed(format!("{detail}: this is not what the preview showed")))
    }
}

fn text_of(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

/// What an effect says besides its files.
fn unhashed(after: &Value) -> Value {
    let mut after = after.clone();
    if let Some(fields) = after.as_object_mut() {
        for key in ["files", "deleted", "sha256"] {
            fields.remove(key);
        }
    }
    after
}

/// A text that a preview predicted, and what a host answered in its place.
type Answered = (String, String);

/// Whether `real` is what `shown` becomes when some of the predicted texts in it turn into the
/// answers. A predicted number such as 1 can also stand in a file by itself, so each place may or
/// may not have changed.
fn derives(shown: &str, real: &str, answered: &[Answered]) -> bool {
    /// More ways to read a text than any template has.
    const MOST: usize = 100_000;
    let (a, b) = (shown.as_bytes(), real.as_bytes());
    let longest = answered.iter().map(|(_, real)| real.len()).max();
    let mut seen = BTreeSet::new();
    let mut open = vec![(0, 0)];
    while let Some((i, j)) = open.pop() {
        if !seen.insert((i, j)) || seen.len() > MOST {
            continue;
        }
        let same = a[i..].iter().zip(&b[j..]).take_while(|(a, b)| a == b);
        let same = same.count();
        if i + same == a.len() && j + same == b.len() {
            return true;
        }
        // An answer can start as the prediction does, so it may begin before the first difference.
        for at in same.saturating_sub(longest.unwrap_or(0))..=same {
            let (i, j) = (i + at, j + at);
            for (shown, real) in answered {
                if a[i..].starts_with(shown.as_bytes()) && b[j..].starts_with(real.as_bytes()) {
                    open.push((i + shown.len(), j + real.len()));
                }
            }
        }
    }
    false
}

/// [`derives`] for everything in a value.
fn value_derives(shown: &Value, real: &Value, answered: &[Answered]) -> bool {
    match (shown, real) {
        (Value::String(shown), Value::String(real)) => derives(shown, real, answered),
        (Value::Number(shown), Value::Number(real)) => {
            let pair = (shown.to_string(), real.to_string());
            shown == real || answered.contains(&pair)
        }
        (Value::Array(shown), Value::Array(real)) => {
            shown.len() == real.len()
                && shown
                    .iter()
                    .zip(real)
                    .all(|(shown, real)| value_derives(shown, real, answered))
        }
        (Value::Object(shown), Value::Object(real)) => {
            shown.len() == real.len()
                && shown.iter().all(|(key, shown)| {
                    let real = real.get(key);
                    real.is_some_and(|real| value_derives(shown, real, answered))
                })
        }
        _ => shown == real,
    }
}

/// [`derives`] for the files of a change, and their paths.
fn files_derive(shown: &Files, real: &Files, answered: &[Answered]) -> bool {
    let change = |shown: &Change, real: &Change| match (shown, real) {
        (
            Change::Write(File::Regular {
                content: shown,
                executable: a,
            }),
            Change::Write(File::Regular {
                content: real,
                executable: b,
            }),
        ) => {
            let texts = std::str::from_utf8(shown)
                .ok()
                .zip(std::str::from_utf8(real).ok());
            a == b && (shown == real || texts.is_some_and(|(s, r)| derives(s, r, answered)))
        }
        _ => shown == real,
    };
    let mut left: Files = shown.clone();
    left.len() == real.len()
        && real.iter().all(|(path, real)| {
            let same = left.contains_key(path).then_some(path);
            let from = same.or_else(|| left.keys().find(|from| derives(from, path, answered)));
            let from = from.cloned();
            let shown = from.and_then(|from| left.remove(&from));
            shown.is_some_and(|shown| change(&shown, real))
        })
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
        for act in acts {
            made.expect(act.effect, doer.files(&act.todo));
        }
        made.predicts |= !outputs.is_empty();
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
    let part = match (made.begun, e.contains(LOST)) {
        (true, _) => Some("only a part of it"),
        (_, true) => Some("it is not known whether this was made"),
        _ => None,
    };
    if let Some(part) = part {
        let mut effect = act.effect;
        effect["detail"] = json!(format!("{detail} ({part})"));
        made.record(effect, out);
    }
    if act.must {
        return Err(Stop::Failed(e));
    }
    let left = if part.is_some() {
        "unfinished"
    } else {
        "skipped"
    };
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

#[cfg(test)]
mod tests {
    use super::*;

    fn files(text: &str) -> Files {
        Files::from([("a".into(), Change::Write(File::text(text)))])
    }

    #[test]
    fn only_a_hosts_answer_may_differ_from_the_preview() {
        let answered = [
            ("1000000001".into(), "12".into()),
            ("1".into(), "10".into()),
        ];
        for (shown, real, same) in [
            (
                "id: 1000000001, version: 1.12.0",
                "id: 12, version: 1.12.0",
                true,
            ),
            ("issues/1 of 1000000001", "issues/10 of 12", true),
            ("issues/1 of 1000000001", "issues/10 of 13", false),
            ("plan: 1", "plan: 10", true),
            ("plan: 2", "plan: 10", false),
            ("a 1 b", "a 10 b!", false),
        ] {
            assert_eq!(derives(shown, real, &answered), same, "{shown} to {real}");
            let whole = files_derive(&files(shown), &files(real), &answered);
            assert_eq!(whole, same, "{shown} to {real}");
        }
        let value = |id: u64| json!({"id": id, "list": [1, "x"]});
        assert!(value_derives(&value(1_000_000_001), &value(12), &answered));
        assert!(!value_derives(&value(1_000_000_001), &value(13), &answered));
    }

    #[test]
    fn a_change_without_a_clear_answer_is_not_forgotten() {
        assert!(lost("POST /x: timed out").contains(LOST));
        assert!(unclear(504) && !unclear(501) && !unclear(422));
    }
}
