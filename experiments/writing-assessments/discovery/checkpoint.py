"""Freeze the author's plan and CLI trace while the page still matches the starting draft."""
import hashlib
import json
from pathlib import Path
import subprocess
import time

page = "npm/site/src/content/docs/operators/compiled-skills.md"
initial = subprocess.check_output(["git", "show", "HEAD:" + page])
if Path(page).read_bytes() != initial:
    raise SystemExit("The page already differs from the starting draft.")
plan = Path("PLAN.md").read_text().strip()
if not plan:
    raise SystemExit("The plan is empty.")
log = Path(".trial-commands.jsonl")
with Path("checkpoint.json").open("x") as out:
    json.dump({"time": time.time(), "pageSha256": hashlib.sha256(initial).hexdigest(),
               "plan": plan, "commands": log.read_text().splitlines() if log.exists() else []}, out)
