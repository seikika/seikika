//! Draft the `catalog-info.yaml` files that repositories lack, from who owns them and who is in a team.
//!
//! A CODEOWNERS file says which team owns a repository, and a list of memberships says who is in
//! it. Nothing here says what a component is or how far along it is, so the drafts say `unknown`.
//! A file that exists is never changed, and what cannot be decided is listed instead of guessed.

use super::catalog_files::few;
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
    /// the one a person signs in with.
    #[arg(long, value_name = "FILE")]
    members: PathBuf,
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
    /// The component file to write in each repository, with its owner.
    components: Vec<(PathBuf, String, String)>,
    /// Repositories that already have a file.
    kept: usize,
    /// Repositories left out, and why.
    skipped: Vec<String>,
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

/// The team that owns a whole repository: the first team on the last rule for every file, which is
/// the rule that GitHub applies. `Err` says why there is none.
fn owner(repo: &Path) -> Result<String, &'static str> {
    let mut places = CODEOWNERS.iter().map(|place| repo.join(place));
    let path = places.find(|p| p.is_file()).ok_or("no CODEOWNERS")?;
    let text = fs::read_to_string(path).map_err(|_| "its CODEOWNERS is not readable")?;
    let rules = parse_codeowners(&text);
    let whole = |rule: &&Value| matches!(rule["pattern"].as_str(), Some("*" | "**" | "/**"));
    let rule = rules.iter().rfind(whole).ok_or("no owner for all files")?;
    let owners = rule["owners"].as_array().into_iter().flatten();
    owners
        .filter_map(|owner| owner.as_str()?.strip_prefix('@')?.split_once('/'))
        .map(|(_, team)| team.to_lowercase())
        .find(|team| valid(team))
        .ok_or("its owner is no team")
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
        let owner = match valid(&name) {
            true => owner(&repo),
            false => Err("its name cannot name a component"),
        };
        match owner {
            Ok(team) => {
                let name = name.into_owned();
                draft
                    .components
                    .push((repo.join(DESCRIPTORS[0]), name, team));
            }
            Err(why) => draft.skipped.push(format!("{name} ({why})")),
        }
    }
    Ok(draft)
}

fn component(name: &str, owner: &str) -> String {
    format!(
        "# Drafted by `seikika catalog draft` from CODEOWNERS. Say what this is: type and lifecycle.
apiVersion: backstage.io/v1alpha1
kind: Component
metadata: {{name: {}}}
spec: {{type: unknown, lifecycle: unknown, owner: {}}}
",
        json!(name),
        json!(owner)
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

/// Draft the files, or say what would be written.
pub fn run(options: &Options) -> Result<(), Box<dyn std::error::Error>> {
    let (root, org) = (&options.dir, &options.org);
    if !valid(org) {
        return Err(format!("--org {org}: name a directory below {}", root.display()).into());
    }
    let list = fs::read_to_string(&options.members)
        .map_err(|e| format!("{}: {e}", options.members.display()))?;
    let mut teams = teams(&list).map_err(|e| format!("{}: {e}", options.members.display()))?;
    let draft = scan(root, org)?;
    let owners = draft.components.iter().map(|(_, _, owner)| owner);
    let empty: BTreeSet<_> = owners
        .filter(|o| !teams.contains_key(*o))
        .cloned()
        .collect();
    for team in &empty {
        teams.insert(team.clone(), BTreeSet::new());
    }
    let file = root.join(org).join("org.yaml");
    if fs::symlink_metadata(&file).is_ok() {
        return Err(format!("{} already exists; nothing was written", file.display()).into());
    }
    let organization = organization(&teams)?;
    if !options.dry_run {
        // The organization last: a run that stopped halfway can then be repeated.
        for (path, name, owner) in &draft.components {
            write_new(path, &component(name, owner))?;
        }
        fs::create_dir_all(root.join(org))?;
        write_new(&file, &organization)?;
    }
    report(options, &draft, &teams, &empty);
    Ok(())
}

fn report(options: &Options, draft: &Draft, teams: &Teams, empty: &BTreeSet<String>) {
    let people: BTreeSet<_> = teams.values().flatten().collect();
    let done = if options.dry_run {
        "Would write"
    } else {
        "Wrote"
    };
    println!(
        "{done} catalog-info.yaml in {} repositories, and {}/org.yaml with {} groups and {} people.",
        draft.components.len(),
        options.org,
        teams.len(),
        people.len()
    );
    if draft.kept > 0 {
        println!("Left alone: {} repositories that have one.", draft.kept);
    }
    if !draft.skipped.is_empty() {
        let skipped = few(draft.skipped.iter().cloned());
        println!("No file, because the owner is unknown or the name does not fit: {skipped}.");
    }
    if !empty.is_empty() {
        println!(
            "Teams without people, named only in CODEOWNERS: {}.",
            few(empty.iter().cloned())
        );
    }
    println!(
        "Every type and lifecycle is `unknown` until the owners say. Next:
  seikika init portal --from-catalog{} --org-from {} --owner GROUP",
        shell_path(&options.dir),
        options.org
    );
}
