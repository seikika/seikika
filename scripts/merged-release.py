#!/usr/bin/env python3
"""Select artifacts approved by a Version Packages merge and wait for its main CI."""

import json
import os
import re
import subprocess
import sys
import time
import tomllib
from pathlib import Path

from changeset_npm import components

REPOSITORY = "seikika/seikika"
BRANCH = "changeset-release/version-packages"
NPM = {"ui": "npm/ui-kit/package.json", "astro-report": "npm/report-ui/package.json"}


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def versions(revision):
    cargo = tomllib.loads(git("show", f"{revision}:Cargo.toml"))
    result = {"portable": cargo["workspace"]["package"]["version"]}
    for name, path in NPM.items():
        manifest = json.loads(git("show", f"{revision}:{path}"))
        if manifest["name"] != f"@seikika/{name}":
            raise ValueError(f"unexpected package in {path}")
        result[name] = manifest["version"]
    return result


def consumed_changesets(base):
    removed = git(
        "diff",
        "--diff-filter=D",
        "--no-renames",
        "--name-only",
        base,
        "HEAD",
        "--",
        ".changeset",
    )
    return any(
        p.parent == Path(".changeset")
        and p.suffix == ".md"
        and p.name.lower() != "readme.md"
        and not p.name.startswith(".")
        for p in map(Path, removed.splitlines())
    )


def push_base(event):
    base = event["before"]
    if not re.fullmatch(r"[0-9a-f]{40}", base):
        raise ValueError("expected a main push base SHA")
    subprocess.run(["git", "merge-base", "--is-ancestor", base, "HEAD"], check=True)
    return base


def merged_versions(base, sha):
    if git("rev-parse", "HEAD") != sha:
        raise ValueError("checkout must match the main push SHA")
    if not consumed_changesets(base):
        return {}
    # A reserved branch name alone cannot authorize a fork or an unrelated
    # merge. The API links a squash, rebase or merge commit to the original PR.
    for delay in (0, 5, 10):
        time.sleep(delay)
        records = subprocess.check_output(
            [
                "gh",
                "api",
                "--paginate",
                "--jq",
                ".[] | @json",
                f"repos/{REPOSITORY}/commits/{sha}/pulls",
            ],
            text=True,
        )
        merged = [
            pr
            for pr in map(json.loads, records.splitlines())
            if pr["merged_at"] and pr["merge_commit_sha"] == sha
        ]
        if merged:
            break
    if not merged:
        raise ValueError(
            "no merged PR found for the commit that consumed changesets; check the SHA and retry"
        )
    if not any(
        pr["base"]["ref"] == "main"
        and pr["head"]["ref"] == BRANCH
        and all(
            (pr[side].get("repo") or {}).get("full_name") == REPOSITORY
            for side in ("base", "head")
        )
        for pr in merged
    ):
        return {}
    before, after = versions(base), versions("HEAD")
    changed = {
        name: version for name, version in after.items() if version != before[name]
    }
    for name, version in changed.items():
        if components(version) <= components(before[name]):
            raise ValueError(f"{name} must advance from {before[name]} to {version}")
    if not changed:
        raise ValueError(
            "Version Packages merge consumed intent without advancing a version"
        )
    return changed


def wait_for_ci(sha):
    # The two push workflows start independently. CI may still be queued.
    deadline = time.monotonic() + 60 * 60
    while time.monotonic() < deadline:
        result = subprocess.check_output(
            [
                "gh",
                "run",
                "list",
                "--repo",
                REPOSITORY,
                "--workflow",
                "ci.yml",
                "--branch",
                "main",
                "--commit",
                sha,
                "--event",
                "push",
                "--limit",
                "1",
                "--json",
                "status,conclusion,url",
            ],
            text=True,
        )
        runs = json.loads(result)
        if runs and runs[0]["status"] == "completed":
            ci = runs[0]
            print(f"Main CI: {ci['url']} ({ci['conclusion']})")
            if ci["conclusion"] != "success":
                raise ValueError("main CI must pass before publication")
            return
        time.sleep(30)
    raise TimeoutError(f"main CI has not completed for {sha}; retry this run")


def main(lane):
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    sha = os.environ["GITHUB_SHA"]
    if (
        os.environ["GITHUB_REPOSITORY"] != REPOSITORY
        or os.environ["GITHUB_REF"] != "refs/heads/main"
    ):
        raise ValueError("release gate requires the canonical repository on main")
    manual = os.environ["GITHUB_EVENT_NAME"] == "workflow_dispatch"
    if manual:
        selected = list(NPM) if lane == "npm" else ["portable"]
        tag = ""
        publish = event.get("inputs", {}).get("publish") == "true"
    else:
        if os.environ["GITHUB_EVENT_NAME"] != "push" or event.get("after") != sha:
            raise ValueError("expected a main push at the release SHA")
        changes = merged_versions(push_base(event), sha)
        selected = [
            name for name in (NPM if lane == "npm" else ["portable"]) if name in changes
        ]
        tag = "v" + changes["portable"] if "portable" in selected else ""
        publish = bool(selected)
        if selected:
            wait_for_ci(sha)
    with open(os.environ["GITHUB_OUTPUT"], "a") as output:
        print(f"selected={' '.join(selected)}", file=output)
        print(f"publish={str(publish).lower()}", file=output)
        print(f"tag={tag}", file=output)


if __name__ == "__main__":
    if sys.argv[1] == "portable-preflight":
        base = (
            push_base(json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text()))
            if os.environ.get("GITHUB_EVENT_NAME") == "push"
            else "HEAD^1"
        )
        print(
            "true"
            if consumed_changesets(base)
            and versions("HEAD")["portable"] != versions(base)["portable"]
            else "false"
        )
    elif sys.argv[1] in ("npm", "portable"):
        main(sys.argv[1])
    else:
        raise SystemExit("expected npm, portable or portable-preflight")
