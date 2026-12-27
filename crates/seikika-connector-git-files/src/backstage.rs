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
//!   names, and never with a guess: a problem in one of those files fails the read, and Seikika
//!   keeps the last good membership.
//! - **An owner can hold access too**, so a second repository that declares an entity never
//!   changes it: the repository already read keeps the entry, and where none was, neither
//!   declaration is used ([`settle`]).

mod files;

use crate::documents::{Content, Files, ReadError, definition};
use crate::{GitFiles, repo_name};
pub use files::{Descriptors, check_paths};
use seikika_connect::sdk::Out;
use seikika_connector_backstage::model::{self, DEFAULT_KINDS, EntityRef};
use serde::Deserialize as _;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// How long one read may answer for the kinds it has not answered yet. A portal asks for each
/// kind in its own command, and reading every repository once per kind would spend the API limit.
const SHARE: Duration = Duration::from_secs(60);
/// The kinds that decide who belongs to what.
const ORG_KINDS: [&str; 2] = ["group", "user"];

/// The `backstage` setting.
pub struct Config {
    deployment: String,
    ui: Option<String>,
    /// The repositories whose groups and users count.
    org_from: BTreeSet<String>,
}

impl Config {
    /// Read the setting, refusing one that would be misread.
    pub fn parse(value: &Value) -> Result<Self, String> {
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
                    n.as_str().filter(|n| repo_name(n)).map(str::to_owned).ok_or(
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
struct Entity {
    reference: EntityRef,
    repo: String,
    path: String,
    doc: Value,
}

/// The repository each entity was last read from, by the entity's canonical reference.
pub type Known = BTreeMap<String, String>;

/// What the connector remembers between commands.
#[derive(Default)]
pub struct State {
    pub known: Known,
    shared: Option<Shared>,
}

impl State {
    /// Drop the last look at the files, so the next command reads them.
    pub fn forget(&mut self) {
        self.shared = None;
    }
}

/// What the repositories declare.
#[derive(Default)]
struct Catalog {
    entities: Vec<Entity>,
    /// Why the groups and users read cannot be trusted to be all of them.
    org_problem: Option<String>,
}

/// The last read, and the kinds it has answered.
struct Shared {
    at: Instant,
    catalog: Catalog,
    answered: BTreeSet<String>,
}

impl Shared {
    /// Whether this read can answer `kinds`: it is recent, no person waits for a newer one, and
    /// it has answered none of them, so a kind is never read twice from one look at the files.
    fn answers(&self, kinds: &BTreeSet<String>, priority: &str) -> bool {
        self.at.elapsed() < SHARE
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
    let kinds = record_kinds
        .iter()
        .map(|k| {
            model::backstage_kind(k)
                .filter(|_| self::kinds().contains(k))
                .map(str::to_owned)
                .ok_or(format!("{k} is not a record kind of `backstage`"))
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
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
    let current = state.shared.as_ref();
    if !current.is_some_and(|s| s.answers(&kinds, priority)) {
        state.shared = None;
        state.shared = Some(Shared {
            at: Instant::now(),
            catalog: read(source, config, &mut state.known, out).await?,
            answered: BTreeSet::new(),
        });
    }
    let shared = state.shared.as_mut().expect("read above");
    emit(config, &shared.catalog, &kinds, out)?;
    shared.answered.extend(kinds);
    Ok(())
}

fn emit(
    config: &Config,
    catalog: &Catalog,
    kinds: &BTreeSet<String>,
    out: &mut Out,
) -> Result<(), String> {
    let mut relations = relations(&catalog.entities);
    let docs: Vec<Value> = catalog.entities.iter().map(|e| e.doc.clone()).collect();
    let logins = model::logins(&docs);
    if kinds.contains("user")
        && let Some(shared) = model::shared_logins(&logins)
    {
        out.log("warn", &shared);
    }
    let mut absent: BTreeSet<String> = relations
        .values()
        .flatten()
        .filter(|(relation, _)| matches!(*relation, "consumesApi" | "providesApi"))
        .map(|(_, target)| target.clone())
        .collect();
    for entity in &catalog.entities {
        absent.remove(&entity.reference.canonical());
    }
    // The read below fails for groups and users only. Someone who was taken out of a team keeps
    // their access until this is fixed, so it is said in the log as well.
    if let Some(problem) = &catalog.org_problem {
        out.log(
            "error",
            &format!("groups and users stay as they were until this is fixed: {problem}"),
        );
    }
    let mut records = Vec::new();
    for (entity, mut doc) in catalog.entities.iter().zip(docs) {
        let kind = entity.reference.kind.to_lowercase();
        if !kinds.contains(&kind) {
            continue;
        }
        let related = relations
            .remove(&entity.reference.canonical())
            .unwrap_or_default();
        // A person's id is their email, which only the organization's files hold. Without them an
        // owner would become somebody else.
        let names_people = related
            .iter()
            .any(|(_, target)| target.starts_with("user:"));
        if let Some(problem) = &catalog.org_problem
            && (names_people || ORG_KINDS.contains(&kind.as_str()))
        {
            return Err(problem.clone());
        }
        doc["relations"] = related
            .into_iter()
            .map(|(relation, target)| json!({"type": relation, "targetRef": target}))
            .collect();
        doc["metadata"]["namespace"] = entity.reference.namespace.clone().into();
        if let Some((id, mut data)) =
            model::record(&config.deployment, &doc, config.ui.as_deref(), &logins)
        {
            model::name_missing_apis(&mut data, &absent);
            data["repo"] = entity.repo.clone().into();
            data["path"] = entity.path.clone().into();
            records.push((model::record_kind(&kind), id, data));
        }
    }
    if let Some(problem) = &catalog.org_problem
        && ORG_KINDS.iter().any(|k| kinds.contains(*k))
    {
        return Err(problem.clone());
    }
    for (kind, id, data) in records {
        out.record(&kind, &id, data);
    }
    for kind in kinds {
        out.snapshot_complete(&model::record_kind(kind));
    }
    Ok(())
}

/// Learn which repository holds each entity, for a command that needs no records of them.
pub async fn learn(
    source: &GitFiles,
    config: &Config,
    state: &mut State,
    out: &mut Out,
) -> Result<(), String> {
    if state.known.is_empty() {
        read(source, config, &mut state.known, out).await?;
    }
    Ok(())
}

/// Read every repository's descriptor files, and remember which one holds each entity.
async fn read(
    source: &GitFiles,
    config: &Config,
    known: &mut Known,
    out: &mut Out,
) -> Result<Catalog, String> {
    let repos = source.repos().await?;
    let mut org_problem = config
        .org_from
        .iter()
        .find(|r| !repos.contains(r))
        .map(|missing| {
            format!("`backstage.orgFrom` names {missing}, which is not among the repositories read")
        });
    let mut found = Found::default();
    for repo in &repos {
        let trusted = config.org_from.contains(repo);
        let descriptors = Descriptors::read(source, repo).await?;
        let mut problems = descriptors.problems;
        for (path, text) in &descriptors.files {
            for doc in documents(text) {
                if let Err(e) = doc.and_then(|doc| found.sort(repo, path, trusted, doc)) {
                    problems.push(format!("{repo}/{path}: {e}"));
                }
            }
        }
        // What an ordinary repository gets wrong costs it an entry. What an organization
        // repository gets wrong could take people out of their groups, so it stops the read.
        for problem in problems.said() {
            if trusted {
                org_problem.get_or_insert_with(|| problem.clone());
            } else {
                out.log("warn", problem);
            }
        }
    }
    if found.declared.is_empty() && org_problem.is_none() {
        return Err(format!(
            "no Backstage entities found in {} repositories; check `org`, `root`, `paths` and what \
             the token may read",
            repos.len()
        ));
    }
    found.tell(out);
    let mut entities = settle(found.declared, known, &mut org_problem, out);
    resolve_definitions(source, &mut entities, out).await?;
    *known = entities
        .iter()
        .map(|e| (e.reference.canonical(), e.repo.clone()))
        .collect();
    Ok(Catalog {
        entities,
        org_problem,
    })
}

/// What the documents of every file turned out to be.
#[derive(Default)]
struct Found {
    declared: Vec<Entity>,
    /// Kinds that are not read, and how many documents have each.
    skipped: BTreeMap<String, usize>,
    /// Files with groups or users in a repository that `orgFrom` does not name.
    org_elsewhere: BTreeSet<String>,
}

impl Found {
    fn sort(&mut self, repo: &str, path: &str, trusted: bool, doc: Value) -> Result<(), String> {
        let kind = doc["kind"].as_str().unwrap_or("no kind");
        if !DEFAULT_KINDS.contains(&kind) {
            if kind != "Location" {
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

/// One declaration for each entity.
///
/// Whoever writes an entity's file chooses its owner and tags, and a portal may grant access on
/// both. So when two repositories declare one entity, the one it was last read from keeps it.
/// When neither was, as after a restart, neither is used: picking one, by name or by order, would
/// let anybody take an entity over. Groups and users fail the read instead, which keeps the last
/// good membership.
fn settle(
    declared: Vec<Entity>,
    known: &Known,
    org_problem: &mut Option<String>,
    out: &mut Out,
) -> Vec<Entity> {
    let mut by_reference: BTreeMap<String, Vec<Entity>> = BTreeMap::new();
    for entity in declared {
        let same = by_reference.entry(entity.reference.canonical());
        same.or_default().push(entity);
    }
    let mut settled = Vec::new();
    for (key, same) in by_reference {
        if same.len() > 1 {
            let places = same
                .iter()
                .map(|e| format!("{}/{}", e.repo, e.path))
                .collect();
            let what = format!("{key} is declared in {}", some(&places));
            if is_org(&same[0].reference.kind) {
                org_problem.get_or_insert(what);
                continue;
            }
            let one_repo = same.iter().all(|e| e.repo == same[0].repo);
            let holder = if one_repo {
                Some(same[0].repo.clone())
            } else {
                known.get(&key).cloned()
            };
            let Some(kept) = same.into_iter().find(|e| Some(&e.repo) == holder.as_ref()) else {
                out.log(
                    "error",
                    &format!("{what}, so it is left out until only one repository declares it"),
                );
                continue;
            };
            out.log(
                "warn",
                &format!("{what}; {}/{} is used", kept.repo, kept.path),
            );
            settled.push(kept);
        } else {
            settled.extend(same);
        }
    }
    settled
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
fn documents(text: &str) -> Vec<Result<Value, String>> {
    let mut found = Vec::new();
    for doc in serde_norway::Deserializer::from_str(text) {
        match Value::deserialize(doc) {
            Ok(Value::Null) => {}
            Ok(doc) => found.push(Ok(doc)),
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
        .filter(|r| [&r.name, &r.namespace].into_iter().all(|n| is_name(n)))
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

/// Letters and digits, with `-`, `_` and `.` between them.
fn is_name(name: &str) -> bool {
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
                let files = Files::list(source, &entity.repo).await?;
                listed.insert(entity.repo.clone(), files);
            }
            match listed[&entity.repo].text(&path, limit).await {
                Ok(None) => out.log("warn", &format!("{}/{path}: no such file", entity.repo)),
                Ok(found) => text = found,
                Err(ReadError::File(e)) => {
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

/// Every entity's relations, by its canonical reference, as (type, target reference). This is
/// `BuiltinKindsEntityProcessor` of Backstage's catalog backend: each `spec` field gives a
/// relation and its inverse, wherever the other entity is declared.
fn relations(entities: &[Entity]) -> BTreeMap<String, BTreeSet<(&'static str, String)>> {
    let mut found: BTreeMap<String, BTreeSet<(&'static str, String)>> = BTreeMap::new();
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
