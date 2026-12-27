//! The change to check: the commit it starts from, which a CI system names, and the files before
//! and after it.

use serde_json::Value;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Environment variables by name.
type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

/// A change in a repository's checkout.
pub struct Change {
    /// The top of the checkout.
    dir: PathBuf,
    /// The commit before the change.
    pub base: Option<String>,
}

/// Where a change starts.
#[derive(Debug, PartialEq)]
enum Start {
    /// The first parent of `HEAD`, which merges the change into its target.
    Parent,
    /// The commit that `HEAD` and this one have in common.
    Fork(String),
    /// This commit.
    At(String),
}

impl Change {
    /// The change in the checkout `dir`, from `base` or from what the CI system says.
    pub fn open(dir: &Path, base: Option<&str>) -> Result<Self, String> {
        let top = git(dir, ["rev-parse", "--show-toplevel"], &[])?;
        let mut change = Self {
            dir: PathBuf::from(top),
            base: None,
        };
        let start = match base {
            Some(base) => Some(Start::Fork(base.to_owned())),
            None => {
                let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
                let event = env("GITHUB_EVENT_PATH").and_then(|p| std::fs::read(p).ok());
                let event = event.and_then(|text| serde_json::from_slice(&text).ok());
                let head = change.git(["rev-parse", "HEAD"])?;
                start(&env, &event.unwrap_or_default(), &head)
            }
        };
        if let Some(start) = start {
            change.deepen(&start);
            change.base = Some(change.resolve(&start)?);
        }
        Ok(change)
    }

    /// The repository's name on GitHub or GitLab, or of its checkout.
    pub fn name(&self) -> String {
        let named = slug();
        let named = named.or_else(|| self.git(["remote", "get-url", "origin"]).ok());
        let named = named.unwrap_or_else(|| self.dir.display().to_string());
        let named = named.trim_end_matches(['/', '\\']);
        let last = named.rsplit(['/', '\\', ':']).next().unwrap_or(named);
        last.trim_end_matches(".git").to_owned()
    }

    fn git<const N: usize>(&self, args: [&str; N]) -> Result<String, String> {
        git(&self.dir, args, &[])
    }

    /// Fetch the history that a CI system left out, because it says where the change starts and
    /// holds its messages. If that fails and it is needed, [`Self::resolve`] says so.
    fn deepen(&self, start: &Start) {
        let shallow = self.git(["rev-parse", "--is-shallow-repository"]);
        if shallow.is_ok_and(|said| said == "true")
            && let Ok(head) = self.git(["rev-parse", "HEAD"])
        {
            let whole = ["--unshallow", "--filter=blob:none"];
            let _ = self.git([
                "fetch",
                "--quiet",
                "--no-tags",
                whole[0],
                whole[1],
                "origin",
                &head,
            ]);
        }
        if let Start::Fork(commit) | Start::At(commit) = start
            && self.commit(commit).is_err()
        {
            let _ = self.git(["fetch", "--quiet", "--no-tags", "origin", commit]);
        }
    }

    fn commit(&self, name: &str) -> Result<String, String> {
        let commit = format!("{name}^{{commit}}");
        self.git([
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &commit,
        ])
    }

    fn resolve(&self, start: &Start) -> Result<String, String> {
        let found = match start {
            Start::Parent => self.commit("HEAD^1"),
            Start::At(commit) => self.commit(commit),
            Start::Fork(commit) => self
                .commit(commit)
                .and_then(|commit| self.git(["merge-base", &commit, "HEAD"])),
        };
        found.map_err(|_| {
            let what = match start {
                Start::Parent => "the commit before the change",
                Start::Fork(commit) | Start::At(commit) => commit,
            };
            format!(
                "{what} is not in this checkout or has no history in common with it. Fetch the \
                 whole history: `fetch-depth: 0` for actions/checkout, `GIT_DEPTH: 0` on GitLab"
            )
        })
    }

    /// The messages of the change's commits.
    pub fn messages(&self) -> Result<String, String> {
        let Some(base) = &self.base else {
            return Ok(String::new());
        };
        self.git(["log", "--format=%B", &format!("{base}..HEAD")])
    }

    /// The files as they are in the checkout, as a tree. Files that Git ignores are left out.
    /// Nothing is written into the repository: the new objects go beside its own.
    pub fn after(&self) -> Result<String, String> {
        // A clean checkout, as in CI, is its last commit.
        if self.git(["status", "--porcelain"])?.is_empty() {
            return Ok("HEAD".into());
        }
        let index = tempfile::NamedTempFile::new().map_err(|e| e.to_string())?;
        // With the times and sizes in it, Git reads only the files that changed.
        let own = self.git(["rev-parse", "--path-format=absolute", "--git-path", "index"])?;
        std::fs::copy(&own, index.path()).map_err(|e| format!("{own}: {e}"))?;
        let env: [(&str, &OsStr); 1] = [("GIT_INDEX_FILE", index.path().as_os_str())];
        git(&self.dir, ["add", "--all"], &env)?;
        git(&self.dir, ["write-tree"], &env)
    }

    /// Write the files of `tree` to the new directory `to`.
    pub fn write(&self, tree: &str, to: &Path) -> Result<(), String> {
        std::fs::create_dir(to).map_err(|e| format!("{}: {e}", to.display()))?;
        let index = tempfile::tempdir().map_err(|e| e.to_string())?;
        let index = index.path().join("index");
        let env = [
            ("GIT_INDEX_FILE", index.as_os_str()),
            ("GIT_WORK_TREE", to.as_os_str()),
            // Large files are no catalog files.
            ("GIT_LFS_SKIP_SMUDGE", OsStr::new("1")),
        ];
        git(&self.dir, ["read-tree", "-u", "--reset", tree], &env).map(drop)
    }
}

/// The repository's whole path on GitHub or GitLab, in their CI.
pub fn slug() -> Option<String> {
    let of = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    of("GITHUB_REPOSITORY").or_else(|| of("CI_PROJECT_PATH"))
}

/// Where the change starts that a CI system runs for.
fn start(env: Env, event: &Value, head: &str) -> Option<Start> {
    let some = |sha: Option<String>| sha.filter(|sha| !sha.trim_matches('0').is_empty());
    let text = |pointer: &str| some(event.pointer(pointer)?.as_str().map(str::to_owned));
    if env("GITHUB_ACTIONS").is_some_and(|v| v == "true") {
        return match env("GITHUB_EVENT_NAME")?.as_str() {
            // GitHub merges a pull request for its own checks, unless the job checks out the head.
            "pull_request" if env("GITHUB_SHA").as_deref() == Some(head) => Some(Start::Parent),
            "pull_request" | "pull_request_target" => {
                text("/pull_request/base/sha").map(Start::Fork)
            }
            "merge_group" => text("/merge_group/base_sha").map(Start::Fork),
            "push" => text("/before").map(Start::At),
            _ => None,
        };
    }
    // The first is set when GitLab has merged the request for its own checks.
    let target = env("CI_MERGE_REQUEST_TARGET_BRANCH_SHA");
    let target = target.or_else(|| env("CI_MERGE_REQUEST_DIFF_BASE_SHA"));
    some(target)
        .map(Start::Fork)
        .or_else(|| some(env("CI_COMMIT_BEFORE_SHA")).map(Start::At))
}

/// Run Git and return what it prints. In CI another user may own the checkout.
fn git<const N: usize>(
    dir: &Path,
    args: [&str; N],
    env: &[(&str, &OsStr)],
) -> Result<String, String> {
    let mut command = Command::new("git");
    command.arg("-C").arg(dir);
    if std::env::var_os("CI").is_some() {
        command.args(["-c", "safe.directory=*"]);
    }
    let output = command
        .args(args)
        .envs(env.iter().copied())
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned());
    }
    let why = String::from_utf8_lossy(&output.stderr);
    Err(format!("git {}: {}", args[0], why.trim()))
}

#[cfg(test)]
mod tests {
    use super::{Start, start};
    use serde_json::json;

    #[test]
    fn a_ci_system_says_where_the_change_starts() {
        let zero = "0000000000000000000000000000000000000000";
        let event = json!({"pull_request": {"base": {"sha": "b"}}, "before": "p",
            "merge_group": {"base_sha": "q"}});
        let github = |name: &'static str| {
            vec![
                ("GITHUB_ACTIONS", "true"),
                ("GITHUB_EVENT_NAME", name),
                ("GITHUB_SHA", "merge"),
            ]
        };
        let fork = |sha: &str| Some(Start::Fork(sha.into()));
        for (vars, head, want) in [
            (github("pull_request"), "merge", Some(Start::Parent)),
            (github("pull_request"), "head", fork("b")),
            (github("pull_request_target"), "merge", fork("b")),
            (github("merge_group"), "merge", fork("q")),
            (github("push"), "merge", Some(Start::At("p".into()))),
            (github("schedule"), "merge", None),
            (
                vec![
                    ("CI_MERGE_REQUEST_DIFF_BASE_SHA", "d"),
                    ("CI_COMMIT_BEFORE_SHA", zero),
                ],
                "x",
                fork("d"),
            ),
            (
                vec![
                    ("CI_MERGE_REQUEST_DIFF_BASE_SHA", "d"),
                    ("CI_MERGE_REQUEST_TARGET_BRANCH_SHA", "t"),
                ],
                "x",
                fork("t"),
            ),
            (vec![("CI_COMMIT_BEFORE_SHA", zero)], "x", None),
            (vec![], "x", None),
        ] {
            let env = |name: &str| {
                let found = vars.iter().find(|(key, _)| *key == name);
                found.map(|(_, value)| (*value).to_owned())
            };
            assert_eq!(start(&env, &event, head), want, "{vars:?} {head}");
        }
    }
}
