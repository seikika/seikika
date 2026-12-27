"""Check out what the templates read, at the pinned commits: only the directories that they name.

First from the corpus itself, then from the needs-source.HALF.json that run.mjs writes, until nothing public is
missing. Git only downloads and writes files here: no submodules, no filters, no template code.

Usage: python3 -I sources.py CORPUS SOURCES_DIR --half dev [--needs needs-source.HALF.json]
"""

import argparse
import collections
import concurrent.futures
import json
import os
import pathlib
import posixpath
import re
import subprocess
from urllib.parse import unquote

URL = re.compile(r"^https?://github\.com/([\w.-]+)/([\w.-]+)(?:/(?:tree|blob|raw|edit)/([^/?#]+)(?:/([^?#]*))?)?")
QUIET = {"GIT_TERMINAL_PROMPT": "0", "GIT_LFS_SKIP_SMUDGE": "1"}


def strings(value, key=""):
    if isinstance(value, dict):
        for name, item in value.items():
            yield from strings(item, name)
    elif isinstance(value, list):
        for item in value:
            yield from strings(item, key)
    elif isinstance(value, str):
        yield key, value


def wanted(template):
    """The repositories and directories that one template reads, as far as its text shows."""
    base = posixpath.dirname(template["path"])
    yield template["repo"], template["ref"], base or template["path"]
    for key, text in strings((template["t"].get("spec") or {}).get("steps")):
        fixed = text.split("${{")[0]
        if fixed != text:
            fixed = fixed.rpartition("/")[0]
        absolute = URL.match(fixed)
        if absolute:
            yield f"{absolute[1]}/{absolute[2].removesuffix('.git')}", absolute[3], unquote(absolute[4] or "")
        elif key in ("url", "templateUrl") and "://" not in text:
            path = posixpath.normpath(posixpath.join(base, fixed))
            yield template["repo"], template["ref"], "" if path in (".", "..") or path.startswith("../") else path


def git(directory, *arguments, seconds=300):
    return subprocess.run(["git", "-C", str(directory), *arguments], capture_output=True, text=True, check=False, timeout=seconds, env={**os.environ, **QUIET})


def checkout(root, repo, refs, paths):
    directory = root / repo.replace("/", "__")
    done = directory / ".done"
    try:
        if not done.exists():
            directory.mkdir(parents=True, exist_ok=True)
            git(directory, "init", "-q")
            git(directory, "remote", "add", "origin", f"https://github.com/{repo}")
            git(directory, "config", "remote.origin.promisor", "true")
            git(directory, "config", "remote.origin.partialclonefilter", "blob:none")
            for ref in [*refs, "HEAD"]:
                fetched = git(directory, "fetch", "-q", "--depth", "1", "--filter=blob:none", "origin", ref)
                if fetched.returncode == 0:
                    break
            else:
                return f"{repo}: cannot fetch, {fetched.stderr.strip()[-120:]}"
            git(directory, "sparse-checkout", "init", "--cone")
        types = {p: git(directory, "cat-file", "-t", f"FETCH_HEAD:{p}").stdout.strip() for p in paths if p}
        folders = sorted({p if types[p] == "tree" else posixpath.dirname(p) for p in types if types[p] and not p.startswith("-")} - {""})
        if "" in paths:
            result = git(directory, "sparse-checkout", "disable")
        elif folders:
            result = git(directory, "sparse-checkout", "add" if done.exists() else "set", *folders)
        else:
            result = None
        if result is not None and result.returncode:
            return f"{repo}: sparse checkout, {result.stderr.strip()[-120:]}"
        if not done.exists():
            written = git(directory, "checkout", "-q", "--detach", "FETCH_HEAD")
            if written.returncode:
                return f"{repo}: checkout, {written.stderr.strip()[-120:]}"
            done.touch()
    except subprocess.TimeoutExpired:
        return f"{repo}: too slow"
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", type=pathlib.Path)
    parser.add_argument("sources", type=pathlib.Path)
    parser.add_argument("--half", choices=["dev", "held"], required=True)
    parser.add_argument("--needs", type=pathlib.Path)
    arguments = parser.parse_args()
    corpus = [t for t in json.loads(arguments.corpus.read_text()) if t["half"] == arguments.half]
    if arguments.needs:
        found = [URL.match(n["url"]) for n in json.loads(arguments.needs.read_text()) if not n["synthetic"]]
        reads = [(f"{m[1]}/{m[2].removesuffix('.git')}", m[3], unquote(m[4] or "")) for m in found if m]
    else:
        reads = [read for template in corpus for read in wanted(template)]
    pinned = {t["repo"]: t["ref"] for t in corpus}
    refs, paths = collections.defaultdict(list), collections.defaultdict(set)
    for repo, ref, path in reads:
        for candidate in (pinned.get(repo), ref):
            if candidate and "{" not in candidate and not candidate.startswith("-") and candidate not in refs[repo]:
                refs[repo].append(candidate)
        paths[repo].add(path)
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        problems = [p for p in pool.map(lambda r: checkout(arguments.sources, r, refs[r], paths[r]), paths) if p]
    print(f"{len(paths) - len(problems)} of {len(paths)} repositories ready")
    print("\n".join(problems))


if __name__ == "__main__":
    main()
