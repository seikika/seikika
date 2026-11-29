#!/usr/local/bin/python3
"""Forward the CLI verbatim; mark observed checks in the outer tool capture."""

import json
import os
import subprocess
import sys

args = sys.argv[1:]
executable = "/opt/tools/seikika"
if args[:2] != ["skills", "check"]:
    os.execv(executable, [executable, *args])
result = subprocess.run([executable, *args], capture_output=True)
sys.stdout.buffer.write(result.stdout)
sys.stderr.buffer.write(result.stderr)
try:
    data = json.loads(result.stdout)
except (ValueError, UnicodeError):
    data = {}
marker = dict(
    args=args,
    exitCode=result.returncode,
    entity=data.get("entity") if isinstance(data, dict) else None,
    findings=len(data["findings"])
    if isinstance(data, dict) and isinstance(data.get("findings"), list)
    else None,
    level=data.get("level") if isinstance(data, dict) else None,
)
print("\nAUTHOR_STUDY_CLI " + json.dumps(marker), file=sys.stderr)
sys.exit(result.returncode)
