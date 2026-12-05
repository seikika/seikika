#!/usr/bin/env python3
"""Grade a platform-team answer about the front-end lint fleet against the frozen truth table.

  python3 grade.py ANSWERS.json            # the final stdout line is the JSON verdict
  python3 grade.py --write-truth           # rebuild truth.json from the example's fixtures

An answer lists every front-end package (project path within the group, directory) with four
facts, and the projects that could not be read. Accuracy is correct facts over four per unit in
the union of the truth and the answer, so a missing or an invented unit costs all four. A run is
accepted at accuracy >= 0.9, with every package's meetsSilver right (the decision the platform team
acts on) and the unreadable projects named exactly. The first version had only the first condition
and accepted the config-only shortcut at exactly 0.9 (controls/config-only.json).
"""

import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXAMPLE = ROOT / "examples/frontend-lint-fleet"
FACTS = ["configured", "ciBlocking", "errors", "meetsSilver"]
THRESHOLD = 0.9


def group_path(project: str) -> str:
    """Drop the group's own name: `acme/web/checkout` and `lintfleet-x/web/checkout` are the same."""
    return project.split("/", 1)[1] if "/" in project else project


def write_truth() -> None:
    records = [
        json.loads(line)
        for line in (EXAMPLE / "fixtures/frontend-lint.ndjson").read_text().splitlines()
    ]
    report = subprocess.run(
        [
            str(ROOT / "target/debug/seikika"),
            "report",
            str(EXAMPLE),
            "--fixtures",
            "-o",
            "json",
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    levels = json.loads(report.stdout)["scores"]["frontend-lint"]
    units = []
    for r in records:
        d = r["data"]
        if r["kind"] != "lint-unit" or not d["frontend"]:
            continue
        units.append(
            {
                "project": d["project"],
                "path": d["path"],
                "configured": d["configured"],
                "ciBlocking": bool(d["ciLints"] and d["ciBlocking"]),
                "errors": d["errors"] if d["measuredBy"] != "none" else None,
                "meetsSilver": levels[r["externalId"]]["level"] in ("silver", "gold"),
            }
        )
    unread = sorted(
        r["data"]["path"]
        for r in records
        if r["kind"] == "lint-project" and r["data"]["status"] != "mirrored"
    )
    truth = {
        "source": "examples/frontend-lint-fleet fixtures, levels from seikika report --fixtures",
        "units": sorted(units, key=lambda u: (u["project"], u["path"])),
        "unread": unread,
    }
    (HERE / "truth.json").write_text(json.dumps(truth, indent=2) + "\n")
    print(f"truth.json: {len(units)} units, {len(unread)} unread projects")


def same(given, want) -> bool:
    """Equal and of the same JSON type: `false` does not answer `0`, nor `true` answer `1`."""
    return type(given) is type(want) and given == want


def grade(answer_path: str) -> dict:
    truth = json.loads((HERE / "truth.json").read_text())
    try:
        answer = json.loads(Path(answer_path).read_text())
        pairs = [((group_path(u["project"]), u["path"]), u) for u in answer["units"]]
        given = dict(pairs)
        unread = sorted(group_path(p) for p in answer["unread"])
    except (OSError, ValueError, KeyError, TypeError) as error:
        return {"decision": "unavailable", "error": f"{type(error).__name__}: {error}"}
    if len(given) != len(pairs):
        return {"decision": "unavailable", "error": "a unit is answered more than once"}
    want = {(group_path(u["project"]), u["path"]): u for u in truth["units"]}
    keys = sorted(set(want) | set(given))
    correct, misses = 0, []
    for key in keys:
        for fact in FACTS:
            ok = (
                key in want
                and key in given
                and same(given[key].get(fact), want[key][fact])
            )
            correct += ok
            if not ok:
                misses.append(f"{key[0]}:{key[1]}.{fact}")
    accuracy = round(correct / (len(FACTS) * len(keys)), 4) if keys else 0.0
    unread_ok = unread == sorted(group_path(p) for p in truth["unread"])
    silver_wrong = sum(1 for m in misses if m.endswith(".meetsSilver"))
    accepted = accuracy >= THRESHOLD and silver_wrong == 0 and unread_ok
    return {
        "decision": "accepted" if accepted else "rejected",
        "accuracy": accuracy,
        "meetsSilverWrong": silver_wrong,
        "unreadExact": unread_ok,
        "units": {
            "truth": len(want),
            "answered": len(given),
            "missing": len(set(want) - set(given)),
            "invented": len(set(given) - set(want)),
        },
        "misses": misses,
    }


if __name__ == "__main__":
    if sys.argv[1:] == ["--write-truth"]:
        write_truth()
    elif len(sys.argv) == 2:
        print(json.dumps(grade(sys.argv[1])))
    else:
        sys.exit(__doc__)
