#!/usr/bin/env python3
"""Free disk in a Cargo target directory without a rebuild of what is current.

Each edit to a crate links new test and binary executables under a new hash in `deps/`, and
starts a new incremental session; Cargo never deletes the old ones. Over a long session they fill
the disk (49 GB in one, 32 GB of it stale executables). This keeps the newest of each and removes
the rest. Libraries (`.rlib`, `.rmeta`, `.so`, `.d`) stay: a dependency's old hash can still be
current for another feature set. A removed file that was current is rebuilt by Cargo, which
checks that its outputs exist.

    python3 scripts/clean-target.py [--dry-run] [TARGET_DIR]   (default: target)
    python3 scripts/clean-target.py --when-low                 before a build: does nothing while
                                                               there is room, and fails without it
"""

from __future__ import annotations

import argparse
import os
import re
import shutil
import sys
from collections import defaultdict
from pathlib import Path

# With less free than LOW_GB, the outputs of one more edit may not fit. With less than NEEDED_GB, a
# build fails with "linking with cc failed", and says only later that the disk is full.
LOW_GB = 10
NEEDED_GB = 2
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


def free_gb(target: Path) -> float:
    return shutil.disk_usage(target if target.is_dir() else ".").free / 1e9


def cargo_runs(proc: Path = Path("/proc")) -> bool:
    """Whether some Cargo is running. It may be about to start a test that looks stale here."""
    for name in proc.glob("[0-9]*/comm"):
        try:
            if name.read_text().strip() == "cargo":
                return True
        except OSError:  # it ended
            continue
    return False


def make_room(target: Path) -> int:
    """Clean only when the disk is nearly full. Say so and fail when that is not enough."""
    if free_gb(target) >= LOW_GB:
        return 0
    if cargo_runs():
        print("clean-target: little disk is left, but Cargo is running, so nothing was removed", file=sys.stderr)
    elif target.is_dir():
        clean(target, dry_run=False)
    left = free_gb(target)
    if left >= NEEDED_GB:
        return 0
    print(
        f"clean-target: {left:.1f} GB free, and a build needs at least {NEEDED_GB}. Free some first, "
        f"for example with `cargo clean`, which makes the next build a full one.",
        file=sys.stderr,
    )
    return 1


def clean(target: Path, dry_run: bool) -> None:
    paths = candidates(target)
    freed = 0
    for p in paths:
        freed += size(p)
        if dry_run:
            print(p)
        elif p.is_dir():
            shutil.rmtree(p)
        else:
            p.unlink()
    verb = "would free" if dry_run else "freed"
    print(f"{verb} {freed / 1e9:.1f} GB in {len(paths)} stale outputs under {target}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("target", nargs="?", default=os.environ.get("CARGO_TARGET_DIR") or "target", type=Path)
    parser.add_argument("--dry-run", action="store_true", help="list what would go; delete nothing")
    parser.add_argument("--when-low", action="store_true", help="clean only when the disk is nearly full")
    args = parser.parse_args(argv)
    if args.when_low:
        return make_room(args.target)
    if not args.target.is_dir():
        print(f"{args.target}: no such directory", file=sys.stderr)
        return 2
    clean(args.target, args.dry_run)
    return 0


if __name__ == "__main__":
    sys.exit(main())
