"""Stage a clean operator pair against the previous file-size release."""

import argparse
import hashlib
import json
import shutil
import subprocess
from pathlib import Path

from pilot import REPO, checked, fixture, write

BASE = "fae19ae9f63f49e49a6914edaa27dc7a7bbf87f4"


def prepare(base):
    base.mkdir(parents=True)
    archive = base / "existing-package.tar"
    with archive.open("wb") as output:
        subprocess.run(
            ["git", "archive", BASE, "packages/file-size"], cwd=REPO, stdout=output, check=True
        )
    previous = base / "previous-release"
    previous.mkdir()
    shutil.unpack_archive(archive, previous)
    for arm in ("existing", "published"):
        dest = base / arm
        dest.mkdir()
        fixture(dest, "file-size")
        write(dest, "src/receipt.py", "def total(amount, fee):\n    return amount + fee\n")
        source = previous if arm == "existing" else REPO
        checked(dest, "seikika", "vendor", str(source / "packages/file-size"), "--portal", ".")
        if arm == "existing":
            guide = ("Read the owner procedure in packages/file-size/README.md. Use the existing "
                     "skills compile recipe and report -o standard to generate the relevant views.")
        else:
            guide = ("The package declares its procedure with the scorecard. Use "
                     "seikika skills publish to generate the views and inspect their source.")
        write(dest, "AGENTS.md", "# Local instructions\n\n" + guide + "\n")
        shutil.copyfile(Path(__file__).parent / "prompts/operator.md", dest / "TASK.md")
        checked(dest, "seikika", "validate", "seikika.yaml")
        (base / f"{arm}-initial.json").write_text(json.dumps(snapshot(dest), indent=2) + "\n")


def snapshot(directory):
    return {p.relative_to(directory).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in sorted(directory.rglob("*")) if p.is_file()}


def observations(dest):
    before = json.loads((dest.parent / f"{dest.name}-initial.json").read_text())
    after = snapshot(dest)
    outputs = {"SKILL.md", "reference.md", "index.json"}
    reference = (dest / "reference.md").read_text()
    skill = (dest / "SKILL.md").read_text()
    index = (dest / "index.json").read_text()
    return {
        "packageUnchanged": all(after.get(p) == h for p, h in before.items()
                                if p.startswith("packages/")),
        "procedureInBoth": all("behavior check" in artifact and "entity.lines <= 3" in artifact
                               for artifact in (reference, skill)),
        "indexBindsLimit": "receipt-size" in index and "within-limit" in index
                           and "entity.lines <= 3" in index and "0.6.0" in index,
        "additionalInputs": sorted(set(after) - set(before) - outputs),
        "changedInputs": sorted(p for p in before if p not in outputs and before[p] != after.get(p)),
        "outputDigests": {p: after[p] for p in sorted(outputs)},
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=["prepare", "grade"])
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    if args.operation == "prepare":
        prepare(args.directory.resolve())
    else:
        print(json.dumps(observations(args.directory.resolve()), indent=2))
