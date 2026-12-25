"""Supplementary diagnostics. These do not affect the registered decisions."""
from pathlib import Path
import json

from grade import parse
from score import ARMS

HERE = Path(__file__).resolve().parent
runs = HERE / "runs"
roster = json.loads((HERE / "roster.json").read_text())
truth = parse((runs / "reference.json").read_text(), roster)
pins = json.loads((HERE / "pins.json").read_text())
for arm in ARMS:
    answer = parse((runs / (arm + ".json")).read_text(), roster)
    print(arm)
    for group in ["all", 0, 1, 2]:
        active = [k for k, pair in truth.items() if any(pair) and (
            group == "all" or pins[int(k[:2])-1]["stratum"] == group)]
        partial = sum(any(set(x) & set(y) for x, y in zip(answer[k], truth[k])) for k in active)
        exact = sum(answer[k] == truth[k] for k in active)
        print(group, "active", len(active), "at least one correct route", partial, "exact", exact)
