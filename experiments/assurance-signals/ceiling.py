"""Post-run upper bound for deterministic decisions from the measured flags."""

from collections import defaultdict
from itertools import combinations
import json
from pathlib import Path

from grade import flags, wrong

here = Path(__file__).resolve().parent
ref = json.loads((here.parent / "adoption-execution/observations.json").read_text())
for repo, study in json.loads((here / "observations.json").read_text()).items():
    groups = defaultdict(lambda: [[], []])
    original = ref[repo]["files"]
    for name, row in study["rows"].items():
        signs = flags(row, original, study["tests"])
        key = tuple(k for k, v in signs.items() if v)
        groups[key][
            wrong(row["counts"], original, row["approved"], row["actual"])
        ].append(name)
    cells = list(groups.values())
    budget = sum(len(good) for good, bad in cells) // 10
    print(repo, "correct and wrong with identical warnings")
    for good, bad in cells:
        if good and bad:
            print(good, bad)
    best = max(
        sum(len(bad) for good, bad in chosen)
        for n in range(len(cells) + 1)
        for chosen in combinations(cells, n)
        if sum(len(good) for good, bad in chosen) <= budget
    )
    print("Maximum errors caught", best, "with false alarm budget", budget)
