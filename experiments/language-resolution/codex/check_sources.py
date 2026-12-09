"""E6 bar B1: every `source` in a profile names a file that exists in the checkout.

    python3 check_sources.py PROFILES CHECKOUT

A source is a path relative to the checkout, optionally followed by `#section` (a heading's
GitHub anchor, which must exist) or `:line` (which must be in range).
Every `exclude` entry must carry one too, and every `review.checklists` entry is checked the
same way. Duplicate headings' `-1` anchors are not supported. Prints each source with ok or MISSING, and exits 1
if any is missing or any exclusion has none.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

import yaml


def sources(node, where=""):
    if isinstance(node, dict):
        for k, v in node.items():
            if k == "source":
                yield where, v
            elif k == "checklists":
                for i, c in enumerate(v):
                    yield f"{where}/checklists[{i}]", c
            else:
                yield from sources(v, f"{where}/{k}")
    elif isinstance(node, list):
        for i, v in enumerate(node):
            yield from sources(v, f"{where}[{i}]")


def slug(heading: str) -> str:
    """GitHub's anchor for a Markdown heading."""
    text = re.sub(r"[^\w\- ]", "", heading.strip().lower())
    return text.replace(" ", "-")


def resolves(checkout: Path, src: str) -> bool:
    """The file exists, and so does its `#section` heading or `:line`."""
    path, _, anchor = src.partition("#")
    path, _, line = path.partition(":")
    f = checkout / path
    if not f.exists():
        return False
    if line:
        return 1 <= int(line) <= len(f.read_text().splitlines())
    if anchor:
        # Headings outside code fences; a closing run of `#` is not part of the heading.
        prose = re.sub(r"(?ms)^```.*?^```", "", f.read_text())
        headings = [h.rstrip("# ") for h in re.findall(r"(?m)^#+ (.+)$", prose)]
        return anchor in {slug(h) for h in headings}
    return True


def main() -> None:
    profiles, checkout = Path(sys.argv[1]), Path(sys.argv[2])
    prof = yaml.safe_load(profiles.read_text())
    bad = 0
    found = list(sources(prof))
    for where, src in found:
        ok = resolves(checkout, src)
        bad += not ok
        print(f"{'ok     ' if ok else 'MISSING'} {src}  ({where})")
    for i, e in enumerate(prof.get("exclude", [])):
        if not e.get("source"):
            bad += 1
            print(f"NOSRC   exclude[{i}]")
    print(f"{len(found)} sources, {bad} problems")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
