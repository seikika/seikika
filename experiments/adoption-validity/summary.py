"""Validate complete rosters, regrade observations and print paired counts."""

import csv
import json
import sys
import tempfile
from collections import Counter
from pathlib import Path

from grade import HERE, detected, mutations, verdict
from run import GRADES, REPOS


def compare(before, after, meta, adoption):
    supplemental = {}
    for source, package, expected in (
        (meta, "meta-scoring", 176),
        (adoption, "repo-adoption", 22),
    ):
        lines = source.read_text().splitlines()
        assert len(lines) == expected
        for line in lines:
            row = json.loads(line)
            key = row["card"], row["rule"], row["op"], row["check"]
            assert key not in supplemental
            supplemental[key] = (package, row["sets"])
    with tempfile.TemporaryDirectory() as tmp:
        tables = []
        for source in (before, after):
            target = Path(tmp) / "grade.csv"
            with source.open() as raw:
                mutations(raw, target)
            with target.open() as stream:
                tables.append(list(csv.DictReader(stream)))
    merged = []
    for a, b in zip(*tables, strict=True):
        for k in ("card", "rule", "operator", "check", "default"):
            assert a[k] == b[k], (a, b)
        key = tuple(a[k] for k in ("card", "rule", "operator", "check"))
        package, suites = supplemental.pop(key, ("", []))
        a["package"] = package
        a["package_result"] = verdict(suites) if package else ""
        a["package_errors"] = (
            "yes" if any(f[0] == "error" for s in suites for f in s["failures"]) else ""
        )
        merged.append(
            {
                **a,
                **{
                    "followup_" + k: b[k]
                    for k in ("full", "witnesses", "kills", "errors")
                },
            }
        )
    assert not supplemental
    with (HERE / "mutations.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(merged[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(merged)


def mutation_summary():
    with (HERE / "mutations.csv").open() as stream:
        rows = list(csv.DictReader(stream))
    keys = {(r["card"], r["rule"], r["operator"]) for r in rows}
    assert len(rows) == len(keys) == 834
    for op in ("true", "false", "edge"):
        subset = [r for r in rows if r["operator"] == op]
        print(op, len(subset))
        for stage in ("default", "full", "followup_full"):
            print(stage, dict(Counter(r[stage] for r in subset)))
        combined = Counter(
            "killed"
            if "killed" in (r["full"], r["package_result"])
            else "error"
            if r["errors"] or r["package_errors"]
            else "survived"
            if "survived" in (r["full"], r["package_result"])
            else "unwitnessed"
            for r in subset
        )
        print("frozen suite plus package tests", dict(combined))
        transitions = Counter((r["default"], r["full"]) for r in subset)
        print("default to full", dict(transitions))
        for key, prefix in (("full", ""), ("followup_full", "followup_")):
            escaped = [r for r in subset if r[key] == "survived"]
            print(
                key,
                "witnessed survivors with errors",
                sum(bool(r[prefix + "errors"]) for r in escaped),
            )
    changes = [r for r in rows if r["full"] != r["followup_full"]]
    print(
        "full to follow-up changes",
        Counter((r["operator"], r["card"]) for r in changes),
    )


def adoption_summary():
    results = json.loads((HERE / "observations.json").read_text())
    assert results.keys() == REPOS.keys()
    positives = {"oversize", "child", "language", "blind", "assertion", "duplicate"}
    controls = {"small", "limit", "docs"}
    for grade in GRADES:
        hits = Counter()
        for repo in REPOS:
            arm = results[repo][grade]
            assert arm["cases"].keys() == positives | controls
            for name, case in arm["cases"].items():
                assert bool(case["targets"]) == (name in positives)
                assert not set(arm["baseline"]).intersection(case["new"])
                signal = (
                    detected(arm["baseline"], case["new"], case["targets"])
                    if case["targets"]
                    else bool(case["new"])
                )
                assert signal == case["signal"]
                hits[name] += signal
        print(
            grade,
            dict(hits),
            "hits",
            sum(hits[k] for k in positives),
            "alarms",
            sum(hits[k] for k in controls),
        )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Enable assertions for roster checks")
    if len(sys.argv) == 5:
        compare(*(Path(name) for name in sys.argv[1:]))
    elif len(sys.argv) != 1:
        sys.exit("Pass either no arguments or four raw streams in the documented order")
    mutation_summary()
    adoption_summary()
