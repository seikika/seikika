"""Build a file-size coverage roster from the Git index at checkout root."""

import argparse
import json
from pathlib import Path
import subprocess


def roster(name, paths):
    if subprocess.check_output(["git", "rev-parse", "--show-prefix"]) != b"\n":
        raise SystemExit("Run from the checkout root with file-size root set to .")
    raw = subprocess.check_output(["git", "ls-files", "--cached", "-z", "--", *paths])
    files = sorted(set(raw.decode("utf-8").split("\0")) - {""})
    if not files:
        raise SystemExit("No tracked files matched the inventory policy")
    return {"subjects": [f"{name}:{path}" for path in files]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--name", default="file-size")
    parser.add_argument("--check", type=Path)
    parser.add_argument(
        "paths", nargs="+", help="Git pathspecs defining required files"
    )
    args = parser.parse_args()
    expected = roster(args.name, args.paths)
    if args.check:
        if json.loads(args.check.read_text()) != expected:
            raise SystemExit(f"Stale inventory in {args.check}")
    else:
        print(json.dumps(expected, indent=2))
