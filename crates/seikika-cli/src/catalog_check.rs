//! `seikika catalog check`: what merging a change to a repository's catalog files would do.
//!
//! The connector that a portal runs reads the files as they were before the change, and then, with
//! what it kept of that, as they are after it. So the check knows what the portal would know, and
//! says it in the portal's words. A mistake that was there before fails nothing.

mod change;
mod portal;

use crate::client::Target;
use change::Change;
use portal::Portal;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

/// A repository beside the one that is checked, so that a change may remove its last entity, and
/// so that groups and users count as known.
const BESIDE: &str = "seikika-catalog-check";
const BESIDE_ORG: &str = "apiVersion: backstage.io/v1alpha1\nkind: Group\n\
    metadata: {name: seikika-catalog-check}\nspec: {type: team, children: []}\n";
const KINDS: [&str; 7] = [
    "api",
    "component",
    "domain",
    "group",
    "resource",
    "system",
    "user",
];

/// The options of `seikika catalog check`.
#[derive(clap::Args)]
pub struct Options {
    /// The repository's checkout.
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// The branch or commit that the change goes into. In a pull or merge request it is known.
    /// Without one, the files are only checked by themselves.
    #[arg(long, value_name = "REF")]
    base: Option<String>,
    /// A catalog file in the repository, by path or pattern, as in the connector's `paths`.
    /// Repeat it for more.
    #[arg(
        long = "path",
        value_name = "PATH",
        default_value = "catalog-info.yaml"
    )]
    paths: Vec<String>,
    /// The connector's `orgFrom` names this repository, so its groups and users count.
    #[arg(long)]
    org: bool,
    /// The repository's name in the portal. By default it is the name on GitHub or GitLab.
    #[arg(long)]
    name: Option<String>,
    /// A running portal, which knows what other repositories declare and which groups exist.
    #[arg(long, env = "SEIKIKA_URL")]
    url: Option<String>,
    /// A token for the portal that may read every entity, such as one with `--scope read`.
    #[arg(long, env = "SEIKIKA_TOKEN", hide_env_values = true)]
    token: Option<String>,
    /// The connector's `deployment`, which is part of every name in the portal.
    #[arg(long, default_value = "default")]
    deployment: String,
}

/// An entity as the portal would get it.
struct Entry {
    /// Its id in the portal.
    id: String,
    path: String,
    /// The owner, as the files name it and as the portal does.
    owner: Option<(String, String)>,
    /// The email of a user.
    login: Option<String>,
}

/// What the connector made of the files.
struct Read {
    entries: BTreeMap<String, Entry>,
    /// What a portal is told, and raises an alert for.
    mistakes: BTreeSet<String>,
    /// What only the log says.
    remarks: BTreeSet<String>,
    /// The mistakes that keep groups and users as they were.
    frozen: BTreeSet<String>,
    /// What the portal keeps for the next read.
    state: Value,
}

impl Read {
    /// Whether the repository declares whoever owns something in it. If not, another one has
    /// groups or users too.
    fn has_every_owner(&self) -> bool {
        let mut owners = self.entries.values().filter_map(|e| e.owner.as_ref());
        owners.all(|(owner, _)| self.entries.contains_key(owner))
    }
}

/// What a check found.
#[derive(Default)]
struct Findings {
    /// The mistakes of this change.
    mistakes: Vec<String>,
    /// What a reviewer should see, though it may be meant.
    notes: Vec<String>,
}

/// Run the check. Exits with 1 when the change has a mistake, and with 2 when nobody can tell.
pub fn run(options: &Options) -> ExitCode {
    let (name, change) = match open(options) {
        Ok(opened) => opened,
        Err(e) => return crate::fail(format!("error: {e}")),
    };
    let (found, count) = match check(options, &name, &change) {
        Ok(found) => found,
        Err(e) => return crate::fail(format!("error: {e}")),
    };
    let on_github = std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true");
    let say = |level: &str, what: &str| println!("{}", line(on_github, level, &name, what));
    found.notes.iter().for_each(|note| say("notice", note));
    found.mistakes.iter().for_each(|what| say("error", what));
    let against = match &change.base {
        Some(base) => format!("compared with {}", &base[..base.len().min(12)]),
        None => "not compared, so nothing tells what the change removes: name a --base".into(),
    };
    println!(
        "{count} entities in {name}, {against}; mistakes: {}",
        found.mistakes.len()
    );
    match found.mistakes.is_empty() {
        true => ExitCode::SUCCESS,
        false => ExitCode::FAILURE,
    }
}

fn open(options: &Options) -> Result<(String, Change), String> {
    let change = Change::open(&options.dir, options.base.as_deref())?;
    let name = options.name.clone().unwrap_or_else(|| change.name());
    // It names a directory, which is emptied between the two reads.
    let mut parts = Path::new(&name).components();
    let plain = matches!((parts.next(), parts.next()), (Some(Component::Normal(part)), None) if part == name.as_str());
    if !plain || name == BESIDE {
        return Err(format!("{name:?} cannot name the repository; use --name"));
    }
    Ok((name, change))
}

/// One line of output. GitHub shows its own form on the file in the pull request.
fn line(on_github: bool, level: &str, repo: &str, what: &str) -> String {
    // The files can hold anything, and a line of their own could look like a command to GitHub.
    let what: String = what
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if !on_github {
        let level = if level == "notice" { "note" } else { level };
        return format!("{level}: {what}");
    }
    let file = what
        .strip_prefix(&format!("{repo}/"))
        .and_then(|rest| rest.split_once(": "))
        .map(|(path, _)| path.replace('%', "%25"))
        .map(|path| path.replace(':', "%3A").replace(',', "%2C"))
        .map(|path| format!("file={path},"))
        .unwrap_or_default();
    let what = what.replace('%', "%25");
    format!("::{level} {file}title=Catalog check::{what}")
}

/// What the change does wrong, and how many entities the repository has after it.
fn check(options: &Options, name: &str, change: &Change) -> Result<(Findings, usize), String> {
    let connector = Connector::new(options, name)?;
    let before = match &change.base {
        Some(base) => Some(connector.read(change, base, None)?),
        None => None,
    };
    let after = connector.read(change, &change.after()?, before.as_ref())?;
    let none = |read: &Read| read.entries.is_empty() && read.mistakes.is_empty();
    if none(&after) && before.as_ref().is_none_or(none) {
        let paths = options.paths.join(", ");
        return Err(format!(
            "{name} declares nothing in {paths}; name its catalog files with --path"
        ));
    }
    let mut found = compare(before.as_ref(), &after);
    let target = target(options)?;
    let portal = Portal::new(target.as_ref())?;
    let slug = change::slug();
    let slug = slug.as_deref();
    if let Some(before) = &before {
        let gone: Vec<_> = before
            .entries
            .iter()
            .filter(|(entity, _)| !after.entries.contains_key(*entity))
            .collect();
        let meant = match gone.is_empty() {
            true => BTreeSet::new(),
            false => removals(&change.messages()?),
        };
        for (entity, was) in gone {
            let what = format!("{name}/{}: {entity} is no longer declared", was.path);
            if let Some(Some(place)) = portal.holder(&was.id, name, slug)? {
                found.notes.push(format!("{what} here. {place} is used"));
                continue;
            }
            // A person's id in the portal is their email.
            let id = was.login.as_ref().map(|l| format!("user:default/{l}"));
            match meant.contains(entity) || id.is_some_and(|id| meant.contains(&id)) {
                true => found
                    .notes
                    .push(format!("{what}, as a commit message says")),
                false => found.mistakes.push(format!(
                    "{what}, so the portal removes it. If that is meant, write \
                     `Catalog-Removes: {entity}` in a commit message of this change"
                )),
            }
        }
    }
    others(options, name, &portal, before.as_ref(), &after, &mut found)?;
    Ok((found, after.entries.len()))
}

/// The portal to ask. A CI system passes a variable that it does not have as an empty one.
fn target(options: &Options) -> Result<Option<Target>, String> {
    let given = |value: &Option<String>| value.clone().filter(|v| !v.trim().is_empty());
    let Some(url) = given(&options.url) else {
        return Ok(None);
    };
    let token = given(&options.token).ok_or(
        "a portal is named without a token: set SEIKIKA_TOKEN. A CI system may keep it from the \
         changes of a fork",
    )?;
    Ok(Some(Target {
        url: url.trim().trim_end_matches('/').to_owned(),
        token: Some(token),
        as_user: None,
    }))
}

/// The mistakes and remarks that the change adds, and who gets what.
fn compare(before: Option<&Read>, after: &Read) -> Findings {
    let mut found = Findings::default();
    for what in &after.mistakes {
        match before.is_some_and(|b| b.mistakes.contains(what)) {
            // Nobody knows here what the file held for the portal.
            true if after.frozen.contains(what) => found.notes.push(format!(
                "groups and users may stay as they were until this is fixed: {what} (not from \
                 this change)"
            )),
            true => found.notes.push(format!("{what} (not from this change)")),
            false => found.mistakes.push(what.clone()),
        }
    }
    let known = |what: &&String| before.is_some_and(|b| b.remarks.contains(*what));
    for what in after.remarks.iter().filter(|what| !known(what)) {
        // A portal does not alert on it, because a repository may hold groups of its own on
        // purpose. A change that adds some expects them to count.
        match what.starts_with("groups and users in ") {
            true => found
                .mistakes
                .push(format!("{what}. If it does, use --org")),
            false => found.notes.push(what.clone()),
        }
    }
    for (entity, now) in &after.entries {
        let Some(was) = before.and_then(|b| b.entries.get(entity)) else {
            continue;
        };
        if was.owner != now.owner {
            let owner = |e: &Entry| e.owner.as_ref().map_or("nobody".into(), |o| o.0.clone());
            let (from, to) = (owner(was), owner(now));
            found
                .notes
                .push(format!("{entity} goes from {from} to {to}"));
        }
        if was.login != now.login {
            let email = |e: &Entry| e.login.clone().unwrap_or("no email".into());
            let (from, to) = (email(was), email(now));
            found
                .notes
                .push(format!("{entity} goes from {from} to {to}"));
        }
    }
    found
}

/// The entities that the commit messages say are removed on purpose.
fn removals(messages: &str) -> BTreeSet<String> {
    let trailer = "catalog-removes:";
    let lines = messages.lines().map(|line| line.trim().to_lowercase());
    let named = lines.filter_map(|line| line.strip_prefix(trailer).map(str::to_owned));
    named
        .flat_map(|names| {
            names
                .split([',', ' '])
                .filter_map(|name| name.split_once(':'))
                .map(|(kind, name)| match name.contains('/') {
                    true => format!("{kind}:{name}"),
                    false => format!("{kind}:default/{name}"),
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Check what the change adds against the rest of the catalog, as far as anybody knows it.
fn others(
    options: &Options,
    name: &str,
    portal: &Portal,
    before: Option<&Read>,
    after: &Read,
    found: &mut Findings,
) -> Result<(), String> {
    let slug = change::slug();
    let slug = slug.as_deref();
    // A portal knows better, and does not say it of a person.
    let has_all = options.org && !portal.is_known() && before.is_some_and(Read::has_every_owner);
    for (entity, now) in &after.entries {
        let was = before.and_then(|b| b.entries.get(entity));
        let here = format!("{name}/{}", now.path);
        if was.is_none()
            && let Some(holder) = portal.holder(&now.id, name, slug)?
        {
            found.mistakes.push(match holder {
                // The portal does not know the file of a group or a person, and the connector
                // reports two in the repositories that may define them.
                None if entity.starts_with("group:") || entity.starts_with("user:") => continue,
                Some(place) => {
                    let mut places = [place.as_str(), &here];
                    places.sort_unstable();
                    let places = places.join(", ");
                    format!("{entity} is declared in {places}; {place} is used")
                }
                None => format!(
                    "{here}: the portal has {entity} already, and does not say from which \
                     repository"
                ),
            });
        }
        let Some((owner, id)) = &now.owner else {
            continue;
        };
        let same = was.is_some_and(|was| was.owner == now.owner);
        if same || after.entries.contains_key(owner) {
            continue;
        }
        let who = match portal.has(owner, id)? {
            Some(false) => "the portal does not have",
            None if has_all => "no file declares",
            _ => continue,
        };
        found
            .mistakes
            .push(format!("{here}: {entity} is owned by {owner}, which {who}"));
    }
    Ok(())
}

/// The connector that reads the files, as a portal runs it.
struct Connector {
    program: String,
    config: Value,
    name: String,
    /// The directory with the repositories. It stays the same for both reads, because the
    /// connector forgets what it kept when it changes.
    root: tempfile::TempDir,
}

impl Connector {
    fn new(options: &Options, name: &str) -> Result<Self, String> {
        let program = crate::install::first_party_connector("builtin:git-files")?;
        let root = tempfile::tempdir().map_err(|e| e.to_string())?;
        let beside = root.path().join(BESIDE);
        let file = format!("{BESIDE}.yaml");
        std::fs::create_dir(&beside)
            .and_then(|()| std::fs::write(beside.join(&file), BESIDE_ORG))
            .map_err(|e| e.to_string())?;
        let mut org_from = vec![BESIDE];
        if options.org {
            org_from.push(name);
        }
        let mut paths = options.paths.clone();
        paths.push(file);
        let config = json!({"org": "catalog-check", "root": root.path(), "paths": paths,
            "backstage": {"deployment": options.deployment, "orgFrom": org_from}});
        Ok(Self {
            program,
            config,
            name: name.to_owned(),
            root,
        })
    }

    /// Read the files of `tree`, with what the connector kept of the read `before`.
    fn read(&self, change: &Change, tree: &str, before: Option<&Read>) -> Result<Read, String> {
        let dir = self.root.path().join(&self.name);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        change.write(tree, &dir)?;
        let mut welcome = json!({"type": "welcome", "protocol": "v1",
            "features": ["open", "connector_state"]});
        if let Some(before) = before {
            welcome["state"] = before.state.clone();
        }
        let kinds: Vec<String> = KINDS.iter().map(|k| format!("backstage-{k}")).collect();
        let config = (
            "SEIKIKA_CONNECTOR_CONFIG".to_owned(),
            self.config.to_string(),
        );
        let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
        let frames = rt.block_on(seikika_connect::conformance::drive_portal_resync(
            &self.program,
            &[],
            &[config],
            &kinds,
            &welcome,
        ))?;
        self.understand(&frames)
    }

    fn understand(&self, frames: &[Value]) -> Result<Read, String> {
        let of = |ty: &'static str| frames.iter().filter(move |f| f["type"] == ty);
        let errors = of("complete").flat_map(|f| f["errors"].as_array().into_iter().flatten());
        let mistakes: BTreeSet<String> = errors.map(|e| text(&e["message"])).collect();
        let Some(state) = of("state").next_back() else {
            let why = mistakes.into_iter().next();
            return Err(why.unwrap_or("the connector did not finish its read".into()));
        };
        // The log says each mistake too, with what follows from it.
        let said = of("log").filter(|f| matches!(f["level"].as_str(), Some("warn" | "error")));
        let said: Vec<String> = said.map(|f| text(&f["message"])).collect();
        let stays = "groups and users stay as they were until this is fixed: ";
        let frozen = said.iter().filter_map(|said| said.strip_prefix(stays));
        let frozen = frozen.map(str::to_owned).collect();
        let remarks = said
            .into_iter()
            .filter(|said| !mistakes.iter().any(|what| said.contains(what)));
        let remarks = remarks.collect();
        let ours = of("record").filter(|f| f["data"]["repo"] == self.name.as_str());
        Ok(Read {
            entries: ours.map(|f| entry(&f["data"])).collect(),
            mistakes,
            remarks,
            frozen,
            state: state["cursor"].clone(),
        })
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// An entity's reference, and what the check needs of its record.
fn entry(data: &Value) -> (String, Entry) {
    let id = |kind: &Value, slug: &Value| format!("{}:{}", text(kind), text(slug)).to_lowercase();
    let mut relations = data["relations"].as_array().into_iter().flatten();
    let owner = relations.find(|r| r["type"] == "ownedBy").map(|r| {
        let target = &r["target"];
        (text(&r["targetRef"]), id(&target["kind"], &target["slug"]))
    });
    let entry = Entry {
        id: id(&data["kind"], &data["slug"]),
        path: text(&data["path"]),
        owner,
        login: data["login"].as_str().map(str::to_owned),
    };
    (text(&data["ref"]), entry)
}

#[cfg(test)]
mod tests {
    use super::{line, removals};

    #[test]
    fn a_line_cannot_be_a_command_of_its_own() {
        let what = "web/a,b.yaml: bad\n::set-output name=x::100%";
        assert_eq!(
            line(true, "error", "web", what),
            "::error file=a%2Cb.yaml,title=Catalog check::web/a,b.yaml: bad ::set-output \
             name=x::100%25"
        );
        assert_eq!(line(false, "notice", "web", "a\u{1b}[2Jb"), "note: a [2Jb");
    }

    #[test]
    fn a_commit_message_names_what_it_removes() {
        let named = removals("Retire pay\n\nCatalog-Removes: Component:Pay, api:x/pay\nother: a:b");
        assert_eq!(
            named.into_iter().collect::<Vec<_>>(),
            ["api:x/pay", "component:default/pay"]
        );
    }
}
