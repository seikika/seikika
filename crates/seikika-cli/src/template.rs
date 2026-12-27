//! `seikika template import`: a portal's settings for Backstage software templates.
//!
//! The templates stay as they are. This writes the action, with its form, and the GitHub or GitLab
//! connector's entry for each one, and says what a person still has to look at.

use seikika_scaffold::location;
use seikika_scaffold::run::{self, Import, Imported};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command as Process, ExitCode};

/// `seikika template` and what it takes.
#[derive(clap::Subcommand)]
pub enum Command {
    /// Write the actions and the connector's settings that run Backstage templates in a
    /// portal. The manifest goes to stdout and the list of what to check goes to stderr. The
    /// templates are read, not run or changed. Exit 1 when one of them needs something that
    /// Seikika does not support.
    Import {
        /// Template files, or directories to search, in a checkout of the repository that holds
        /// them.
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        /// Add to this portal: print only the parts that it lacks.
        #[arg(long)]
        portal: Option<PathBuf>,
        /// The GitHub repository that holds the templates. Read from the `origin` remote when
        /// left out.
        #[arg(long, value_name = "OWNER/NAME")]
        repository: Option<String>,
        /// The tag, branch or commit to run the templates from.
        #[arg(long = "ref", default_value = "main")]
        reference: String,
        /// The organization or group that new repositories go to. The portal's, or the owner of the
        /// repository, when left out.
        #[arg(long)]
        org: Option<String>,
        /// The GitHub Enterprise Server or GitLab that holds the templates, such as
        /// `github.example.com`. The portal's, or the `origin` remote's, when left out.
        #[arg(long)]
        host: Option<String>,
        /// What the host is. The portal's connector or the host's name says it when left out.
        #[arg(long, value_enum)]
        host_kind: Option<HostKind>,
        /// How to print the result.
        #[arg(long, value_enum, default_value = "text")]
        format: crate::Format,
    },
}

/// A source host that templates can be read from.
#[derive(Clone, Copy, PartialEq, clap::ValueEnum)]
pub enum HostKind {
    Github,
    Gitlab,
}

impl HostKind {
    fn name(self) -> &'static str {
        match self {
            HostKind::Github => "github",
            HostKind::Gitlab => "gitlab",
        }
    }
}

/// What the import needs from an existing portal.
#[derive(Default)]
struct Portal {
    /// The kind of host that its connector is for.
    kind: Option<HostKind>,
    connector: Option<String>,
    org: Option<String>,
    host: Option<String>,
    kinds: Vec<String>,
    template_kind: Option<String>,
    /// The names of its actions, and of the connector's templates.
    names: Vec<String>,
    /// The repository and path of each template it has.
    templates: Vec<(String, String)>,
}

/// Read a portal: its connector for this kind of host, or the first one that it has.
fn portal(path: &Path, kind: Option<HostKind>) -> Result<Portal, String> {
    let (_, manifest) = crate::install::manifest(path)?;
    let kinds = [HostKind::Github, HostKind::Gitlab].into_iter();
    let found = kinds
        .filter(|one| kind.is_none_or(|kind| kind == *one))
        .find_map(|kind| {
            let package = format!("builtin:{}", kind.name());
            let connector = manifest.connectors.iter().find(|c| c.package == package)?;
            Some((kind, connector))
        });
    let github = found.map(|(_, connector)| connector);
    let source = github.map(|c| format!("{}/repository-template", c.name));
    let shows_templates = |maps: &Value| {
        let maps = maps.as_array().into_iter().flatten();
        maps.filter_map(|m| m["from"].as_str())
            .any(|from| Some(from) == source.as_deref())
    };
    let config = github.and_then(|c| c.config.clone()).unwrap_or_default();
    let config = json!(config);
    let templates = config["templates"].as_object().into_iter().flatten();
    let templates: Vec<_> = templates.collect();
    let actions = manifest.actions.iter().map(|a| a.name.clone());
    let named = templates.iter().map(|(name, _)| (*name).clone());
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    Ok(Portal {
        kind: found.map(|(kind, _)| kind),
        host: ["url", "apiUrl"]
            .iter()
            .find_map(|key| config[key].as_str())
            .and_then(|url| url::Url::parse(url).ok()?.host_str().map(str::to_owned))
            .map(|host| match host.as_str() {
                "api.github.com" => "github.com".to_owned(),
                _ => host,
            }),
        names: actions.chain(named).collect(),
        templates: templates
            .iter()
            .map(|(_, t)| (text(&t["repository"]), text(&t["template"])))
            .collect(),
        connector: github.map(|c| c.name.clone()),
        org: ["org", "group"]
            .iter()
            .find_map(|key| config[key].as_str())
            .map(str::to_owned),
        kinds: manifest.kinds.iter().map(|k| k.name.clone()).collect(),
        template_kind: manifest
            .kinds
            .iter()
            .find(|k| shows_templates(&json!(k.map)))
            .map(|k| k.name.clone()),
    })
}

fn git(directory: &Path, args: &[&str]) -> Option<String> {
    let out = Process::new("git")
        .arg("-C")
        .arg(directory)
        .args(args)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// The host and `owner/name` in a remote's address.
fn remote(address: &str) -> Option<(String, String)> {
    let (_, bare) = address.split_once("://").unwrap_or(("", address));
    let bare = bare.split_once('@').map_or(bare, |(_, rest)| rest);
    let (host, path) = bare.split_once([':', '/'])?;
    // `ssh://git@host:22/owner/name` has a port.
    let path = path.trim_start_matches(|c: char| c.is_ascii_digit() && address.contains("://"));
    let path = path.trim_start_matches('/').trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    (!host.is_empty() && is_slug(path, true)).then(|| (host.to_owned(), path.to_owned()))
}

/// `owner/name`. In GitLab the owner can be a path of groups.
fn is_slug(text: &str, nested: bool) -> bool {
    let parts: Vec<&str> = text.split('/').collect();
    (parts.len() == 2 || nested && parts.len() > 2) && parts.iter().all(|part| !part.is_empty())
}

fn is_template(path: &Path) -> bool {
    let yaml = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("yaml") || e.eq_ignore_ascii_case("yml"));
    // Only a quick look: the files of a skeleton are often not valid YAML.
    yaml && std::fs::read_to_string(path).is_ok_and(|text| {
        text.lines().any(|line| {
            // An older `backstage.io/v1beta2` template is found too, and refused by name.
            line.trim_start_matches(['"', '\'', '{'])
                .starts_with("apiVersion")
                && ["scaffolder.backstage.io/", "backstage.io/v1beta2"]
                    .iter()
                    .any(|version| line.contains(version))
        })
    })
}

/// The template files that `paths` name, in order.
fn files(paths: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut found = vec![];
    for path in paths {
        if path.is_file() {
            found.push(path.clone());
            continue;
        }
        if !path.is_dir() {
            return Err(format!("{} does not exist", path.display()));
        }
        let before = found.len();
        let entries = walkdir::WalkDir::new(path)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|e| e.file_name() != ".git" && e.file_name() != "node_modules")
            .flatten();
        found.extend(
            entries
                .filter(|e| e.file_type().is_file() && is_template(e.path()))
                .map(walkdir::DirEntry::into_path),
        );
        if found.len() == before {
            return Err(format!("{} holds no Backstage template", path.display()));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    found.retain(|path| seen.insert(std::fs::canonicalize(path).unwrap_or(path.clone())));
    Ok(found)
}

/// The template with the files of its own repository that it includes with `$yaml` and the like.
fn text(root: &Path, host: &str, repository: &str, path: &str) -> Result<String, String> {
    let read = |path: &str| {
        std::fs::read_to_string(root.join(path)).map_err(|e| format!("cannot read {path}: {e}"))
    };
    let source = read(path)?;
    let base = format!("https://{host}/{repository}/blob/HEAD/{path}");
    let mut included = BTreeMap::new();
    for written in run::includes(&source, None)? {
        let at = location::Location::parse(&location::resolve(&written, &base)?)?;
        if at.host != host || !at.slug().eq_ignore_ascii_case(repository) {
            return Err(format!("it includes {written}, from another repository"));
        }
        included.insert(written, read(&at.path)?);
    }
    run::include(&source, None, &included)
}

/// The directory that the paths of the templates start at.
fn root(paths: &[PathBuf], file: &Path) -> Result<PathBuf, String> {
    let first = std::fs::canonicalize(file).map_err(|e| e.to_string())?;
    let directory = first.parent().unwrap_or(&first);
    let root = match git(directory, &["rev-parse", "--show-toplevel"]) {
        Some(root) => PathBuf::from(root),
        None => {
            // Not a checkout: what was named stands for the repository.
            let root = if paths[0].is_dir() {
                &paths[0]
            } else {
                directory
            };
            eprintln!(
                "{} is not in a git checkout, so the templates' paths start there. Check `template` in each entry",
                root.display()
            );
            root.to_owned()
        }
    };
    std::fs::canonicalize(root).map_err(|e| e.to_string())
}

/// The templates that were named, sorted by what happens to them.
#[derive(Default)]
struct Found {
    /// The path and the text of each one to import.
    templates: Vec<(String, String)>,
    refused: Vec<String>,
    /// The paths of those that the portal already has.
    present: Vec<String>,
}

impl Found {
    fn add(
        &mut self,
        file: &Path,
        root: &Path,
        (host, repository): (&str, &str),
        portal: Option<&Portal>,
    ) -> Result<(), String> {
        let file = std::fs::canonicalize(file).map_err(|e| e.to_string())?;
        let path = file
            .strip_prefix(root)
            .map_err(|_| format!("{} is outside {}", file.display(), root.display()))?
            .to_string_lossy()
            .replace('\\', "/");
        let has = |p: &Portal| {
            let mut own = p.templates.iter();
            own.any(|(r, t)| r.eq_ignore_ascii_case(repository) && *t == path)
        };
        if portal.is_some_and(has) {
            self.present.push(path);
            return Ok(());
        }
        match text(root, host, repository, &path) {
            Ok(text) => {
                let source = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
                for other in run::names(&source)?.iter().skip(1) {
                    self.refused.push(format!(
                        "{path}: the template {other} is not the first in its file. Give it a file of its own"
                    ));
                }
                self.templates.push((path, text));
            }
            Err(e) => self.refused.push(format!("{path}: {e}")),
        }
        Ok(())
    }
}

/// Run `seikika template`.
pub fn command(command: Command) -> Result<ExitCode, String> {
    let Command::Import {
        paths,
        portal: portal_path,
        repository,
        reference,
        org,
        host,
        host_kind,
        format,
    } = command;
    let portal = portal_path.as_deref().map(|path| portal(path, host_kind));
    let portal = portal.transpose()?;
    let files = files(&paths)?;
    let root = root(&paths, &files[0])?;
    let origin = git(&root, &["remote", "get-url", "origin"]).and_then(|a| remote(&a));
    let host = host
        .or_else(|| portal.as_ref().and_then(|p| p.host.clone()))
        .or_else(|| repository.is_none().then_some(origin.as_ref()?.0.clone()))
        .unwrap_or_else(|| "github.com".into());
    let kind = kind_of(&host, host_kind.or_else(|| portal.as_ref()?.kind))?;
    let nested = kind == HostKind::Gitlab;
    let repository = repository
        .or_else(|| Some(origin?.1))
        .ok_or("name the repository that holds the templates: --repository OWNER/NAME")?;
    let Some((owner, _)) = repository
        .rsplit_once('/')
        .filter(|_| is_slug(&repository, nested))
    else {
        return Err(format!("--repository {repository} is not OWNER/NAME"));
    };
    let mut found = Found::default();
    for file in &files {
        found.add(file, &root, (&host, &repository), portal.as_ref())?;
    }
    let Found {
        templates,
        refused,
        present,
    } = found;
    let known = portal.as_ref();
    let own = |f: fn(&Portal) -> &Option<String>| known.and_then(|p| f(p).clone());
    let mut imported = run::import(
        &templates,
        &Import {
            host,
            kind: kind.name().into(),
            org: org
                .or_else(|| own(|p| &p.org))
                .unwrap_or_else(|| owner.to_owned()),
            repository: repository.clone(),
            reference,
            connector: own(|p| &p.connector).unwrap_or_else(|| kind.name().into()),
            template_kind: own(|p| &p.template_kind).unwrap_or_else(|| "SoftwareTemplate".into()),
            kinds: known.map(|p| p.kinds.clone()).unwrap_or_default(),
            portal: known.map_or(
                Value::Null,
                |p| json!({"templateKind": p.template_kind, "names": p.names}),
            ),
        },
    )?;
    imported.refused.splice(0..0, refused);
    let blocked = !imported.refused.is_empty()
        || imported.templates.iter().any(|t| t.status == "unsupported");
    print(&imported, &present, format);
    Ok(ExitCode::from(u8::from(blocked)))
}

/// Whether a host is a GitHub or a GitLab, when nobody said so.
fn kind_of(host: &str, said: Option<HostKind>) -> Result<HostKind, String> {
    let others = ["bitbucket", "dev.azure", "gitea", "codeberg"];
    if others.iter().any(|other| host.contains(other)) {
        return Err(format!(
            "Seikika runs templates from GitHub and GitLab, and {host} is neither"
        ));
    }
    Ok(said.unwrap_or(match host.contains("gitlab") {
        true => HostKind::Gitlab,
        false => HostKind::Github,
    }))
}

fn print(imported: &Imported, present: &[String], format: crate::Format) {
    match format {
        crate::Format::Json => {
            let mut out = json!(imported);
            out["present"] = json!(present);
            println!("{out:#}");
        }
        crate::Format::Text => {
            if !imported.templates.is_empty() {
                print!("{}", imported.manifest);
            }
            eprint!("{}", report(imported, present));
        }
    }
}

fn report(imported: &Imported, present: &[String]) -> String {
    let mut out = String::new();
    for t in &imported.templates {
        let says = match t.status.as_str() {
            "unchanged" => "runs unchanged",
            "edit" => "check the points below",
            _ => "needs something that is not supported",
        };
        out += &format!("{} ({}): {says}\n", t.name, t.path);
        for level in ["unsupported", "edit", "note"] {
            for n in t.notes.iter().filter(|n| n.level == level) {
                out += &format!("  {level}: {}: {}\n", n.at, n.message);
            }
        }
    }
    for path in present {
        out += &format!("{path}: already in the portal\n");
    }
    for problem in &imported.refused {
        out += &format!("not imported: {problem}\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remotes_name_their_repository() {
        for remote in [
            "https://github.com/acme/templates.git",
            "git@github.com:acme/templates.git",
            "ssh://git@github.com/acme/templates",
            "https://github.com/acme/templates/",
        ] {
            let (host, slug) = super::remote(remote).unwrap();
            assert_eq!(
                (host.as_str(), slug.as_str()),
                ("github.com", "acme/templates"),
                "{remote}"
            );
        }
        for address in [
            "ssh://git@ghe.example:2222/acme/templates.git",
            "https://user:pass@ghe.example/acme/templates",
        ] {
            let (host, slug) = remote(address).unwrap();
            assert_eq!(
                (host.as_str(), slug.as_str()),
                ("ghe.example", "acme/templates")
            );
        }
        assert_eq!(
            remote("git@gitlab.com:acme/eng/templates.git"),
            Some(("gitlab.com".into(), "acme/eng/templates".into()))
        );
        assert_eq!(remote("https://github.com/acme"), None);
        assert_eq!(remote("/srv/git/templates"), None);
    }
}
