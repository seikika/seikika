#!/usr/bin/env python3
"""Check (or, with --write, apply) Yamark formatting on every tracked YAML file CI checks (D97).

The generated pnpm-lock.yaml and .github/workflows/release.yml, which `dist plan` owns (D98),
are excluded. One list for `mise run check:yaml` and CI, instead of a shell substitution in each.
"""

import argparse
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
EXCLUDED = (":!.github/workflows/release.yml", ":!pnpm-lock.yaml")


def tracked_yaml():
    out = subprocess.run(
        ["git", "ls-files", "-z", "*.yaml", "*.yml", *EXCLUDED],
        cwd=ROOT, check=True, capture_output=True,
    ).stdout
    return [path for path in out.decode().split("\0") if path]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="format the files in place")
    args = parser.parse_args()
    files = tracked_yaml()
    command = ["yamark", "format", *([] if args.write else ["--check"]), *files]
    return subprocess.run(command, cwd=ROOT, check=False).returncode


if __name__ == "__main__":
    sys.exit(main())
