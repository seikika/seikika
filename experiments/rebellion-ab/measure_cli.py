#!/usr/bin/env python3
"""Trial CLI shim. Forward each byte to its original stream and log only invocation metadata."""
import json
import os
from pathlib import Path
import selectors
import signal
import subprocess
import sys
import time


def append(path, record):
    with path.open("a") as sink:
        sink.write(json.dumps(record, separators=(",", ":")) + "\n")


def command_label(argv):
    # Do not retain user-provided text, references, scope, or unknown command arguments.
    known = {"report", "validate", "rebellion", "describe", "test", "explain", "score",
             "doctor", "--help", "--version", "-h", "-V"}
    label = [argv[0] if argv and argv[0] in known else "other"]
    if label == ["rebellion"]:
        # Clap accepts --portal before or after the verb. Its value can look like a verb.
        rest = iter(argv[1:])
        for arg in rest:
            if arg == "--portal":
                next(rest, None)
            elif arg.startswith("--portal="):
                continue
            elif arg in {"file", "reject", "respond", "identity", "digest", "list", "show", "assignments"}:
                label.append(arg)
                break
            elif not arg.startswith("-"):
                break
    if label[0] != "--help" and any(arg in {"--help", "-h"} for arg in argv):
        label.append("--help")
    return label


def main():
    tools = Path(__file__).resolve().parent
    label = command_label(sys.argv[1:])
    append(tools / "commands.jsonl", label)
    environment = {**os.environ, "PATH": str(tools) + os.pathsep + os.environ["PATH"]}
    began = time.monotonic_ns()
    counts = {"stdoutBytes": 0, "stderrBytes": 0}
    child = subprocess.Popen([tools / "seikika-bin", *sys.argv[1:]], stdout=subprocess.PIPE,
                             stderr=subprocess.PIPE, env=environment)
    try:
        with selectors.DefaultSelector() as streams:
            streams.register(child.stdout, selectors.EVENT_READ, (1, "stdoutBytes"))
            streams.register(child.stderr, selectors.EVENT_READ, (2, "stderrBytes"))
            while streams.get_map():
                for key, _ in streams.select():
                    fd, counter = key.data
                    chunk = os.read(key.fd, 65536)
                    if not chunk:
                        streams.unregister(key.fileobj)
                        key.fileobj.close()
                        continue
                    counts[counter] += len(chunk)
                    try:
                        while chunk:
                            chunk = chunk[os.write(fd, chunk):]
                    except BrokenPipeError:
                        # The downstream reader closed this stream (e.g. head). Propagate that to
                        # the child by closing its reader, allowing its own broken-pipe behavior.
                        streams.unregister(key.fileobj)
                        key.fileobj.close()
        code = child.wait()
    finally:
        if child.poll() is None:
            child.kill()
            child.wait()
        child.stdout.close()
        child.stderr.close()
        append(tools / "command-costs.jsonl", {"command": label, **counts, "returnCode": child.returncode,
                                               "elapsedMs": round((time.monotonic_ns() - began) / 1e6, 3)})
    if code < 0:
        sig = -code
        if sig not in {signal.SIGKILL, signal.SIGSTOP}:
            signal.signal(sig, signal.SIG_DFL)
        os.kill(os.getpid(), sig)
    return code


if __name__ == "__main__":
    sys.exit(main())
