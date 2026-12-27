#!/usr/bin/env python3
"""Apply the registered bar to results/runs.tsv: exact two-sided Mann-Whitney, Holm over three costs.

A run that fails the grader ranks as slower and costlier than every run that passes. Unless four runs
of each arm pass, every cost is inconclusive: a product that could not be set up reliably is a
different finding from one that is faster. A run over 60 minutes counts as failed. The table must hold five scored runs per arm, and every
run that is not scored must say why.
"""

import csv
import itertools
import json
import pathlib
import statistics
import sys

MEASURES = ["seconds", "tokens", "toolCalls"]
RUNS, NEEDED, LIMIT = 5, 4, 3600


def passed(run):
    return run["pass"] == "true" and float(run["seconds"]) <= LIMIT


def u(a, b):
    return sum((x > y) + 0.5 * (x == y) for x in a for y in b)


def exact_p(a, b):
    pool, n, center = a + b, len(a), len(a) * len(b) / 2
    seen = abs(u(a, b) - center)
    splits = list(itertools.combinations(range(len(pool)), n))
    hits = sum(
        abs(u([pool[i] for i in s], [pool[i] for i in range(len(pool)) if i not in s]) - center) >= seen - 1e-9
        for s in splits)
    return hits / len(splits)


def main():
    path = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parents[1] / "results/runs.tsv")
    table = list(csv.DictReader(path.open(), delimiter="\t"))
    for r in table:
        if r["scored"] not in ("yes", "no") or r["pass"] not in ("true", "false"):
            sys.exit(f"run {r['run']}: scored is yes or no, pass is true or false")
        if r["scored"] == "no" and not r["note"]:
            sys.exit(f"run {r['run']}: say why it is not scored")
    rows = [r for r in table if r["scored"] == "yes"]
    arms = {p: [r for r in rows if r["product"] == p] for p in ("seikika", "backstage")}
    if any(len(v) != RUNS for v in arms.values()):
        sys.exit(f"need {RUNS} scored runs per arm, got { {k: len(v) for k, v in arms.items()} }")
    passes = {p: sum(map(passed, v)) for p, v in arms.items()}
    raw = {}
    for m in MEASURES:
        value = lambda r: float(r[m]) if passed(r) else float("inf")
        s, b = ([value(r) for r in arms[p]] for p in ("seikika", "backstage"))
        raw[m] = (exact_p(s, b), s, b)
    out, worst = {}, 0.0
    for i, m in enumerate(sorted(MEASURES, key=lambda m: raw[m][0])):
        p, s, b = raw[m]
        worst = max(worst, min(1.0, p * (len(MEASURES) - i)))
        ms, mb = statistics.median(s), statistics.median(b)
        label = "inconclusive" if worst > 0.05 or min(passes.values()) < NEEDED else "holds" if ms < mb else "fails"
        spread = lambda v: [str(x) for x in (min(v), statistics.median(v), max(v))]
        wider = max(max(v) - min(v) for v in (s, b)) if float("inf") not in s + b else "unbounded"
        out[m] = {"widerRange": wider, "p": round(p, 4), "holm": round(worst, 4), "seikika": spread(s), "backstage": spread(b), "label": label}
    print(json.dumps({"runs": {k: len(v) for k, v in arms.items()}, "passes": passes, "hypotheses": out}, indent=1))


if __name__ == "__main__":
    main()
