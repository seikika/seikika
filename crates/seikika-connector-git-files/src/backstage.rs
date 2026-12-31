//! `backstage: {deployment, orgFrom, uiUrl}`: Backstage descriptor files as the records
//! `seikika-connector-backstage` sends, with no Backstage running.
//!
//! - **The same records.** Each entity is one `backstage-<kind>` record with the id, slug and
//!   login the Catalog REST API's connector gives it ([`model`]), so `packages/backstage` maps
//!   both and ids do not change when a team turns Backstage off.
//! - **Relations** come from `spec` across every file read, in both directions, with the default
//!   kinds and namespaces of Backstage's `BuiltinKindsEntityProcessor` ([`relations`]).
//! - **Files.** `paths` may hold globs, and a `Location` adds files of its own repository. Another
//!   repository's files and URLs are never followed.
//! - **Groups and users decide access**, so they are read only from the repositories `orgFrom`
//!   names, and never with a guess: a problem in one of those files leaves both kinds as they
//!   were, and Seikika keeps the last good membership.
//! - **A mistake is not a deletion.** While a file cannot be read, a portal keeps what it declared
//!   before. Without that history, new claims that could conflict wait for repair ([`read`]).
//! - **An owner can hold access too**, so a second repository that declares an entity never
//!   changes it: the repository already read keeps the entry, also over a restart, and where none
//!   was, neither declaration is used ([`settle`]).

mod claims;
mod files;
mod kept;

use crate::documents::{Content, Files, ReadError, definition};
use crate::{GitFiles, repo_name};
use claims::Claims;
use files::Problems;
pub use files::{Descriptors, MAX_DESCRIPTOR, check_paths, first_reads, glob};
use seikika_connect::sdk::Out;
use seikika_connector_backstage::model::{self, DEFAULT_KINDS, EntityRef};
use serde::Deserialize as _;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// How long one read may answer for the kinds it has not answered yet. A portal asks for each
/// kind in its own command, and reading every repository once per kind would spend the API limit.
const SHARE: Duration = Duration::from_secs(60);
/// How many reasons for an incomplete read a portal is told. The log has them all.
const SHOWN: usize = 20;
/// The kinds that decide who belongs to what.
const ORG_KINDS: [&str; 2] = ["group", "user"];

/// The `backstage` setting.
pub struct Config {
    deployment: String,
    ui: Option<String>,
    /// The repositories whose groups and users count.
    org_from: BTreeSet<String>,
    /// An empty list says that no repository may define them.
    org_nowhere: bool,
}

impl Config {
    /// Read the setting, refusing one that would be misread. On a `host`, a repository's name can
    /// hold a project or group before a slash.
    pub fn parse(value: &Value, on_host: bool) -> Result<Self, String> {
        let given = value
            .as_object()
            .ok_or("`backstage` must be an object with a `deployment`")?;
        if let Some(key) = given
            .keys()
            .find(|k| !["deployment", "orgFrom", "uiUrl"].contains(&k.as_str()))
        {
            return Err(format!("`backstage` has no setting `{key}`"));
        }
        let text = |key: &str| match given.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(format!("`backstage.{key}` must be text")),
        };
        let deployment = text("deployment")?
            .filter(|d| model::valid_deployment(d))
            .ok_or(
                "`backstage.deployment` must be lowercase letters, digits and hyphens. Use the \
                 label the Backstage connector used, and ids stay the same",
            )?;
        let org_from = match given.get("orgFrom") {
            None | Some(Value::Null) => BTreeSet::new(),
            Some(Value::Array(names)) => names
                .iter()
                .map(|n| {
                    n.as_str()
                        .filter(|n| match on_host {
                            true => !n.is_empty() && !n.contains(['*', '?', '[', '{']),
                            false => repo_name(n),
                        })
                        .map(str::to_owned)
                        .ok_or(
                        "`backstage.orgFrom` must list repository names, without patterns: their \
                         files decide who belongs to each group",
                    )
                })
                .collect::<Result<_, _>>()?,
            Some(_) => return Err("`backstage.orgFrom` must be a list of repository names".into()),
        };
        let ui = text("uiUrl")?;
        if ui
            .as_ref()
            .is_some_and(|u| !u.starts_with("https://") && !u.starts_with("http://"))
        {
            return Err("`backstage.uiUrl` must be an http or https URL".into());
        }
        Ok(Config {
            deployment,
            ui,
            org_nowhere: given.get("orgFrom").is_some_and(Value::is_array) && org_from.is_empty(),
            org_from,
        })
    }
}

/// The record kinds offered. Groups and users are among them without `orgFrom` too, so asking for
/// them fails with the reason instead of finding none.
pub fn kinds() -> Vec<String> {
    DEFAULT_KINDS
        .iter()
        .map(|k| model::record_kind(k))
        .collect()
}

/// One entity and the file that declares it.
#[derive(Clone)]
struct Entity {
    reference: EntityRef,
    repo: String,
    path: String,
    doc: Value,
}

/// The repository each entity was last read from, by the entity's canonical reference.
pub type Known = BTreeMap<String, String>;

/// The files that a `Location` names in vain, as (repository, path), and that took nothing with
/// them. Some catalogs have one for years, and it must not hold up what is removed later.
type Dead = BTreeSet<(String, String)>;

/// What the connector remembers between commands.
#[derive(Default)]
pub struct State {
    pub known: Known,
    dead: Dead,
    claims: Claims,
    last: Option<Look>,
}

impl State {
    /// Start from what the portal kept of an earlier process, as far as it still applies.
    pub fn restore(source: &GitFiles, config: &Config, kept: &str) -> Self {
        kept::restore(source, config, kept).unwrap_or_default()
    }

    /// The repositories whose directory is gone from the checkouts, though entities were read from
    /// it. A checkout that is made again, or a disk that is not mounted, looks the same as a
    /// repository that somebody took away, so an empty directory has to say that it was meant.
    /// A code host lists its repositories itself, and what it leaves out is gone. So is what a
    /// changed setting, which leaves no last look, no longer reads.
    pub fn vanished(&self, source: &GitFiles, repos: &[String]) -> BTreeSet<String> {
        let is_same = source.root.is_some() && self.last.is_some();
        let holders = self.known.values().filter(|_| is_same);
        holders.filter(|r| !repos.contains(r)).cloned().collect()
    }

    /// Start on a portal that has no records of this connector.
    pub fn of_a_new_portal() -> Self {
        State {
            claims: Claims::of_a_new_portal(),
            ..State::default()
        }
    }

    /// Whether no files have been read, and nothing was restored.
    pub fn is_new(&self) -> bool {
        self.last.is_none() && self.known.is_empty()
    }

    /// Have the next command look at the files again. What they declared until now stays, for the
    /// ones that turn out to be broken.
    pub fn forget(&mut self) {
        if let Some(last) = &mut self.last {
            last.at = None;
        }
    }
}

/// What the repositories declare.
#[derive(Default)]
struct Catalog {
    entities: Vec<Entity>,
    /// Whether `entities` has all groups and users: those of this look at the files, or of the last
    /// one that found no problem with them.
    org_known: bool,
    /// Why the groups and users of this look cannot be trusted to be all of them.
    org_problem: Option<String>,
    /// Whether everything that broken files declared is known, and among `entities`. It is not when
    /// they were broken when a portal first read them.
    whole: bool,
    /// Files and entries that could not be read, and why.
    broken: Vec<String>,
    /// Files that a `Location` names and that do not exist, and the like, when nothing that was
    /// declared before is gone with them.
    missing: Vec<String>,
    dead: Dead,
    /// The repositories with such a file or entry.
    broken_repos: BTreeSet<String>,
    /// Those, and the ones where a `Location` names a file that is not there.
    unread: BTreeSet<String>,
    /// The files that name others, as (repository, path), and the broken ones that did.
    indexes: BTreeSet<(String, String)>,
    /// The repositories with none of the files in `paths`.
    without: BTreeSet<String>,
}

impl Catalog {
    fn holders(&self) -> Known {
        let entities = by_repo(&self.entities);
        entities.map(|(repo, name)| (name, repo.into())).collect()
    }

    /// Whether a file that cannot be read may have declared a group or user. One that did not,
    /// when everything could be read, holds up nobody's removal. What it named is `held`.
    fn org_file(&self, repo: &str, path: &str) -> bool {
        let mut org = self.entities.iter().filter(|e| is_org(&e.reference.kind));
        !(self.whole && self.org_known) || org.any(|e| e.repo == repo && e.path == path)
    }

    /// The entity that `doc` was when its kind was last written right. A kind that is not read is
    /// skipped, so with a letter wrong the entity would look deleted.
    fn mistyped(&self, repo: &str, path: &str, doc: &Value) -> Option<String> {
        let kind = doc["kind"].as_str().unwrap_or_default();
        if DEFAULT_KINDS.contains(&kind) || kind == "Location" || !doc.is_object() {
            return None;
        }
        let same = |e: &&Entity| {
            let mut now = doc.clone();
            now["kind"] = e.reference.kind.as_str().into();
            (e.repo.as_str(), e.path.as_str()) == (repo, path)
                && (kind.is_empty() || is_near(kind, &e.reference.kind))
                && EntityRef::of(&now).is_some_and(|r| r.canonical() == e.reference.canonical())
        };
        let entity = self.entities.iter().find(same)?;
        Some(entity.reference.canonical())
    }
}

/// The last look at the files, and the kinds it has answered.
struct Look {
    /// When, unless a file changed since.
    at: Option<Instant>,
    catalog: Catalog,
    /// The text that lets a later process start from this look.
    kept: String,
    answered: BTreeSet<String>,
}

impl Look {
    /// Whether this look can answer `kinds`: it is recent, no person waits for a newer one, and
    /// it has answered none of them, so a kind is never read twice from one look at the files.
    fn answers(&self, kinds: &BTreeSet<String>, priority: &str) -> bool {
        self.at.is_some_and(|at| at.elapsed() < SHARE)
            && matches!(priority, "background" | "freshness")
            && self.answered.is_disjoint(kinds)
    }
}

/// Answer a resync of `record_kinds`.
pub async fn resync(
    source: &GitFiles,
    config: &Config,
    record_kinds: &[String],
    priority: &str,
    state: &mut State,
    out: &mut Out,
) -> Result<(), String> {
    let mut kinds = record_kinds
        .iter()
        .map(|k| {
            model::backstage_kind(k)
                .filter(|_| self::kinds().contains(k))
                .map(str::to_owned)
                .ok_or(format!("{k} is not a record kind of `backstage`"))
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    if config.org_nowhere {
        // There are none, which is a complete answer: the portal would count another as a failed
        // read forever. It still holds back the removal of groups that an earlier setting read.
        for kind in kinds.iter().filter(|k| is_org(k)) {
            out.snapshot_complete(&model::record_kind(kind));
        }
        kinds.retain(|k| !is_org(k));
    }
    if kinds.is_empty() {
        return Ok(());
    }
    if config.org_from.is_empty() && ORG_KINDS.iter().any(|k| kinds.contains(*k)) {
        return Err(
            "groups and users decide access, so they are read only from repositories you name: \
             set `backstage.orgFrom`, or leave backstage-group and backstage-user out of `records`"
                .into(),
        );
    }
    if !state
        .last
        .as_ref()
        .is_some_and(|l| l.answers(&kinds, priority))
    {
        look(source, config, state, out).await?;
    }
    let last = state.last.as_mut().expect("looked above");
    emit(source, config, &last.catalog, &kinds, out)?;
    // With each command, because the portal keeps none from one that fails.
    out.connector_state(&last.kept);
    last.answered.extend(kinds);
    Ok(())
}

/// Send the records of `kinds`.
///
/// A portal removes what a complete read of a kind leaves out, so a kind is complete only when what
/// the broken files declared before is known and sent again. Each problem is reported, which makes
/// the read `partial`: it shows as failed, and the next one comes as soon as after a good one. An
/// export, which has no `welcome` and keeps nothing, gets what could be read.
fn emit(
    source: &GitFiles,
    config: &Config,
    catalog: &Catalog,
    kinds: &BTreeSet<String>,
    out: &mut Out,
) -> Result<(), String> {
    let serving = out.has("open");
    let org_known = catalog.org_known && (serving || catalog.org_problem.is_none());
    let (records, unsent) = records(source, config, catalog, kinds, org_known, out);
    if let Some(problem) = &catalog.org_problem
        && !org_known
        && (kinds.iter().all(|k| is_org(k)) || (!serving && lacks_org(kinds, unsent)))
    {
        return Err(problem.clone());
    }
    for (kind, id, data) in records {
        out.record(&kind, &id, data);
    }
    for kind in kinds {
        let complete = match is_org(kind) {
            true => org_known,
            false => !serving || (catalog.whole && unsent == 0),
        };
        if complete {
            out.snapshot_complete(&model::record_kind(kind));
        }
    }
    if serving {
        report(catalog, unsent, kinds, out);
    } else {
        count_mistakes(catalog, out);
    }
    Ok(())
}

/// The records of `kinds`, as (kind, id, data), and how many entities have to wait until the
/// groups and users are known.
fn records(
    source: &GitFiles,
    config: &Config,
    catalog: &Catalog,
    kinds: &BTreeSet<String>,
    org_known: bool,
    out: &mut Out,
) -> (Vec<(String, String, Value)>, usize) {
    let mut relations = relations(&catalog.entities);
    let docs: Vec<Value> = catalog.entities.iter().map(|e| e.doc.clone()).collect();
    let logins = model::logins(&docs);
    if kinds.contains("user")
        && let Some(shared) = model::shared_logins(&logins)
    {
        out.log("warn", &shared);
    }
    let absent = absent_apis(&relations, &catalog.entities);
    let (mut records, mut unsent) = (Vec::new(), 0);
    for (entity, mut doc) in catalog.entities.iter().zip(docs) {
        let kind = entity.reference.kind.to_lowercase();
        if !kinds.contains(&kind) || (is_org(&kind) && !org_known) {
            continue;
        }
        let related = relations
            .remove(&entity.reference.canonical())
            .unwrap_or_default();
        // A person's id is their email, which only the organization's files hold. Without them an
        // owner would become somebody else.
        if !org_known && related.iter().any(|(_, to)| to.starts_with("user:")) {
            unsent += 1;
            continue;
        }
        doc["relations"] = related
            .into_iter()
            .map(|(relation, target)| json!({"type": relation, "targetRef": target}))
            .collect();
        doc["metadata"]["namespace"] = entity.reference.namespace.clone().into();
        // Where a running Backstage says it too, so that whoever sees the entity can find its file.
        let annotations = &mut doc["metadata"]["annotations"];
        if annotations.is_object() || annotations.is_null() {
            let location = source.location(&entity.repo, &entity.path);
            annotations["backstage.io/managed-by-location"] = location.into();
        }
        if let Some((id, mut data)) =
            model::record(&config.deployment, &doc, config.ui.as_deref(), &logins)
        {
            model::name_missing_apis(&mut data, &absent);
            data["repo"] = entity.repo.clone().into();
            data["path"] = entity.path.clone().into();
            records.push((model::record_kind(&kind), id, data));
        }
    }
    (records, unsent)
}

/// Whether an answer for `kinds` misses something when the groups and users are not known.
fn lacks_org(kinds: &BTreeSet<String>, unsent: usize) -> bool {
    unsent > 0 || kinds.iter().any(|k| is_org(k))
}

/// A read without a portal has no failed read to show its mistakes on, so it ends with an error.
fn count_mistakes(catalog: &Catalog, out: &mut Out) {
    let mistakes = catalog.broken.len() + catalog.missing.len();
    if mistakes > 0 {
        let what = format!("mistakes in the files: {mistakes}, each in a line above");
        out.log("error", &what);
    }
}

/// Tell a portal why what it got is not all, or not new.
fn report(catalog: &Catalog, unsent: usize, kinds: &BTreeSet<String>, out: &mut Out) {
    let org = catalog.org_problem.iter();
    let org = org.filter(|_| lacks_org(kinds, unsent));
    let mistakes = || catalog.broken.iter().chain(&catalog.missing);
    for problem in mistakes().take(SHOWN).chain(org) {
        out.error("source", problem, None);
    }
    let more = mistakes().count().saturating_sub(SHOWN);
    if more > 0 {
        let what = format!("{more} more mistakes in the files, which the log names");
        out.error("source", &what, None);
    }
    if unsent > 0 {
        out.log(
            "warn",
            &format!(
                "{unsent} entities name a person and stay as they were, because people's emails \
                 are not known until the groups and users can be read"
            ),
        );
    }
}

/// The APIs that entities use or provide and that no file declares.
fn absent_apis(relations: &Relations, entities: &[Entity]) -> BTreeSet<String> {
    let mut absent: BTreeSet<String> = relations
        .values()
        .flatten()
        .filter(|(relation, _)| matches!(*relation, "consumesApi" | "providesApi"))
        .map(|(_, target)| target.clone())
        .collect();
    for entity in entities {
        absent.remove(&entity.reference.canonical());
    }
    absent
}

/// Learn which repository holds each entity, for a command that needs no records of them.
pub async fn learn(
    source: &GitFiles,
    config: &Config,
    state: &mut State,
    out: &mut Out,
) -> Result<(), String> {
    if state.known.is_empty() {
        look(source, config, state, out).await?;
    }
    Ok(())
}

/// Look at every repository's files, and remember what they declare.
async fn look(
    source: &GitFiles,
    config: &Config,
    state: &mut State,
    out: &mut Out,
) -> Result<(), String> {
    let mut claims = state.claims.clone();
    let catalog = read(source, config, state, &mut claims, out).await?;
    let before = std::mem::take(&mut state.known);
    let mut known = before.clone();
    // What a broken file declared may not be among the entities. Its repository holds it until the
    // file can be read.
    known.retain(|name, repo| {
        !catalog.whole && catalog.broken_repos.contains(repo) && !claims.is_disputed(name)
    });
    known.extend(catalog.holders());
    let unread = catalog.unread.iter().map(String::as_str).collect();
    claims.looked(&before, &known, &unread);
    state.known = known;
    state.dead = catalog.dead.clone();
    state.claims = claims;
    state.last = Some(Look {
        at: Some(Instant::now()),
        kept: kept::keep(source, config, &catalog, state),
        catalog,
        answered: BTreeSet::new(),
    });
    Ok(())
}

/// What is wrong when a repository that `orgFrom` names is not there.
fn absent_org(config: &Config, repos: &[String]) -> Option<String> {
    let absent = config.org_from.iter().find(|r| !repos.contains(r))?;
    Some(format!(
        "`backstage.orgFrom` names {absent}, which is not among the repositories read"
    ))
}

/// Read every repository's descriptor files. What a broken file declared comes from the `last` look.
async fn read(
    source: &GitFiles,
    config: &Config,
    state: &State,
    claims: &mut Claims,
    out: &mut Out,
) -> Result<Catalog, String> {
    let State { known, dead, .. } = state;
    let last = state.last.as_ref().map(|l| &l.catalog);
    let repos = source.warm_repos().await?;
    let mut org_said: Vec<String> = absent_org(config, &repos).into_iter().collect();
    let mut found = Found::default();
    let mut broken = Broken::default();
    for repo in &repos {
        let trusted = config.org_from.contains(repo);
        let mut descriptors = Descriptors::read(source, repo).await?;
        found.note(repo, &descriptors);
        if let Some(last) = last {
            descriptors.read_again(source, repo, last, dead).await?;
        }
        let org_problems = found.collect(repo, descriptors, trusted, last, &mut broken, out);
        org_said.extend_from_slice(org_problems.said());
    }
    broken.vanished(state.vanished(source, &repos), known, &found.declared);
    if last.is_none() {
        broken.recall(known, dead, &found.declared);
    }
    broken.absent(dead, out);
    let held = broken.held(last, &found.declared);
    if org_said.is_empty() {
        org_said.extend(broken.lost_person(&held));
    }
    let mut org_problem = org_said.first().cloned();
    let whole = broken.why.is_empty() || last.is_some_and(|l| l.whole);
    let why = broken.tell(whole, claims.is_sure(), out);
    if last.is_none_or(|l| l.without != found.without) {
        tell_without(&found.without, repos.len(), &source.paths, out);
    }
    if found.declared.is_empty() && org_problem.is_none() {
        return Err(format!(
            "no Backstage entities found in {} repositories; check `org`, `root`, `paths` and what \
             the token may read",
            repos.len()
        ));
    }
    found.tell(out);
    let names = broken.unreadable(last, known, &held, &found.declared);
    let (mut entities, twice) =
        settle(found.declared, known, claims, &names, &mut org_problem, out);
    let all_sent = broken.retain_confirmed(&mut entities, known, claims, whole, out);
    // A portal that has what waits here, from before this connector's memory, must not remove it.
    let whole = whole && (all_sent || last.is_some_and(|l| l.whole));
    broken.missing.extend(found.misspelled);
    broken.missing.extend(twice);
    if org_said.is_empty() {
        org_said.extend(org_problem.clone());
    }
    log_org(&org_said, out);
    resolve_definitions(source, &mut entities, out).await?;
    entities.extend(held);
    if org_problem.is_some() {
        keep_org(&mut entities, last);
    }
    entities.sort_by_cached_key(|e| e.reference.canonical());
    Ok(Catalog {
        entities,
        org_known: org_problem.is_none() || last.is_some_and(|l| l.org_known),
        org_problem,
        whole,
        broken: why,
        unread: broken.unread().into_iter().map(Into::into).collect(),
        missing: broken.missing,
        dead: broken.dead,
        broken_repos: broken.why.into_keys().collect(),
        indexes: broken.indexes,
        without: found.without,
    })
}

/// Put the groups and users of the `last` look, if it knew them all, in place of these.
fn keep_org(entities: &mut Vec<Entity>, last: Option<&Catalog>) {
    if let Some(last) = last.filter(|l| l.org_known) {
        entities.retain(|e| !is_org(&e.reference.kind));
        let org = last.entities.iter().filter(|e| is_org(&e.reference.kind));
        entities.extend(org.cloned());
    }
}

/// Log what is wrong with the groups and users. Someone who was taken out of a team keeps their
/// access until it is fixed, so the failed read alone is not enough.
fn log_org(said: &[String], out: &mut Out) {
    for problem in said {
        out.log(
            "error",
            &format!("groups and users stay as they were until this is fixed: {problem}"),
        );
    }
}

/// What could not be read.
#[derive(Default)]
struct Broken {
    /// Repositories with a `Location` that names a file in vain. That can confirm a deletion, but
    /// cannot settle an earlier conflict between repositories where neither held the entity.
    vain: BTreeSet<String>,
    /// Why, by repository.
    why: BTreeMap<String, Problems>,
    files: BTreeSet<(String, String)>,
    /// Entities whose entry is refused, with the repository and file it is in.
    entries: BTreeSet<(String, String)>,
    /// The files that were read.
    read: BTreeSet<(String, String)>,
    /// The files that are named and not there, and why that is said.
    absent: BTreeMap<(String, String), String>,
    /// The repositories where one of them may stand for a file that was read before.
    lost: BTreeSet<String>,
    /// What to say of the others.
    missing: Vec<String>,
    dead: Dead,
    /// The files that name others, now or before they broke.
    indexes: BTreeSet<(String, String)>,
}

impl Broken {
    /// A partial upsert can change access even without snapshot_complete. Decide before
    /// computing relations, learning document holders or saving the cursor for another kind.
    /// Returns whether all of them are.
    fn retain_confirmed(
        &self,
        entities: &mut Vec<Entity>,
        known: &Known,
        claims: &Claims,
        whole: bool,
        out: &mut Out,
    ) -> bool {
        if !out.has("open") || (self.why.is_empty() && self.vain.is_empty()) {
            return true;
        }
        let before = entities.len();
        let unread = self.unread();
        // Membership has its own trust boundary and must still reflect removals when unrelated
        // files break. With complete history, settle already protected previous holders.
        entities.retain(|entity| {
            let name = entity.reference.canonical();
            is_org(&entity.reference.kind)
                || known
                    .get(&name)
                    .is_some_and(|repo| whole || repo == &entity.repo)
                || claims.may_claim(&name, &entity.repo, &unread)
        });
        let all = entities.len() == before;
        if !all {
            out.log(
                "warn",
                "new catalog entries are waiting for other repositories to be readable",
            );
        }
        all
    }

    /// The repositories that may declare more than could be read.
    fn unread(&self) -> BTreeSet<&str> {
        let repos = self.vain.iter().chain(self.why.keys());
        repos.map(String::as_str).collect()
    }

    fn file(&mut self, repo: &str, path: &str, why: String) {
        self.files.insert((repo.to_owned(), path.to_owned()));
        self.why.entry(repo.to_owned()).or_default().push(why);
    }

    /// Add what one repository's files leave unknown, and to `org_problems` what may be said there
    /// of groups and users: only a `trusted` repository has any, in an `org_file`.
    fn add(
        &mut self,
        repo: &str,
        descriptors: &mut Descriptors,
        org_file: impl Fn(&str) -> bool,
        trusted: bool,
        org_problems: &mut Problems,
    ) {
        if descriptors.lost {
            self.lost.insert(repo.to_owned());
        }
        for (path, why) in std::mem::take(&mut descriptors.missing) {
            if org_file(&path) {
                org_problems.push(why.clone());
            }
            self.vain.insert(repo.to_owned());
            self.absent.insert((repo.to_owned(), path), why);
        }
        let named = std::mem::take(&mut descriptors.indexes).into_iter();
        self.indexes
            .extend(named.map(|path| (repo.to_owned(), path)));
        let cut = trusted && descriptors.is_cut;
        for (path, why) in std::mem::take(&mut descriptors.unread) {
            if cut || org_file(&path) {
                org_problems.push(why.clone());
            }
            self.file(repo, &path, why);
        }
    }

    /// Keep what the repositories `gone` from the checkouts declared, unless others declare all of it
    /// now, as after a new name for the directory.
    fn vanished(&mut self, gone: BTreeSet<String>, known: &Known, declared: &[Entity]) {
        let declared: BTreeSet<String> = by_repo(declared).map(|(_, name)| name).collect();
        for repo in gone {
            let held = known.iter().filter(|(_, holder)| **holder == repo);
            let held = held.filter(|(name, _)| !declared.contains(*name)).count();
            if held > 0 {
                let why = format!(
                    "the directory {repo} is gone from `root`; to remove what it declared, make it \
                     again and leave it empty"
                );
                self.why.entry(repo.clone()).or_default().push(why);
                self.lost.insert(repo);
            }
        }
    }

    /// Without a last look, a file that is not there may have declared what is only `known` by name.
    fn recall(&mut self, known: &Known, dead: &Dead, declared: &[Entity]) {
        let declared: BTreeSet<(&str, String)> = by_repo(declared).collect();
        let gone = known
            .iter()
            .filter(|(name, repo)| !declared.contains(&(repo.as_str(), (*name).clone())));
        let gone: BTreeSet<&String> = gone.map(|(_, repo)| repo).collect();
        let new = self.absent.keys().filter(|place| !dead.contains(*place));
        let lost = new.map(|(repo, _)| repo).filter(|repo| gone.contains(repo));
        self.lost.extend(lost.cloned());
    }

    /// Why nobody can be sure of groups and users. A file that named others, or names the wrong
    /// ones, says nothing of people unless one of them is gone with it.
    fn lost_person(&self, held: &[Entity]) -> Option<String> {
        let person = held.iter().find(|e| is_org(&e.reference.kind))?;
        self.why.get(&person.repo).and_then(Problems::first)
    }

    /// Sort the files that are not there. In a repository that lost something, its entities stay.
    fn absent(&mut self, dead: &Dead, out: &mut Out) {
        let mut others: BTreeMap<String, Problems> = BTreeMap::new();
        for (place, why) in std::mem::take(&mut self.absent) {
            let is_lost = self.lost.contains(&place.0) && !dead.contains(&place);
            let problems = if is_lost { &mut self.why } else { &mut others };
            problems.entry(place.0.clone()).or_default().push(why);
            if !is_lost {
                self.dead.insert(place);
            }
        }
        for problem in others.values().flat_map(Problems::said) {
            out.log("warn", problem);
            self.missing.push(problem.clone());
        }
    }

    /// Log what could not be read, and return it.
    fn tell(&self, whole: bool, sure: bool, out: &mut Out) -> Vec<String> {
        let effect = if whole {
            "what it declared before stays until it is repaired"
        } else if sure {
            "what it declares is not known until it is repaired"
        } else {
            "repair the catalog before accepting new claims from other repositories"
        };
        let why = self.why();
        for why in &why {
            out.log("warn", &format!("{why}; {effect}"));
        }
        why
    }

    /// Why, with each repository's first problem ahead of anyone's second.
    fn why(&self) -> Vec<String> {
        let each = self.why.values().flat_map(|p| p.said().iter().enumerate());
        let mut why: Vec<_> = each.collect();
        why.sort_by_key(|(nth, _)| *nth);
        why.into_iter().map(|(_, said)| said.clone()).collect()
    }

    /// An entry that Backstage would refuse. Without a name it could be any entity of its file.
    fn entry(&mut self, repo: &str, path: &str, reference: Option<String>, why: String) {
        match reference {
            Some(reference) => {
                self.entries.insert((repo.to_owned(), reference));
                self.why.entry(repo.to_owned()).or_default().push(why);
            }
            None => self.file(repo, path, why),
        }
    }

    /// The entities that nobody else may declare now: those `held`, or when it is not known what
    /// the broken files declared, those `known` to be of a repository that has one.
    fn unreadable(
        &self,
        last: Option<&Catalog>,
        known: &Known,
        held: &[Entity],
        declared: &[Entity],
    ) -> BTreeSet<String> {
        if last.is_some_and(|l| l.whole) {
            return by_repo(held).map(|(_, name)| name).collect();
        }
        let declared: BTreeSet<(&str, String)> = by_repo(declared).collect();
        let missing = known.iter().filter(|(name, repo)| {
            self.why.contains_key(*repo) && !declared.contains(&(repo.as_str(), (*name).clone()))
        });
        missing.map(|(name, _)| name.clone()).collect()
    }

    /// The entities last read from what is broken now, and not declared by their repository
    /// elsewhere. A broken file can also have named the files that others were in, and so can one
    /// that names a file in vain.
    fn held(&mut self, last: Option<&Catalog>, declared: &[Entity]) -> Vec<Entity> {
        if let Some(last) = last {
            let named = last.indexes.intersection(&self.files);
            self.indexes.extend(named.cloned());
        }
        let declared: BTreeSet<(&str, String)> = by_repo(declared).collect();
        let indexes = self.files.intersection(&self.indexes);
        let repos = indexes.map(|(repo, _)| repo).chain(&self.lost);
        let repos: BTreeSet<&str> = repos.map(String::as_str).collect();
        let before = last.map(|l| l.entities.as_slice()).unwrap_or_default();
        let held = before.iter().filter(|e| {
            let name = e.reference.canonical();
            let place = (e.repo.clone(), e.path.clone());
            !declared.contains(&(e.repo.as_str(), name.clone()))
                && (self.entries.contains(&(e.repo.clone(), name))
                    || self.files.contains(&place)
                    || (repos.contains(e.repo.as_str()) && !self.read.contains(&place)))
        });
        held.cloned().collect()
    }
}

/// What the documents of every file turned out to be.
#[derive(Default)]
struct Found {
    declared: Vec<Entity>,
    /// Kinds that are not read, and how many documents have each.
    skipped: BTreeMap<String, usize>,
    /// Files with groups or users in a repository that `orgFrom` does not name.
    org_elsewhere: BTreeSet<String>,
    /// Documents without a kind, or of one that looks like one that is read, and what to say of each.
    misspelled: BTreeSet<String>,
    /// The repositories with none of the files in `paths`.
    without: BTreeSet<String>,
}

impl Found {
    /// Remember a repository that has none of the files in `paths`.
    fn note(&mut self, repo: &str, descriptors: &Descriptors) {
        if descriptors.files.is_empty() && descriptors.unread.is_empty() {
            self.without.insert(repo.to_owned());
        }
    }

    /// Sort what one repository's files declare, and return what is wrong with its groups and
    /// users. Only a `trusted` repository has any. `last` is what the last look found.
    fn collect(
        &mut self,
        repo: &str,
        mut descriptors: Descriptors,
        trusted: bool,
        last: Option<&Catalog>,
        broken: &mut Broken,
        out: &mut Out,
    ) -> Problems {
        for problem in &descriptors.outside {
            out.log("warn", problem);
        }
        // What an organization repository gets wrong could take people out of their groups, so
        // it leaves groups and users as they were. An entry of another kind says nothing of them.
        let org_file = |path: &str| trusted && last.is_none_or(|l| l.org_file(repo, path));
        let mut org_problems = Problems::default();
        broken.add(repo, &mut descriptors, org_file, trusted, &mut org_problems);
        for (path, text) in &descriptors.files {
            broken.read.insert((repo.to_owned(), path.clone()));
            for doc in documents(text) {
                let doc = match doc {
                    Ok(doc) => doc,
                    Err(e) => {
                        let why = format!("{repo}/{path}: {e}");
                        if org_file(path) {
                            org_problems.push(why.clone());
                        }
                        broken.file(repo, path, why);
                        continue;
                    }
                };
                let kind = doc["kind"].as_str().unwrap_or_default().to_owned();
                if let Some(old) = last.and_then(|l| l.mistyped(repo, path, &doc)) {
                    let why = format!(
                        "{repo}/{path}: {kind:?} is not a kind that is read, and {old} was declared here"
                    );
                    match is_org(old.split(':').next().unwrap_or_default()) {
                        true => org_problems.push(why),
                        false => broken.entry(repo, path, Some(old), why),
                    }
                    continue;
                }
                // A name that is not valid says nothing of the entity that had another one.
                let reference = EntityRef::of(&doc)
                    .filter(has_valid_name)
                    .map(|r| r.canonical());
                if let Err(e) = self.sort(repo, path, trusted, doc) {
                    let why = format!("{repo}/{path}: {e}");
                    if is_org(&kind) {
                        org_problems.push(why);
                    } else {
                        broken.entry(repo, path, reference, why);
                    }
                }
            }
        }
        org_problems
    }

    fn sort(&mut self, repo: &str, path: &str, trusted: bool, doc: Value) -> Result<(), String> {
        let kind = doc["kind"].as_str().unwrap_or("no kind");
        if !DEFAULT_KINDS.contains(&kind) {
            if doc["kind"].is_null() && doc.is_object() {
                let why = format!("{repo}/{path}: an entry has no kind, so it is not read");
                self.misspelled.insert(why);
            } else if let Some(read) = meant(kind) {
                let why = format!("{repo}/{path}: kind {kind:?} is not read, but {read} is");
                self.misspelled.insert(why);
            } else if kind != "Location" {
                *self.skipped.entry(kind.to_owned()).or_default() += 1;
            }
        } else if is_org(kind) && !trusted {
            self.org_elsewhere.insert(format!("{repo}/{path}"));
        } else {
            self.declared.push(Entity {
                reference: check(&doc)?,
                repo: repo.to_owned(),
                path: path.to_owned(),
                doc,
            });
        }
        Ok(())
    }

    fn tell(&self, out: &mut Out) {
        if !self.org_elsewhere.is_empty() {
            out.log(
                "warn",
                &format!(
                    "groups and users in {} are not read: `backstage.orgFrom` does not name the \
                     repository",
                    some(&self.org_elsewhere)
                ),
            );
        }
        for problem in &self.misspelled {
            out.log("warn", problem);
        }
        if !self.skipped.is_empty() {
            let kinds = self.skipped.iter().map(|(kind, n)| format!("{kind} ({n})"));
            let kinds = some(&kinds.collect());
            out.log("warn", &format!("kinds not read: {kinds}"));
        }
    }
}

fn is_org(kind: &str) -> bool {
    ORG_KINDS.iter().any(|k| k.eq_ignore_ascii_case(kind))
}

/// Which repository declares which entity.
fn by_repo(entities: &[Entity]) -> impl Iterator<Item = (&str, String)> {
    let entities = entities.iter();
    entities.map(|e| (e.repo.as_str(), e.reference.canonical()))
}

/// One declaration for each entity.
///
/// Whoever writes an entity's file chooses its owner and tags, and a portal may grant access on
/// both. So when two repositories declare one entity, the one it was last read from keeps it.
/// When neither was, as on a portal's first read, neither is used: picking one, by name or by
/// order, would let anybody take an entity over. Groups and users fail the read instead, which
/// keeps the last good membership. Also returns what to say of every entity that is declared twice.
fn settle(
    declared: Vec<Entity>,
    known: &Known,
    claims: &mut Claims,
    held: &BTreeSet<String>,
    org_problem: &mut Option<String>,
    out: &mut Out,
) -> (Vec<Entity>, Vec<String>) {
    let mut by_reference: BTreeMap<String, Vec<Entity>> = BTreeMap::new();
    for entity in declared {
        let same = by_reference.entry(entity.reference.canonical());
        same.or_default().push(entity);
    }
    let (mut settled, mut twice) = (Vec::new(), Vec::new());
    for (key, same) in by_reference {
        if held.contains(&key) {
            // Its own file is broken, and nobody else may take it over meanwhile.
            let (other, holder) = (&same[0], &known[&key]);
            let what = format!(
                "{key} is declared in {}/{}, and belongs to {holder}, where it cannot be read \
                 now, so it stays as it was",
                other.repo, other.path
            );
            out.log("warn", &what);
            twice.push(what);
            continue;
        }
        if same.len() == 1 {
            settled.extend(same);
            continue;
        }
        let places: BTreeSet<String> = same
            .iter()
            .map(|e| format!("{}/{}", e.repo, e.path))
            .collect();
        let times = if places.len() == 1 {
            " more than once"
        } else {
            ""
        };
        let what = format!("{key} is declared{times} in {}", some(&places));
        if is_org(&same[0].reference.kind) {
            org_problem.get_or_insert(what);
            continue;
        }
        let one_repo = same.iter().all(|e| e.repo == same[0].repo);
        let holder = if one_repo {
            Some(same[0].repo.clone())
        } else {
            let declarers = same.iter().map(|e| e.repo.clone()).collect();
            claims.holder(&key, declarers, known)
        };
        let (level, what) = match holder.and_then(|repo| pick(same, &repo)) {
            None => (
                "error",
                format!("{what}, so it is left out until only one repository declares it"),
            ),
            Some(kept) => {
                let used = match times {
                    "" => format!("{what}; {}/{} is used", kept.repo, kept.path),
                    _ => format!("{what}; the last one is used"),
                };
                settled.push(kept);
                ("warn", used)
            }
        };
        out.log(level, &what);
        twice.push(what);
    }
    (settled, twice)
}

/// Say which of `all` repositories have none of the files in `paths`. That is usual for some, so
/// it is not a warning, but nothing else tells a file in an unexpected place from a missing one.
pub fn tell_without(without: &BTreeSet<String>, all: usize, paths: &[String], out: &mut Out) {
    if without.is_empty() {
        return;
    }
    let paths = paths.join(", ");
    let (some, n) = (some(without), without.len());
    out.log(
        "info",
        &format!("{n} of {all} repositories have none of the files in `paths` ({paths}): {some}"),
    );
}

/// The declaration to use of those in `repo`: the last one of its first file, because the last one
/// of a file is what Backstage uses too.
fn pick(same: Vec<Entity>, repo: &str) -> Option<Entity> {
    let mut same: Vec<Entity> = same.into_iter().filter(|e| e.repo == repo).collect();
    let first = same.first()?.path.clone();
    let last = same.iter().rposition(|e| e.path == first)?;
    Some(same.swap_remove(last))
}

/// The first few names, and how many more there are.
fn some(names: &BTreeSet<String>) -> String {
    let shown: Vec<&str> = names.iter().take(5).map(String::as_str).collect();
    match names.len().saturating_sub(shown.len()) {
        0 => shown.join(", "),
        more => format!("{} and {more} more", shown.join(", ")),
    }
}

/// The YAML documents of a file. Reading stops at the first one that is not YAML.
///
/// A key written twice is an error, as in YAML itself and in Backstage. The JSON value would keep
/// the last one, so two entities without a `---` between them would read as the second, and the
/// first would be removed.
fn documents(text: &str) -> Vec<Result<Value, String>> {
    let mut found = Vec::new();
    let strict = serde_norway::Deserializer::from_str(text);
    for (doc, strict) in serde_norway::Deserializer::from_str(text).zip(strict) {
        match Value::deserialize(doc) {
            Ok(Value::Null) => {}
            Ok(doc) => found.push(match serde_norway::Value::deserialize(strict) {
                Ok(_) => Ok(doc),
                Err(e) => Err(format!(
                    "not valid YAML: {e}. A `---` may be missing between two entities"
                )),
            }),
            Err(e) => {
                found.push(Err(format!("not valid YAML: {e}")));
                break;
            }
        }
    }
    found
}

/// The entity's reference, if Backstage would accept it: its API version, a valid name, and the
/// `spec` fields its kind requires.
fn check(doc: &Value) -> Result<EntityRef, String> {
    let kind = doc["kind"].as_str().unwrap_or_default();
    let name = doc["metadata"]["name"].as_str().unwrap_or_default();
    let what = format!("{kind} {name:?}");
    if !matches!(
        doc["apiVersion"].as_str(),
        Some("backstage.io/v1alpha1" | "backstage.io/v1beta1")
    ) {
        return Err(format!("{what} has no Backstage apiVersion"));
    }
    // Backstage also refuses a name over 63 characters. It says nothing about the entity, so a
    // component Backstage never showed can appear here.
    let reference = EntityRef::of(doc)
        .filter(has_valid_name)
        .ok_or_else(|| format!("{what} has no valid name and namespace"))?;
    let required: &[&str] = match kind {
        "Component" => &["type", "lifecycle", "owner"],
        "API" => &["type", "lifecycle", "owner", "definition"],
        "Resource" => &["type", "owner"],
        "System" | "Domain" => &["owner"],
        "Group" => &["type", "children"],
        "User" => &["memberOf"],
        _ => &[],
    };
    // An MCP server API names `remotes` where the others have a definition.
    let remotes = !doc["spec"]["remotes"].is_null();
    match required
        .iter()
        .find(|f| doc["spec"][**f].is_null() && !(**f == "definition" && remotes))
    {
        Some(field) => Err(format!("{what} has no spec.{field}")),
        None => Ok(reference),
    }
}

fn has_valid_name(reference: &EntityRef) -> bool {
    is_name(&reference.name) && is_name(&reference.namespace)
}

/// The kind that is read and that `kind` looks like, though it is not known to have been one. Short
/// names are alike by chance, so only the case may differ there.
pub(crate) fn meant(kind: &str) -> Option<&'static str> {
    let first = |name: &str| name.chars().next().map(|c| c.to_ascii_lowercase());
    let like = |read: &&&str| {
        kind.eq_ignore_ascii_case(read)
            || (read.len() > 4 && first(kind) == first(read) && is_near(kind, read))
    };
    DEFAULT_KINDS.iter().find(like).copied()
}

/// Whether `kind` is `read` with one or two letters wrong, left out, added or swapped.
fn is_near(kind: &str, read: &str) -> bool {
    let (kind, read): (Vec<char>, Vec<char>) = (kind.chars().collect(), read.chars().collect());
    if kind.len().abs_diff(read.len()) > 2 {
        return false;
    }
    let mut row: Vec<usize> = (0..=read.len()).collect();
    for (i, a) in kind.iter().enumerate() {
        let mut before = std::mem::replace(&mut row[0], i + 1);
        for (j, b) in read.iter().enumerate() {
            let change = before + usize::from(!a.eq_ignore_ascii_case(b));
            before = row[j + 1];
            row[j + 1] = change.min(before + 1).min(row[j] + 1);
        }
    }
    row[read.len()] <= 2
}

/// Letters and digits, with `-`, `_` and `.` between them.
pub(crate) fn is_name(name: &str) -> bool {
    let edge = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    edge(name.chars().next())
        && edge(name.chars().next_back())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// Put the text of the file `spec.definition` names in its place. One that cannot be read is
/// left out: the API stays in the catalog without its definition.
async fn resolve_definitions(
    source: &GitFiles,
    entities: &mut [Entity],
    out: &mut Out,
) -> Result<(), String> {
    let mut listed: BTreeMap<String, Files> = BTreeMap::new();
    for entity in entities {
        if !entity.doc["spec"]["definition"].is_object() {
            continue;
        }
        let mut text = None;
        if let Some(Content::File { path, limit }) =
            definition(&entity.repo, &entity.path, &entity.doc, out)
        {
            if !listed.contains_key(&entity.repo) {
                let files = Files::known(source, &entity.repo).await?;
                listed.insert(entity.repo.clone(), files);
            }
            match listed[&entity.repo].text(&path, limit).await {
                Ok(None) => out.log("warn", &format!("{}/{path}: no such file", entity.repo)),
                Ok(found) => text = found,
                Err(ReadError::File(e) | ReadError::Unread(e)) => {
                    out.log("warn", &format!("{}: {e}; skipped", entity.repo));
                }
                Err(ReadError::Source(e)) => return Err(e),
            }
        }
        if let Some(spec) = entity.doc["spec"].as_object_mut() {
            match text {
                Some(text) => spec.insert("definition".into(), text.into()),
                None => spec.remove("definition"),
            };
        }
    }
    Ok(())
}

/// Every entity's relations, by its canonical reference, as (type, target reference).
type Relations = BTreeMap<String, BTreeSet<(&'static str, String)>>;

/// The relations of `entities`. This is `BuiltinKindsEntityProcessor` of Backstage's catalog
/// backend: each `spec` field gives a relation and its inverse, wherever the other entity is
/// declared.
fn relations(entities: &[Entity]) -> Relations {
    let mut found = Relations::new();
    for entity in entities {
        let own = entity.reference.canonical();
        for &(field, default_kind, outgoing, incoming) in fields(&entity.reference.kind) {
            let value = &entity.doc["spec"][field];
            let many = value.as_array().into_iter().flatten();
            for target in value
                .as_str()
                .into_iter()
                .chain(many.filter_map(Value::as_str))
            {
                let target = EntityRef::parse(target, default_kind, &entity.reference.namespace);
                let Some(target) = target.map(|t| t.canonical()) else {
                    continue;
                };
                found
                    .entry(own.clone())
                    .or_default()
                    .insert((outgoing, target.clone()));
                found
                    .entry(target)
                    .or_default()
                    .insert((incoming, own.clone()));
            }
        }
    }
    found
}

/// A `spec` field that names entities: its default kind, its relation and the inverse.
type Field = (
    &'static str,
    Option<&'static str>,
    &'static str,
    &'static str,
);

const OWNER: Field = ("owner", Some("Group"), "ownedBy", "ownerOf");
const SYSTEM: Field = ("system", Some("System"), "partOf", "hasPart");
const DEPENDS_ON: Field = ("dependsOn", None, "dependsOn", "dependencyOf");
const DEPENDENCY_OF: Field = ("dependencyOf", None, "dependencyOf", "dependsOn");

fn fields(kind: &str) -> &'static [Field] {
    match kind {
        "Component" => &[
            OWNER,
            SYSTEM,
            DEPENDS_ON,
            DEPENDENCY_OF,
            ("subcomponentOf", Some("Component"), "partOf", "hasPart"),
            ("providesApis", Some("API"), "providesApi", "apiProvidedBy"),
            ("consumesApis", Some("API"), "consumesApi", "apiConsumedBy"),
        ],
        "API" => &[OWNER, SYSTEM],
        "Resource" => &[OWNER, SYSTEM, DEPENDS_ON, DEPENDENCY_OF],
        "System" => &[OWNER, ("domain", Some("Domain"), "partOf", "hasPart")],
        "Domain" => &[OWNER, ("subdomainOf", Some("Domain"), "partOf", "hasPart")],
        "Group" => &[
            ("parent", Some("Group"), "childOf", "parentOf"),
            ("children", Some("Group"), "parentOf", "childOf"),
            ("members", Some("User"), "hasMember", "memberOf"),
        ],
        "User" => &[("memberOf", Some("Group"), "memberOf", "hasMember")],
        _ => &[],
    }
}

#[cfg(test)]
mod tests;
