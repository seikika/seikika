//! Draft the `catalog-info.yaml` files that repositories lack, from who owns them and who is in a team.
//!
//! A CODEOWNERS file says which team owns a repository, and a list of memberships says who is in
//! it. The checkout says where it came from and whether it has a docs folder, so that its page can
//! show builds and documentation. Nothing here says what a component is or how far along it is, so the drafts say `unknown`.
//! A file that exists is never changed, and what cannot be decided is listed instead of guessed.

use super::catalog_files::{few, groups};
use super::shell_path;
use seikika_connect::facts::repo::{CODEOWNERS, parse_codeowners};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

const DESCRIPTORS: [&str; 2] = ["catalog-info.yaml", "catalog-info.yml"];
/// The longest name that Backstage accepts.
const NAME: usize = 63;

/// The options of `seikika catalog draft`.
#[derive(clap::Args)]
pub struct Options {
    /// The directory that holds one checkout per repository.
    dir: PathBuf,
    /// Who is in which team: a CSV file with one `team,email` line per membership. The email is
    /// the one a person signs in with. Not needed when the file with groups and users exists.
    #[arg(long, value_name = "FILE")]
    members: Option<PathBuf>,
    /// The directory below DIR for the file with groups and users. Whoever can write it decides
    /// who is in a team, so give it a repository of its own.
    #[arg(long, value_name = "NAME", default_value = "org")]
    org: String,
    /// Say what would be written, and write nothing.
    #[arg(long)]
    dry_run: bool,
}

/// What a scan of the repositories leads to.
#[derive(Default)]
struct Draft {
    components: Vec<Component>,
    /// Repositories that already have a file.
    kept: usize,
    /// Repositories left out, and why.
    skipped: Vec<String>,
}

/// A component file to write.
struct Component {
    path: PathBuf,
    name: String,
    /// The teams that own every file. The first one owns the component.
    teams: Vec<String>,
    annotations: Vec<(&'static str, String)>,
}

/// Teams, and the emails of the people in each.
type Teams = BTreeMap<String, BTreeSet<String>>;

/// A name that Backstage accepts for an entity.
fn valid(name: &str) -> bool {
    let edge = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    name.len() <= NAME
        && edge(name.chars().next())
        && edge(name.chars().next_back())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// The memberships in a CSV file. A header line is one whose second field is no email.
fn teams(text: &str) -> Result<Teams, String> {
    let mut teams = Teams::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<_> = line
            .split(',')
            .map(|f| f.trim().trim_matches('"'))
            .collect();
        let [team, email] = fields[..] else {
            return Err(format!(
                "line {}: write one `team,email`, not `{line}`",
                i + 1
            ));
        };
        if !email.contains('@') {
            if teams.is_empty() && i == 0 {
                continue;
            }
            return Err(format!("line {}: `{email}` is not an email", i + 1));
        }
        let team = team.trim_start_matches('@');
        let team = team.rsplit('/').next().unwrap_or(team).to_lowercase();
        if !valid(&team) {
            return Err(format!("line {}: `{team}` cannot name a group", i + 1));
        }
        teams.entry(team).or_default().insert(email.to_lowercase());
    }
    if teams.is_empty() {
        return Err("no `team,email` lines".into());
    }
    Ok(teams)
}

/// The teams that own a whole repository: those on the last rule for every file, which is the rule
/// that GitHub applies. `Err` says why there is none.
fn owners(repo: &Path) -> Result<Vec<String>, &'static str> {
    let mut places = CODEOWNERS.iter().map(|place| repo.join(place));
    let path = places.find(|p| p.is_file()).ok_or("no CODEOWNERS")?;
    let text = fs::read_to_string(path).map_err(|_| "its CODEOWNERS is not readable")?;
    let rules = parse_codeowners(&text);
    let whole = |rule: &&Value| matches!(rule["pattern"].as_str(), Some("*" | "**" | "/**"));
    let rule = rules.iter().rfind(whole).ok_or("no owner for all files")?;
    let owners = rule["owners"].as_array().into_iter().flatten();
    let teams: Vec<_> = owners
        .filter_map(|owner| owner.as_str()?.strip_prefix('@')?.split_once('/'))
        .map(|(_, team)| team.to_lowercase())
        .filter(|team| valid(team))
        .collect();
    if teams.is_empty() {
        return Err("its owner is no team");
    }
    Ok(teams)
}

/// The project on github.com or gitlab.com that a checkout was cloned from.
fn project(repo: &Path) -> Option<(&'static str, String)> {
    let config = fs::read_to_string(repo.join(".git/config")).ok()?;
    let origin = config.split("[remote \"origin\"]").nth(1)?;
    let lines = origin.lines().skip(1).map(str::trim);
    let mut lines = lines.take_while(|line| !line.starts_with('['));
    let url = lines.find_map(|line| line.strip_prefix("url")?.trim_start().strip_prefix('='))?;
    [
        ("github.com", "github.com/project-slug"),
        ("gitlab.com", "gitlab.com/project-slug"),
    ]
    .into_iter()
    .find_map(|(host, annotation)| {
        let (before, path) = url.trim().split_once(host)?;
        // `https://github.com/`, `https://user@github.com/` and `git@github.com:`.
        let whole = before.is_empty() || before.ends_with(['/', '@']);
        let path = path.strip_prefix(['/', ':'])?.trim_end_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let plain = |c: char| c.is_ascii_alphanumeric() || "-_./".contains(c);
        (whole && path.contains('/') && path.chars().all(plain))
            .then(|| (annotation, path.to_owned()))
    })
}

/// The annotations that a component's documentation and its panels need.
fn annotations(repo: &Path) -> Vec<(&'static str, String)> {
    let pages = ["mkdocs.yml", "docs/index.md", "docs/README.md"];
    let documented = pages.iter().any(|page| repo.join(page).is_file());
    let docs = documented.then(|| ("backstage.io/techdocs-ref", "dir:.".to_owned()));
    project(repo).into_iter().chain(docs).collect()
}

fn scan(root: &Path, org: &str) -> Result<Draft, String> {
    let entries = fs::read_dir(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let mut repos: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    repos.sort();
    let mut draft = Draft::default();
    for repo in repos.into_iter().filter(|p| p.is_dir()) {
        let name = repo.file_name().unwrap_or_default().to_string_lossy();
        if name == org || name.starts_with('.') {
            continue;
        }
        if DESCRIPTORS
            .iter()
            .any(|f| fs::symlink_metadata(repo.join(f)).is_ok())
        {
            draft.kept += 1;
            continue;
        }
        let teams = match valid(&name) {
            true => owners(&repo),
            false => Err("its name cannot name a component"),
        };
        match teams {
            Ok(teams) => draft.components.push(Component {
                path: repo.join(DESCRIPTORS[0]),
                name: name.into_owned(),
                teams,
                annotations: annotations(&repo),
            }),
            Err(why) => draft.skipped.push(format!("{name} ({why})")),
        }
    }
    Ok(draft)
}

fn component(c: &Component) -> String {
    let annotations = c.annotations.iter();
    let annotations = annotations.map(|(name, value)| format!("\n    {name}: {}", json!(value)));
    let annotations = match annotations.collect::<String>() {
        none if none.is_empty() => none,
        some => format!("\n  annotations:{some}"),
    };
    format!(
        "# Drafted by `seikika catalog draft` from CODEOWNERS. Say what this is: type and lifecycle.
apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: {}{annotations}
spec: {{type: unknown, lifecycle: unknown, owner: {}}}
",
        json!(c.name),
        json!(c.teams[0])
    )
}

/// A name for each person: the part of the email before the `@`, or all of it when two share that.
fn names(people: &BTreeSet<&String>) -> Result<BTreeMap<String, String>, String> {
    let local = |email: &str| email.split('@').next().unwrap_or_default().to_owned();
    let mut shared = BTreeMap::<String, usize>::new();
    for email in people {
        *shared.entry(local(email)).or_default() += 1;
    }
    let mut names = BTreeMap::new();
    let mut used = BTreeSet::new();
    for email in people {
        let short = local(email);
        let name = match shared[&short] {
            1 => short,
            _ => (*email).clone(),
        };
        let name = name.replace('@', ".at.").replace('+', "-");
        if !valid(&name) || !used.insert(name.clone()) {
            return Err(format!("{email}: no name for a User can be made from it"));
        }
        names.insert((*email).clone(), name);
    }
    Ok(names)
}

fn organization(teams: &Teams) -> Result<String, String> {
    let people: BTreeSet<_> = teams.values().flatten().collect();
    let mut text = String::from(
        "# Drafted by `seikika catalog draft`. Whoever can change this file decides who is in a team.\n",
    );
    for team in teams.keys() {
        let _ = write!(
            text,
            "---\napiVersion: backstage.io/v1alpha1\nkind: Group\nmetadata: {{name: {}}}\nspec: {{type: team, children: []}}\n",
            json!(team)
        );
    }
    for (email, name) in names(&people)? {
        let of = teams.iter().filter(|(_, people)| people.contains(&email));
        let of: Vec<_> = of.map(|(team, _)| team).collect();
        let _ = write!(
            text,
            "---\napiVersion: backstage.io/v1alpha1\nkind: User\nmetadata: {{name: {}}}\nspec: {{profile: {{email: {}}}, memberOf: {}}}\n",
            json!(name),
            json!(email),
            json!(of)
        );
    }
    Ok(text)
}

/// Write a file that did not exist, never through a link, and changeable by its owner and group only.
fn write_new(path: &Path, text: &str) -> Result<(), String> {
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o664);
    options
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The text for the file with groups and users, from the list of memberships and the owners.
fn organization_from(list: &Path, draft: &Draft) -> Result<(String, Teams), String> {
    let at = |e: String| format!("{}: {e}", list.display());
    let text = fs::read_to_string(list).map_err(|e| at(e.to_string()))?;
    let mut teams = teams(&text).map_err(at)?;
    for component in &draft.components {
        teams.entry(component.teams[0].clone()).or_default();
    }
    Ok((organization(&teams)?, teams))
}

/// Draft the files, or say what would be written.
pub fn run(options: &Options) -> Result<(), Box<dyn std::error::Error>> {
    let (root, org) = (&options.dir, &options.org);
    if !valid(org) {
        return Err(format!("--org {org}: name a directory below {}", root.display()).into());
    }
    let draft = scan(root, org)?;
    let file = root.join(org).join("org.yaml");
    let organization = if fs::symlink_metadata(&file).is_ok() {
        None
    } else {
        let list = options.members.as_deref().ok_or_else(|| {
            format!(
                "--members is needed, because {} does not exist: give a CSV with one \
                 `team,email` line per membership, or write {} yourself",
                file.display(),
                file.display()
            )
        })?;
        Some(organization_from(list, &draft)?)
    };
    if !options.dry_run {
        // The organization last: a run that stopped halfway can then be repeated.
        for c in &draft.components {
            write_new(&c.path, &component(c))?;
        }
        if let Some((text, _)) = &organization {
            fs::create_dir_all(root.join(org))?;
            write_new(&file, text)?;
        }
    }
    report(
        options,
        &draft,
        organization.as_ref().map(|(_, teams)| teams),
    );
    Ok(())
}

fn report(options: &Options, draft: &Draft, teams: Option<&Teams>) {
    let done = match options.dry_run {
        true => "Would write",
        false => "Wrote",
    };
    println!(
        "{done} catalog-info.yaml in {} repositories, with these owners:",
        draft.components.len()
    );
    for c in &draft.components {
        let others = match &c.teams[1..] {
            [] => String::new(),
            others => format!(" (CODEOWNERS also names {})", others.join(", ")),
        };
        println!("  {}: {}{others}", c.name, c.teams[0]);
    }
    if draft.kept > 0 {
        println!("Left alone: {} repositories that have one.", draft.kept);
    }
    if !draft.skipped.is_empty() {
        println!("No file: {}.", few(draft.skipped.iter().cloned()));
    }
    let org = &options.org;
    if let Some(teams) = teams {
        let people: BTreeSet<_> = teams.values().flatten().collect();
        println!(
            "{done} {org}/org.yaml with {} groups and {} people.",
            teams.len(),
            people.len()
        );
        let empty = teams.iter().filter(|(_, people)| people.is_empty());
        let empty: Vec<_> = empty.map(|(team, _)| team.clone()).collect();
        if !empty.is_empty() {
            println!("Groups without people: {}.", few(empty.into_iter()));
        }
    } else {
        let known = groups(&options.dir.join(org));
        let owners: BTreeSet<_> = draft
            .components
            .iter()
            .map(|c| c.teams[0].clone())
            .collect();
        let missing = |team: &String| !known.contains(&format!("group:default/{team}"));
        let missing: Vec<_> = owners.into_iter().filter(missing).collect();
        println!("Left alone: {org}/org.yaml.");
        if !missing.is_empty() {
            println!("Groups to add to it: {}.", few(missing.into_iter()));
        }
    }
    println!(
        "Every type and lifecycle is `unknown` until the owners say. Next:
  seikika init portal --name NAME --from-catalog{} --org-from {org} --owner GROUP",
        shell_path(&options.dir)
    );
}
