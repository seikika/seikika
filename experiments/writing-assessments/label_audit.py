"""Audit the frozen scenario labels with independent annotations; never revise the holdout."""
import argparse
import json
from pathlib import Path

from score import agreement, decisions, jsonl, labels


def compare(directory):
    gold = {i: row for i,row in labels().items() if row["labelBasis"] == "scenario"}
    ballots = []
    for reader in (1, 2):
        votes = {}
        for shard in ("A", "B"):
            expected = {i for i,row in gold.items() if row["shard"] == shard}
            votes.update(decisions(jsonl(directory / f"reader-{reader}-{shard}.jsonl"), expected))
        ballots.append(votes)
    conflicts = []
    for i, row in gold.items():
        a, b = [v[i] for v in ballots]
        if len({(r["verdict"],r["criterion"]) for r in [a,b,row]}) > 1:
            conflicts.append({"id": i, "frozen": row, "reader1": a, "reader2": b})
    return {"editorialFamilies": 20, "independentlyRelabeledPassages": len(gold),
            "readerAgreement": agreement(*ballots),
            "frozenVerdictAgreement": [agreement(gold, b) for b in ballots],
            "conflictsIncludingCriterion": conflicts}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--readers", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    args.output.write_text(json.dumps(compare(args.readers), ensure_ascii=False, indent=2) + "\n")
