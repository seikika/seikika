//! Scaffold a shared portal over the `catalog-info.yaml` files of a directory of repositories.
//!
//! What decides access is never guessed: the operator names the repositories that may define
//! groups and users, and nobody is an administrator until the operator names one. Everything else
//! comes from the files.

mod extras;
mod folders;

use super::{DEFAULT_OWNER, InputType, check_destination, shell_path, write_new};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const MANIFEST: &str = include_str!("catalog-files/portal.yaml");
const MODEL: &str = include_str!("catalog-files/model.fga");
const DESCRIPTOR: &str = "catalog-info.yaml";
/// Most names an error lists.
const SHOWN: usize = 10;

/// The `--from-catalog` options of `seikika init`.
#[derive(clap::Args)]
pub struct Options {
    /// Create a shared portal over the Backstage catalog files in this directory, which holds one
    /// checkout per repository.
    #[arg(long, value_name = "DIR", conflicts_with_all = ["yes", "ratchet_sarif"])]
    from_catalog: Option<std::path::PathBuf>,
    /// Also read these files of every repository: a path or a pattern, such as
    /// `services/**/catalog-info.yaml`. Repeat it for more.
    #[arg(long, value_name = "PATTERN", requires = "from_catalog")]
    also_path: Vec<String>,
    /// A repository whose files may define groups and users. Its writers decide who is in a team,
    /// and so who has access. Repeat it for more.
    #[arg(long, value_name = "REPO", requires = "from_catalog")]
    org_from: Vec<String>,
    /// The administrator: the email of a person in those files, or a group such as
    /// `group:default/platform`. Without it the portal has none.
    #[arg(long, value_name = "EMAIL|GROUP", requires = "from_catalog")]
    admin: Option<String>,
    /// The group that owns the portal, such as `group:default/platform`. Without it, the
    /// administrator's group does, or `group:maintainers` when there is none.
    #[arg(long, value_name = "GROUP", requires = "from_catalog")]
    owner: Option<String>,
    /// The portal's name, such as your organization's.
    #[arg(long, requires = "from_catalog", default_value = "portal")]
    name: String,
}

/// A group or user that a repository's files define.
struct Member {
    /// `group:default/platform`, or a person's email.
    id: String,
    groups: Vec<String>,
}

/// What the scan found.
#[derive(Default)]
struct Found {
    repos: usize,
    /// Repositories without a descriptor file at the top, which the portal passes over.
    without: Vec<String>,
    /// Names of the descriptor files at the top of a repository.
    paths: BTreeSet<String>,
    /// Descriptor files in folders that nothing names, as `repository/path`.
    unread: Vec<String>,
    /// The groups and users of each repository that defines any.
    org: BTreeMap<String, Vec<Member>>,
    /// What the components' annotations name.
    extras: extras::Extras,
}

fn documents(path: &Path) -> Vec<Value> {
    let text = fs::read_to_string(path).unwrap_or_default();
    // Most YAML in a repository is something else, and some of it is large.
    if !text.contains("backstage.io/") {
        return Vec::new();
    }
    serde_norway::Deserializer::from_str(&text)
        .map_while(|doc| <Value as serde::Deserialize>::deserialize(doc).ok())
        .filter(|doc| {
            doc["apiVersion"]
                .as_str()
                .is_some_and(|v| v.starts_with("backstage.io/"))
        })
        .collect()
}

fn group_id(namespace: &str, name: &str) -> String {
    match namespace {
        "default" => format!("group:default/{name}"),
        other => format!("group:default/{other}/{name}"),
    }
    .to_lowercase()
}

/// The ID of a group as a file refers to it: `platform`, `ops/platform` or `group:ops/platform`.
fn group_ref(text: &str, namespace: &str) -> String {
    let rest = text.split_once(':').map_or(text, |(_, rest)| rest);
    let (namespace, name) = rest.split_once('/').unwrap_or((namespace, rest));
    group_id(namespace, name)
}

fn member(doc: &Value) -> Option<Member> {
    let name = doc["metadata"]["name"].as_str()?;
    let namespace = doc["metadata"]["namespace"].as_str().unwrap_or("default");
    match doc["kind"].as_str()?.to_lowercase().as_str() {
        "group" => Some(Member {
            id: group_id(namespace, name),
            groups: Vec::new(),
        }),
        "user" => {
            let email = doc["spec"]["profile"]["email"].as_str()?.trim();
            let groups = doc["spec"]["memberOf"].as_array().into_iter().flatten();
            Some(Member {
                id: email.to_lowercase(),
                groups: groups
                    .filter_map(|g| Some(group_ref(g.as_str()?, namespace)))
                    .collect(),
            })
        }
        _ => None,
    }
}

/// The IDs of the groups that a directory's files define.
pub(super) fn groups(dir: &Path) -> BTreeSet<String> {
    let folders = folders::Folders::read(dir);
    let ids = folders.documents().filter_map(member).map(|m| m.id);
    ids.filter(|id| id.starts_with("group:")).collect()
}

fn is_yaml(name: &str) -> bool {
    name.ends_with(".yaml") || name.ends_with(".yml")
}

fn scan(root: &Path, also: &[String]) -> Result<Found, String> {
    let also = folders::patterns(also)?;
    let mut found = Found::default();
    let mut matched = false;
    let entries = fs::read_dir(root).map_err(|e| format!("{}: {e}", root.display()))?;
    for repo in entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        found.repos += 1;
        let mut read = false;
        // Files that a Location names are read through it.
        let main = fs::read_to_string(repo.join(DESCRIPTOR)).unwrap_or_default();
        for file in fs::read_dir(&repo).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let named = name != DESCRIPTOR && main.contains(&name);
            if is_yaml(&name) && !named && !documents(&file.path()).is_empty() {
                found.paths.insert(name);
                read = true;
            }
        }
        let name = repo.file_name().unwrap_or_default().to_string_lossy();
        let folders = folders::Folders::read(&repo);
        let documents = folders.read_documents(&also);
        documents.for_each(|entity| found.extras.count(entity));
        let org: Vec<Member> = folders.documents().filter_map(member).collect();
        if !org.is_empty() {
            found.org.insert(name.clone().into_owned(), org);
        }
        let (more, unread) = folders.sorted(&also);
        matched |= more;
        if !read && !more {
            found.without.push(name.clone().into_owned());
        }
        let unread = unread.into_iter().map(|path| format!("{name}/{path}"));
        found.unread.extend(unread);
    }
    found.unread.sort();
    if found.paths.is_empty() && !matched && !found.unread.is_empty() {
        return Err(format!(
            "no repository in {} has a Backstage catalog file at its top. {}: add --also-path with a \
             path or pattern in the repository, such as --also-path '{}'",
            root.display(),
            unread(&found),
            folders::pattern(&found.unread[0])
        ));
    }
    if found.paths.is_empty() && !matched {
        return Err(format!(
            "no Backstage catalog files in the {} directories of {}; name the directory that \
             holds one checkout per repository, or draft a catalog file for each repository \
             from its CODEOWNERS with `seikika catalog draft`",
            found.repos,
            root.display()
        ));
    }
    Ok(found)
}

/// The catalog files in folders that the portal does not read.
fn unread(found: &Found) -> String {
    let files = few(found.unread.iter().cloned());
    format!("Catalog files in folders are not read by themselves: {files}")
}

pub(super) fn few(names: impl Iterator<Item = String>) -> String {
    let mut names: Vec<String> = names.collect();
    let more = names.len().saturating_sub(SHOWN);
    names.truncate(SHOWN);
    let list = names.join(", ");
    if more > 0 {
        format!("{list} and {more} more")
    } else {
        list
    }
}

/// Who decides on access.
struct Access {
    /// The administrator, as the subject of a relationship.
    admin: Option<String>,
    /// The group that owns the portal.
    owner: String,
}

/// The repositories that may define groups and users, as the operator named them.
fn check_org_from(found: &Found, named: &[String]) -> Result<(), String> {
    let unknown = named.iter().filter(|repo| !found.org.contains_key(*repo));
    let unknown: Vec<_> = unknown
        .map(|repo| format!("--org-from {repo}: that repository defines no groups or users"))
        .collect();
    if !unknown.is_empty() {
        return Err(unknown.join("\n"));
    }
    if !named.is_empty() || found.org.is_empty() {
        return Ok(());
    }
    // Those with most people first: the list ends early, and without people nobody signs in.
    let mut repos: Vec<_> = found
        .org
        .iter()
        .map(|(repo, members)| {
            let groups = members.iter().filter(|m| m.id.starts_with("group:"));
            let groups = groups.count();
            (members.len() - groups, groups, repo)
        })
        .collect();
    repos.sort_by_key(|&(people, groups, _)| std::cmp::Reverse((people, groups)));
    let repos = repos
        .iter()
        .map(|(people, groups, repo)| format!("{repo} ({groups} groups, {people} people)"));
    Err(format!(
        "--org-from is needed: which repositories may decide who is in a team, and so who has \
         access? These define groups or users: {}",
        few(repos)
    ))
}

/// The group named with `--owner`, which must be one that the trusted repositories define.
fn owning_group(owner: &str, trusted: &[&Member], org_from: &[String]) -> Result<String, String> {
    let id = group_ref(owner.trim(), "default");
    if trusted.iter().any(|m| m.id == id) {
        return Ok(id);
    }
    let groups = trusted.iter().filter(|m| m.id.starts_with("group:"));
    let groups: BTreeSet<_> = groups.map(|m| m.id.clone()).collect();
    Err(format!(
        "--owner {owner}: {} defines no such group. It has: {}",
        org_from.join(", "),
        few(groups.into_iter())
    ))
}

/// Who has access, or what is still to decide.
fn access(found: &Found, options: &Options) -> Result<Access, String> {
    let org_from = &options.org_from;
    check_org_from(found, org_from)?;
    let trusted: Vec<&Member> = org_from.iter().flat_map(|repo| &found.org[repo]).collect();
    let named = match &options.owner {
        Some(owner) => Some(owning_group(owner, &trusted, org_from)?),
        None => None,
    };
    let Some(admin) = &options.admin else {
        return Ok(Access {
            admin: None,
            owner: named.unwrap_or_else(|| DEFAULT_OWNER.into()),
        });
    };
    if trusted.is_empty() {
        return Err(format!(
            "--admin {admin}: no repository defines a group or user"
        ));
    }
    let text = admin.trim().to_lowercase();
    let id = text.strip_prefix("user:").unwrap_or(&text);
    let Some(member) = trusted.iter().find(|m| m.id == id) else {
        let ids: BTreeSet<_> = trusted.iter().map(|m| m.id.clone()).collect();
        let (groups, people): (Vec<_>, Vec<_>) =
            ids.into_iter().partition(|id| id.starts_with("group:"));
        return Err(format!(
            "--admin {id}: no group or person with that ID or email in {}. Name a person's email: \
             {}; or a group, which makes every member an administrator: {}",
            org_from.join(", "),
            few(people.into_iter()),
            few(groups.into_iter())
        ));
    };
    let (admin, owner) = if id.starts_with("group:") {
        (format!("{id}#member"), id.to_owned())
    } else {
        let own = member.groups.first().cloned();
        let owner = own.unwrap_or_else(|| DEFAULT_OWNER.into());
        (format!("user:{id}"), owner)
    };
    Ok(Access {
        admin: Some(admin),
        owner: named.unwrap_or(owner),
    })
}

/// Create the portal in `path`, if the options ask for one over catalog files.
pub fn create(path: &Path, options: &Options) -> Result<bool, Box<dyn std::error::Error>> {
    let Some(root) = &options.from_catalog else {
        return Ok(false);
    };
    InputType::Name
        .parse(&options.name)
        .map_err(|hint| format!("--name: {hint}"))?;
    let root = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let mut found = scan(&root, &options.also_path)?;
    // The usual name too, so that a repository added later is read.
    found.paths.insert(DESCRIPTOR.into());
    found.paths.extend(options.also_path.iter().cloned());
    let access = access(&found, options)?;
    // A flow entry of the manifest's `static` list, or a comment that shows where it goes.
    let admin = match &access.admin {
        Some(admin) => format!("- {{user: {}, ", json!(admin)),
        None => "# - {user: \"user:EMAIL\", ".into(),
    };
    let version = concat!(
        env!("CARGO_PKG_VERSION_MAJOR"),
        ".",
        env!("CARGO_PKG_VERSION_MINOR")
    );
    let manifest = MANIFEST
        // Quoted where the name alone would be `true` or a number.
        .replace(
            "__NAME_VALUE__",
            serde_norway::to_string(&options.name)?.trim(),
        )
        .replace("__NAME__", &options.name)
        .replace("__OWNER__", &json!(access.owner).to_string())
        .replace("__SEIKIKA__", &json!(version).to_string())
        // The package of this release has the settings that this release's guides use.
        .replace("__RELEASE__", env!("CARGO_PKG_VERSION"))
        .replace("__ROOT__", &json!(root).to_string())
        .replace("__PATHS__", &json!(found.paths).to_string())
        .replace("__ORG_FROM__", &json!(options.org_from).to_string())
        .replace("- {user: __ADMIN__, ", &admin)
        // As far as the list's items are indented.
        .replace(
            "# __TOOLS__",
            &found.extras.includes().replace('\n', "\n  "),
        );
    check_destination(path)?;
    let (authz, file) = (path.join("authz"), path.join("seikika.yaml"));
    write_new(&authz, &authz.join("model.fga"), MODEL)
        .map_err(|e| format!("{}: {e}", authz.join("model.fga").display()))?;
    write_new(path, &file, &manifest).map_err(|e| format!("{}: {e}", file.display()))?;
    report(path, &found, &options.org_from, &access);
    Ok(true)
}

/// Say what was created, who has access and what to run next.
fn report(path: &Path, found: &Found, org_from: &[String], access: &Access) {
    let arg = shell_path(path);
    let (org, people) = if org_from.is_empty() {
        let none = "No repository defines a group or user, so nobody can sign in to this portal yet and only \
                    programs can read it. Define them in one, and name it under backstage.orgFrom in \
                    seikika.yaml. Its writers then decide who is in a team";
        ("the catalog".into(), none.to_owned())
    } else {
        let org = org_from.join(", ");
        let people = format!(
            "Groups and users come only from {org}, whose writers decide who is in a team (backstage.orgFrom)"
        );
        (org, people)
    };
    let admin = access.admin.as_deref().unwrap_or(
        "none, so nobody sees restricted fields. Name one under authz in seikika.yaml before the first start",
    );
    let known = |m: &Member| m.id == group_ref(&access.owner, "default");
    let owned = org_from
        .iter()
        .any(|repo| found.org[repo].iter().any(known));
    let owner = match owned {
        true => access.owner.clone(),
        false => format!(
            "{}, a group that {org} does not define. Name yours with --owner, or as owner in seikika.yaml",
            access.owner
        ),
    };
    let without = match found.without.is_empty() {
        true => String::new(),
        false => format!(
            "\nNo catalog file at the top of: {}.",
            few(found.without.iter().cloned())
        ),
    };
    println!(
        "Created {} and {}.
It reads {} in {} repositories, and again when a file changes.{without}
{people}.
Portal owner: {owner}.
Administrator: {admin}.
{}

Next, with DATABASE_URL set to a PostgreSQL database, which `serve` creates if it is missing:
  seikika install{arg}
  SEIKIKA_AUTH_MODE=token seikika serve --listen 127.0.0.1:8080 --detach{arg}
  seikika token create --user catalog-reader --scope read
  SEIKIKA_TOKEN=... seikika verify{arg} --sources
`serve` also runs without a database, and keeps its state in memory. `token create` needs one.
To let people sign in with your OpenID Connect provider, start it with these instead. Tokens work too:
  SEIKIKA_AUTH_MODE=oidc SEIKIKA_ISSUER=... SEIKIKA_OIDC_CLIENT_ID=... SEIKIKA_OIDC_CLIENT_SECRET=...
  SEIKIKA_PUBLIC_URL=http://127.0.0.1:8080, and SEIKIKA_PUBLIC_URL/auth/callback as redirect address
`install` fetches the connectors and the OpenFGA server unless this machine has them. The token is
for a program: any name that is nobody's reads what every signed-in person reads.
Guide: https://seikika.com/operators/catalog-files/",
        path.join("seikika.yaml").display(),
        path.join("authz/model.fga").display(),
        few(found.paths.iter().cloned()),
        found.repos - found.without.len(),
        found.extras.report(),
    );
    if let Some(first) = found.unread.first() {
        println!(
            "\n{}. If you want them, add their path or a pattern such as {} to `paths` in seikika.yaml.",
            unread(found),
            folders::pattern(first)
        );
    }
}
