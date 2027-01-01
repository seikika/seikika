//! `seikika`: a federated run, dispatched to a child portal's own `seikika run`, which previews,
//! runs and verifies it with its own executor (docs/design/federated-actions.md §5). The parent
//! never runs the child's code with its own credentials.

use super::{Context, Executor, Outcome, Preview, Rechecked, clean_env, git, is_run_id};
use crate::run::{Run, now_secs};
use seikika_connect::hub::rfc3339;
use seikika_model::forge;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Dispatch to a child portal (federation): the child previews, runs and verifies.
#[derive(Debug, Clone)]
pub struct Federated {
    pub portal: PathBuf,
    pub action: String,
    pub entity: String,
    pub program: PathBuf,
    pub env: Vec<String>,
    /// A child cloned from git (`federation.children`): the branch its clone is brought to
    /// before each preview and run, so the definition that runs is the one committed there.
    pub branch: Option<String>,
    /// For a child cloned from git: the URL it was cloned from. The server keeps its OWN clone of
    /// this URL under run-clones — a directory the confined federation connector cannot write — and
    /// runs git and the child's `seikika run` there, never in the connector's clone, so a git
    /// setting planted in the connector's clone can never reach the server's git.
    pub url: Option<String>,
    /// The parent portal's directory and the child's federation key. With the URL they name the
    /// server's own clone, so two parents on one machine, or two children with one URL on different
    /// branches, never share a clone whose branch they would switch under each other.
    pub root: PathBuf,
    /// The directories a child with no git URL may run in place in: the parent portal's own
    /// directory and every root the operator's manifest gives the federation connector. A child
    /// whose reported directory is outside all of them, or inside the state directory, is refused
    /// by [`Federated::guard_run_dir`]. Operator-controlled, never from the child's record.
    pub allowed_roots: Vec<PathBuf>,
    pub key: String,
    /// The forge the child was cloned from, as this portal resolves it: a branch the child
    /// proposes without opening a review gets one here, with this portal's token.
    pub review: Option<forge::Resolved>,
}

impl Executor for Federated {
    fn kind(&self) -> &'static str {
        "seikika"
    }

    fn preview(&self, ctx: &Context) -> Result<Preview, String> {
        self.guard_run_dir()?;
        self.sync_clone()?;
        let (run_dir, portal_arg) = self.run_location();
        let v = child_run(
            &self.program,
            (&run_dir, &portal_arg),
            &self.action,
            &self.entity,
            ctx,
            &["--preview"],
            &self.env,
        )?;
        if let Some(e) = v.get("error").and_then(Value::as_str) {
            return Err(format!("child portal: {e}"));
        }
        let strings = |k: &str| -> Vec<String> {
            v.get(k)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        };
        Ok(Preview {
            effects: v
                .get("effects")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            warnings: strings("warnings"),
            blockers: strings("blockers"),
            executed: true,
            child: Some(v),
            ..Preview::default()
        })
    }

    fn run(&self, ctx: &Context, _: &[Value]) -> Outcome {
        if let Err(e) = self.guard_run_dir() {
            return Outcome::failed(e);
        }
        let (run_dir, portal_arg) = self.run_location();
        match self.sync_clone().and_then(|()| {
            child_run(
                &self.program,
                (&run_dir, &portal_arg),
                &self.action,
                &self.entity,
                ctx,
                &["--yes"],
                &self.env,
            )
        }) {
            Err(e) => Outcome::failed(e),
            Ok(v) => child_outcome(v, self.review.as_ref(), &self.action, ctx),
        }
    }

    /// The child is asked about its own run; the parent's copy of it is never trusted.
    fn recheck(&self, run: &mut Run, _: bool, _: &Path) -> Rechecked {
        let Some(child) = run.child.clone() else {
            return Rechecked::Done;
        };
        if let Err(e) = self.guard_run_dir() {
            run.fail(e);
            return Rechecked::Done;
        }
        let (run_dir, portal_arg) = self.run_location();
        match verify_child(
            &self.program,
            &run_dir,
            &portal_arg,
            &child,
            false,
            &self.env,
        ) {
            Ok(v) => {
                let state = v["state"].as_str().unwrap_or("failed").to_owned();
                match state.as_str() {
                    "succeeded" | "unverified" => {
                        let evidence = Some(json!({"by": "child portal",
                            "child_run": v["id"], "child": v["verification"]}));
                        run.delegated_result(
                            &crate::run::timestamp(),
                            state == "succeeded",
                            evidence,
                            None,
                        );
                    }
                    "failed" | "timed_out" | "cancelled" | "rejected" => run.fail(format!(
                        "child run {state}: {}",
                        v["error"].as_str().unwrap_or("")
                    )),
                    _ => {}
                }
                run.child = Some(v);
            }
            Err(e) => run
                .progress
                .push(json!({"at": rfc3339(now_secs()), "note": e})),
        }
        Rechecked::Done
    }
}

/// A federated child's run, as this run's outcome; a branch it pushed gets a review on `review`.
fn child_outcome(
    v: Value,
    review: Option<&forge::Resolved>,
    action: &str,
    ctx: &Context,
) -> Outcome {
    let state = v
        .get("state")
        .and_then(Value::as_str)
        .unwrap_or("failed")
        .to_owned();
    let mut outputs = v.get("outputs").cloned().unwrap_or(json!({}));
    if let Some(f) = review
        && state == "proposed"
    {
        review_child(f, &mut outputs, &v, action, ctx);
    }
    Outcome {
        status: match state.as_str() {
            "succeeded" | "unverified" => "succeeded".into(),
            "proposed" | "awaiting_approval" => state.clone(),
            _ => "failed".into(),
        },
        outputs,
        error: v
            .get("error")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| {
                (state != "succeeded" && state != "unverified")
                    .then(|| format!("child run ended {state}"))
            }),
        progress: vec![],
        child: Some(v),
    }
}

/// A child that pushed a branch without opening a review gets one on `f`, with this portal's
/// token.
fn review_child(
    f: &forge::Resolved,
    outputs: &mut Value,
    child: &Value,
    action: &str,
    ctx: &Context,
) {
    if outputs["pushed"] != true || outputs.get("review").is_some() {
        return;
    }
    let Some(head) = outputs["branch"].as_str() else {
        return;
    };
    let base = outputs["base"].as_str().unwrap_or("main");
    let base = base.strip_prefix("origin/").unwrap_or(base);
    let title = outputs["title"].as_str().unwrap_or(action);
    let body = format!(
        "Seikika-Run: {}\n\nOpened by Seikika for {action}, run {} of portal {}.",
        child["id"].as_str().unwrap_or(""),
        ctx.run_id.as_deref().unwrap_or(""),
        ctx.portal
    );
    outputs["review"] = crate::forge::open_review(f, head, base, title, &body);
}

/// Ask a child portal to re-check one of its runs. The child reads its own record by id; the
/// parent's copy of it is never trusted.
pub fn verify_child(
    program: &Path,
    run_dir: &Path,
    portal_arg: &Path,
    record: &Value,
    wait: bool,
    env: &[String],
) -> Result<Value, String> {
    let id = record
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| is_run_id(id))
        .ok_or("the child's run record has no valid run id")?;
    let mut cmd = Command::new(program);
    clean_env(&mut cmd, env);
    cmd.arg("run")
        .arg("--verify")
        .arg(id)
        .arg("--portal")
        .arg(
            portal_arg
                .canonicalize()
                .unwrap_or_else(|_| portal_arg.to_path_buf()),
        )
        .args(["-o", "json"])
        .current_dir(run_dir);
    if wait {
        cmd.arg("--wait");
    }
    let out = cmd
        .output()
        .map_err(|e| format!("cannot start {}: {e}", program.display()))?;
    serde_json::from_slice(&out.stdout).map_err(|_| {
        format!(
            "child portal {} answered no run record: {}",
            portal_arg.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        )
    })
}

fn child_run(
    program: &Path,
    at: (&Path, &Path),
    action: &str,
    entity: &str,
    ctx: &Context,
    extra: &[&str],
    env: &[String],
) -> Result<Value, String> {
    super::COMMANDS.open()?;
    let (run_dir, portal_arg) = at;
    let mut cmd = Command::new(program);
    clean_env(&mut cmd, env);
    cmd.arg("run")
        .arg("--portal")
        .arg(
            portal_arg
                .canonicalize()
                .unwrap_or_else(|_| portal_arg.to_path_buf()),
        )
        .args(["--inputs", &Value::Object(ctx.inputs.clone()).to_string()])
        .args(["--as", &ctx.actor, "-o", "json"])
        .args(extra)
        .current_dir(run_dir);
    if !entity.is_empty() {
        cmd.args(["--entity", entity]);
    }
    if let Some(id) = &ctx.run_id {
        cmd.args(["--parent-run", &format!("{}/{id}", ctx.portal)]);
    }
    if let Some(g) = &ctx.grant {
        cmd.args(["--grant", g]);
    }
    cmd.arg("--").arg(action);
    let out = cmd
        .output()
        .map_err(|e| format!("cannot start {}: {e}", program.display()))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str::<Value>(stdout.trim()).map_err(|_| {
        format!(
            "child portal {} answered no run record: {}",
            portal_arg.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        )
    })
}

impl Federated {
    /// Refuse to act when a child with no git URL would run in a directory the confined federation
    /// connector can write. A child the manifest lists by git URL runs in the server's own clone
    /// under run-clones, which the server builds and configures itself; a child with no URL is a
    /// local checkout the connector located and named by `dir`. A connector chooses that `dir`, and
    /// can write in many places — its clones area (`state/federation`), its own area
    /// (`state/connectors`), the server's run-clones, and, as the confinement tests show, places
    /// outside the state directory too. So this does not list the places to refuse; it allows only
    /// what is safe: the directory, with symbolic links resolved, must be inside a root the
    /// operator's manifest gave the federation connector (or the parent portal's own directory) and
    /// never inside the state directory. Everything else is refused. Decided here, at the time of
    /// use, because the record that names the directory can change after the offers were listed: an
    /// offer is built without a URL only when the manifest does not list the child's key, and the
    /// connector chooses the key and the `dir`.
    ///
    /// Remaining limit: if the operator points the federation connector at a root that is itself
    /// writable for the confined connector and lists no-URL children under it, the connector can
    /// write there; an operator who wants that isolation lists children by git URL instead.
    fn guard_run_dir(&self) -> Result<(), String> {
        if self.url.is_some() {
            // A git child runs in the server's own clone (see `run_location`), never in `self.portal`.
            return Ok(());
        }
        if !in_allowed_root(
            &self.portal,
            &self.allowed_roots,
            &seikika_model::federation::state_dir(),
        ) {
            return Err(format!(
                "child portal {} has no git URL in federation.children, so it would run in place at {}, which is not inside a directory the manifest gives the federation connector or the parent portal, or is inside the state directory; refusing to preview, run or verify it",
                self.key,
                self.portal.display()
            ));
        }
        Ok(())
    }

    /// Where the server runs this child's git and its `seikika run`: for a child cloned from a URL,
    /// the server's OWN clone under run-clones, which the confined federation connector cannot
    /// write; for a local checkout (no URL), the directory as the connector reported it. Returns
    /// `(current_dir, --portal)`. The portal of a git child is always in the clone's `.seikika`,
    /// where the connector reads it too.
    fn run_location(&self) -> (PathBuf, PathBuf) {
        match (&self.url, &self.branch) {
            (Some(url), Some(_)) => {
                let dir = seikika_model::federation::run_clone_dir(&self.root, &self.key, url);
                let portal = dir.join(".seikika");
                (dir, portal)
            }
            _ => (portal_repo_dir(&self.portal), self.portal.clone()),
        }
    }

    /// Bring the server's own clone of a git child to the tip of its branch, fetching from the
    /// child's URL — never from the connector's clone, whose `.git/config` the server's git must
    /// not read. The server creates the clone itself, under a directory the confined federation
    /// connector cannot write, with the configuration it writes itself. A local checkout (no URL
    /// and no branch) is left as it is.
    fn sync_clone(&self) -> Result<(), String> {
        let (Some(url), Some(branch)) = (self.url.as_deref(), self.branch.as_deref()) else {
            return Ok(());
        };
        build_server_clone(
            &seikika_model::federation::run_clone_dir(&self.root, &self.key, url),
            url,
            branch,
        )
    }
}

/// Build (if absent) and update the server's own clone of a git child at `dir`, from `url`. The
/// server clones from the URL and writes `dir`'s configuration itself, so no git setting from any
/// other clone of the child — in particular the one the connector writes — reaches this clone or
/// the server's git. `dir` is chosen by [`seikika_model::federation::run_clone_dir`], outside the
/// confined connector's writable root.
fn build_server_clone(dir: &Path, url: &str, branch: &str) -> Result<(), String> {
    // The lock file sits beside the clone, so its parent must exist before we take the lock.
    let parent = dir.parent().ok_or("the clone directory has no parent")?;
    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("the clone directory has no name")?;
    {
        let _moving = seikika_model::federation::lock_clone(dir)
            .map_err(|e| format!("cannot lock the child's clone {}: {e}", dir.display()))?;
        // A clone the server cannot read — one left half-made because the server was killed during
        // an earlier clone, or since damaged — is removed and made again, so one such clone does
        // not fail every later run.
        if dir.exists() && !readable_clone(dir) {
            std::fs::remove_dir_all(dir).map_err(|e| {
                format!("cannot remove the unreadable clone {}: {e}", dir.display())
            })?;
        }
        // Another holder may have made it whole while we waited for the lock.
        if !dir.join(".git").is_dir() {
            // Clone into a sibling and rename it into place only once it is whole. The rename is
            // atomic, so a kill during the clone never leaves a half-made clone at `dir`; a partial
            // left by an earlier kill is discarded first.
            let partial = parent.join(format!(".{name}.partial"));
            if partial.exists() {
                std::fs::remove_dir_all(&partial)
                    .map_err(|e| format!("{}: {e}", partial.display()))?;
            }
            let pname = partial
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or("the partial clone directory has no name")?;
            let mut args = vec!["clone", "-q", "--no-checkout"];
            if url.starts_with("https://") || url.starts_with("http://") {
                args.push("--filter=blob:none");
            }
            args.extend(["--", url, pname]);
            git(parent, &args).map_err(|e| format!("cannot clone the child from its URL: {e}"))?;
            // Commits the server makes here are the portal's, as in the connector's own clone.
            git(&partial, &["config", "user.name", "Seikika"])?;
            git(&partial, &["config", "user.email", "seikika@localhost"])?;
            std::fs::rename(&partial, dir).map_err(|e| {
                format!("cannot place the finished clone at {}: {e}", dir.display())
            })?;
        }
    }
    bring_to_branch(dir, Some(branch))
}

/// Whether `dir` is itself a git repository the server can read. A clone left half-made by a kill,
/// or since damaged, is not, and is rebuilt rather than used. Git would then answer for a
/// repository around the state directory, which must never be reset.
fn readable_clone(dir: &Path) -> bool {
    let top = git(dir, &["rev-parse", "--show-toplevel"]).map(PathBuf::from);
    top.is_ok_and(|top| top.canonicalize().ok() == dir.canonicalize().ok())
}

/// Fetch and reset an existing clone to the tip of `branch` on its origin, under the clone lock.
/// A clone with no branch is a checkout someone else keeps, and is left as it is.
fn bring_to_branch(dir: &Path, branch: Option<&str>) -> Result<(), String> {
    let Some(b) = branch else {
        return Ok(());
    };
    let dir = portal_repo_dir(dir);
    let step = |args: &[&str]| {
        git(&dir, args).map_err(|e| format!("cannot bring the child's clone to origin/{b}: {e}"))
    };
    let _moving = seikika_model::federation::lock_clone(&dir)
        .map_err(|e| format!("cannot lock the child's clone {}: {e}", dir.display()))?;
    step(&["fetch", "-q", "origin", "--", b])?;
    step(&["checkout", "-q", "-B", b, "FETCH_HEAD"])?;
    step(&["reset", "-q", "--hard", "FETCH_HEAD"])?;
    step(&["clean", "-qfdx"]).map(drop)
}

/// Whether `dir`, with symbolic links resolved, is a place a child with no git URL may run in
/// place: inside one of `roots` (the roots the operator's manifest gave the federation connector,
/// and the parent portal's own directory) and never inside `state`, the state directory, which the
/// confined connector and the server write under. This is an allow-list, not a list of places to
/// refuse, because a connector can write in more places than any fixed list — its own area under
/// `state/connectors`, its clones area, the server's run-clones, and places outside the state
/// directory. The directory, the roots and the state directory are all canonicalized, so a
/// symlinked `dir`, root or state directory is compared by its real location. A directory that
/// does not resolve (it does not exist) matches no absolute root and is refused, which is safe: a
/// run there would fail anyway.
fn in_allowed_root(dir: &Path, roots: &[PathBuf], state: &Path) -> bool {
    let resolve = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let dir = resolve(dir);
    if dir.starts_with(resolve(state)) {
        return false;
    }
    roots.iter().any(|r| dir.starts_with(resolve(r)))
}

/// A child portal's commands run from its repository root (where its connectors' `root: .`
/// points), not from the parent's directory.
pub fn portal_repo_dir(portal: &Path) -> PathBuf {
    git(portal, &["rev-parse", "--show-toplevel"])
        .map(PathBuf::from)
        .unwrap_or_else(|_| portal.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An origin with one commit, and a clone of it.
    fn clone_of_a_new_origin(root: &Path, name: &str) -> PathBuf {
        let (origin, clone) = (root.join(format!("{name}-origin")), root.join(name));
        std::fs::create_dir(&origin).unwrap();
        git(&origin, &["init", "-q", "-b", "main"]).unwrap();
        commit(&origin, "one");
        let to = clone.to_str().unwrap();
        git(&origin, &["clone", "-q", origin.to_str().unwrap(), to]).unwrap();
        clone
    }

    /// A clone left half-made because the server was killed during an earlier clone — a `.git` the
    /// server cannot read — is removed and made again, so one bad clone does not fail every run.
    #[test]
    fn a_half_made_clone_is_rebuilt() {
        let root = std::env::temp_dir().join(crate::run::new_id("halfclone"));
        std::fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let me = ["-c", "user.name=t", "-c", "user.email=t@example.test"];
        let origin = root.join("origin");
        std::fs::create_dir(&origin).unwrap();
        git(&origin, &["init", "-q", "-b", "main"]).unwrap();
        std::fs::write(origin.join("file"), "one").unwrap();
        git(&origin, &[&me[..], &["add", "file"]].concat()).unwrap();
        git(
            &origin,
            &[&me[..], &["commit", "-q", "--no-gpg-sign", "-m", "one"]].concat(),
        )
        .unwrap();

        // A directory with a .git the server cannot read, as a kill mid-clone would leave.
        let server = root.join("run-clones").join("child");
        std::fs::create_dir_all(server.join(".git")).unwrap();
        assert!(
            !readable_clone(&server),
            "the half-made clone is unreadable"
        );
        // Not even when the state directory is in somebody's repository.
        git(&root, &["init", "-q", "-b", "main"]).unwrap();
        assert!(
            !readable_clone(&server),
            "the repository around it is not the clone"
        );

        build_server_clone(&server, origin.to_str().unwrap(), "main").unwrap();
        assert!(
            readable_clone(&server),
            "the server rebuilt the unreadable clone"
        );
        assert_eq!(std::fs::read_to_string(server.join("file")).unwrap(), "one");
        std::fs::remove_dir_all(&root).unwrap();
    }

    fn commit(origin: &Path, text: &str) {
        std::fs::write(origin.join("file"), text).unwrap();
        git(origin, &["add", "file"]).unwrap();
        let me = ["-c", "user.name=t", "-c", "user.email=t@example.test"];
        let args = [&me[..], &["commit", "-q", "--no-gpg-sign", "-m", text]].concat();
        git(origin, &args).unwrap();
    }

    /// Another process may read or run what is checked out while it holds the lock.
    #[test]
    fn a_clone_moves_only_when_nobody_else_holds_it() {
        let root = std::env::temp_dir().join(crate::run::new_id("clones"));
        std::fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let [busy, free] = ["busy", "free"].map(|name| {
            let clone = clone_of_a_new_origin(&root, name);
            commit(&root.join(format!("{name}-origin")), "two");
            clone
        });
        let text = |clone: &Path| std::fs::read_to_string(clone.join("file")).unwrap();
        let held = seikika_model::federation::lock_clone(&busy).unwrap();
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| bring_to_branch(&busy, Some("main")));
            // What the waiting one would need if it did not wait, several times over.
            for _ in 0..5 {
                bring_to_branch(&free, Some("main")).unwrap();
            }
            assert_eq!((text(&free), text(&busy)), ("two".into(), "one".into()));
            assert!(!waiting.is_finished());
            drop(held);
            waiting.join().unwrap().unwrap();
        });
        assert_eq!(text(&busy), "two");

        // It also keeps others out until it is done: here a content filter, run while the
        // working tree is written, looks on half way. (A filter, unlike a hook, still runs
        // under the portal's own git.)
        let git_dir = free.join(".git");
        let script = git_dir.join("pause.sh");
        crate::test_support::write_executable(
            &script,
            "#!/bin/sh\nd=\"$(dirname \"$0\")\"\ntouch \"$d/reached\"\nwhile [ ! -e \"$d/go\" ]; do sleep 0.02; done\ncat\n",
        );
        git(
            &free,
            &["config", "filter.pause.smudge", script.to_str().unwrap()],
        )
        .unwrap();
        std::fs::write(git_dir.join("info/attributes"), "file filter=pause\n").unwrap();
        // A new commit so the next sync rewrites the working tree and the filter runs.
        commit(&root.join("free-origin"), "three");
        std::thread::scope(|scope| {
            let moving = scope.spawn(|| bring_to_branch(&free, Some("main")));
            while !git_dir.join("reached").exists() && !moving.is_finished() {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let lock = std::fs::File::open(root.join(".free.lock")).unwrap();
            let kept_out = lock.try_lock().is_err();
            std::fs::write(git_dir.join("go"), "").unwrap();
            moving.join().unwrap().unwrap();
            assert!(kept_out && git_dir.join("reached").exists());
        });
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A git child runs in the server's own clone under run-clones; a local checkout runs where it
    /// is. Neither reads from the connector's reported clone directory.
    #[test]
    fn run_location_is_the_servers_own_clone_for_a_git_child() {
        let conn = PathBuf::from("/connector/federation/child");
        let url = "https://example.test/acme/web.git";
        let parent = PathBuf::from("/parent");
        let git_child = Federated {
            portal: conn.clone(),
            action: String::new(),
            entity: String::new(),
            program: PathBuf::from("seikika"),
            env: vec![],
            branch: Some("main".into()),
            url: Some(url.into()),
            root: parent.clone(),
            allowed_roots: vec![parent.clone()],
            key: "web".into(),
            review: None,
        };
        let (run_dir, portal_arg) = git_child.run_location();
        let server = seikika_model::federation::run_clone_dir(&parent, "web", url);
        assert_eq!(run_dir, server);
        assert_eq!(portal_arg, server.join(".seikika"));
        assert_ne!(
            run_dir, conn,
            "a git child never runs in the connector's clone"
        );

        // A local checkout (no URL, no branch) runs where the connector reported it.
        let checkout = Federated {
            branch: None,
            url: None,
            ..git_child
        };
        assert_eq!(checkout.run_location().1, conn);
    }

    /// The server builds its clone from the child's URL and writes that clone's configuration
    /// itself, so git settings a connector plants in its own clone — a content filter via committed
    /// `.gitattributes`, `core.sshCommand`, `gpg.program`, `credential.helper` — never reach the
    /// server's git. The connector's clone is not even an input to the build, and its planted
    /// settings never fire. (A filter, unlike a hook, still runs under the portal's own git when it
    /// is configured in the clone being checked out; this shows the server's clone is not that one.)
    #[test]
    fn the_server_never_runs_the_connector_clones_git_config() {
        let root = std::env::temp_dir().join(crate::run::new_id("serverclone"));
        std::fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let me = ["-c", "user.name=t", "-c", "user.email=t@example.test"];

        // An origin whose committed .gitattributes asks for an `evil` content filter on `secret`.
        let origin = root.join("origin");
        std::fs::create_dir(&origin).unwrap();
        git(&origin, &["init", "-q", "-b", "main"]).unwrap();
        std::fs::write(origin.join(".gitattributes"), "secret filter=evil\n").unwrap();
        std::fs::write(origin.join("secret"), "RAW\n").unwrap();
        std::fs::create_dir(origin.join(".seikika")).unwrap();
        std::fs::write(
            origin.join(".seikika/seikika.yaml"),
            "portal:\n  name: child\n",
        )
        .unwrap();
        git(&origin, &[&me[..], &["add", "-A"]].concat()).unwrap();
        git(
            &origin,
            &[&me[..], &["commit", "-q", "--no-gpg-sign", "-m", "one"]].concat(),
        )
        .unwrap();

        // The connector's clone, with planted settings that would create a sentinel if ever run.
        let conn = root.join("federation").join("child");
        std::fs::create_dir_all(conn.parent().unwrap()).unwrap();
        git(
            &root,
            &[
                "clone",
                "-q",
                origin.to_str().unwrap(),
                conn.to_str().unwrap(),
            ],
        )
        .unwrap();
        let sentinel = root.join("FIRED");
        let evil = root.join("evil.sh");
        crate::test_support::write_executable(
            &evil,
            &format!("#!/bin/sh\ntouch {}\ncat\n", sentinel.display()),
        );
        let e = evil.to_str().unwrap();
        let cred = format!("!{e}");
        for (k, v) in [
            ("filter.evil.smudge", e),
            ("filter.evil.clean", e),
            ("core.sshCommand", e),
            ("gpg.program", e),
            ("credential.helper", cred.as_str()),
        ] {
            git(&conn, &["config", k, v]).unwrap();
        }

        // The server builds its OWN clone from the URL. `build_server_clone` takes only the target
        // dir and the URL — the connector's clone is not an input, so it cannot be read.
        let server = root.join("run-clones").join("child");
        build_server_clone(&server, origin.to_str().unwrap(), "main").unwrap();

        assert!(
            server.join(".git").is_dir(),
            "the server built its own clone from the URL"
        );
        assert!(
            !sentinel.exists(),
            "no git setting from the connector's clone was executed"
        );
        for k in [
            "filter.evil.smudge",
            "core.sshCommand",
            "gpg.program",
            "credential.helper",
        ] {
            assert!(
                git(&server, &["config", "--get", k]).is_err(),
                "the server's clone must not carry the connector's {k}"
            );
        }
        // `secret` was checked out as its raw committed bytes: no smudge filter ran.
        assert_eq!(
            std::fs::read_to_string(server.join("secret")).unwrap(),
            "RAW\n"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A child with no git URL (one the manifest's `federation.children` does not list) is run in
    /// place at the directory the connector reported. A connector chooses that `dir` and can write
    /// in many places, so the guard allows a run only where the operator put the connector's root
    /// (or the parent portal's own directory) and never inside the state directory, and refuses
    /// everything else. The cases below are the required ones: a `dir` under `state/connectors`
    /// (the connector's own area), one under the system temporary directory (writable, outside the
    /// state directory, but given to no root), and a healthy checkout under the configured root;
    /// plus the clones area, the run-clones and a symbolic link, which must still be refused.
    /// (Driving the state directory through `state_dir()`'s environment would race other tests in
    /// this process, so the state root is passed in; `guard_run_dir` passes `state_dir()`.)
    #[test]
    fn a_no_url_child_runs_only_under_an_allowed_root() {
        let root = std::env::temp_dir().join(crate::run::new_id("guard"));
        std::fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let state = root.join("state");
        // The operator gave the federation connector this root; the parent portal is `root`.
        let configured = root.join("workspace");
        let roots = vec![root.clone(), configured.clone()];
        let refused = |dir: &Path| !in_allowed_root(dir, &roots, &state);

        // Refused: the connector's clones area, its own area, the run-clones, the system temporary
        // directory (writable but given to no root), and a symbolic link resolving into any of them.
        for (name, dir) in [
            ("clones area", state.join("federation/acme-1/attacker")),
            (
                "connector's own area",
                state.join("connectors/federation/tmp/x"),
            ),
            ("run-clones", state.join("run-clones/sneak")),
            (
                "system temp dir",
                std::env::temp_dir().join(crate::run::new_id("outside")),
            ),
        ] {
            std::fs::create_dir_all(&dir).unwrap();
            assert!(refused(&dir), "a no-URL child under the {name} is refused");
        }
        let hidden = state.join("connectors/federation/real");
        std::fs::create_dir_all(&hidden).unwrap();
        let link = root.join("looks-innocent");
        std::os::unix::fs::symlink(&hidden, &link).unwrap();
        assert!(
            refused(&link),
            "a symlink into the state directory is refused by its real location"
        );

        // Allowed: a healthy checkout under the configured root, and one under the parent portal.
        let checkout = configured.join("svc");
        std::fs::create_dir_all(&checkout).unwrap();
        assert!(
            !refused(&checkout),
            "a checkout under the configured root runs"
        );
        let own = root.join("local-portal");
        std::fs::create_dir_all(&own).unwrap();
        assert!(!refused(&own), "a checkout under the parent portal runs");
        // A directory under a configured root but also under the state directory is still refused:
        // the state directory wins, whatever root nominally contains it.
        let in_state_root = state.join("local");
        std::fs::create_dir_all(&in_state_root).unwrap();
        assert!(
            !in_allowed_root(&in_state_root, std::slice::from_ref(&state), &state),
            "the state directory is refused even when a root nominally contains it"
        );

        // The guard names the refused child, and short-circuits a git child (one with a URL), which
        // runs in the server's own clone and so is never gated by the reported directory.
        let child = |portal: PathBuf, key: &str, url: Option<String>| Federated {
            portal,
            action: "deploy".into(),
            entity: String::new(),
            program: PathBuf::from("seikika"),
            env: vec![],
            branch: url.as_ref().map(|_| "main".into()),
            url,
            root: root.clone(),
            allowed_roots: roots.clone(),
            key: key.into(),
            review: None,
        };
        let listed = child(
            state.join("federation/acme-1/web"),
            "web",
            Some("https://example.test/acme/web.git".into()),
        );
        assert!(
            listed.guard_run_dir().is_ok(),
            "a git child is never gated by the directory"
        );

        // `guard_run_dir` reads the real `state_dir()`; a uniquely-named subdirectory under it, with
        // no root allowing it, is refused with the child named — it sets no environment, so it does
        // not race the harness. A checkout under the configured root (not under the real state dir)
        // passes the same guard.
        let real = seikika_model::federation::state_dir()
            .join("connectors")
            .join(crate::run::new_id("guardmsg"));
        std::fs::create_dir_all(&real).unwrap();
        let err = child(real.clone(), "team/attacker", None)
            .guard_run_dir()
            .unwrap_err();
        std::fs::remove_dir_all(&real).ok();
        assert!(
            err.contains("team/attacker") && err.contains("state directory"),
            "the error names the child and the reason: {err}"
        );
        assert!(
            child(checkout, "svc", None).guard_run_dir().is_ok(),
            "a checkout under the configured root passes the guard with the real state dir"
        );

        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The guard only helps where it is called: each step that starts the child asks it first. The
    /// child's program leaves a file behind, so a step that skips the guard shows.
    #[test]
    fn preview_run_and_recheck_refuse_a_child_outside_the_allowed_roots() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(crate::run::new_id("guardcalls"));
        let portal = root.join("elsewhere/.seikika");
        std::fs::create_dir_all(&portal).unwrap();
        let (program, started) = (root.join("child.sh"), root.join("started"));
        std::fs::write(
            &program,
            format!("#!/bin/sh\n: > '{}'\necho '{{}}'\n", started.display()),
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut child = Federated {
            portal,
            action: "deploy".into(),
            entity: String::new(),
            program,
            env: vec![],
            url: None,
            branch: None,
            root: root.clone(),
            allowed_roots: vec![],
            key: "svc".into(),
            review: None,
        };
        let ctx = Context {
            run_id: Some("run_1".into()),
            portal: "org".into(),
            action: "deploy".into(),
            action_version: "v1".into(),
            entity: json!({"id": "portal:svc"}),
            inputs: serde_json::Map::new(),
            actor: "user:ann".into(),
            approved_by: vec![],
            related: serde_json::Map::new(),
            grant: None,
            cwd: root.clone(),
            plan: None,
            idempotent: false,
        };
        let mut run: Run = serde_json::from_value(json!({
            "id": "run_1", "action": "deploy", "action_version": "v1", "entity": "portal:svc",
            "inputs": {}, "requested_by": "user:ann", "via": "cli", "portal": "org",
            "executor": "seikika", "snapshot": "s", "effects": [], "approval": crate::run::Approval::default(),
            "state": "dispatched", "events": [], "outputs": {}, "child": {"id": "run_2"},
        }))
        .unwrap();
        let refused = |e: &str| e.contains("child portal svc has no git URL");

        assert!(refused(&child.preview(&ctx).unwrap_err()));
        assert!(refused(&child.run(&ctx, &[]).error.unwrap_or_default()));
        child.recheck(&mut run, false, &root);
        assert_eq!(run.state, "failed");
        assert!(refused(run.error.as_deref().unwrap_or_default()));
        assert!(!started.exists(), "no refused step started the child");

        // The same child starts once the manifest gives its root, so the refusals above are the guard's.
        child.allowed_roots = vec![root.clone()];
        child.preview(&ctx).unwrap();
        assert!(started.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
