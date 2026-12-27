"""Exploratory analysis after scoring. Contrast target alarms with whole batches."""

from collections import Counter
import json
from pathlib import Path
from grade import concordance, detected

here = Path(__file__).resolve().parent
base = json.loads((here / "baseline.json").read_text())["trees"]
data = json.loads((here / "observations.json").read_text())["trees"]
batches = Counter()
for repo, profiles in data.items():
    for key, trial in profiles.items():
        for case in ["control", "drop", "loosen", "exception", "reverse"]:
            rows = [
                r
                for events in trial["events"].values()
                for r in events
                if r["case"] == case
            ]
            assert len(rows) == (10 if case == "drop" else 2)
            alarm = any(r["missing"] or r["failed"] for r in rows)
            batches[case, alarm] += 1
    for card in ("file-size", "pattern-count"):
        hits = {
            key: sum(
                detected(card, row)
                for row in trial["events"][card]
                if row["case"] != "control" and not row["path"].startswith("generated/")
            )
            for key, trial in profiles.items()
        }
        ranks = {
            k: concordance({p: d["scores"][k] for p, d in base[repo].items()}, hits)
            for k in ("local", "assurance")
        }
        print("Without hidden addition", repo, card, ranks)
print("Batches by intervention and presence of any coverage or test failure", batches)
