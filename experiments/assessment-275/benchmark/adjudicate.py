"""Score public desk and verdict files. Independent adjudicator checks reasons and P7 label."""
import argparse
import itertools
import json
import pathlib
import statistics

ARMS = ("checklist", "whole", "field")
ORACLE = {"A": set(), "B": {"vector"}, "C": {"ordering"}}


def exact_p(field, whole):
    joined = field + whole
    ranks = [1 + sum(y < x for y in joined) + (joined.count(x) - 1) / 2 for x in joined]
    midpoint = len(field) * (len(joined) + 1) / 2
    observed = abs(sum(ranks[:len(field)]) - midpoint)
    perms = list(itertools.combinations(ranks, len(field)))
    return sum(abs(sum(p) - midpoint) >= observed for p in perms) / len(perms)


def score(folder):
    assignments = json.loads((folder / "assignment.json").read_text())
    outcomes = {arm: [] for arm in ARMS}
    for key, arm in assignments.items():
        log = [json.loads(line) for line in (folder / "logs" / (key + ".jsonl")).read_text().splitlines()]
        assert 0 <= len(log) <= 18
        assert all(len(line["response"]) == line["characters"] for line in log)
        verdict = json.loads((folder / "finals" / (key + ".json")).read_text())
        correct, critical, reopened = 0, 0, 0
        for case, due in ORACLE.items():
            for criterion in ("vector", "ordering"):
                row = verdict[case][criterion]
                required = criterion in due
                action = "reopen" if required else "retain"
                grade = "fail" if required else "pass"
                ok = row["action"] == action and row["verdict"] == grade
                correct += ok
                critical += bool(required and not ok)
                reopened += bool(not required and row["action"] == "reopen")
        outcomes[arm].append({"key": key, "reads": sum(x["characters"] for x in log), "correct": correct,
                              "missed": critical, "unnecessaryReopens": reopened, "calls": len(log)})
    reads = {arm: [r["reads"] for r in rows] for arm, rows in outcomes.items()}
    pvalue = exact_p(reads["field"], reads["whole"])
    summaries = {arm: [min(values), statistics.median(values), max(values)] for arm, values in reads.items()}
    assert all(len(outcomes[k]) == 5 for k in ARMS)
    return {"status": "provisional pending independent reason checks", "outcomes": outcomes, "minMedianMax": summaries, "p": pvalue,
            "W": max(max(v) - min(v) for v in [reads["field"], reads["whole"]]),
            "relativeReduction": (1 - summaries["field"][1] / summaries["whole"][1] if summaries["whole"][1] else None)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=pathlib.Path)
    print(json.dumps(score(parser.parse_args().folder), indent=2))
