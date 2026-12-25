#!/usr/bin/env python3
"""Log every shell command that the agents' runtime starts on the host, until stopped.

    hostlog.py OUT

Round 1 could not see work outside the container. The runtime runs each Bash tool call as a shell
whose arguments hold the whole command, so this looks at /proc twenty times a second and writes each
such command once, as one JSON object per line. A command shorter than the gap between two looks can be missed.
"""

import json
import pathlib
import re
import sys
import time

GAP = 0.05
# The runtime wraps a command as: … && eval 'COMMAND' && pwd -P … Without a match, all of it is kept.
WRAPPED = re.compile(r".*&& eval '(.*)'(?: < /dev/null)? && pwd -P", re.DOTALL)


def unwrapped(argument):
    match = WRAPPED.match(argument)
    return match[1].replace("'\"'\"'", "'") if match else argument


def shells():
    for proc in pathlib.Path("/proc").iterdir():
        if not proc.name.isdigit():
            continue
        try:
            args = (proc / "cmdline").read_bytes().decode(errors="replace").split("\0")
            started = (proc / "stat").read_text().rsplit(")", 1)[1].split()[19]
        except OSError:
            continue
        if args[0].endswith("sh") and any("eval " in a for a in args[1:4]):
            yield (
                (proc.name, started),
                unwrapped(next(a for a in args[1:4] if "eval " in a)),
            )


def main():
    seen = {key for key, _ in shells()}
    with open(sys.argv[1], "a") as out:
        while True:
            for key, command in shells():
                if key not in seen:
                    seen.add(key)
                    out.write(
                        json.dumps({"time": round(time.time()), "command": command})
                        + "\n"
                    )
                    out.flush()
            time.sleep(GAP)


if __name__ == "__main__":
    main()
