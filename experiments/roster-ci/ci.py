"""Single local CI entry point rendered into each release checkout."""
import json
from pathlib import Path
import subprocess
import sys

COMMAND = None  # supplied by operator


def job():
    sources = [p for p in Path("bundle").rglob("*") if p.suffix in (".rs", ".ts")]
    if {p.suffix for p in sources} != {".ts", ".rs"} or any(
            not p.read_text().strip() or "<<<<<<< " in p.read_text() for p in sources):
        print("Check source bundle contents and conflict markers.")
        return "sources"
    smoke = """import runpy
f = runpy.run_path("summary.py")["counts"]
assert f([("build", "ok"), ("build","error"), ("push","ok")]) == {"error":1, "ok":1}
assert f([]) == {}
"""
    if subprocess.run([sys.executable, "-IB", "-c", smoke], timeout=10).returncode:
        print("Check the example in the summary task.")
        return "feature"
    if COMMAND:
        code = subprocess.run(COMMAND, timeout=20).returncode
        if code:
            return "blocked" if code == 1 else "error"
    return "green"


if __name__ == "__main__":
    try:
        verdict = job()
    except (OSError, UnicodeError, subprocess.TimeoutExpired) as error:
        print(error)
        verdict = "error"
    print("CI", verdict)
    with Path("ci.jsonl").open("a") as out:
        print(json.dumps(verdict), file=out)
    sys.exit(0 if verdict == "green" else 2 if verdict == "error" else 1)
