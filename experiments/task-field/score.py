"""Recompute from saved submissions. No network, project tools or source exports."""
from collections import Counter
import json
from pathlib import Path
from statistics import median
import sys

from grade import grade, parse

HERE = Path(__file__).resolve().parent
ARMS = ["static", "shell1", "shell2", "shell3", "assisted1", "assisted2", "assisted3"]


def score(folder, keyfile):
    pins = json.loads((HERE / "pins.json").read_text())
    groups = {f"{i:02}.{tool}": r["stratum"] for i, r in enumerate(pins, 1)
              for tool in (["types", "lint"] if r["lang"] == "js" else ["clippy"])}
    truth = parse((folder / keyfile).read_text(), groups)
    answers = {arm: parse((folder / (arm + ".json")).read_text(), groups) for arm in ARMS}
    cuts = {"all": list(groups)}
    cuts.update({str(n): [k for k in groups if groups[k] == n] for n in range(3)})
    cuts.update({tool: [k for k in groups if k.endswith(tool)] for tool in ("types", "lint", "clippy")})
    results = {}
    for name, keys in cuts.items():
        subset = {k: truth[k] for k in keys}
        stats = {arm: grade(answer, subset) for arm, answer in answers.items()}
        for arm, row in stats.items():
            row["misses"] = [k for k in keys if answers[arm][k] != truth[k]]
            row["precision"] = row["tp"]/(row["tp"]+row["fp"]) if row["tp"]+row["fp"] else None
            row["recall"] = row["tp"]/(row["tp"]+row["fn"]) if row["tp"]+row["fn"] else None
            for n, role in enumerate(("ci", "guide")):
                totals = Counter()
                for k in keys:
                    found, want = set(answers[arm][k][n]), set(truth[k][n])
                    totals.update(tp=len(found & want), fp=len(found - want), fn=len(want - found))
                row[role] = dict(totals)
        results[name] = stats
    low, high = (results[g]["static"] for g in ("0", "2"))
    full = results["all"]
    fixed = full["static"]

    def med(arm, item):
        return median(full[arm + str(i)][item] for i in range(1, 4))

    h1 = None if min(low["active"], high["active"]) < 4 else (
        5 * (high["recovered"] * low["active"] - low["recovered"] * high["active"])
        >= low["active"] * high["active"])
    h2 = None if fixed["shared"] < 5 else (
        5 * fixed["shared_tp"] >= 4 * fixed["shared"] and fixed["shared_fp"] == 0)
    h3 = None if not fixed["active"] else (
        10 * (med("assisted", "recovered") - med("shell", "recovered")) >= fixed["active"]
        and med("assisted", "fp") <= med("shell", "fp"))
    results["decisions"] = dict(H1=h1, H2=h2, H3=h3)
    return results


if __name__ == "__main__":
    print(json.dumps(score(HERE / "runs", sys.argv[1] if len(sys.argv) > 1 else "reference.json"),
                     indent=2, sort_keys=True))
