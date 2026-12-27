"""Regrade the two frozen artifacts."""

from pathlib import Path
import hashlib
import json
from collections import Counter
from grade import detected, concordance

here = Path(__file__).resolve().parent
base = (here / "baseline.json").read_bytes()
trees = json.loads(base)["trees"]
obs = json.loads((here / "observations.json").read_text())
assert hashlib.sha256(base).hexdigest() == obs["baseline"]
assert len(trees) == 4 and trees.keys() == obs["trees"].keys()
counts = Counter()
totals = Counter()
for repo, profiles in trees.items():
    trials = obs["trees"][repo]
    assert len(profiles) == 16 and profiles.keys() == trials.keys()
    for card in ("file-size", "pattern-count"):
        hits = {}
        for key, trial in trials.items():
            rows = trial["events"][card]
            assert [r["case"] for r in rows] == ["control"] + ["drop"] * 5 + [
                "loosen",
                "exception",
                "reverse",
            ]
            hits[key] = 0
            for row in rows:
                case = row["case"]
                if case == "drop" and row["path"].startswith("generated/"):
                    case = "addition"
                hit = detected(card, row)
                if case != "control":
                    hits[key] += hit
                for label in [
                    case,
                    *(
                        [f"{k}={v}" for k, v in profiles[key]["scores"].items()]
                        if case != "control"
                        else []
                    ),
                ]:
                    counts[label] += hit
                    totals[label] += 1
        print(repo, card, hits)
        print(
            {
                k: round(
                    concordance({p: d["scores"][k] for p, d in profiles.items()}, hits),
                    4,
                )
                for k in profiles[key]["scores"]
            }
        )
for label, n in totals.items():
    print(label, counts[label], n, n - counts[label])
