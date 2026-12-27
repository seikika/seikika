"""Print the Git-based roster, or check Ruff's native selection from the checkout root."""

import argparse
import json
import os
import subprocess
import sys


def check_ruff(paths):
    # The maintainer job passes explicit paths after -- and reads Ruff's repository config.
    # With no arguments Ruff would walk the current directory.
    if not paths:
        return
    command = ["ruff", "check", "--show-files", "--"]
    if any(b"\n" in path for path in paths):
        # Ruff prints one path per line. Separate the arguments when a filename contains a newline.
        missing = [
            path for path in paths
            if subprocess.check_output([*command, path]).rstrip(b"\n") != os.path.abspath(path)
        ]
    else:
        selected = set(subprocess.check_output([*command, *paths]).split(b"\n"))
        missing = [path for path in paths if os.path.abspath(path) not in selected]
    for path in missing:
        print(f"Ruff did not select enrolled file {os.fsdecode(path)!r}", file=sys.stderr)
    if missing:
        sys.exit(1)


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--check-ruff", action="store_true", help="fail if Ruff omits an enrolled file")
args = parser.parse_args()
tracked = subprocess.check_output(
    ["git", "ls-files", "-z", "--cached", "--", "*.py", ":(top,exclude)experiments/**"]
)
paths = [path for path in tracked.split(b"\0") if path]
if args.check_ruff:
    check_ruff(paths)
else:
    subjects = ["maintainer-python:" + path.decode() for path in paths]
    tracked = {"prefix": "maintainer-python:", "include": ["**/*.py"], "exclude": ["experiments/**"]}
    print(json.dumps({"subjects": subjects, "tracked": tracked}, indent=2))
