#!/usr/bin/env python3
"""Apply the registered bar to results/runs.tsv: exact two-sided Mann-Whitney, Holm over all six tests.

Three costs from two starting points make six tests. A run that fails the grader, or takes over 60 minutes, ranks as
costlier than every run that passes. Unless five of six runs of each product pass from a starting point, its three
costs are inconclusive. Every run that is not scored must say why. The test itself is setup-ab's.
"""

import csv
import importlib.util
import json
import pathlib
import statistics
import sys

HERE = pathlib.Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("setup_ab_analyze", HERE.parents[1] / "setup-ab/harness/analyze.py")
first = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(first)
RUNS, NEEDED = 6, 5


def spread(v):
    return [str(x) for x in (min(v), statistics.median(v), max(v))]


def main():
    path = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else HERE.parent / "results/runs.tsv"
    table = list(csv.DictReader(path.open(), delimiter="\t"))
    for run in table:
        if run["scored"] not in ("yes", "no") or run["pass"] not in ("true", "false"):
            sys.exit(f"run {run['run']}: scored is yes or no, pass is true or false")
        if run["scored"] == "no" and not run["note"]:
            sys.exit(f"run {run['run']}: say why it is not scored")
    tests, passes = [], {}
    for start in ("files", "plain"):
        arms = {p: [r for r in table if r["scored"] == "yes" and (r["product"], r["start"]) == (p, start)]
                for p in ("seikika", "backstage")}
        for product, runs in arms.items():
            if len(runs) != RUNS:
                sys.exit(f"need {RUNS} scored runs of {product} from {start}, got {len(runs)}")
            passes[f"{start} {product}"] = sum(map(first.passed, runs))
        reliable = all(passes[f"{start} {p}"] >= NEEDED for p in arms)
        for cost in first.MEASURES:
            ours, theirs = ([float(r[cost]) if first.passed(r) else float("inf") for r in arms[p]] for p in arms)
            tests.append((first.exact_p(ours, theirs), start, cost, ours, theirs, reliable))
    report, worst = {}, 0.0
    for i, (p, start, cost, ours, theirs, reliable) in enumerate(sorted(tests, key=lambda t: t[0])):
        worst = max(worst, min(1.0, p * (len(tests) - i)))
        ahead = first.u(theirs, ours) > len(ours) * len(theirs) / 2
        label = "inconclusive" if worst > 0.05 or not reliable else "holds" if ahead else "fails"
        finite = float("inf") not in ours + theirs
        wider = max(max(v) - min(v) for v in (ours, theirs)) if finite else "unbounded"
        report[f"{start} {cost}"] = {"p": round(p, 4), "holm": round(worst, 4), "seikika": spread(ours),
                                     "backstage": spread(theirs), "widerRange": wider, "label": label}
    print(json.dumps({"passes": passes, "tests": report}, indent=1))


if __name__ == "__main__":
    main()
