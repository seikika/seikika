//! What a project's default branch holds and what its latest pipeline reported, read through the
//! API with a `read_api` token: no clone, no mirror on disk (`repository` in the config).
//!
//! For each active project, at the default branch's head commit:
//! - the repository tree, which gives the packages (`units`: directories holding a marker file
//!   such as `package.json`), `file` records for paths matching `files` (with `counts` of
//!   regexes over those matching `read`), and `package-json` records for `packages`;
//! - the latest finished default-branch pipeline's jobs (`ci-job`), with GitLab's own
//!   `allow_failure` and status, so "does CI block on lint" is the forge's answer, not a parse of
//!   `.gitlab-ci.yml`;
//! - the `artifacts` those jobs kept, read in the tool's own format with the shared parsers
//!   ([`seikika_connect::lint`]) and rolled up to packages: one `lint` record per package and
//!   report ([`lint::roll_up`]: counts, top rules, worst files), or one with `error` for a report
//!   that could not be read, and `lint-config` for a `--print-config` artifact. `{unit}` in an
//!   artifact path stands for each package directory, so `{unit}/eslint-config.json` finds a
//!   `--print-config` per package.
//!
//! A project whose repository cannot be read keeps its `project` record with
//! `repositoryStatus` `error` and the reason, so it stays in a report's denominator.

use crate::{GitLab, encode, is_commit_sha};
use regex::Regex;
use seikika_connect::lint::{self, ByFile};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Record kinds this module emits, besides `project`.
pub const KINDS: [&str; 5] = ["file", "package-json", "ci-job", "lint", "lint-config"];

/// Largest repository file read for `counts` or `packages`, and largest artifact read.
const MAX_FILE: usize = 1 << 20;
const MAX_ARTIFACT: usize = 32 << 20;

/// One file a job keeps in its artifact archive, and the format to read it in.
#[derive(Clone)]
pub struct Artifact {
    path: String,
    parse: String,
}

/// The `repository` setting: which files to read from each project's default branch, and which
/// artifacts to read from its latest pipeline's jobs.
#[derive(Clone, Default)]
pub struct Config {
    units: Vec<String>,
    packages: Vec<Regex>,
    files: Vec<Regex>,
    read: Vec<Regex>,
    counts: Vec<(String, Regex)>,
    artifacts: Vec<Artifact>,
}

impl Config {
    /// Read the `repository` setting; `None` when it is absent, and an error naming the key that
    /// is not valid.
    pub fn from_value(v: &Value) -> Result<Option<Config>, String> {
        if v.is_null() {
            return Ok(None);
        }
        let strings = |key: &str| -> Vec<String> {
            v[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s.as_str().map(str::to_owned))
                .collect()
        };
        let globs = |key: &str| -> Result<Vec<Regex>, String> {
            strings(key)
                .iter()
                .map(|g| seikika_connect::files::glob(g))
                .collect()
        };
        Ok(Some(Config {
            units: strings("units"),
            packages: globs("packages")?,
            files: globs("files")?,
            read: globs("read")?,
            counts: counts(&v["counts"])?,
            artifacts: artifacts(&v["artifacts"])?,
        }))
    }
}

/// `counts`: a name for each regex counted in the files `read` matches.
fn counts(v: &Value) -> Result<Vec<(String, Regex)>, String> {
    let mut counts = Vec::new();
    for (name, re) in v.as_object().into_iter().flatten() {
        let re = re
            .as_str()
            .ok_or(format!("repository.counts.{name} must be a regex"))?;
        counts.push((
            name.clone(),
            Regex::new(re).map_err(|e| format!("repository.counts.{name}: {e}"))?,
        ));
    }
    Ok(counts)
}

/// `artifacts`: a path in a job's archive and its format (`eslint` when not given).
fn artifacts(v: &Value) -> Result<Vec<Artifact>, String> {
    let mut artifacts = Vec::new();
    for a in v.as_array().into_iter().flatten() {
        let path = a["path"]
            .as_str()
            .ok_or("repository.artifacts: each needs a `path`")?;
        let parse = a["parse"].as_str().unwrap_or("eslint");
        if !matches!(parse, "eslint" | "codequality" | "sarif" | "print-config") {
            return Err(format!(
                "repository.artifacts {path}: unknown parse {parse}"
            ));
        }
        artifacts.push(Artifact {
            path: path.trim_start_matches("./").to_owned(),
            parse: parse.to_owned(),
        });
    }
    Ok(artifacts)
}

/// The artifacts to look for in each job: `{unit}` in a path stands for each package directory
/// (the root's is the bare name).
fn expand(artifacts: &[Artifact], units: &BTreeSet<String>) -> Vec<Artifact> {
    let mut expanded = Vec::new();
    for a in artifacts {
        if !a.path.contains("{unit}") {
            expanded.push(a.clone());
            continue;
        }
        for u in units {
            expanded.push(Artifact {
                path: a
                    .path
                    .replace("{unit}", u)
                    .trim_start_matches("./")
                    .to_owned(),
                parse: a.parse.clone(),
            });
        }
    }
    expanded
}

fn matches(globs: &[Regex], path: &str) -> bool {
    globs.iter().any(|g| g.is_match(path))
}

/// The records read from one project: `(kind, external id, data)`, and fields for its `project`
/// record.
#[derive(Default)]
pub struct Read {
    pub records: Vec<(String, String, Value)>,
    pub project: serde_json::Map<String, Value>,
}

impl Read {
    fn status(&mut self, status: &str, error: impl Into<Value>) {
        self.project
            .insert("repositoryStatus".into(), json!(status));
        self.project.insert("repositoryError".into(), error.into());
    }
}

/// One record: kind, external id and data.
type Record = (String, String, Value);

/// A project read at its default branch's head: what the file and artifact readers share.
struct At<'a> {
    id: u64,
    path: &'a str,
    sha: &'a str,
    known: &'a BTreeSet<String>,
    units: &'a BTreeSet<String>,
}

impl At<'_> {
    /// The fields every record about a repository path carries.
    fn located(&self, p: &str) -> Value {
        json!({"project": self.path, "path": p, "unit": lint::unit_of(p, self.units),
               "unitAndBelow": lint::unit_and_below(p, self.units)})
    }
}

/// The branch to read, or the status and reason a project's repository cannot be read.
fn default_branch(project: &Value) -> Result<&str, (&'static str, String)> {
    if project["empty_repo"] == true {
        return Err(("empty", "The repository has no commits.".to_owned()));
    }
    // GitLab hides the default branch from a token that cannot read the repository (its
    // repository feature is disabled, or private to members above the token's role).
    project["default_branch"].as_str().ok_or_else(|| {
        let access = project["repository_access_level"]
            .as_str()
            .unwrap_or("unknown");
        (
            "error",
            format!("GitLab shows this token no default branch (repository access: {access})"),
        )
    })
}

/// One finished job of the pipeline read, as the records of its artifacts describe it.
struct Job<'a> {
    id: u64,
    name: &'a str,
    allow_failure: bool,
    status: &'a Value,
    sha: &'a str,
    current: bool,
    api: &'a str,
}

impl Job<'_> {
    /// The fields every record read from one of this job's artifacts carries.
    fn common(&self, at: &At<'_>, artifact: &Artifact) -> Value {
        let (name, path) = (self.name, &artifact.path);
        json!({"project": at.path, "job": name, "artifact": path,
               "report": format!("{name}/{path}"),
               "allowFailure": self.allow_failure, "jobStatus": self.status,
               "sha": self.sha, "current": self.current, "via": artifact.parse,
               "command": format!(
                   "curl --header \"PRIVATE-TOKEN: $GITLAB_TOKEN\" {}/projects/{}/jobs/{}/artifacts/{path}",
                   self.api, at.id, self.id)})
    }

    fn external(&self, at: &At<'_>, kind: &str, rest: &str) -> String {
        format!("gitlab:{kind}/{}/{}/{rest}", at.id, self.name)
    }
}

impl GitLab {
    /// Read one project's default branch and latest pipeline. Failures are recorded on the
    /// project (`repositoryStatus`, `repositoryError`, `pipelineError`), never dropped.
    pub async fn read_repository(&self, project: &Value, cfg: &Config) -> Read {
        let mut read = Read::default();
        let id = project["id"].as_u64().unwrap_or_default();
        let path = project["path_with_namespace"].as_str().unwrap_or_default();
        let branch = match default_branch(project) {
            Ok(branch) => branch,
            Err((status, error)) => {
                read.status(status, error);
                return read;
            }
        };
        let (sha, paths) = match self.head_and_tree(id, branch).await {
            Ok(tree) => tree,
            Err(e) => {
                read.status("error", e);
                return read;
            }
        };
        read.project
            .insert("repositoryStatus".into(), json!("read"));
        read.project.insert("revision".into(), json!(sha));
        let known: BTreeSet<String> = paths.iter().cloned().collect();
        let units = lint::unit_dirs(paths.iter().map(String::as_str), &cfg.units);
        read.project.insert("units".into(), json!(units));
        let at = At {
            id,
            path,
            sha: &sha,
            known: &known,
            units: &units,
        };
        for p in &paths {
            if matches(&cfg.packages, p) {
                read.records.push(self.package_json(&at, p).await);
            }
            if matches(&cfg.files, p) {
                read.records.push(self.file(&at, p, cfg).await);
            }
        }
        let web = project["web_url"].as_str().unwrap_or_default();
        if let Err(e) = self.read_pipeline(&at, web, branch, cfg, &mut read).await {
            read.project.insert("pipelineError".into(), json!(e));
        }
        read
    }

    /// The default branch's head commit and every file path in its tree.
    async fn head_and_tree(&self, id: u64, branch: &str) -> Result<(String, Vec<String>), String> {
        let b = self
            .get(&format!(
                "/projects/{id}/repository/branches/{}",
                encode(branch)
            ))
            .await?
            .ok_or("default branch unavailable")?;
        let sha = b["commit"]["id"]
            .as_str()
            .filter(|s| is_commit_sha(s))
            .ok_or("branch has no commit SHA")?
            .to_owned();
        let tree = self
            .list(&format!(
                "/projects/{id}/repository/tree?recursive=true&ref={sha}"
            ))
            .await?;
        let mut paths: Vec<String> = tree
            .iter()
            .filter(|e| e["type"] == "blob")
            .filter_map(|e| e["path"].as_str().map(str::to_owned))
            .collect();
        paths.sort();
        Ok((sha, paths))
    }

    async fn raw_file(&self, at: &At<'_>, p: &str) -> Result<Option<String>, String> {
        let (id, sha) = (at.id, at.sha);
        self.raw(
            &format!(
                "/projects/{id}/repository/files/{}/raw?ref={sha}",
                encode(p)
            ),
            MAX_FILE,
        )
        .await
    }

    /// A `package-json` record: the package's name and requirements, or why they are unread.
    async fn package_json(&self, at: &At<'_>, p: &str) -> Record {
        let (pkg, error) = match self.raw_file(at, p).await {
            Ok(Some(text)) => match serde_json::from_str::<Value>(&text) {
                Ok(v) => (v, None),
                Err(e) => (Value::Null, Some(format!("not JSON: {e}"))),
            },
            Ok(None) => (Value::Null, Some("not found".to_owned())),
            Err(e) => (Value::Null, Some(e)),
        };
        let mut data = at.located(p);
        data["name"] = json!(pkg["name"].as_str().unwrap_or("").trim());
        data["requirements"] = json!(seikika_connect::npm::requirements(&pkg));
        data["error"] = json!(error);
        (
            "package-json".into(),
            format!("gitlab:package-json/{}/{p}", at.id),
            data,
        )
    }

    /// A `file` record, with `counts` when the file is one to read.
    async fn file(&self, at: &At<'_>, p: &str, cfg: &Config) -> Record {
        let mut data = at.located(p);
        if matches(&cfg.read, p) && !cfg.counts.is_empty() {
            match self.raw_file(at, p).await {
                Ok(Some(text)) => {
                    let counts: serde_json::Map<String, Value> = cfg
                        .counts
                        .iter()
                        .map(|(n, re)| (n.clone(), json!(re.find_iter(&text).count())))
                        .collect();
                    data["counts"] = Value::Object(counts);
                }
                Ok(None) => data["error"] = json!("not found"),
                Err(e) => data["error"] = json!(e),
            }
        }
        ("file".into(), format!("gitlab:file/{}/{p}", at.id), data)
    }

    /// The latest default-branch pipeline that ran: GitLab counts a `[skip ci]` commit's
    /// pipeline as finished, but it ran no job, so the latest result is the pipeline before it.
    async fn latest_pipeline(&self, id: u64, branch: &str) -> Result<Option<Value>, String> {
        let pipelines = self
            .get(&format!(
                "/projects/{id}/pipelines?ref={}&scope=finished&order_by=id&sort=desc&per_page=20",
                encode(branch)
            ))
            .await?
            .ok_or("pipelines unavailable")?;
        Ok(pipelines
            .as_array()
            .and_then(|a| a.iter().find(|p| p["status"] != "skipped"))
            .cloned())
    }

    /// The latest pipeline's jobs (`ci-job`) and the artifacts they kept.
    async fn read_pipeline(
        &self,
        at: &At<'_>,
        web: &str,
        branch: &str,
        cfg: &Config,
        read: &mut Read,
    ) -> Result<(), String> {
        let Some(pipeline) = self.latest_pipeline(at.id, branch).await? else {
            return Ok(()); // no finished pipeline: no jobs, nothing measured
        };
        let pid = pipeline["id"].as_u64().unwrap_or_default();
        // The API as the project's own web address reaches it, for commands a person can rerun.
        let api = web
            .strip_suffix(&format!("/{}", at.path))
            .map_or_else(|| self.api.clone(), |origin| format!("{origin}/api/v4"));
        let sha = pipeline["sha"].as_str().unwrap_or_default();
        let current = sha == at.sha;
        read.project.insert(
            "pipeline".into(),
            json!({"id": pid, "sha": sha, "status": pipeline["status"], "current": current}),
        );
        let jobs = self
            .list(&format!("/projects/{}/pipelines/{pid}/jobs", at.id))
            .await?;
        let artifacts = expand(&cfg.artifacts, at.units);
        for job in &jobs {
            let job_read = Job {
                id: job["id"].as_u64().unwrap_or_default(),
                name: job["name"].as_str().unwrap_or_default(),
                allow_failure: job["allow_failure"].as_bool().unwrap_or(false),
                status: &job["status"],
                sha,
                current,
                api: &api,
            };
            read.records.push((
                "ci-job".into(),
                format!("gitlab:ci-job/{}/{}", at.id, job_read.name),
                json!({"project": at.path, "name": job_read.name, "stage": job["stage"],
                       "status": job["status"], "allowFailure": job_read.allow_failure,
                       "pipeline": pid, "sha": sha, "current": current}),
            ));
            let has_archive = job["artifacts"]
                .as_array()
                .is_some_and(|a| a.iter().any(|f| f["file_type"] == "archive"));
            if has_archive {
                for artifact in &artifacts {
                    self.read_artifact(at, &job_read, artifact, read).await;
                }
            }
        }
        Ok(())
    }

    /// Read one artifact a job may have kept; a job that did not keep it adds nothing.
    async fn read_artifact(
        &self,
        at: &At<'_>,
        job: &Job<'_>,
        artifact: &Artifact,
        read: &mut Read,
    ) {
        let url = format!(
            "/projects/{}/jobs/{}/artifacts/{}",
            at.id, job.id, artifact.path
        );
        match self.raw(&url, MAX_ARTIFACT).await {
            Ok(Some(text)) => read
                .records
                .extend(artifact_records(at, job, artifact, &text)),
            Ok(None) => {} // this job did not keep that file
            Err(e) => {
                read.project
                    .insert("artifactError".into(), json!(format!("{}: {e}", job.name)));
            }
        }
    }
}

/// The records one artifact gives: a `lint-config` for a printed configuration; otherwise a
/// `lint` record per package the report covers, or one with `error` when it cannot be read.
fn artifact_records(at: &At<'_>, job: &Job<'_>, artifact: &Artifact, text: &str) -> Vec<Record> {
    let common = job.common(at, artifact);
    let path = &artifact.path;
    if artifact.parse == "print-config" {
        let mut data = match lint::print_config(text) {
            Ok(Some(rules)) => rules,
            Ok(None) => json!({"error": "no configuration matches the file"}),
            Err(e) => json!({"error": e}),
        };
        merge(&mut data, &common);
        data["unit"] = json!(lint::unit_of(path, at.units));
        return vec![(
            "lint-config".into(),
            job.external(at, "lint-config", path),
            data,
        )];
    }
    let by_file = match findings(&artifact.parse, text, at.known, lint::parent(path)) {
        Ok(by_file) => by_file,
        Err(e) => {
            // Every package the report covers, as a readable report reaches them.
            let covered = lint::unit_and_below(path, at.units);
            if covered.is_empty() {
                let mut data = common;
                data["unit"] = Value::Null;
                data["error"] = json!(e);
                return vec![("lint".into(), job.external(at, "lint", path), data)];
            }
            return covered
                .into_iter()
                .map(|u| {
                    let mut data = common.clone();
                    data["unit"] = json!(u);
                    data["error"] = json!(e);
                    let id = job.external(at, "lint", &format!("{path}/{u}"));
                    ("lint".into(), id, data)
                })
                .collect();
        }
    };
    let files = by_file
        .into_iter()
        .map(|(file, found)| {
            let rec = lint::record(&file, "", &artifact.parse, found);
            (file, rec)
        })
        .collect();
    let lists_clean = artifact.parse == "eslint";
    lint::roll_up(&files, at.units, lists_clean, path)
        .into_iter()
        .map(|(u, mut data)| {
            merge(&mut data, &common);
            let id = job.external(at, "lint", &format!("{path}/{u}"));
            ("lint".into(), id, data)
        })
        .collect()
}

/// A lint report's findings by repository file, read in the report's own format. A path is
/// tried first in the artifact's directory (a job that ran there prints paths relative to it),
/// then as the longest repository file it ends with. Findings in a file the repository does not
/// hold cannot be given to a package, so they make the report unreadable rather than vanish.
fn findings(
    parse: &str,
    text: &str,
    known: &BTreeSet<String>,
    dir: &str,
) -> Result<ByFile, String> {
    let as_printed = |p: &str| Some(p.to_owned());
    let printed: ByFile = match parse {
        "eslint" => lint::eslint_json(text, as_printed)?,
        "codequality" => lint::code_quality(text, as_printed)?,
        _ => seikika_connect::sarif::by_file(text, std::path::Path::new("/nonexistent"))?
            .into_iter()
            .collect(),
    };
    let mut by_file = ByFile::new();
    let (mut lost, mut first) = (0, None);
    for (p, found) in printed {
        match locate(&p, dir, known) {
            Some(file) => by_file.entry(file).or_default().extend(found),
            None if found.is_empty() => {} // a clean file outside the repository
            None => {
                lost += found.len();
                first.get_or_insert(p);
            }
        }
    }
    match first {
        None => Ok(by_file),
        Some(first) => Err(format!(
            "{lost} {} in files this commit does not hold (first: {first}), so no package can \
             be given {}",
            if lost == 1 {
                "finding is"
            } else {
                "findings are"
            },
            if lost == 1 { "it" } else { "them" }
        )),
    }
}

fn locate(printed: &str, dir: &str, known: &BTreeSet<String>) -> Option<String> {
    let relative = printed.trim_start_matches("./");
    if dir != "." && !relative.starts_with('/') {
        let joined = format!("{dir}/{relative}");
        if known.contains(&joined) {
            return Some(joined);
        }
    }
    lint::locate_in(printed, known)
}

fn merge(into: &mut Value, from: &Value) {
    if let (Some(into), Some(from)) = (into.as_object_mut(), from.as_object()) {
        for (k, v) in from {
            into.insert(k.clone(), v.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake GitLab API: answers each request from `routes` (path and query → status, body)
    /// until the test ends; anything else is a 404.
    async fn serve(routes: Vec<(String, u16, String)>) -> String {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut line = String::new();
                let mut reader = BufReader::new(&mut stream);
                reader.read_line(&mut line).await.unwrap();
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).await.unwrap();
                    if header.trim().is_empty() {
                        break;
                    }
                }
                let target = line
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or_default()
                    .to_owned();
                let target = target
                    .replace("&per_page=100&page=1", "")
                    .replace("?per_page=100&page=1", "");
                let (status, body) = routes
                    .iter()
                    .find(|(path, _, _)| *path == target)
                    .map(|(_, s, b)| (*s, b.clone()))
                    .unwrap_or((404, "{}".into()));
                let response = format!(
                    "HTTP/1.1 {status} X\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(response.as_bytes()).await.unwrap();
            }
        });
        api
    }

    #[test]
    fn a_report_from_a_job_in_a_subdirectory_is_placed_there_and_a_lost_finding_is_an_error() {
        let known: BTreeSet<String> = ["apps/web/src/a.jsx", "src/a.jsx"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        // `cd apps/web && biome ci --reporter=gitlab`: paths relative to apps/web.
        let issue = |p: &str| {
            json!([{"check_name": "lint/x", "severity": "major", "description": "d",
                    "location": {"path": p, "lines": {"begin": 1}}}])
            .to_string()
        };
        let by = findings("codequality", &issue("src/a.jsx"), &known, "apps/web").unwrap();
        assert_eq!(by.keys().collect::<Vec<_>>(), ["apps/web/src/a.jsx"]);
        let by = findings("codequality", &issue("src/a.jsx"), &known, ".").unwrap();
        assert_eq!(by.keys().collect::<Vec<_>>(), ["src/a.jsx"]);
        let lost = findings("codequality", &issue("gone/b.jsx"), &known, "apps/web");
        assert_eq!(
            lost.unwrap_err(),
            "1 finding is in files this commit does not hold (first: gone/b.jsx), so no package \
             can be given it"
        );
        // A clean file ESLint linted outside the repository (a build output) is no finding.
        let clean = json!([{"filePath": "/builds/acme/m/dist/x.js", "messages": []}]).to_string();
        assert!(findings("eslint", &clean, &known, ".").unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_resync_keeps_ci_lint_on_projects_and_reads_nothing_it_was_not_asked_for() {
        let projects = json!([{"id": 7, "path_with_namespace": "acme/m", "archived": false,
                               "empty_repo": true}]);
        let api = serve(vec![(
            "/groups/acme/projects?include_subgroups=true&archived=false&with_shared=false&order_by=id&sort=asc".into(),
            200,
            projects.to_string(),
        )])
        .await;
        let gitlab = GitLab::from_config(
            &json!({"group": "acme", "apiUrl": api, "ciLint": true,
                    "repository": {"units": ["package.json"]}}),
            Some("t".into()),
        )
        .unwrap();
        let mut out = seikika_connect::sdk::Out::for_test();
        gitlab
            .emit_repositories(&["project".to_owned()], &mut out)
            .await
            .unwrap();
        let project = &out.messages()[0]["data"];
        assert_eq!(project["repositoryStatus"], "empty");
        assert_eq!(
            project["ciLint"]["diagnostics"],
            json!(["no default branch"])
        );
        // Asked for no repository kind, it sends no request: this API refuses connections.
        let offline = GitLab::from_config(
            &json!({"group": "acme", "apiUrl": "http://127.0.0.1:9",
                    "repository": {"units": ["package.json"]}}),
            Some("t".into()),
        )
        .unwrap();
        let mut none = seikika_connect::sdk::Out::for_test();
        offline.emit_repositories(&[], &mut none).await.unwrap();
        assert!(none.messages().is_empty());
    }

    #[tokio::test]
    async fn a_project_is_read_through_the_api_with_units_jobs_and_artifacts() {
        let sha = "a".repeat(40);
        let tree = json!([
            {"type": "blob", "path": "package.json"}, {"type": "blob", "path": "apps/web/package.json"},
            {"type": "blob", "path": "apps/web/eslint.config.js"}, {"type": "blob", "path": "apps/web/src/a.jsx"},
            {"type": "blob", "path": "apps/web/src/b.jsx"}, {"type": "blob", "path": "AGENTS.md"},
            {"type": "tree", "path": "apps"}]);
        let report = json!([
            {"filePath": "/builds/acme/m/apps/web/src/a.jsx", "messages": [{"ruleId": "no-undef", "severity": 2, "line": 3, "message": "x"}]},
            {"filePath": "/builds/acme/m/apps/web/src/b.jsx", "messages": [], "suppressedMessages": [{"ruleId": "eqeqeq", "severity": 2, "line": 1, "message": "y"}]}]);
        let r = |p: &str, s: u16, b: String| (p.to_owned(), s, b);
        let api = serve(vec![
            r("/projects/7/repository/branches/main", 200, json!({"commit": {"id": sha}}).to_string()),
            r(&format!("/projects/7/repository/tree?recursive=true&ref={sha}"), 200, tree.to_string()),
            r(&format!("/projects/7/repository/files/package.json/raw?ref={sha}"), 200, r#"{"name":"m","devDependencies":{"turbo":"^2"}}"#.into()),
            r(&format!("/projects/7/repository/files/apps%2Fweb%2Fpackage.json/raw?ref={sha}"), 200, r#"{"name":"web","dependencies":{"react":"^19"},"devDependencies":{"eslint":"^10.1.0"}}"#.into()),
            r(&format!("/projects/7/repository/files/AGENTS.md/raw?ref={sha}"), 200, "Run `pnpm lint` and `pnpm lint`.".into()),
            r("/projects/7/pipelines?ref=main&scope=finished&order_by=id&sort=desc&per_page=20", 200,
              json!([{"id": 41, "sha": sha, "status": "skipped"},
                     {"id": 40, "sha": "b".repeat(40), "status": "failed"}]).to_string()),
            r("/projects/7/pipelines/40/jobs", 200, json!([
                {"id": 401, "name": "eslint", "stage": "test", "status": "failed", "allow_failure": false,
                 "artifacts": [{"file_type": "archive"}]},
                {"id": 402, "name": "build", "stage": "build", "status": "success", "allow_failure": true, "artifacts": []}]).to_string()),
            r("/projects/7/jobs/401/artifacts/eslint-report.json", 200, report.to_string()),
            r("/projects/7/jobs/401/artifacts/apps/web/eslint-config.json", 200,
              r#"{"rules":{"@acme/no-legacy-http":[2],"no-console":"off"}}"#.into()),
        ])
        .await;
        let gitlab =
            GitLab::from_config(&json!({"group": "acme", "apiUrl": api}), Some("t".into()))
                .unwrap();
        let cfg = Config::from_value(&json!({"units": ["package.json"], "packages": ["**/package.json"],
            "files": ["**/eslint.config.*", "AGENTS.md"], "read": ["AGENTS.md"], "counts": {"lint": "pnpm lint"},
            "artifacts": [{"path": "eslint-report.json"}, {"path": "{unit}/eslint-config.json", "parse": "print-config"},
                          {"path": "gl-code-quality.json", "parse": "codequality"}]}))
        .unwrap()
        .unwrap();
        let project = json!({"id": 7, "path_with_namespace": "acme/m", "default_branch": "main"});
        let read = gitlab.read_repository(&project, &cfg).await;
        assert_eq!(read.project["repositoryStatus"], "read");
        assert_eq!(read.project["units"], json!([".", "apps/web"]));
        assert_eq!(read.project["pipeline"]["current"], false);
        let by: std::collections::BTreeMap<&str, &Value> = read
            .records
            .iter()
            .map(|(_, id, d)| (id.as_str(), d))
            .collect();
        assert_eq!(
            by["gitlab:package-json/7/apps/web/package.json"]["requirements"],
            json!(["eslint@^10.1.0", "react@^19"])
        );
        assert_eq!(
            by["gitlab:package-json/7/apps/web/package.json"]["unit"],
            "apps/web"
        );
        assert_eq!(
            by["gitlab:file/7/apps/web/eslint.config.js"]["unit"],
            "apps/web"
        );
        assert_eq!(by["gitlab:file/7/AGENTS.md"]["counts"]["lint"], 2);
        assert_eq!(by["gitlab:ci-job/7/eslint"]["allowFailure"], false);
        assert_eq!(by["gitlab:ci-job/7/build"]["allowFailure"], true);
        assert_eq!(
            by["gitlab:file/7/AGENTS.md"]["unitAndBelow"],
            json!([".", "apps/web"])
        );
        let web = by["gitlab:lint/7/eslint/eslint-report.json/apps/web"];
        assert_eq!(
            (
                web["unit"].as_str(),
                web["files"].as_u64(),
                web["current"].as_bool()
            ),
            (Some("apps/web"), Some(2), Some(false))
        );
        assert_eq!(
            (
                web["activeCounts"]["error"].as_u64(),
                web["suppressed"].as_u64()
            ),
            (Some(1), Some(1))
        );
        assert_eq!(
            (web["report"].as_str(), web["allowFailure"].as_bool()),
            (Some("eslint/eslint-report.json"), Some(false))
        );
        assert_eq!(
            web["worst"],
            json!(["apps/web/src/a.jsx: 1 error, 0 warnings"])
        );
        assert!(
            !by.contains_key("gitlab:lint/7/eslint/eslint-report.json/."),
            "ESLint linted nothing at the root"
        );
        let c = by["gitlab:lint-config/7/eslint/apps/web/eslint-config.json"];
        assert_eq!(
            (c["unit"].as_str(), &c["rulesOn"]),
            (Some("apps/web"), &json!(["@acme/no-legacy-http"]))
        );
        assert!(
            !by.keys().any(|k| k.contains("gl-code-quality")),
            "a file the job did not keep is skipped"
        );

        // A project whose repository the token cannot read stays, with the reason.
        let closed =
            json!({"id": 8, "path_with_namespace": "acme/closed", "default_branch": "main"});
        let read = gitlab.read_repository(&closed, &cfg).await;
        assert_eq!(read.project["repositoryStatus"], "error");
        assert!(read.records.is_empty());
        // As GitLab lists them: a repository closed to the token shows no default branch, and an
        // empty one shows the instance's default branch.
        let hidden = json!({"id": 10, "path_with_namespace": "acme/hidden", "empty_repo": false,
                            "repository_access_level": "disabled"});
        let read = gitlab.read_repository(&hidden, &cfg).await;
        assert_eq!(read.project["repositoryStatus"], "error");
        assert_eq!(
            read.project["repositoryError"],
            "GitLab shows this token no default branch (repository access: disabled)"
        );
        let empty = json!({"id": 9, "path_with_namespace": "acme/empty", "default_branch": "main", "empty_repo": true});
        assert_eq!(
            gitlab.read_repository(&empty, &cfg).await.project["repositoryStatus"],
            "empty"
        );
    }

    #[test]
    fn config_reads_globs_counts_and_artifacts() {
        let c = Config::from_value(&json!({"units": ["package.json"], "packages": ["**/package.json"],
            "files": ["**/eslint.config.*", "AGENTS.md"], "read": ["AGENTS.md"], "counts": {"lint": "eslint"},
            "artifacts": [{"path": "./eslint-report.json"}, {"path": "eslint-config.json", "parse": "print-config"}]}))
        .unwrap()
        .unwrap();
        assert!(
            matches(&c.packages, "apps/web/package.json")
                && matches(&c.files, "apps/web/eslint.config.js")
        );
        assert_eq!(c.artifacts[0].path, "eslint-report.json");
        assert_eq!(c.artifacts[0].parse, "eslint");
        assert!(Config::from_value(&Value::Null).unwrap().is_none());
        assert!(
            Config::from_value(&json!({"artifacts": [{"path": "x", "parse": "junit"}]})).is_err()
        );
        assert!(Config::from_value(&json!({"counts": {"x": "("}})).is_err());
    }
}
