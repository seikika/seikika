"""Regrade saved observations without executing a consumer."""

from collections import Counter
import json
from pathlib import Path
import runpy
from grade import wrong, flags

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / "adoption-execution"
alarm = runpy.run_path(str(OLD / "grade.py"))["alarm"]
ref = json.loads((OLD / "observations.json").read_text())
data = json.loads((HERE / "observations.json").read_text())
assert data.keys() == ref.keys()
total = {}
sync = Counter()
for repo, study in data.items():
    original = ref[repo]["files"]
    rows = study["rows"]
    assert len(rows) == 20 and rows["base"]["level"] == "gold"
    print(repo)
    for name, row in rows.items():
        bad = wrong(row["counts"], original, row["approved"], row["actual"])
        signs = flags(row, original, study["tests"])
        print(name, int(bad), *(k for k, v in signs.items() if v))
        for signal, value in signs.items():
            index = (not bad) * 2 + int(not value)
            total.setdefault(signal, {}).setdefault(repo, [0] * 4)[index] += 1
    silver = study["silver"]
    gold = ref[repo]["arms"]["gold-sync"]
    assert silver["cases"].keys() == gold["cases"].keys()
    for name, c in silver["cases"].items():
        g = gold["cases"][name]
        assert all(c[k] == g[k] for k in ("path", "added", "removed"))

        def hit(panel):
            return alarm(
                name, c["path"], panel["before"], panel["cases"][name]["after"]
            )

        sync["disagree"] += hit(silver) != hit(gold)
        sync[
            "clean"
            if name in runpy.run_path(str(OLD / "grade.py"))["CLEAN"]
            else "fault"
        ] += hit(silver)
print("TP FN FP TN")
for signal, trees in total.items():
    print(signal, list(map(sum, zip(*trees.values(), strict=True))), *trees.values())
print("Silver sync", sync)
