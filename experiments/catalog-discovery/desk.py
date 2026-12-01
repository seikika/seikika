"""Capture the exact repository search or CLI output delivered in a discovery session."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time

def main():
    root = Path(os.environ["DISCOVERY_SESSION"])
    seat, command = sys.argv[1:]
    settings = json.loads((root / "sessions.json").read_text())[seat]
    ledger = root / "logs" / (seat + ".jsonl")
    count = len(ledger.read_text().splitlines())
    if count >= 8:
        raise SystemExit("The eight-call budget is exhausted.")
    env = os.environ.copy()
    env["PATH"] = str(root / settings["tools"]) + ":" + env["PATH"]
    start = time.monotonic()
    try:
        run = subprocess.run(["bash", "-o", "pipefail", "-c", command], cwd=settings["repo"],
                             env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                             timeout=45)
        output, code = run.stdout, run.returncode
    except subprocess.TimeoutExpired:
        output, code = "Command exceeded 45 seconds.", 124
    if len(output) > 7000:
        output = output[:6965] + "\n[7,000-character desk limit]\n"
    if not output:
        output = "(no output)\n"
    response = f"Exit {code}\n{output.rstrip()}\n"
    with ledger.open("a") as stream:
        print(json.dumps({"n":count+1,"command":command,"exit":code,"response":response,
                          "elapsedSeconds":round(time.monotonic()-start,3)}),file=stream)
    sys.stdout.write(response)

if __name__ == "__main__":
    main()
