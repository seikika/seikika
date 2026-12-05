#!/usr/bin/env python3
"""Grade a platform-team answer about the front-end lint fleet against the frozen truth table.

  python3 grade.py ANSWERS.json            # the final stdout line is the JSON verdict

An answer lists every front-end package (project path within the group, directory) with four
facts, and the projects that could not be read. Accuracy is correct facts over four per unit in
the union of the truth and the answer, so a missing or an invented unit costs all four. A run is
accepted at accuracy >= 0.9, with every package's meetsSilver right (the decision the platform team
acts on) and the unreadable projects named exactly. The first version had only the first condition
and accepted the config-only shortcut at exactly 0.9 (controls/config-only.json).

truth.json is frozen. It describes the fleet, not what either arm's tools can see: it was generated
at eea38d0 from a reading that also ran the pinned toolchain on projects whose CI publishes no
report, and the adjudicator checks it against the example's files before the first run.
"""

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
FACTS = ["configured", "ciBlocking", "errors", "meetsSilver"]
THRESHOLD = 0.9


def group_path(project: str) -> str:
    """Drop the group's own name: `acme/web/checkout` and `lintfleet-x/web/checkout` are the same."""
    return project.split("/", 1)[1] if "/" in project else project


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
    if len(sys.argv) == 2:
        print(json.dumps(grade(sys.argv[1])))
    else:
        sys.exit(__doc__)
