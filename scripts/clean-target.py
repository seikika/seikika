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
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

# With less free than LOW_GB, the outputs of one more edit may not fit. With less than NEEDED_GB, a
# build fails with "linking with cc failed", and says only later that the disk is full.
LOW_GB = 10
NEEDED_GB = 2
HASHED = re.compile(r"^(?P<name>.+)-(?P<hash>[0-9a-z]{13,16})$")


def modified_and_size(path: Path) -> tuple[float, int]:
    """Zeros for a file that another build or clean-up removed after it was listed."""
    try:
        found = path.stat()
    except FileNotFoundError:
        return 0, 0
    return found.st_mtime, found.st_size


def size(path: Path) -> int:
    if path.is_dir():
        return sum(modified_and_size(f)[1] for f in path.rglob("*") if f.is_file() and not f.is_symlink())
    return modified_and_size(path)[1]


def origins(profile: Path) -> dict[str, tuple[str, ...]]:
    """The package and target of each hash. A program and its unit tests share a name, and so do
    tests of one name in two packages, but neither replaces the other."""
    found = {}
    for unit in (profile / ".fingerprint").glob("*"):
        m = HASHED.match(unit.name)
        if m:
            found[m["hash"]] = (m["name"], *sorted(p.stem for p in unit.glob("*.json")))
    return found


def stale(entries: list[Path], origin: dict[str, tuple[str, ...]]) -> list[Path]:
    """All but the newest of each target, or of each name where Cargo's records do not say."""
    groups: dict[tuple[str, tuple[str, ...]], list[Path]] = defaultdict(list)
    for p in entries:
        m = HASHED.match(p.name)
        if m:
            groups[m["name"], origin.get(m["hash"], ())].append(p)
    out: list[Path] = []
    for paths in groups.values():
        paths.sort(key=lambda p: modified_and_size(p)[0])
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
        found.extend(stale(executables, origins(profile.parent)))
        incremental = profile.parent / "incremental"
        if incremental.is_dir():
            found.extend(stale([p for p in incremental.iterdir() if p.is_dir()], {}))
    return found


def free_gb(target: Path) -> float:
    return shutil.disk_usage(target if target.is_dir() else ".").free / 1e9


def cargo_runs() -> bool:
    """Whether some Cargo is running, or may be. It could be about to start a test removed here."""
    try:
        listed = subprocess.run(["ps", "-A", "-o", "comm="], capture_output=True, text=True, check=True)
    except (OSError, subprocess.CalledProcessError):
        return True
    return any(Path(line.strip()).name == "cargo" for line in listed.stdout.splitlines())


def make_room(target: Path) -> int:
    """Clean only when the disk is nearly full. Say so and fail when that is not enough."""
    if free_gb(target) >= LOW_GB:
        return 0
    if cargo_runs():
        print("clean-target: little disk is left, but Cargo may be running, so nothing was removed", file=sys.stderr)
    elif target.is_dir():
        clean(target, dry_run=False)
    left = free_gb(target)
    if left >= NEEDED_GB:
        return 0
    print(
        f"clean-target: {left:.1f} GB free, which is too little to build safely (under {NEEDED_GB} GB). Free some first, "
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
            try:
                shutil.rmtree(p)
            except FileNotFoundError:
                pass  # another clean-up is removing it too
        else:
            p.unlink(missing_ok=True)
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
