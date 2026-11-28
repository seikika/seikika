"""Validate blind decisions against frozen labels and retain paired, family-level uncertainty."""
import argparse
import hashlib
import itertools
import json
import math
from pathlib import Path
import random
from statistics import median

from holdout import CRITERIA, HERE

HASHES = {"A": "1da0b84181000477d30193e0331154423359fceb9f6adc0d24be2ac58f752253",
          "B": "1f98b1e7d91abcbbfd828103a83155fddcf2bb9946735d4bee51c96563a6eae7",
          "labels": "6493536785e7c0e8363cf0318c9e1bdce480359f9cdda4842616ffdaab7c9899"}


def jsonl(path):
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()]


def labels():
    for name, digest in HASHES.items():
        got = hashlib.sha256((HERE / "corpus" / (name + ".jsonl")).read_bytes()).hexdigest()
        if got != digest:
            raise ValueError(f"Changed frozen corpus file: {name}")
    return {r["id"]: r for r in jsonl(HERE / "corpus/labels.jsonl")}


def decisions(rows, expected, structural=False):
    by_id = {}
    for row in rows:
        ident, vote = row["id"], row["verdict"]
        if ident in by_id or ident not in expected or vote not in {"pass", "fail", "unsure"}:
            raise ValueError(f"Unexpected/duplicate ID or vote: {row}")
        if not structural:
            if not isinstance(row.get("reason"), str) or not row["reason"].strip():
                raise ValueError(f"Missing reason for {ident}")
            if vote == "pass" and row.get("criterion") is not None:
                raise ValueError(f"Pass has criterion: {row}")
            if vote == "fail" and row.get("criterion") not in CRITERIA:
                raise ValueError(f"Failure has no valid criterion: {row}")
        by_id[ident] = row
    if set(by_id) != expected:
        raise ValueError(f"Missing IDs: {sorted(expected - set(by_id))}")
    return by_id


def ratio(n, d):
    return round(n / d, 4) if d else None


def interval(k, n):
    """Wilson interval for independent families (one deficient or healthy passage per family)."""
    if not n:
        return None
    z = 1.96
    center = (k + z * z / 2) / (n + z * z)
    half = z * math.sqrt(k * (n - k) / n + z * z / 4) / (n + z * z)
    return [round(max(0, center - half), 4), round(min(1, center + half), 4)]


def metrics(gold, votes):
    deficient = [i for i in votes if gold[i]["verdict"] == "fail"]
    healthy = [i for i in votes if gold[i]["verdict"] == "pass"]
    critical = [i for i in deficient if gold[i]["critical"]]
    detected = [i for i in deficient if votes[i]["verdict"] == "fail"]
    false_fail = [i for i in healthy if votes[i]["verdict"] == "fail"]
    false_pass = [i for i in deficient if votes[i]["verdict"] == "pass"]
    missed = [i for i in critical if i not in detected]
    unsure = [i for i in votes if votes[i]["verdict"] == "unsure"]
    exact = [i for i in detected if gold[i]["criterion"] == votes[i].get("criterion")]
    by_criterion = {}
    for criterion in CRITERIA:
        examples = [i for i in deficient if gold[i]["criterion"] == criterion]
        predictions = [i for i in votes if votes[i].get("criterion") == criterion and votes[i]["verdict"] == "fail"]
        matches = len(set(examples) & set(predictions))
        by_criterion[criterion] = {"defects": len(examples), "detected": len(set(examples) & set(detected)),
                                   "exact": matches, "exactPrecision": ratio(matches, len(predictions)),
                                   "exactRecall": ratio(matches, len(examples))}
    return {"healthy": len(healthy), "defective": len(deficient), "critical": len(critical),
            "detected": len(detected), "falseFailures": false_fail, "falsePasses": false_pass,
            "unsure": unsure, "criticalMisses": missed,
            "precision": ratio(len(detected), len(detected) + len(false_fail)),
            "recall": ratio(len(detected), len(deficient)),
            "recallWilson95": interval(len(detected), len(deficient)),
            "falseFailureRate": ratio(len(false_fail), len(healthy)),
            "falseFailureWilson95": interval(len(false_fail), len(healthy)),
            "coverage": ratio(len(votes) - len(unsure), len(votes)), "exactCriterion": len(exact),
            "perCriterion": by_criterion, "pilotDetectionBar": not missed
            and len(detected) >= .9 * len(deficient) and len(false_fail) <= .1 * len(healthy)}


def agreement(left, right):
    ids = set(left)
    observed = sum(left[i]["verdict"] == right[i]["verdict"] for i in ids) / len(ids)
    expected = sum(sum(left[i]["verdict"] == v for i in ids) *
                   sum(right[i]["verdict"] == v for i in ids) / len(ids)**2
                   for v in ["pass", "fail", "unsure"])
    return {"agreement": round(observed, 4),
            "kappa": round((observed - expected) / (1 - expected), 4) if expected < 1 else None}


def paired(gold, left, right):
    """Resample families together, keeping all repetitions and both variants within family."""
    rng = random.Random(7117)
    families = sorted({g["family"] for g in gold.values()})
    differences = []
    for family in families:
        ids = [k for k in gold if gold[k]["family"] == family]
        changes = []
        for before, after in zip(left, right, strict=True):
            changes.extend(int(after[i]["verdict"] == gold[i]["verdict"])
                           - int(before[i]["verdict"] == gold[i]["verdict"]) for i in ids)
        differences.append(sum(changes) / len(changes))
    draws = sorted(sum(rng.choices(differences, k=len(families))) / len(families) for _ in range(3000))
    return {"accuracyDifference": round(sum(differences) / len(families), 4),
            "familyBootstrap95": [round(draws[75], 4), round(draws[2924], 4)],
            "improvedFamilies": sum(d > 0 for d in differences),
            "worseFamilies": sum(d < 0 for d in differences)}


def score(runs, structural):
    gold = labels()
    baseline = json.loads(structural.read_text())
    measures = metrics(gold, decisions(baseline["rows"], set(gold), structural=True))
    output = {"structural": measures, "structuralSeconds": baseline["elapsedSeconds"],
              "structuralWithin60Seconds": baseline["elapsedSeconds"] <= 60, "runs": {}, "arms": {}}
    if not runs:
        return output
    ballots = {}
    for arm in ("guide", "rubric"):
        replicas = []
        recall = []
        for repetition in (1, 2, 3):
            votes = {}
            for shard in ("A", "B"):
                path = runs / f"{arm}-{repetition}-{shard}.jsonl"
                votes.update(decisions(jsonl(path), {i for i,v in gold.items() if v["shard"] == shard}))
            result = metrics(gold, votes)
            output["runs"][f"{arm}-{repetition}"] = result
            replicas.append(votes)
            recall.append(result["recall"])
        ballots[arm] = replicas
        output["arms"][arm] = {"recallMinMedianMax": [min(recall), median(recall), max(recall)],
                               "repeatAgreement": [agreement(a,b) for a,b in itertools.combinations(replicas, 2)]}
    output["rubricMinusGuide"] = paired(gold, ballots["guide"], ballots["rubric"])
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runs", type=Path)
    parser.add_argument("--structural", type=Path, default=HERE / "structural.json")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.write_text(json.dumps(score(args.runs, args.structural), indent=2) + "\n")
