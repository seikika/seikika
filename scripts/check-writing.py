#!/usr/bin/env python3
"""Lint prose with Vale, and fail when no writing profile covers the path.

    python3 scripts/check-writing.py [PATH]      (mise run check:writing PATH)

Vale exits 0 on a path that .vale.ini gives no profile, with "0 errors in 0 files", which reads as a
pass. Exits with Vale's own status otherwise.
"""

import re
import subprocess
import sys


def main(argv):
    path = argv[0] if argv else "."
    vale = ["vale", "--no-global", "--config=.vale.ini", path]
    done = subprocess.run(vale, stdout=subprocess.PIPE, text=True, encoding="utf-8")
    print(done.stdout, end="")
    if re.search(r"\bin 0 files\b", done.stdout):
        print(
            f"check:writing: no profile in .vale.ini covers {path}, so nothing was checked",
            file=sys.stderr,
        )
        return 1
    return done.returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
