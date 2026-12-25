"""Prepare the two states and compare raw deterministic replays before opening results."""
import json
from pathlib import Path
import subprocess
import sys

from cases import CASES, make

SCANNER = Path(__file__).resolve().parents[2] / "packages/task-runner/discover.py"


def answer(routes, caller, practice):
    found = set()
    for route in routes:
        if route["caller"] != caller:
            continue
        if route["check"] == practice:
            found.add((route["chain"] or ["direct"])[-1])
        elif route["status"] in ("unknown", "broken"):
            found.add(route["status"])
    if len(found) > 1:
        raise ValueError("ambiguous calibration case")
    return next(iter(found), "none")


def trial(folder):
    if folder.exists():
        raise ValueError("use an empty destination")
    fixture = folder / "trees"
    make(fixture)
    results = {}
    for name, (tool, *_) in CASES.items():
        results[name] = []
        for phase in ["initial", "changed"]:
            cmd = [sys.executable, "-B", str(SCANNER), str(fixture / phase / name)]
            raw = subprocess.check_output(cmd)
            if subprocess.check_output(cmd) != raw:
                raise ValueError("inventory changed between replays")
            data = json.loads(raw)
            dest = folder / "inventory" / phase
            dest.mkdir(parents=True, exist_ok=True)
            (dest / (name + ".json")).write_bytes(raw)
            results[name].append([answer(data["routes"], role, tool) for role in ["ci", "agent"]])
    (folder / "detector.json").write_text(json.dumps(results, indent=2) + "\n")


if __name__ == "__main__":
    trial(Path(sys.argv[1]))
