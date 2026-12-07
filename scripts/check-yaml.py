#!/usr/bin/env python3
"""Check (or, with --write, apply) Yamark formatting on every tracked YAML file CI checks (D97).

The generated pnpm-lock.yaml and .github/workflows/release.yml, which `dist plan` owns (D98),
are excluded. One list for `mise run check:yaml`, scripts/check-generated.sh and CI, instead of a
shell substitution in each.

Yamark versions format differently, so the `yamark` on PATH must be the version
scripts/requirements-yamark.txt pins, which CI installs. `yamark` has no --version flag: the
version is read from the pip package that installed the executable, as this python3 sees it.
Exit status: Yamark's own (0, or 1 when a file is not formatted), or 2 when yamark is missing or
not the pinned version.
"""

import argparse
import importlib.metadata
from pathlib import Path
import re
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
EXCLUDED = (":!.github/workflows/release.yml", ":!pnpm-lock.yaml")
REQUIREMENTS = "scripts/requirements-yamark.txt"
INSTALL = f"python3 -m pip install --require-hashes -r {REQUIREMENTS}"


def tracked_yaml():
    out = subprocess.run(
        ["git", "ls-files", "-z", "*.yaml", "*.yml", *EXCLUDED],
        cwd=ROOT,
        check=True,
        capture_output=True,
    ).stdout
    return [path for path in out.decode().split("\0") if path]


def pinned_version(root=ROOT):
    """The `yamark==VERSION` pin in the requirements file CI installs from."""
    found = re.search(r"^yamark==(\S+)", (root / REQUIREMENTS).read_text(), re.M)
    if not found:
        raise SystemExit(f"check-yaml: {REQUIREMENTS} has no yamark== pin")
    return found.group(1)


def installed_version(executable, distributions=importlib.metadata.distributions):
    """The version of the yamark pip package that installed `executable`, or None."""
    target = Path(executable).resolve()
    for dist in distributions():
        if (dist.metadata["Name"] or "").lower() != "yamark":
            continue
        for file in dist.files or []:
            if Path(dist.locate_file(file)).resolve() == target:
                return dist.version
    return None


def version_problem(executable, installed, pinned):
    """Why this yamark cannot check the files, or None when it is the pinned version."""
    if executable is None:
        return f"yamark is not on PATH; install the pinned {pinned}: {INSTALL}"
    if installed is None:
        return (
            f"cannot tell which yamark {executable} is (no pip package this python3 sees "
            f"installed it); install the pinned {pinned} and put it first on PATH: {INSTALL}"
        )
    if installed != pinned:
        return f"yamark {installed} at {executable}, but CI pins {pinned}: {INSTALL}"
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument(
        "--write", action="store_true", help="format the files in place"
    )
    args = parser.parse_args()
    executable = shutil.which("yamark")
    installed = installed_version(executable) if executable else None
    problem = version_problem(executable, installed, pinned_version())
    if problem:
        print(f"check-yaml: {problem}", file=sys.stderr)
        return 2
    files = tracked_yaml()
    command = [executable, "format", *([] if args.write else ["--check"]), *files]
    return subprocess.run(command, cwd=ROOT, check=False).returncode


if __name__ == "__main__":
    sys.exit(main())
