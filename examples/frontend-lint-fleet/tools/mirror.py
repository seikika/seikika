#!/usr/bin/env python3
"""Mirror a GitLab group's lint evidence into a directory lint-inventory can scan.

For every active project in the group and its subgroups:
- a sparse, partial clone of the default branch's lint-relevant files (package.json files,
  linter configs, CI definitions, hooks, agent instructions), without .git;
- the lint reports its latest successful default-branch pipeline published as artifacts;
- `.fleet.json`: id, path, revision, web URL, status and the artifacts' revisions. A project
  that cannot be read is written with status `empty` or `error`, so it stays in the report.

  GITLAB_TOKEN=... python3 mirror.py --url https://gitlab.example.com --group acme --out fleet

The token needs read_api and read_repository. It is sent as a header, never stored in a URL
or in the mirror. Python 3.11+ and git 2.31+ (sparse-checkout --no-cone, GIT_CONFIG_COUNT); no other dependency.
"""

from __future__ import annotations

import argparse
import base64
import concurrent.futures
import json
import os
import shutil
import subprocess
import sys
import tempfile
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

# Files lint-inventory reads. Non-cone sparse patterns: a name without a slash matches anywhere.
SPARSE = [
    "package.json",
    "pnpm-workspace.yaml",
    "eslint.config.*",
    ".eslintrc",
    ".eslintrc.*",
    "eslint-suppressions.json",
    "biome.json",
    "biome.jsonc",
    ".oxlintrc.json",
    "oxlint.json",
    "oxlint.config.ts",
    "/.gitlab-ci.yml",
    "/Jenkinsfile",
    "/.github/workflows/",
    "/.husky/",
    "/lefthook.yml",
    "/lefthook.yaml",
    "/.lefthook.yml",
    "/.pre-commit-config.yaml",
    "/.lintstagedrc*",
    "/lint-staged.config.*",
    "/AGENTS.md",
    "/CLAUDE.md",
    "/GEMINI.md",
    "/.cursorrules",
    "/.github/copilot-instructions.md",
]

# (job, artifact path) pairs to collect: the shared component's contract first, then the
# formats other teams' jobs publish. Override with --artifact JOB:PATH.
ARTIFACTS = [
    ("eslint", "eslint-report.json"),
    ("lint", "eslint-report.json"),
    ("lint-web", "eslint-report.json"),
    ("oxlint", "oxlint-report.json"),
    ("biome", "gl-code-quality.json"),
]


class GitLab:
    def __init__(self, url: str, token: str):
        self.api = url.rstrip("/") + "/api/v4"
        self.token = token

    def get(self, path: str, raw: bool = False):
        req = urllib.request.Request(
            self.api + path, headers={"PRIVATE-TOKEN": self.token}
        )
        with urllib.request.urlopen(req, timeout=30) as resp:
            body = resp.read()
        return body if raw else json.loads(body)

    def pages(self, path: str):
        sep = "&" if "?" in path else "?"
        page = 1
        while True:
            items = self.get(f"{path}{sep}per_page=100&page={page}")
            yield from items
            if len(items) < 100:
                return
            page += 1


def enc(s: str) -> str:
    return urllib.parse.quote(str(s), safe="")


def sparse_clone(project: dict, branch: str, token: str, dest: Path) -> str:
    """Clone only the SPARSE files at the branch head; return the commit SHA."""
    auth = base64.b64encode(f"oauth2:{token}".encode()).decode()
    # The header goes through git's environment config, so it is not on the command line, where
    # other users of a shared runner could read it and an error message would repeat it.
    env = {
        **os.environ,
        "GIT_TERMINAL_PROMPT": "0",
        "GIT_CONFIG_COUNT": "1",
        "GIT_CONFIG_KEY_0": "http.extraHeader",
        "GIT_CONFIG_VALUE_0": f"Authorization: Basic {auth}",
    }

    def run(*args, cwd=None):
        return subprocess.run(
            ["git", *args], cwd=cwd, env=env, check=True, capture_output=True, text=True
        ).stdout

    run(
        "clone",
        "--quiet",
        "--filter=blob:none",
        "--no-checkout",
        "--depth=1",
        f"--branch={branch}",
        project["http_url_to_repo"],
        str(dest),
    )
    run("sparse-checkout", "set", "--no-cone", *SPARSE, cwd=dest)
    run("checkout", "--quiet", branch, cwd=dest)
    sha = run("rev-parse", "HEAD", cwd=dest).strip()
    shutil.rmtree(dest / ".git")
    return sha


def artifacts(gl: GitLab, pid: int, branch: str, wanted, dest: Path) -> list[dict]:
    """Download wanted artifacts from the latest successful default-branch pipeline."""
    pipelines = gl.get(
        f"/projects/{pid}/pipelines?ref={enc(branch)}&status=success&order_by=id&sort=desc&per_page=1"
    )
    if not pipelines:
        return []
    pipeline = pipelines[0]
    jobs = {
        j["name"]: j
        for j in gl.pages(f"/projects/{pid}/pipelines/{pipeline['id']}/jobs")
    }
    out = []
    for job, path in wanted:
        if job not in jobs:
            continue
        try:
            body = gl.get(
                f"/projects/{pid}/jobs/{jobs[job]['id']}/artifacts/{path}", raw=True
            )
        except urllib.error.HTTPError as error:
            if error.code == 404:
                continue
            raise
        rel = f".fleet/artifacts/{job}/{Path(path).name}"
        (dest / rel).parent.mkdir(parents=True, exist_ok=True)
        (dest / rel).write_bytes(body)
        out.append(
            {
                "job": job,
                "file": rel,
                "revision": pipeline["sha"],
                "pipeline": pipeline["id"],
                "base": "",
            }
        )
    return out


def describe(error: Exception) -> str:
    """A short error for .fleet.json: git's stderr or the HTTP error, never a command line."""
    if isinstance(error, subprocess.CalledProcessError):
        detail = error.stderr or f"git exited with status {error.returncode}"
    else:
        detail = str(error)
    return " ".join(str(detail).split())[:300]


def mirror_one(gl: GitLab, token: str, project: dict, out: Path, wanted) -> dict:
    meta = {
        "id": project["id"],
        "path": project["path_with_namespace"],
        "defaultBranch": project.get("default_branch"),
        "revision": None,
        "webUrl": project.get("web_url"),
        "status": "mirrored",
        "error": None,
        "artifacts": [],
    }
    dest = out / project["path_with_namespace"]
    try:
        branch = project.get("default_branch")
        if project.get("repository_access_level") == "disabled":
            meta.update(
                status="error", error="The repository is disabled for this project."
            )
        elif not branch or project.get("empty_repo"):
            meta.update(status="empty", error="The repository has no commits.")
        else:
            with tempfile.TemporaryDirectory() as tmp:
                clone = Path(tmp) / "clone"
                meta["revision"] = sparse_clone(project, branch, token, clone)
                shutil.copytree(clone, dest, dirs_exist_ok=True)
    except (subprocess.CalledProcessError, urllib.error.URLError, OSError) as error:
        meta.update(status="error", error=describe(error))
    if meta["status"] == "mirrored":
        # The files are read; a missing artifact leaves the project in the report, unmeasured.
        try:
            meta["artifacts"] = artifacts(gl, project["id"], branch, wanted, dest)
        except (urllib.error.URLError, OSError) as error:
            meta["artifactError"] = describe(error)
    dest.mkdir(parents=True, exist_ok=True)
    (dest / ".fleet.json").write_text(json.dumps(meta, indent=2) + "\n")
    return meta


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument(
        "--url", default=os.environ.get("GITLAB_URL", "https://gitlab.com")
    )
    parser.add_argument(
        "--group",
        default=os.environ.get("GITLAB_GROUP"),
        required="GITLAB_GROUP" not in os.environ,
    )
    parser.add_argument(
        "--out", required=True, type=Path, help="An empty or missing directory."
    )
    parser.add_argument(
        "--artifact",
        action="append",
        metavar="JOB:PATH",
        help="Replace the default artifact list.",
    )
    parser.add_argument(
        "--jobs", type=int, default=4, help="Projects mirrored at once."
    )
    args = parser.parse_args(argv)
    token = os.environ.get("GITLAB_TOKEN", "")
    if not token:
        parser.error("set GITLAB_TOKEN")
    if args.out.exists() and any(args.out.iterdir()):
        parser.error(f"{args.out} is not empty")
    wanted = (
        [tuple(a.split(":", 1)) for a in args.artifact] if args.artifact else ARTIFACTS
    )
    gl = GitLab(args.url, token)
    projects = list(
        gl.pages(
            f"/groups/{enc(args.group)}/projects?include_subgroups=true&archived=false&with_shared=false&order_by=id&sort=asc"
        )
    )
    args.out.mkdir(parents=True, exist_ok=True)
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        metas = list(
            pool.map(lambda p: mirror_one(gl, token, p, args.out, wanted), projects)
        )
    by = {
        s: sum(m["status"] == s for m in metas) for s in ("mirrored", "empty", "error")
    }
    arts = sum(len(m["artifacts"]) for m in metas)
    print(
        f"mirrored {by['mirrored']} projects ({by['empty']} empty, {by['error']} unreadable) and {arts} lint reports into {args.out}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
