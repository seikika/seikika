#!/usr/bin/env python3
"""Free disk in a Cargo target directory without a rebuild of what is current.

Each edit to a crate links new test and binary executables under a new hash in `deps/`, and
starts a new incremental session; Cargo never deletes the old ones. Over a long session they fill
the disk (49 GB in one, 32 GB of it stale executables). This keeps the newest of each and removes
the rest. Libraries (`.rlib`, `.rmeta`, `.so`, `.d`) stay: a dependency's old hash can still be
current for another feature set. A removed file that was current is rebuilt by Cargo, which
checks that its outputs exist.

    python3 scripts/clean-target.py [--dry-run] [TARGET_DIR]   (default: target)
"""

from __future__ import annotations

import argparse
import os
import re
import shutil
import sys
from collections import defaultdict
from pathlib import Path

HASHED = re.compile(r"^(?P<name>.+)-(?P<hash>[0-9a-z]{13,16})$")


def size(path: Path) -> int:
    if path.is_dir():
        return sum(f.stat().st_size for f in path.rglob("*") if f.is_file() and not f.is_symlink())
    return path.stat().st_size


def stale(entries: list[Path]) -> list[Path]:
    """All but the newest of each name, where a name is the entry less its trailing hash."""
    groups: dict[str, list[Path]] = defaultdict(list)
    for p in entries:
        m = HASHED.match(p.name)
        if m:
            groups[m["name"]].append(p)
    out: list[Path] = []
    for paths in groups.values():
        paths.sort(key=lambda p: p.stat().st_mtime)
        out.extend(paths[:-1])
    return out


def candidates(target: Path) -> list[Path]:
    """Stale executables in each profile's `deps/` and stale sessions in its `incremental/`."""
    found: list[Path] = []
    for profile in sorted(p for p in target.glob("**/deps") if p.is_dir()):
        executables = [
            p
            for p in profile.iterdir()
            if p.is_file() and "." not in p.name and os.access(p, os.X_OK)
        ]
        found.extend(stale(executables))
        incremental = profile.parent / "incremental"
        if incremental.is_dir():
            found.extend(stale([p for p in incremental.iterdir() if p.is_dir()]))
    return found


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("target", nargs="?", default="target", type=Path)
    parser.add_argument("--dry-run", action="store_true", help="list what would go; delete nothing")
    args = parser.parse_args(argv)
    if not args.target.is_dir():
        print(f"{args.target}: no such directory", file=sys.stderr)
        return 2
    paths = candidates(args.target)
    freed = 0
    for p in paths:
        freed += size(p)
        if args.dry_run:
            print(p)
        elif p.is_dir():
            shutil.rmtree(p)
        else:
            p.unlink()
    verb = "would free" if args.dry_run else "freed"
    print(f"{verb} {freed / 1e9:.1f} GB in {len(paths)} stale outputs under {args.target}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
