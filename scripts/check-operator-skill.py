"""Check the optional operator entry point and command discovery without installing a harness."""

import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from functools import cache


@cache
def help_text(command):
    text = subprocess.check_output([binary, *command, "--help"], text=True)
    if f"Usage: {' '.join(('seikika', *command))}" not in text:
        sys.exit(f"Missing usage for {command}")
    return text


def check_route(directory):
    entries = sorted(directory.glob("*/SKILL.md"))
    entry = directory / "seikika/SKILL.md"
    if entries != [entry]:
        sys.exit(f"Expected one operator skill at {entry}, found {entries}")
    body = entry.read_text()
    for guide in ("build", "review"):
        path = f"references/{guide}.md"
        if f"]({path})" not in body or not (entry.parent / path).read_text().strip():
            sys.exit(f"Missing operator route to {path}")
    if "```sh\nseikika --help\nseikika validate .seikika\n```" not in body:
        sys.exit("Missing portal validation example")


def check_example():
    source = Path("examples/standards-playground/seikika.yaml")
    with tempfile.TemporaryDirectory() as root:
        portal = Path(root) / ".seikika"
        portal.mkdir()
        manifest = portal / "seikika.yaml"
        manifest.write_text(source.read_text())
        command = [binary, "validate", ".seikika"]
        subprocess.run(command, cwd=root, check=True)
        manifest.write_text("portal: [")
        broken = subprocess.run(command, cwd=root, text=True, capture_output=True)
        if broken.returncode != 2 or "not valid YAML or JSON" not in broken.stderr:
            sys.exit(f"Expected a YAML diagnostic, got {broken.stderr}")


def check_discovery():
    records = subprocess.check_output([binary, "describe"], text=True)
    commands = [r["data"]["name"].split() for line in records.splitlines()
                if (r := json.loads(line))["kind"] == "command"]
    if not commands:
        sys.exit("Empty CLI catalog")
    for command in commands:
        parent = ()
        for word in command:
            if not re.search(rf"^  {re.escape(word)}\s", help_text(parent), re.MULTILINE):
                sys.exit(f"{word} missing from help for {parent}")
            parent += (word,)
        help_text(parent)
    print(f"Checked help paths for {len(commands)} commands")


if __name__ == "__main__":
    binary = Path(sys.argv[1]).resolve()
    check_route(Path("plugins/seikika-operator/skills"))
    check_example()
    check_discovery()
