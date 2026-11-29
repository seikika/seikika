"""Verify the registration and replay the six graded handoffs from the published evidence."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
from statistics import median
import sys
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import lifecycle as lc  # noqa: E402
from compare import compare  # noqa: E402


def summary(comparison):
    result = {k: comparison[k] for k in ("teamsPerArm", "successes", "barMet")}
    result["arms"] = {}
    for arm in ("native", "seikika"):
        slots = [pair[arm] for pair in comparison["pairs"]]
        stage_cost = {}
        for role in lc.ROLES:
            stages = [s["stages"][role] for s in slots if role in s["stages"]]
            stage_cost[role] = {
                "observed": len(stages),
                "medianSeconds": median(s["seconds"] for s in stages) if stages else None,
                "tokens": sum(s["tokens"] for s in stages),
                "shellCalls": sum(s["toolCalls"] for s in stages),
            }
        versions = {}
        for version in ("release1", "release2"):
            counts, migration = Counter(), Counter()
            agreed = 0
            for s in slots:
                d = s["diagnostics"][version]
                counts.update(d["decisionCounts"])
                migration.update(d["migrationErrors"])
                agreed += d["agreeingReaders"]
            versions[version] = dict(decisionCounts=counts, migrationErrors=migration,
                                     agreeingReaderPairs=agreed)
        result["arms"][arm] = {"stages": stage_cost, "diagnostics":versions,
                               "incorrectRows":[s["errors"] for s in slots],
                               "handoffFindings":[{k:v["verdict"] for k,v in s["review"].items()} for s in slots]}
    return result


def score(root):
    allocation = root / "registration/allocation.json"
    expected = (HERE / "commitment.txt").read_text().strip()
    if lc.digest(allocation) != expected:
        raise ValueError("Allocation commitment mismatch")
    registered = lc.read(allocation)
    if hashlib.sha256((HERE / "dispatch.py").read_bytes()).hexdigest() not in registered["settings"]["harness"]:
        raise ValueError("Participant harness differs from the registration")
    for slot in registered["order"]:
        review = lc.read(root / "reviews" / (slot + ".json"))
        result = lc.grade(root / "states" / slot, review)
        (root / "reports").mkdir(exist_ok=True)
        lc.write(root / "reports" / (slot + ".json"),result)
    published = summary(compare(registered, root/"reports"))
    details = []
    for slot in registered["order"]:
        state = root / "states" / slot
        meta = lc.read(state / "session.json")
        bank = lc.read(state / "bank.json")
        for role, stage in meta["stages"].items():
            log = lc.read(root / "logs" / slot / (role + ".json"))
            row = {"slot": slot, "arm": meta["arm"], "role": role, "status": log["status"],
                   "handoff": not stage["missing"], "seconds": stage["seconds"],
                   "promptTokens": log["promptTokens"], "completionTokens": log["completionTokens"],
                   "shellCalls": log["shellCalls"], "modelCallsWithUsage": log["requests"],
                   "checkpointSeconds": {p["name"]: p["seconds"] for p in stage.get("checkpoints", [])}}
            if role.startswith("reader") and row["handoff"]:
                version = role[-2]
                answers = lc.load_answers(state, role)
                exact = folded = 0
                for case in bank:
                    answer = answers.get(case["id"])
                    value = answer.get("decision") if isinstance(answer, dict) else None
                    exact += value == case["v" + version]
                    folded += isinstance(value, str) and value.lower() == case["v" + version]
                row["decisionOnly"] = {"pages":len(bank), "exact":exact, "caseInsensitiveDiagnostic":folded}
            details.append(row)
    published["roleReceipts"] = details
    return published


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check",action="store_true")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        root=Path(temp)
        with zipfile.ZipFile(HERE/"evidence.zip") as archive:
            archive.extractall(root)
        result=score(root)
        if args.check:
            if result != lc.read(HERE/"results.json"):
                sys.exit("Published results differ from replay")
            print("Verified frozen allocation, sealed handoffs, reviews and all paired scores.")
        else:
            print(json.dumps(result,indent=2))
