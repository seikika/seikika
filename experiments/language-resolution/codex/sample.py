"""E6's sample, as registered in README.md: seed 6, two files per top-level directory that has
at least two tracked non-binary files, then uniform draws from the rest until there are 32.

    python3 sample.py CHECKOUT > sample.txt
"""

from __future__ import annotations

import random
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from linguist import tracked


def text(root: Path, path: str) -> bool:
    with open(root / path, "rb") as f:
        return b"\0" not in f.read(8000)


def main() -> None:
    root = Path(sys.argv[1])
    files = sorted(p for p in tracked(root) if text(root, p))
    rng = random.Random(6)
    by_dir: dict[str, list[str]] = defaultdict(list)
    for p in files:
        if "/" in p:
            by_dir[p.split("/")[0]].append(p)
    chosen: list[str] = []
    for d in sorted(by_dir):
        if len(by_dir[d]) >= 2:
            chosen += rng.sample(by_dir[d], 2)
    if len(chosen) > 32:
        sys.exit("more than 16 top-level directories: the registered rule doesn't fit")
    rest = [p for p in files if p not in set(chosen)]
    chosen += rng.sample(rest, 32 - len(chosen))
    print("\n".join(chosen))


if __name__ == "__main__":
    main()
