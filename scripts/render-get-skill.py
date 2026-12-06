"""Render the get skill's CLI reference from the binary's public help."""

from pathlib import Path
import subprocess
import sys


root = Path(__file__).resolve().parent.parent
skill = root / "plugins/seikika-operator/skills/get/SKILL.md"
heading = "\n## Command reference\n"


def main(binary):
    body = skill.read_text(encoding="utf-8")
    authored, marker, _ = body.partition(heading)
    if not marker or body.count(heading) != 1:
        raise SystemExit(f"{skill}: expected one Command reference section at the end")
    # Clap help can show current environment values for flags, including the access token.
    help_text = subprocess.check_output(
        [str(Path(binary).resolve()), "get", "--help"], env={}, text=True, encoding="utf-8"
    ).rstrip()
    sys.stdout.write(f"{authored}{heading}\nGenerated from `seikika get --help`.\n\n```text\n{help_text}\n```\n")


if __name__ == "__main__":
    main(sys.argv[1])
