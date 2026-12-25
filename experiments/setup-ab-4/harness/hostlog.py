#!/usr/bin/env python3
"""Log every process that the agents' runtime starts on the host, until stopped.

    hostlog.py OUT RUNTIME_PID

Round 3 looked for shells whose arguments hold `eval`, and missed four calls. This logs each direct child of the
runtime's process instead, whatever it looks like, and still looks for those shells anywhere. It looks at /proc twenty
times a second and writes each process once per command line, as one JSON object per line. A process that lives for less
than the gap between two looks can be missed.
"""

import json
import pathlib
import re
import sys
import time

GAP = 0.05
# The runtime wraps a command as: … && eval 'COMMAND' && pwd -P … Without a match, all of it is kept.
WRAPPED = re.compile(r".*&& eval '(.*)'(?: < /dev/null)? && pwd -P", re.DOTALL)


def unwrapped(arguments):
    for argument in arguments:
        match = WRAPPED.match(argument)
        if match:
            return match[1].replace("'\"'\"'", "'")
    return " ".join(arguments).strip()


def started_by(runtime):
    for proc in pathlib.Path("/proc").iterdir():
        if not proc.name.isdigit():
            continue
        try:
            args = (proc / "cmdline").read_bytes().decode(errors="replace").split("\0")
            stat = (proc / "stat").read_text().rsplit(")", 1)[1].split()
        except OSError:
            continue
        shell = args[0].endswith("sh") and any("eval " in a for a in args[1:4])
        if args[0] and (shell or stat[1] == runtime):
            # A child that has not yet replaced its image shows the runtime's own arguments first.
            yield (proc.name, stat[19], hash(tuple(args))), args


def main():
    out_path, runtime = sys.argv[1:]
    own = (
        (pathlib.Path("/proc") / runtime / "cmdline").read_bytes().decode().split("\0")
    )
    seen = {key for key, _ in started_by(runtime)}
    with open(out_path, "a") as out:
        while True:
            for key, args in started_by(runtime):
                if key not in seen:
                    seen.add(key)
                    if args != own:
                        line = {"time": round(time.time()), "command": unwrapped(args)}
                        out.write(json.dumps(line) + "\n")
                        out.flush()
            time.sleep(GAP)


if __name__ == "__main__":
    main()
