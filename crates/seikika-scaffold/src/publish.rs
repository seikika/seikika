//! What the steps that publish send, and what they return.
//!
//! The files follow Backstage: a new repository gets what `git add .` would stage, and a pull request
//! gets the same without links that lead to a file. [`predict`] names the outputs of a first
//! successful run, so that a preview can go on to the steps that read them.

use crate::js::Engine;
use crate::location;
use crate::run::{Change, Outputs};
use crate::workspace::{self, File, Tree};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub type Files = BTreeMap<String, Change>;

/// The commit that a preview shows in place of one that does not exist yet.
pub const UNKNOWN_COMMIT: &str = "0000000000000000000000000000000000000000";
/// The number that a preview shows for a pull request, issue or run that does not exist yet.
pub const UNKNOWN_NUMBER: u64 = 1;

/// The files that a publishing step sends, or `None` for a step that publishes none.
pub fn files(tree: &Tree, action: &str, input: &Value) -> Result<Option<Files>, String> {
    let text = |key: &str| input[key].as_str().filter(|s| !s.is_empty());
    let write = |files: Tree| {
        files
            .into_iter()
            .map(|(path, file)| (path, Change::Write(file)))
            .collect::<Files>()
    };
    Ok(Some(match action {
        "publish:github"
        | "github:repo:push"
        | "publish:azure"
        | "publish:bitbucketCloud"
        | "publish:bitbucketServer"
        | "publish:gitea"
        | "publish:gerrit"
        | "publish:gerrit:review" => write(workspace::committed(&source(tree, text("sourcePath")))),
        "publish:gitlab" if input["sourcePath"] == false => return Ok(None),
        "publish:gitlab" => write(workspace::committed(&source(tree, text("sourcePath")))),
        "publish:github:pull-request" | "gitlab:repo:push" | "publish:gitlab:merge-request" => {
            let into = repository_path(text("targetPath").unwrap_or(""))?;
            let from = match (action, text("sourcePath")) {
                (_, Some(path)) => path,
                ("publish:gitlab:merge-request", None) => text("targetPath").unwrap_or(""),
                _ => "",
            };
            let from = workspace::under(tree, &workspace::inside(from)?);
            let target = |path: &str| {
                if into.is_empty() {
                    path.to_owned()
                } else {
                    format!("{into}/{path}")
                }
            };
            let mut files: Files = if input["commitAction"] == "skip" {
                Files::new()
            } else {
                proposed(&from)
                    .into_iter()
                    .map(|(path, file)| (target(&path), Change::Write(file)))
                    .collect()
            };
            for path in input["filesToDelete"].as_array().into_iter().flatten() {
                let path = path.as_str().ok_or("filesToDelete must list paths")?;
                files.insert(target(&repository_path(path)?), Change::Delete);
            }
            files
        }
        "publish:bitbucketCloud:pull-request" | "publish:bitbucketServer:pull-request" => {
            write(proposed(tree))
        }
        action if KUBERNETES.contains(&action) => {
            let Some(path) = text("manifestPath") else {
                return Ok(None);
            };
            let path = workspace::inside(path)?;
            let file = tree
                .get(&path)
                .ok_or(format!("there is no file {path} in the workspace"))?;
            write(Tree::from([(path, file.clone())]))
        }
        _ => return Ok(None),
    }))
}

/// The directory a new repository is made from. Backstage drops a leading `../`.
fn source(tree: &Tree, path: Option<&str>) -> Tree {
    let mut parts: Vec<&str> = vec![];
    for part in path.unwrap_or("").split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    workspace::under(tree, &parts.join("/"))
}

fn proposed(tree: &Tree) -> Tree {
    let mut files = workspace::committed(tree);
    files.retain(|path, file| match file {
        File::Regular { .. } => true,
        File::Link(to) => {
            let base = path.rsplit_once('/').map_or("", |(directory, _)| directory);
            !workspace::join(base, to).is_some_and(|to| workspace::exists(tree, &to))
        }
    });
    files
}

/// A path in the repository that a pull request changes.
fn repository_path(path: &str) -> Result<String, String> {
    if path.starts_with('/') || path.split('/').any(|part| part == "..") {
        return Err(format!(
            "Invalid path {path:?}: it must be relative and stay within the target repository"
        ));
    }
    workspace::inside(path)
}

/// `kind:namespace/name` in the form the catalog keys entities by.
pub fn entity_ref(
    reference: &str,
    kind: Option<&str>,
    namespace: Option<&str>,
) -> Result<String, String> {
    let slash = reference.find('/');
    let colon = reference
        .find(':')
        .filter(|colon| slash.is_none_or(|slash| *colon < slash));
    let start = colon.map_or(0, |at| at + 1);
    let named = colon.map(|at| &reference[..at]).or(kind);
    let space = slash.map(|at| &reference[start..at]).or(namespace);
    let name = &reference[slash.map_or(start, |at| at + 1)..];
    match (named, space.unwrap_or("default"), name) {
        (None | Some(""), ..) => Err(format!(
            "Entity reference {reference:?} had missing or empty kind"
        )),
        (_, "", _) | (_, _, "") => Err(format!(
            "Entity reference {reference:?} was not on the form [<kind>:][<namespace>/]<name>"
        )),
        (Some(kind), namespace, name) => Ok(format!("{kind}:{namespace}/{name}").to_lowercase()),
    }
}

/// An entity that a catalog file declares.
#[derive(Debug, Clone, Deserialize)]
pub struct Declared {
    kind: String,
    name: String,
    namespace: Option<String>,
    targets: Vec<String>,
}

impl Declared {
    pub fn reference(&self) -> String {
        let namespace = self.namespace.as_deref().unwrap_or("default");
        format!("{}:{namespace}/{}", self.kind, self.name).to_lowercase()
    }
}

/// Files that this run published, and the addresses they have since.
pub struct Published {
    roots: Vec<String>,
    files: Files,
}

impl Published {
    /// `None` when the outputs do not say where the files went.
    pub fn new(input: &Value, outputs: &Outputs, files: Files) -> Option<Published> {
        let output = |key: &str| {
            let found = outputs.iter().find(|(name, _)| name == key);
            found.and_then(|(_, value)| value.as_str())
        };
        let contents = output("repoContentsUrl").map(str::to_owned).or_else(|| {
            // A pull request's files are on its branch: `<repository>/pull/7` or `/-/merge_requests/7`.
            let branch = input["branchName"].as_str()?;
            let review = output("remoteUrl").or(output("mergeRequestUrl"))?;
            let (web, last) = review.rsplit_once('/')?.0.rsplit_once('/')?;
            matches!(last, "pull" | "merge_requests").then(|| format!("{web}/blob/{branch}"))
        })?;
        let contents = contents.trim_end_matches('/');
        let mut roots = vec![format!("{contents}/")];
        for form in ["tree", "raw", "edit"] {
            roots.push(format!(
                "{}/",
                contents.replacen("/blob/", &format!("/{form}/"), 1)
            ));
        }
        Some(Published { roots, files })
    }

    /// The file at `address`: its path, and its text.
    fn read(&self, address: &str) -> Option<(String, String)> {
        let path = self
            .roots
            .iter()
            .find_map(|r| address.strip_prefix(r.as_str()))?;
        let path = path.trim_start_matches('/');
        let path = path.split(['?', '&']).next()?;
        match self.files.get(path)? {
            Change::Write(File::Regular { content, .. }) => Some((
                path.to_owned(),
                String::from_utf8_lossy(content).into_owned(),
            )),
            _ => None,
        }
    }
}

/// Every entity that the catalog file at `address` declares, and those of the files it points to.
pub fn entities(
    engine: &Engine,
    published: &[Published],
    address: &str,
) -> Result<Vec<Declared>, String> {
    let mut found = vec![];
    let mut seen = std::collections::BTreeSet::new();
    let mut waiting = vec![address.to_owned()];
    while let Some(address) = waiting.pop() {
        let read = published.iter().enumerate().rev();
        let Some((at, (path, text))) = read
            .filter_map(|(at, p)| Some((at, p.read(&address)?)))
            .next()
        else {
            continue;
        };
        // One file has many addresses, such as with `//`, and two files can point to each other.
        if !seen.insert((at, path)) {
            continue;
        }
        let declared: Vec<Declared> = engine.call("entities", &json!({"text": text}))?;
        for entity in declared {
            if entity.kind == "Location" {
                for target in &entity.targets {
                    waiting.extend(location::resolve(target, &address).ok());
                }
            }
            found.push(entity);
        }
    }
    Ok(found)
}

/// The entity a registration is about: a component when there is one.
pub fn primary(found: &[Declared]) -> Option<&Declared> {
    let written = |e: &&Declared| !e.name.starts_with("generated-");
    found
        .iter()
        .find(|e| written(e) && e.kind == "Component")
        .or_else(|| found.iter().find(written))
        .or_else(|| found.first())
}

/// A repository, as a `repoUrl` input names it: `github.com?owner=acme&repo=ledger`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub host: String,
    pub owner: String,
    pub repository: String,
}

impl Target {
    pub fn parse(input: &Value) -> Result<Target, String> {
        let bad = || {
            format!(
                "{} does not name a repository: use host?owner=...&repo=...",
                input["repoUrl"]
            )
        };
        let text = input["repoUrl"].as_str().ok_or_else(bad)?;
        let url = url::Url::parse(&format!("https://{text}")).map_err(|_| bad())?;
        let part = |key: &str| {
            let found = url.query_pairs().find(|(k, _)| k == key)?.1.into_owned();
            Some(found.trim_matches('/').to_owned()).filter(|s| !s.is_empty())
        };
        Ok(Target {
            host: url[url::Position::BeforeHost..url::Position::AfterPort].to_owned(),
            owner: part("owner").ok_or_else(bad)?,
            repository: part("repo").ok_or_else(bad)?,
        })
    }

    pub fn slug(&self) -> String {
        format!("{}/{}", self.owner, self.repository)
    }

    /// The address of the host's REST API.
    pub fn api(&self) -> String {
        match self.host.as_str() {
            "github.com" => "https://api.github.com".into(),
            host => format!("https://{host}/api/v3"),
        }
    }

    pub fn web(&self) -> String {
        format!("https://{}/{}", self.host, self.slug())
    }
}

/// The GitHub actions whose outputs [`predict`] knows.
pub const GITHUB: [&str; 10] = [
    "publish:github",
    "publish:github:pull-request",
    "github:repo:create",
    "github:repo:push",
    "github:actions:dispatch",
    "github:issues:label",
    "github:issues:create",
    "github:environment:create",
    "github:webhook",
    "github:branch-protection:create",
];

/// The GitLab actions that `seikika-templates` carries out.
pub const GITLAB: [&str; 7] = [
    "publish:gitlab",
    "publish:gitlab:merge-request",
    "gitlab:repo:push",
    "gitlab:group:ensureExists",
    "gitlab:projectVariable:create",
    "gitlab:issues:create",
    "gitlab:pipeline:trigger",
];

/// The actions of Backstage's module for Gitea.
pub const GITEA: [&str; 1] = ["publish:gitea"];

/// The actions of the community that create an Argo CD application.
pub const ARGO_CD: [&str; 2] = ["argocd:create-resources", "cnoe:create-argocd-app"];

/// The actions of the community that apply a manifest to a cluster.
pub const KUBERNETES: [&str; 3] = ["kubernetes:apply", "cnoe:kubernetes:apply", "kube:apply"];

/// The outputs of a GitHub step that succeeds. Commits and numbers are not known before it runs.
pub fn predict(action: &str, input: &Value) -> Result<Outputs, String> {
    let target = Target::parse(input)?;
    let web = target.web();
    let text = |key: &str| input[key].as_str().filter(|s| !s.is_empty());
    let contents = format!("{web}/blob/{}", text("defaultBranch").unwrap_or("main"));
    let number = json!(UNKNOWN_NUMBER);
    let outputs = match action {
        "publish:github" => vec![
            ("commitHash", json!(UNKNOWN_COMMIT)),
            ("remoteUrl", json!(format!("{web}.git"))),
            ("repoContentsUrl", json!(contents)),
        ],
        "github:repo:push" => vec![
            ("remoteUrl", json!(format!("{web}.git"))),
            ("repoContentsUrl", json!(contents)),
            ("commitHash", json!(UNKNOWN_COMMIT)),
        ],
        "github:repo:create" => vec![("remoteUrl", json!(format!("{web}.git")))],
        "publish:github:pull-request" => vec![
            (
                "targetBranchName",
                json!(text("targetBranchName").unwrap_or("main")),
            ),
            ("remoteUrl", json!(format!("{web}/pull/{UNKNOWN_NUMBER}"))),
            ("pullRequestNumber", number),
        ],
        "github:issues:create" => vec![
            ("issueUrl", json!(format!("{web}/issues/{UNKNOWN_NUMBER}"))),
            ("issueNumber", number),
        ],
        "github:actions:dispatch" if input["returnWorkflowRunDetails"] == true => {
            let runs = format!("actions/runs/{UNKNOWN_NUMBER}");
            vec![
                ("workflowRunId", number),
                (
                    "workflowRunUrl",
                    json!(format!("{}/repos/{}/{runs}", target.api(), target.slug())),
                ),
                ("workflowRunHtmlUrl", json!(format!("{web}/{runs}"))),
            ]
        }
        _ => vec![],
    };
    Ok(outputs
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_references_are_completed_and_lowered() {
        assert_eq!(
            entity_ref("Group:Team-A", None, None).unwrap(),
            "group:default/team-a"
        );
        assert_eq!(
            entity_ref("ops/db", Some("Resource"), None).unwrap(),
            "resource:ops/db"
        );
        assert_eq!(
            entity_ref("db", Some("api"), Some("x")).unwrap(),
            "api:x/db"
        );
        for bad in ["db", ":db", "a:/db", "a:b/"] {
            assert!(entity_ref(bad, None, None).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_pull_request_moves_files_under_its_target_and_names_deletions() {
        let tree = Tree::from([
            ("out/a".to_owned(), File::text("a")),
            ("out/link".to_owned(), File::Link("a".into())),
            ("out/broken".to_owned(), File::Link("gone".into())),
            ("other".to_owned(), File::text("b")),
        ]);
        let input = json!({"sourcePath": "./out", "targetPath": "apps", "filesToDelete": ["old"]});
        let found = files(&tree, "publish:github:pull-request", &input)
            .unwrap()
            .unwrap();
        assert_eq!(
            found.keys().collect::<Vec<_>>(),
            ["apps/a", "apps/broken", "apps/old"]
        );
        assert_eq!(found["apps/old"], Change::Delete);
        let escape = json!({"targetPath": "../elsewhere"});
        assert!(files(&tree, "publish:github:pull-request", &escape).is_err());
    }
}
