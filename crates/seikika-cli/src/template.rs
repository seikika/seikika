//! `seikika template import`: a portal's settings for Backstage software templates.
//!
//! The templates stay as they are. This writes the action, with its form, and the GitHub
//! connector's entry for each one, and says what a person still has to look at.

use seikika_scaffold::location;
use seikika_scaffold::run::{self, Import, Imported};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command as Process, ExitCode};

#[derive(clap::Subcommand)]
pub enum Command {
    /// Write the actions and the GitHub connector's settings that run Backstage templates in a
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
        /// The organization that new repositories go to. The portal's, or the owner of the
        /// repository, when left out.
        #[arg(long)]
        org: Option<String>,
        /// How to print the result.
        #[arg(long, value_enum, default_value = "text")]
        format: crate::Format,
    },
}

/// What the import needs from an existing portal.
#[derive(Default)]
struct Portal {
    connector: Option<String>,
    org: Option<String>,
    kinds: Vec<String>,
    template_kind: Option<String>,
}

fn portal(path: &Path) -> Result<Portal, String> {
    let (_, manifest) = crate::install::manifest(path)?;
    let github = manifest
        .connectors
        .iter()
        .find(|c| c.package == "builtin:github");
    let source = github.map(|c| format!("{}/repository-template", c.name));
    let shows_templates = |maps: &Value| {
        let maps = maps.as_array().into_iter().flatten();
        maps.filter_map(|m| m["from"].as_str())
            .any(|from| Some(from) == source.as_deref())
    };
    Ok(Portal {
        connector: github.map(|c| c.name.clone()),
        org: github
            .and_then(|c| c.config.as_ref()?["org"].as_str())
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

/// `owner/name` in a github.com remote's address.
fn slug(remote: &str) -> Option<String> {
    let (_, path) = remote.split_once("github.com")?;
    let path = path.trim_start_matches([':', '/']).trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let named = path.split('/').filter(|part| !part.is_empty()).count() == 2;
    named.then(|| path.to_owned())
}

fn is_template(path: &Path) -> bool {
    let yaml = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("yaml") || e.eq_ignore_ascii_case("yml"));
    // Only a quick look: the files of a skeleton are often not valid YAML.
    yaml && std::fs::read_to_string(path).is_ok_and(|text| {
        text.lines().any(|line| {
            line.strip_prefix("apiVersion:")
                .is_some_and(|v| v.contains("scaffolder.backstage.io/"))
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
    found.dedup();
    Ok(found)
}

/// The template with the files of its own repository that it includes with `$yaml` and the like.
fn text(root: &Path, repository: &str, path: &str) -> Result<String, String> {
    let read = |path: &str| {
        std::fs::read_to_string(root.join(path)).map_err(|e| format!("cannot read {path}: {e}"))
    };
    let source = read(path)?;
    let base = format!("https://github.com/{repository}/blob/HEAD/{path}");
    let mut included = BTreeMap::new();
    for written in run::includes(&source, None)? {
        let at = location::Location::parse(&location::resolve(&written, &base)?)?;
        if !at.slug().eq_ignore_ascii_case(repository) {
            return Err(format!("it includes {written}, from another repository"));
        }
        included.insert(written, read(&at.path)?);
    }
    run::include(&source, None, &included)
}

pub fn command(command: Command) -> Result<ExitCode, String> {
    let Command::Import {
        paths,
        portal: portal_path,
        repository,
        reference,
        org,
        format,
    } = command;
    let portal = portal_path.as_deref().map(portal).transpose()?;
    let files = files(&paths)?;
    let first = std::fs::canonicalize(&files[0]).map_err(|e| e.to_string())?;
    let directory = first.parent().unwrap_or(&first);
    let root = git(directory, &["rev-parse", "--show-toplevel"]).map_or_else(
        || std::env::current_dir().map_err(|e| e.to_string()),
        |root| std::fs::canonicalize(root).map_err(|e| e.to_string()),
    )?;
    let repository = repository
        .or_else(|| slug(&git(&root, &["remote", "get-url", "origin"])?))
        .ok_or("name the GitHub repository that holds the templates: --repository OWNER/NAME")?;
    let Some((owner, _)) = repository.split_once('/') else {
        return Err(format!("--repository {repository} is not OWNER/NAME"));
    };
    let mut templates = vec![];
    let mut refused = vec![];
    for file in &files {
        let file = std::fs::canonicalize(file).map_err(|e| e.to_string())?;
        let path = file
            .strip_prefix(&root)
            .map_err(|_| format!("{} is outside {}", file.display(), root.display()))?
            .to_string_lossy()
            .replace('\\', "/");
        match text(&root, &repository, &path) {
            Ok(text) => templates.push((path, text)),
            Err(e) => refused.push(format!("{path}: {e}")),
        }
    }
    let known = portal.as_ref();
    let own = |f: fn(&Portal) -> &Option<String>| known.and_then(|p| f(p).clone());
    let imported = run::import(
        &templates,
        &Import {
            org: org
                .or_else(|| own(|p| &p.org))
                .unwrap_or_else(|| owner.to_owned()),
            repository: repository.clone(),
            reference,
            connector: own(|p| &p.connector).unwrap_or_else(|| "github".into()),
            template_kind: own(|p| &p.template_kind).unwrap_or_else(|| "SoftwareTemplate".into()),
            kinds: known.map(|p| p.kinds.clone()).unwrap_or_default(),
            portal: known.map_or(Value::Null, |p| json!({"templateKind": p.template_kind})),
        },
    )?;
    let blocked =
        !refused.is_empty() || imported.templates.iter().any(|t| t.status == "unsupported");
    match format {
        crate::Format::Json => {
            let mut out = json!(imported);
            out["refused"] = json!(refused);
            println!("{out:#}");
        }
        crate::Format::Text => {
            if !imported.templates.is_empty() {
                print!("{}", imported.manifest);
            }
            eprint!("{}", report(&imported, &refused));
        }
    }
    Ok(ExitCode::from(u8::from(blocked)))
}

fn report(imported: &Imported, refused: &[String]) -> String {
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
    for problem in refused {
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
            assert_eq!(slug(remote).as_deref(), Some("acme/templates"), "{remote}");
        }
        assert_eq!(slug("https://gitlab.com/acme/templates.git"), None);
        assert_eq!(slug("https://github.com/acme"), None);
    }
}
