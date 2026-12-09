#!/usr/bin/env python3
"""Read-only evidence view. Operator provisions the private per-run ledger separately."""
import fcntl
import json
from pathlib import Path
import sys
import time

root = Path("/tmp/s275round")
key, case, item = sys.argv[1:]
arm = json.loads((root / "assignment.json").read_text())[key]
if case not in ("A", "B", "C") or item not in ("workflow", "diff", "ci", "before", "after"):
    raise SystemExit("Unknown case or item")
log = root / "logs" / (key + ".jsonl")
body = json.loads((root / case / (arm + ".json")).read_text())[item]
reply = body if len(body) <= 7900 else body[:7900] + "\n[desk limit]"
if not reply.endswith("\n"):
    reply += "\n"
entry = {"t_ns": time.time_ns(), "case": case, "item": item, "response": reply, "characters": len(reply)}
with log.open("a+") as stream:
    fcntl.flock(stream, fcntl.LOCK_EX)
    stream.seek(0)
    if len(stream.readlines()) >= 18:
        raise SystemExit("Request budget exhausted")
    print(json.dumps(entry), file=stream)
    stream.flush()
sys.stdout.write(reply)
