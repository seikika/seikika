"""Reuse only the version writer's exact second parent, never a PR artifact."""

import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

REPO = "seikika/seikika"
WORKFLOW = "version-packages.yml"


def command(*args):
    return subprocess.check_output(args, encoding="utf-8").strip()


def select(base, candidate, runs):
    matches = [
        run for run in runs
        if run["path"] == ".github/workflows/" + WORKFLOW
        and run["event"] == "push" and run["head_branch"] == "main"
        and run["head_repository"]["full_name"] == REPO
        and run["repository"]["full_name"] == REPO
        and run["head_sha"] == base and run["conclusion"] == "success"
        and run["status"] == "completed" and run["run_attempt"] == 1
    ]
    if len(matches) != 1:
        return None
    run = matches[0]
    name = f"prepared-{candidate}-{os.environ['DIST_RUNNER']}-{os.environ['TARGET']}"
    artifacts = api(f"runs/{run['id']}/artifacts?name={name}")
    if artifacts["total_count"] != 1:
        return None
    artifact, = artifacts["artifacts"]
    source = artifact["workflow_run"]
    if artifact["expired"]:
        return None
    if (artifact["name"] != name or source["id"] != run["id"]
            or source["head_sha"] != base or source["head_branch"] != "main"
            or not re.fullmatch(r"sha256:[a-f0-9]{64}", artifact["digest"])):
        raise SystemExit("inconsistent preparation receipt")
    return int(run["id"]), int(artifact["id"])


def api(path):
    return json.loads(command("gh", "api", f"repos/{REPO}/actions/{path}"))


def git(fmt, rev="HEAD"):
    return command("git", "show", "-s", "--format=" + fmt, rev)


def lookup():
    parents = git("%P").split()
    if len(parents) != 2 or os.environ["GITHUB_REPOSITORY"] != REPO:
        return
    base, candidate = parents
    if git("%P", candidate) != base or git("%T", candidate) != git("%T"):
        return
    runs = api(f"workflows/{WORKFLOW}/runs?branch=main&event=push&head_sha={base}")
    found = select(base, candidate, runs["workflow_runs"])
    if found:
        run, artifact = found
        print(f"Reusing {candidate} from https://github.com/{REPO}/actions/runs/{run} artifact {artifact}")
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf8") as out:
            print(f"run={run}\nartifact={artifact}", file=out)


def inventory(manifest, target):
    return {name for name, item in manifest["artifacts"].items()
            if item.get("target_triples") == [target] and item["kind"] == "executable-zip"}


def verify(root, target, tag, plan):
    manifest = json.loads((root / "dist-manifest.json").read_bytes())
    names = inventory(manifest, target)
    if (not names or manifest["announcement_tag"] != tag or plan["announcement_tag"] != tag
            or plan["dist_version"] != manifest["dist_version"] or names != inventory(plan, target)):
        raise SystemExit("prepared release differs from dist plan")
    directory = root / "target/distrib"
    expected = names | {name + ".sha256" for name in names}
    if {entry.name for entry in directory.iterdir()} != expected:
        raise SystemExit("unexpected or missing distribution files")
    if sorted(Path(path).name for path in manifest["upload_files"]) != sorted(expected):
        raise SystemExit("unexpected upload paths")
    for name in names:
        if not re.fullmatch(r"[a-zA-Z0-9_-]+-" + re.escape(target) + r"\.(tar\.xz|zip)", name):
            raise SystemExit("unexpected archive name")
        with (directory / name).open("rb") as archive:
            digest = hashlib.file_digest(archive, "sha256").hexdigest()
        checksum = (directory / (name + ".sha256")).read_text().split()
        if (checksum != [digest, "*" + name] or
                manifest["artifacts"][name]["checksums"]["sha256"] != digest):
            raise SystemExit("digest mismatch for " + name)


    return manifest


def main(mode):
    if mode == "lookup":
        lookup()
        return
    root = Path("prepared")
    plan = json.loads(Path(os.environ["DIST_PLAN"]).read_bytes())
    if mode == "seal":
        root.mkdir()
        (root / "target/distrib").mkdir(parents=True)
        Path("dist-manifest.json").rename(root / "dist-manifest.json")
        for path in Path("target/distrib").glob("*-" + os.environ["TARGET"] + ".*"):
            if path.is_file():
                path.rename(root / "target/distrib" / path.name)
    elif mode != "restore":
        raise SystemExit("expected lookup, seal or restore")
    manifest = verify(root, os.environ["TARGET"], os.environ["DIST_TAG"], plan)
    if mode == "restore":
        Path("target/distrib").mkdir(parents=True, exist_ok=True)
        outputs = {path: Path("target/distrib") / path.name for path in (root / "target/distrib").iterdir()}
        for file in [Path("dist-manifest.json"), *outputs.values()]:
            if file.exists() or file.is_symlink():
                raise SystemExit(f"refusing to replace {file}")
        for source, destination in outputs.items():
            source.rename(destination)
        # Local paths in the build manifest refer to the preparation runner.
        files = [Path("target/distrib").resolve() / Path(path).name for path in manifest["upload_files"]]
        manifest["upload_files"] = [str(path) for path in files]
        for path in files:
            manifest["artifacts"][path.name]["path"] = str(path)
        Path("dist-manifest.json").write_text(json.dumps(manifest), encoding="utf8")


if __name__ == "__main__":
    main(sys.argv[1])
