"""Generate per-project inventory and compare exact replays."""
from pathlib import Path
import json
import subprocess
import sys

HERE = Path(__file__).resolve().parent
SCANNER = HERE.parents[1] / "packages/task-runner/discover.py"


def run(folder):
    out = folder / "inventory"
    out.mkdir()
    answers, roster = {}, {}
    for i, row in enumerate(json.loads((folder / "pins.json").read_text()), 1):
        repo = row["repo"]
        cmd = [sys.executable, "-IB", str(SCANNER), str(folder / "trees" / repo)]
        raw = subprocess.check_output(cmd)
        if subprocess.check_output(cmd) != raw:
            raise ValueError("unstable replay " + repo)
        (out / f"{i:02}.json").write_bytes(raw)
        routes = json.loads(raw)["routes"]
        for practice in (["types", "lint"] if row["lang"] == "js" else ["clippy"]):
            key = f"{i:02}.{practice}"
            roster[key] = repo
            answers[key] = [sorted({(r["chain"] or ["direct"])[-1] for r in routes
                                    if r["caller"] == who and r["check"] == practice})
                            for who in ["ci", "agent"]]
    for name, value in [("roster", roster), ("static", answers)]:
        (folder / (name + ".json")).write_text(json.dumps(value, indent=2) + "\n")


if __name__ == "__main__":
    run(Path(sys.argv[1]))
