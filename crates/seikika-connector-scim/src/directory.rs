//! What the provider has told this connector, and what the portal should therefore hold.
//!
//! The portal keeps both: the catalog records, and beside them, in the same transaction, the
//! resource each came from ([`MEMORY_KIND`]). Nothing is only in this process, so a restart loses
//! nothing, and no answer to the provider says "done" about something that is not stored.
//!
//! Every batch also moves one record on, the [`REVISION`], and names the version it has to be at.
//! When it is not, another instance or a late request wrote in between. The batch is then refused as
//! a whole, and decided again on what is stored. Otherwise a change computed from an old member
//! list could put someone back who was removed.

use crate::scim::{Kind, Refusal, Resource, folded};
use seikika_connect::portal::{MEMORY_KIND, Portal, PortalError, Stored};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Duration;

/// The record that every batch moves on.
const REVISION: &str = "idp:revision";
/// About how much one batch holds. The portal takes 8 MiB.
const BATCH: usize = 6 << 20;
/// How long a change is tried while the portal cannot store it. Okta does not repeat a request by
/// itself, and gives up on one after about a minute.
const PATIENCE: Duration = Duration::from_secs(20);
/// The kinds of catalog record this connector stores.
const CATALOG: [&str; 2] = ["user", "group"];

/// A resource with what the server adds to it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entry {
    pub(crate) resource: Resource,
    pub(crate) created: String,
    pub(crate) modified: String,
}

impl Entry {
    fn stored(&self) -> Value {
        json!({
            "attributes": self.resource.attributes,
            "members": self.resource.members,
            "created": self.created,
            "modified": self.modified,
        })
    }

    fn read(data: &Value) -> Option<Entry> {
        let text = |name: &str| data[name].as_str().map(str::to_owned);
        let members = data["members"].as_array()?.iter();
        Some(Entry {
            resource: Resource {
                attributes: data["attributes"].as_object()?.clone(),
                members: members
                    .map(|m| m.as_str().map(str::to_owned))
                    .collect::<Option<_>>()?,
            },
            created: text("created")?,
            modified: text("modified")?,
        })
    }
}

/// A catalog record: its kind and external id, and its data.
type Records = BTreeMap<(&'static str, String), Value>;

#[derive(Debug, Default, Clone)]
pub(crate) struct Directory {
    resources: BTreeMap<(Kind, String), Entry>,
    /// Which resource has a login or a slug.
    names: HashMap<(Kind, String), String>,
    /// The groups that list an id as a member.
    listed: HashMap<String, BTreeSet<String>>,
    /// Ids the provider deleted. A late request must not bring one back.
    gone: BTreeSet<(Kind, String)>,
}

/// The slug that names a group in the portal: the one the provider sends, or its display name
/// without what an entity id cannot hold.
fn slug(group: &Resource) -> String {
    match group.extra(Kind::Group, "slug") {
        Some(slug) => plain(slug),
        None => plain(&group.text("displayName").unwrap_or_default().to_lowercase()),
    }
}

fn plain(name: &str) -> String {
    let special = |c: char| c.is_whitespace() || c.is_control() || matches!(c, ':' | '#' | '*');
    name.trim().replace(special, "-")
}

/// What no two resources of a kind may share.
fn unique_name(kind: Kind, resource: &Resource) -> String {
    match kind {
        Kind::User => folded(resource.text("userName").unwrap_or_default()),
        Kind::Group => slug(resource),
    }
}

impl Directory {
    pub(crate) fn get(&self, kind: Kind, id: &str) -> Option<&Entry> {
        self.resources.get(&(kind, id.to_owned()))
    }

    pub(crate) fn is_gone(&self, kind: Kind, id: &str) -> bool {
        self.gone.contains(&(kind, id.to_owned()))
    }

    pub(crate) fn is_group(&self, id: &str) -> bool {
        self.get(Kind::Group, id).is_some()
    }

    /// The resources of a kind, in an order that does not change between two pages.
    pub(crate) fn all(&self, kind: Kind) -> impl Iterator<Item = (&str, &Entry)> {
        self.resources
            .iter()
            .filter(move |((k, _), _)| *k == kind)
            .map(|((_, id), entry)| (id.as_str(), entry))
    }

    /// The user with this login, in any case.
    pub(crate) fn user_named(&self, login: &str) -> Option<&str> {
        self.names
            .get(&(Kind::User, folded(login)))
            .map(String::as_str)
    }

    /// Puts `entry` in place of the resource `id`, or takes it away, and returns the one before.
    fn put(&mut self, kind: Kind, id: &str, entry: Option<Entry>) -> Option<Entry> {
        let key = (kind, id.to_owned());
        let before = self.resources.remove(&key);
        if let Some(before) = &before {
            let name = (kind, unique_name(kind, &before.resource));
            if self.names.get(&name).is_some_and(|holder| holder == id) {
                self.names.remove(&name);
            }
            for member in &before.resource.members {
                if let Some(groups) = self.listed.get_mut(member) {
                    groups.remove(id);
                    if groups.is_empty() {
                        self.listed.remove(member);
                    }
                }
            }
        }
        if let Some(entry) = entry {
            let name = (kind, unique_name(kind, &entry.resource));
            self.names.insert(name, id.to_owned());
            for member in &entry.resource.members {
                let groups = self.listed.entry(member.clone()).or_default();
                groups.insert(id.to_owned());
            }
            self.gone.remove(&key);
            self.resources.insert(key, entry);
        }
        before
    }

    /// The catalog record of a resource. Someone who was deactivated has none.
    fn record(&self, kind: Kind, id: &str) -> Option<((&'static str, String), Value)> {
        let resource = &self.get(kind, id)?.resource;
        Some(match kind {
            Kind::User => user_record(resource)?,
            Kind::Group => self.group_record(resource),
        })
    }

    fn group_record(&self, group: &Resource) -> ((&'static str, String), Value) {
        let slug = slug(group);
        let (mut logins, mut groups) = (BTreeSet::new(), BTreeSet::new());
        for id in &group.members {
            if let Some(user) = self.get(Kind::User, id) {
                let login = user.resource.text("userName");
                logins.extend(login.filter(|_| user.resource.active()));
            } else if let Some(nested) = self.get(Kind::Group, id) {
                groups.insert(self::slug(&nested.resource));
            }
        }
        groups.remove(&slug);
        let mut data = json!({
            "slug": slug,
            "displayName": group.text("displayName"),
            "members": logins,
        });
        if !groups.is_empty() {
            data["memberGroups"] = json!(groups);
        }
        if let Some(id) = group.text("externalId") {
            data["externalId"] = json!(id);
        }
        for name in ["parent", "githubTeam"] {
            if let Some(value) = group.extra(Kind::Group, name) {
                data[name] = json!(value);
            }
        }
        (("group", format!("idp:group/{slug}")), data)
    }

    /// The catalog records that change with this resource: its own, and those of the groups that
    /// list it.
    fn around(&self, kind: Kind, id: &str) -> Records {
        let groups = self.listed.get(id).into_iter().flatten();
        groups
            .filter_map(|group| self.record(Kind::Group, group))
            .chain(self.record(kind, id))
            .collect()
    }

    /// Every catalog record the portal should hold from this connector.
    fn records(&self) -> Records {
        self.resources
            .keys()
            .filter_map(|(kind, id)| self.record(*kind, id))
            .collect()
    }

    /// Whether another resource has the name this one would get.
    fn taken(&self, kind: Kind, id: &str, resource: &Resource) -> bool {
        self.names
            .get(&(kind, unique_name(kind, resource)))
            .is_some_and(|holder| holder != id)
    }

    /// Takes in a record of [`MEMORY_KIND`].
    fn remember(&mut self, stored: &Stored) -> Result<(), String> {
        let id = stored.external_id.strip_prefix("idp:").unwrap_or_default();
        let Some((endpoint, id)) = id.split_once('/') else {
            return Ok(());
        };
        let kind = Kind::of(endpoint).ok_or("written by a newer connector")?;
        if stored.data["gone"] == json!(true) {
            self.put(kind, id, None);
            self.gone.insert((kind, id.to_owned()));
            return Ok(());
        }
        let entry = Entry::read(&stored.data).ok_or("written by a newer connector")?;
        self.put(kind, id, Some(entry));
        Ok(())
    }
}

fn user_record(user: &Resource) -> Option<((&'static str, String), Value)> {
    let login = user.text("userName").filter(|_| user.active())?;
    let part = |name: &str| user.attributes.get("name")?.get(name)?.as_str();
    let whole = || match (part("givenName"), part("familyName")) {
        (Some(given), Some(family)) => Some(format!("{given} {family}")),
        _ => None,
    };
    let name = part("formatted").or(user.text("displayName"));
    let name = name.map(str::to_owned).or_else(whole);
    let emails = user.attributes.get("emails").and_then(Value::as_array);
    let emails = || emails.into_iter().flatten();
    let email = emails()
        .find(|e| e["primary"] == json!(true))
        .or_else(|| emails().find(|e| e["type"] == json!("work")))
        .or_else(|| emails().next())
        .and_then(|e| e["value"].as_str());
    let mut data = json!({
        "login": login,
        "name": name.unwrap_or_else(|| login.to_owned()),
        "email": email.unwrap_or_default(),
    });
    let more = [
        ("externalId", user.text("externalId")),
        ("title", user.text("title")),
        ("department", user.extra(Kind::User, "department")),
    ];
    for (name, value) in more {
        if let Some(value) = value {
            data[name] = json!(value);
        }
    }
    Some((("user", format!("idp:user/{login}")), data))
}

/// What makes the portal's `before` into `after`. What goes comes first, so that a change that is
/// stored in several batches takes access away before it gives any.
fn difference(before: &Records, after: &Records) -> Vec<Value> {
    let gone = before.keys().filter(|key| !after.contains_key(key));
    let deletes = gone.map(|(kind, id)| json!({"type": "delete", "kind": kind, "externalId": id}));
    let new = after
        .iter()
        .filter(|(key, data)| before.get(key) != Some(data));
    let records = new.map(
        |((kind, id), data)| json!({"type": "record", "kind": kind, "externalId": id, "data": data}),
    );
    deletes.chain(records).collect()
}

fn memory(external_id: &str, data: Value) -> Value {
    json!({"type": "record", "kind": MEMORY_KIND, "externalId": external_id, "data": data})
}

/// Why a change was not made.
#[derive(Debug)]
pub(crate) enum Failure {
    Refused(Refusal),
    /// Another resource has this name.
    Taken(String),
    Missing,
    /// The portal could not store it. The provider should send it again.
    Unstored(String),
}

/// What to do to one resource, decided on what is stored now.
pub(crate) type Decision<'a> =
    &'a (dyn Fn(Option<&Entry>) -> Result<Option<Resource>, Refusal> + Sync);

/// The directory as the portal stores it, and the only way to change it.
pub(crate) struct Keeper {
    portal: Portal,
    directory: Directory,
    /// The version of the [`REVISION`] record, 0 while there is none.
    revision: u64,
    /// Everything stored up to this input version is in `directory`.
    seen: u64,
    epoch: String,
    /// Whether nothing from a release that did not keep a memory is left at the portal.
    settled: bool,
    /// A change was stored in part, and the provider has not repeated it yet.
    partial: bool,
    /// The portal lost everything, and does not have all of it again yet.
    owed: bool,
}

impl Keeper {
    pub(crate) fn new(portal: Portal) -> Keeper {
        Keeper {
            portal,
            directory: Directory::default(),
            revision: 0,
            seen: 0,
            epoch: String::new(),
            settled: false,
            partial: false,
            owed: false,
        }
    }

    /// Reads the directory from the portal, and corrects the catalog records that differ from it.
    /// `forget` also removes those that only an earlier release knew the reason for.
    ///
    /// # Errors
    ///
    /// Returns why the portal did not give it, or cannot.
    pub(crate) async fn start(&mut self, forget: bool) -> Result<(), PortalError> {
        self.refresh().await?;
        if forget && self.directory.all(Kind::User).next().is_none() {
            eprintln!(
                "seikika-connector-scim: --remove-unprovisioned would remove everyone, because the \
                 provider has sent nobody yet. Provision everyone first."
            );
        } else {
            self.settled |= forget;
        }
        self.settle().await
    }

    pub(crate) fn directory(&self) -> &Directory {
        &self.directory
    }

    /// Takes in what was stored since. When nothing was, this is one short question.
    ///
    /// # Errors
    ///
    /// Returns why the portal did not answer.
    pub(crate) async fn refresh(&mut self) -> Result<(), PortalError> {
        loop {
            let read = self.portal.records(MEMORY_KIND, self.seen).await?;
            let other_store = !self.epoch.is_empty() && read.epoch != self.epoch;
            // A backup that was restored has the same epoch and an earlier version.
            if other_store || read.version < self.seen {
                self.read_again().await?;
                continue;
            }
            self.epoch = read.epoch;
            self.seen = read.version;
            if !read.stored.is_empty() {
                self.take_in(&read.stored)?;
                continue;
            }
            if self.owed {
                self.store(self.everything()).await?;
                self.owed = false;
            }
            return Ok(());
        }
    }

    /// The portal's store is another one, or went back in time: only what it holds now counts. One
    /// that is empty lost everything in a restart, as a portal without a database does, and gets it
    /// from here.
    async fn read_again(&mut self) -> Result<(), PortalError> {
        let read = self.portal.records(MEMORY_KIND, 0).await?;
        (self.revision, self.seen, self.epoch) = (0, 0, read.epoch);
        if !read.stored.is_empty() {
            self.directory = Directory::default();
            return Ok(());
        }
        if !self.owed {
            eprintln!(
                "seikika-connector-scim: the portal starts empty, so it gets every user and group again"
            );
        }
        self.owed = true;
        Ok(())
    }

    fn take_in(&mut self, stored: &[Stored]) -> Result<(), PortalError> {
        for record in stored {
            if record.external_id == REVISION {
                self.revision = record.version;
                self.settled = record.data["settled"] == json!(true);
            } else {
                let newer = |e| PortalError::Refused(format!("{}: {e}", record.external_id));
                self.directory.remember(record).map_err(newer)?;
            }
        }
        Ok(())
    }

    /// Makes the portal's catalog records what the directory says. They can differ after a change
    /// that was stored in part, and after an upgrade that writes records in another way.
    async fn settle(&mut self) -> Result<(), PortalError> {
        let mut held = Records::new();
        for kind in CATALOG {
            let read = self.portal.records(kind, 0).await?;
            held.extend(
                read.stored
                    .into_iter()
                    .map(|r| ((kind, r.external_id), r.data)),
            );
        }
        let wanted = self.directory.records();
        let mut strangers = held.keys().filter(|key| !wanted.contains_key(key));
        let first = strangers.next().cloned();
        let was_settled = self.settled;
        if let Some((_, first)) = first.filter(|_| !self.settled) {
            eprintln!(
                "seikika-connector-scim: the portal has {} users and groups, such as {first}, that the \
                 provider sent to an earlier release only. Provision everyone again, then start once \
                 with --remove-unprovisioned to remove those that are left.",
                strangers.count() + 1,
            );
            held.retain(|key, _| wanted.contains_key(key));
        } else {
            self.settled = true;
        }
        let messages = difference(&held, &wanted);
        if !messages.is_empty() || self.settled != was_settled {
            self.store(messages).await?;
        }
        self.partial = false;
        Ok(())
    }

    /// The memory of every resource.
    fn everything(&self) -> Vec<Value> {
        let resources = self.directory.resources.iter();
        let gone = self.directory.gone.iter();
        resources
            .map(|((kind, id), entry)| remembered(*kind, id, Some(entry)))
            .chain(gone.map(|(kind, id)| remembered(*kind, id, None)))
            .chain(difference(&Records::new(), &self.directory.records()))
            .collect()
    }

    /// Stores `messages` in as many batches as they need, each only if nothing else was stored since
    /// the one before.
    async fn store(&mut self, messages: Vec<Value>) -> Result<(), PortalError> {
        let mut parts = vec![Vec::new()];
        let mut size = 0;
        for message in messages {
            let more = message.to_string().len();
            if size > 0 && size + more > BATCH {
                parts.push(Vec::new());
                size = 0;
            }
            size += more;
            parts.last_mut().expect("never empty").push(message);
        }
        let several = parts.len() > 1;
        for mut part in parts {
            let mut revision = memory(REVISION, json!({"settled": self.settled}));
            revision["if_version"] = json!(self.revision);
            part.push(revision);
            match self.portal.push(&part).await {
                Ok(version) => (self.revision, self.seen) = (version, version),
                Err(e) => {
                    self.partial |= several;
                    return Err(e);
                }
            }
        }
        Ok(())
    }

    /// Changes one resource. `decide` says what it becomes, from what it is now: `None` is a
    /// resource that is not there. The change is stored when this returns, or was not needed.
    ///
    /// # Errors
    ///
    /// Returns why nothing changed. After [`Failure::Unstored`] the provider has to repeat it.
    pub(crate) async fn change(
        &mut self,
        kind: Kind,
        id: &str,
        now: &str,
        decide: Decision<'_>,
    ) -> Result<Option<Entry>, Failure> {
        let until = tokio::time::Instant::now() + PATIENCE;
        let mut pause = Duration::from_millis(250);
        let mut again = false;
        loop {
            let error = match self.attempt(kind, id, now, decide).await {
                Ok(entry) => {
                    if self.partial
                        && let Err(e) = self.settle().await
                    {
                        eprintln!("seikika-connector-scim: could not compare with the portal: {e}");
                    }
                    return Ok(entry);
                }
                // The request before was stored after all, only its answer was lost.
                Err(Attempt::Failed(Failure::Missing)) if again => return Ok(None),
                Err(Attempt::Failed(failure)) => return Err(failure),
                Err(Attempt::Portal(error)) => error,
            };
            if matches!(error, PortalError::Refused(_))
                || tokio::time::Instant::now() + pause > until
            {
                return Err(Failure::Unstored(error.to_string()));
            }
            again = true;
            let known = (self.revision, self.epoch.clone());
            // What was stored in between is read first, so this one does not have to wait.
            if matches!(error, PortalError::Changed(_))
                && self.refresh().await.is_ok()
                && known != (self.revision, self.epoch.clone())
            {
                continue;
            }
            tokio::time::sleep(pause).await;
            pause *= 2;
            // Nothing new, and still not what the portal has: a restored backup, on which others
            // have stored more since than was lost.
            if matches!(error, PortalError::Changed(_))
                && let Err(e) = self.read_again().await
            {
                eprintln!("seikika-connector-scim: cannot read the portal again: {e}");
            }
        }
    }

    async fn attempt(
        &mut self,
        kind: Kind,
        id: &str,
        now: &str,
        decide: Decision<'_>,
    ) -> Result<Option<Entry>, Attempt> {
        self.refresh().await?;
        let current = self.directory.get(kind, id);
        let next = decide(current).map_err(Failure::Refused)?;
        if current.map(|e| &e.resource) == next.as_ref() {
            return match current {
                Some(entry) => Ok(Some(entry.clone())),
                None => Err(Failure::Missing.into()),
            };
        }
        if next.is_some() && current.is_none() && self.directory.is_gone(kind, id) {
            return Err(Failure::Missing.into());
        }
        if let Some(next) = next.as_ref().filter(|n| self.directory.taken(kind, id, n)) {
            return Err(Failure::Taken(unique_name(kind, next)).into());
        }
        let entry = next.map(|resource| Entry {
            resource,
            created: current.map_or(now, |e| &e.created).to_owned(),
            modified: now.to_owned(),
        });
        let before = self.directory.around(kind, id);
        let old = self.directory.put(kind, id, entry.clone());
        let mut messages = difference(&before, &self.directory.around(kind, id));
        messages.push(remembered(kind, id, entry.as_ref()));
        let stored = self.store(messages).await;
        match (&stored, &entry) {
            (Ok(()), None) => drop(self.directory.gone.insert((kind, id.to_owned()))),
            (Ok(()), Some(_)) => {}
            (Err(_), _) => drop(self.directory.put(kind, id, old)),
        }
        stored?;
        Ok(entry)
    }
}

fn remembered(kind: Kind, id: &str, entry: Option<&Entry>) -> Value {
    let data = entry.map_or_else(|| json!({"gone": true}), Entry::stored);
    memory(&format!("idp:{}/{id}", kind.endpoint()), data)
}

enum Attempt {
    Failed(Failure),
    Portal(PortalError),
}

impl From<Failure> for Attempt {
    fn from(failure: Failure) -> Self {
        Attempt::Failed(failure)
    }
}

impl From<PortalError> for Attempt {
    fn from(error: PortalError) -> Self {
        Attempt::Portal(error)
    }
}
