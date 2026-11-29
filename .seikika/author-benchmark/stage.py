"""Copy the task standard into an isolated checkout without including study arms or calibration answers."""

import argparse
from pathlib import Path
import shutil


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    target = parser.parse_args().directory.resolve()
    root = Path(__file__).resolve().parents[2]
    files = [
        ".seikika/author-benchmark/seikika.yaml",
        ".seikika/author-benchmark/authoring.yaml",
        ".seikika/author-benchmark/recipe.json",
        ".seikika/author-benchmark/collect.py",
        ".seikika/author-benchmark/standards.test.yaml",
        ".seikika/author-benchmark/fixtures/proposals.ndjson",
        ".seikika/standards/benchmarks.yaml",
        ".agents/skills/author-benchmark/SKILL.md",
        "docs/design/benchmark-authoring.md",
    ]
    for name in files:
        dest = target / name
        if dest.exists() and dest.read_bytes() != (root / name).read_bytes():
            parser.error(f"Destination already has a different {name}")
    for name in files:
        dest = target / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(root / name, dest)


if __name__ == "__main__":
    main()
