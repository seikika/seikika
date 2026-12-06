"""Render the get skill's CLI reference from the binary's public help."""

import argparse
import difflib
from pathlib import Path
import subprocess
import sys


root = Path(__file__).resolve().parent.parent
skill = root / "plugins/seikika-operator/skills/get/SKILL.md"
heading = "\n## Command reference\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--check", action="store_true", help="fail if the installed skill differs")
    args = parser.parse_args()
    body = skill.read_text(encoding="utf-8")
    authored, marker, _ = body.partition(heading)
    if not marker or body.count(heading) != 1:
        raise SystemExit(f"{skill}: expected one Command reference section at the end")
    # Clap help can show current environment values for flags, including the access token.
    help_text = subprocess.check_output(
        [str(args.binary.resolve()), "get", "--help"], env={}, text=True, encoding="utf-8"
    ).rstrip()
    rendered = f"{authored}{heading}\nGenerated from `seikika get --help`.\n\n```text\n{help_text}\n```\n"
    if not args.check:
        sys.stdout.write(rendered)
    elif body != rendered:
        sys.stderr.writelines(difflib.unified_diff(
            body.splitlines(keepends=True), rendered.splitlines(keepends=True),
            str(skill.relative_to(root)), "generated from seikika get --help",
        ))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
