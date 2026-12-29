#!/usr/bin/env python3
"""Lint prose with Vale, and fail when no writing profile covers the path.

    python3 scripts/check-writing.py [PATH...]      (mise run check:writing PATH...)

Vale exits 0 on a path that .vale.ini gives no profile, with "0 errors in 0 files", which reads as a
pass. Among several paths, one without a profile is only named, and it fails when none has one.
"""

import re
import subprocess
import sys


def main(argv):
    paths, uncovered, status = argv or ["."], [], 0
    for path in paths:
        vale = ["vale", "--no-global", "--config=.vale.ini", path]
        done = subprocess.run(vale, stdout=subprocess.PIPE, text=True, encoding="utf-8")
        if re.search(r"\bin 0 files\b", done.stdout):
            uncovered.append(path)
            continue
        print(done.stdout, end="", flush=True)
        status = max(status, done.returncode)
    if uncovered:
        print(f"check:writing: not checked, no profile in .vale.ini covers {', '.join(uncovered)}", file=sys.stderr)
    return 1 if len(uncovered) == len(paths) else status


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
