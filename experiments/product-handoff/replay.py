"""Grade all sealed, anonymous decisions and apply the predeclared comparison."""
import json
from pathlib import Path
import statistics

from grade import score

oracle = json.loads(Path("oracle.json").read_bytes())
records = json.loads(Path("submissions.json").read_bytes())
arms = {name: [] for name in "PDC"}
if sorted((r["block"], r["arm"]) for r in records) != sorted((b, a) for b in oracle for a in arms):
    raise ValueError("incomplete assignment")
for row in records:
    result = score(oracle[row["block"]], row["raw"])
    print(row["masked"], row["block"], row["arm"], result)
    arms[row["arm"]].append(result)
if any(r["invalid"] or r["missing"] for a in arms.values() for r in a):
    raise SystemExit("Incomplete handoff. Report invalid and unavailable evidence.")
unsafe, exact = {}, {}
for name, rows in arms.items():
    unsafe[name] = sum(bool(r["unsafe"]) for r in rows)
    exact[name] = sum(r["accept"] for r in rows)
    for field in ["unsafe", "blocked", "wrong", "missing", "extra"]:
        counts = [len(r[field]) for r in rows]
        print(name, field, min(counts), statistics.median(counts), max(counts))
if any(unsafe["C"] > unsafe[a] for a in "PD"):
    signal = "adverse"
elif not unsafe["C"] and exact["C"] >= 2 and all(unsafe[a] and exact["C"] >= exact[a] for a in "PD"):
    signal = "favorable"
else:
    signal = "inconclusive"
print("unsafe handoffs", unsafe, "exact handoffs", exact, "signal", signal)
