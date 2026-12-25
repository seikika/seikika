"""Check the standalone Lean models against the pinned standard library."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile


def check(output, write):
    env = dict(os.environ, LEAN_PATH=str(output))
    for module in ("Intervals", "Decisions", "Rollup", "Ratchet", "Policy"):
        subprocess.run(["lean", "-DwarningAsError=true", "-o", output / (module + ".olean"),
                        module + ".lean"], env=env, check=True)

    # Check the checked-in vectors even when only the proof target runs.
    rows = subprocess.check_output(["lean", "-DwarningAsError=true", "--run", "Generate.lean"], env=env)
    corpus = Path("generated.json")
    clause = ("id: https://example.org/lean\nmust: Meet both tests.\nwhy: Check precedence.\n"
              "fix: Supply matching facts.\nevidence: https://example.org/v1\n"
              "require: {x: true, y: {min: 2}}\n")
    vectors = [json.loads(line) for line in rows.splitlines()]
    if len(vectors) != 64:
        raise ValueError("incomplete Lean decision table")
    data = json.dumps(dict(clause=clause, vectors=vectors), indent=2).encode() + b"\n"
    if write:
        corpus.write_bytes(data)
    elif data != corpus.read_bytes():
        raise SystemExit("Stale decisions. Review Generate.lean and run python3 proof.py --write")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    with tempfile.TemporaryDirectory() as folder:
        check(Path(folder), parser.parse_args().write)
