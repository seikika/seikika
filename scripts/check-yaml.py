#!/usr/bin/env python3
"""Check (or, with --write, apply) Yamark formatting on every tracked YAML file CI checks (D97).

The generated pnpm-lock.yaml and .github/workflows/release.yml, which `dist plan` owns (D98),
are excluded. One list for `mise run check:yaml`, scripts/check-generated.sh and CI, instead of a
shell substitution in each.

Yamark versions format differently, so the `yamark` on PATH must be the version
scripts/requirements-yamark.txt pins, which CI installs. `yamark` has no --version flag: the
version is read from the pip package that installed the executable, as this python3 sees it.
Exit status: Yamark's own (0, or 1 when a file is not formatted), 2 for missing or wrong-version
Yamark, or 3 when a tracked YAML file is missing from the checkout.

Yamark 0.6.1's format is not idempotent: a quoted value in a flow mapping it expands keeps its
quotes until a second pass drops them (#451). So --write formats until --check passes, at most
PASSES times.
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
PASSES = 3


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


def write_until_stable(executable, files, run, passes=PASSES):
    """Format `files` until `yamark format --check` passes; return the last check's status.

    `run(argv)` runs one yamark command and returns its exit status.
    """
    status = 1
    for attempt in range(1, passes + 1):
        run([executable, "format", *files])
        status = run([executable, "format", "--check", *files])
        if status == 0:
            print(f"check-yaml: formatted {len(files)} files ({attempt} pass(es))")
            return 0
    print(
        f"check-yaml: yamark format still changes files after {passes} passes; "
        "report the input upstream and format the file by hand",
        file=sys.stderr,
    )
    return status


def run_yamark(argv):
    return subprocess.run(argv, cwd=ROOT, check=False).returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument(
        "--write", action="store_true", help="format the files in place"
    )
    args = parser.parse_args()
    files = tracked_yaml()
    missing = [file for file in files if not (ROOT / file).is_file()]
    if missing:
        print("check-yaml: tracked YAML files are missing; stage the deletion or rename:", file=sys.stderr)
        for file in missing:
            print(f"  {file}", file=sys.stderr)
        return 3
    executable = shutil.which("yamark")
    installed = installed_version(executable) if executable else None
    problem = version_problem(executable, installed, pinned_version())
    if problem:
        print(f"check-yaml: {problem}", file=sys.stderr)
        return 2
    if args.write:
        return write_until_stable(executable, files, run_yamark)
    return run_yamark([executable, "format", "--check", *files])


if __name__ == "__main__":
    sys.exit(main())
