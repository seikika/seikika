//! Materialize the complete index, including policy and saved judgments, in a detached worktree.
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new("git");
    if args.first() == Some(&"worktree") {
        for name in git(root, &["rev-parse", "--local-env-vars"])?.lines() {
            command.env_remove(name);
        }
    }
    let out = command
        .args(["-c", "core.hooksPath=/dev/null"])
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "git {}: {}",
            args[0],
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().into())
}

pub(super) fn staged_plan(
    plan: &super::Plan,
    web: Option<&Path>,
) -> Result<serde_json::Value, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let root = PathBuf::from(git(&cwd, &["rev-parse", "--show-toplevel"])?);
    let relative = std::path::absolute(&plan.portal).map_err(|e| e.to_string())?;
    let relative = relative
        .strip_prefix(&root)
        .map_err(|_| "portal must be inside the indexed repository")?;
    if relative
        .components()
        .any(|p| p == std::path::Component::ParentDir)
    {
        return Err("portal path may not traverse parent directories".into());
    }
    let tree = git(&root, &["write-tree"])?;
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let path = tmp.path().join("checkout");
    let dest = path.to_str().ok_or("checkout path is not UTF-8")?;
    materialize(&root, &tree, dest)?;
    let result = (|| {
        let mut child =
            Command::new(seikika_model::artifacts::own_program().map_err(|e| e.to_string())?);
        for name in git(&root, &["rev-parse", "--local-env-vars"])?.lines() {
            child.env_remove(name);
        }
        child
            .current_dir(
                path.join(
                    cwd.strip_prefix(&root)
                        .map_err(|_| "invalid Git working directory")?,
                ),
            )
            .args([
                "lifecycle",
                "plan",
                "--at",
                "pre-commit",
                "-o",
                "json",
                "--materialized-tree",
                &tree,
                "--portal",
            ])
            .arg(path.join(relative));
        if let Some(dir) = web {
            child.arg("--web").arg(dir);
        }
        if let Some(id) = &plan.entity {
            child.arg("--entity").arg(id);
        }
        if let Some(name) = &plan.rubric {
            child.arg("--rubric").arg(name);
        }
        if !plan.skip.is_empty() {
            child.arg("--skip").arg(plan.skip.join(","));
        }
        if plan.fixtures {
            child.arg("--fixtures");
        }
        let out = child.output().map_err(|e| e.to_string())?;
        if !matches!(out.status.code(), Some(0 | 1)) {
            return Err(String::from_utf8_lossy(&out.stderr).into_owned());
        }
        serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
    })();
    git(&root, &["worktree", "remove", "--force", dest])?;
    result
}

fn materialize(root: &Path, tree: &str, dest: &str) -> Result<(), String> {
    let mut args = vec![
        "-c",
        "user.name=Seikika",
        "-c",
        "user.email=lifecycle@localhost",
        "commit-tree",
        tree,
        "-m",
        "Staged lifecycle evaluation",
    ];
    let parent = git(root, &["rev-parse", "--verify", "HEAD"]);
    if let Ok(ref head) = parent {
        args.extend(["-p", head])
    }
    let commit = git(root, &args)?;
    git(
        root,
        &["worktree", "add", "--quiet", "--detach", dest, &commit],
    )?;
    Ok(())
}

/// Verify the detached snapshot before its child process labels or exports any evaluation.
pub(super) fn verify_snapshot(stage: &str, tree: &str, portal: &Path) -> Result<(), String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let root = PathBuf::from(git(&cwd, &["rev-parse", "--show-toplevel"])?);
    let path = portal.canonicalize().map_err(|e| e.to_string())?;
    if stage != "pre-commit"
        || !path.starts_with(root)
        || git(&cwd, &["rev-parse", "--abbrev-ref", "HEAD"])? != "HEAD"
        || git(&cwd, &["rev-parse", "HEAD^{tree}"])? != tree
        || !git(
            &cwd,
            &[
                "status",
                "--porcelain",
                "--untracked-files=all",
                "--ignored",
            ],
        )?
        .is_empty()
    {
        return Err("expected a clean detached checkout of the staged tree".into());
    }
    Ok(())
}
