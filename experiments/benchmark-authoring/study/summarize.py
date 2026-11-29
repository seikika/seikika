"""Join sealed blind scores to the released allocation and recount the registered measures."""

import argparse
import hashlib
import json
from pathlib import Path
from statistics import median


def read(path):
    return json.loads(path.read_text())


def spread(values):
    known = [value for value in values if value is not None]
    if len(known) != len(values):
        return {"reported": len(known), "attempts": len(values)}
    return {"min": min(known), "median": median(known), "max": max(known)}


def summarize(runs, adjudication):
    assignment_path = runs / "allocation.json"
    commitment = read(runs / "assignment-commitment.json")
    if hashlib.sha256(assignment_path.read_bytes()).hexdigest() != commitment["sha256"]:
        raise ValueError("Released allocation differs from the sealed commitment")
    allocation = {row["id"]: row["arm"] for row in read(assignment_path)}
    blinded = read(adjudication)
    if (
        blinded["judgeSha256"]
        != hashlib.sha256(Path(__file__).with_name("judge.py").read_bytes()).hexdigest()
    ):
        raise ValueError("Judgments were produced by a different grader")
    if (
        len(blinded["results"]) != 6
        or len(allocation) != 6
        or {row["id"] for row in blinded["results"]} != set(allocation)
    ):
        raise ValueError("Expected one sealed judgment and allocation per author")
    rows = []
    for score in blinded["results"]:
        ident = score["id"]
        receipt = read(runs / "receipts" / (ident + ".json"))
        if receipt["id"] != ident or receipt["arm"] != allocation[ident]:
            raise ValueError("Receipt disagrees with released allocation for " + ident)
        authored = runs / "submissions" / ident
        python_lines = sum(
            len(file.read_bytes().splitlines()) for file in authored.rglob("*.py")
        )
        rows.append(
            {
                "id": ident,
                "arm": allocation[ident],
                "primary": score["primarySuccess"],
                "correct": score["correctDecisions"],
                "ungraded": score["missingDecisions"],
                "observedBothRuns": score["observedBothSuppliedSubjects"],
                "planSeenBeforeRun": score["planObservedBeforeFirstInvocation"],
                "missingDeliverables": score["missingDeliverables"],
                "sessionStatus": receipt["status"],
                "wallSeconds": receipt["wallSeconds"],
                "toolCalls": receipt["toolCalls"],
                "pythonLines": python_lines,
                "observedFullSkillRead": bool(receipt["uptake"]["completeSkillReadAt"]),
                "observedCliChecks": len(receipt["uptake"]["cliChecks"]),
                "tokens": (receipt["tokenUsage"] or {}).get("totalTokens"),
            }
        )
    groups = {}
    for arm in ("scratch", "standard"):
        members = [row for row in rows if row["arm"] == arm]
        if len(members) != 3:
            raise ValueError("Expected three authors per arm")
        groups[arm] = {
            "fullySuccessful": sum(row["primary"] for row in members),
            "observedBothRuns": sum(row["observedBothRuns"] for row in members),
            "observedPreRunPlans": sum(
                row["planSeenBeforeRun"] is True for row in members
            ),
            "spread": {
                key: spread([row[key] for row in members])
                for key in (
                    "correct",
                    "wallSeconds",
                    "toolCalls",
                    "tokens",
                    "pythonLines",
                )
            },
        }
    yes = groups["standard"]["fullySuccessful"]
    advantage = yes >= 2 and yes - groups["scratch"]["fullySuccessful"] >= 2
    return {
        "caseCount": blinded["caseCount"],
        "authors": rows,
        "arms": groups,
        "registeredAdvantageThresholdMet": advantage,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("adjudication", type=Path)
    args = parser.parse_args()
    print(json.dumps(summarize(args.runs, args.adjudication), indent=2))
