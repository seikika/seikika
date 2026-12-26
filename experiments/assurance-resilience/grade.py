"""Targeted independent alarm attribution. Higher scores predict more detections."""

from itertools import combinations
from pathlib import Path
import hashlib
import json


def detected(card, row):
    return (
        card + ":" + row["path"] in row["missing"]
        or card + " fail" in row["failed"]
        or row["state"] == "fail"
    )


def concordance(scores, hits):
    credits = []
    for a, b in combinations(scores, 2):
        if hits[a] == hits[b]:
            continue
        product = (scores[a] - scores[b]) * (hits[a] - hits[b])
        credits.append(0.5 if product == 0 else int(product > 0))
    if not credits:
        raise ValueError("No unequal outcomes")
    return sum(credits) / len(credits)


if __name__ == "__main__":

    def alarm(ids=(), failed=(), state="pass"):
        return detected(
            "a", dict(path="src/x", missing=ids, failed=failed, state=state)
        )

    ranks = dict(a=0, b=1)
    print(
        json.dumps(
            dict(
                hit=alarm(["a:src/x"]),
                other=alarm(["a:src/y"]),
                otherCard=alarm(failed=["b fail"]),
                test=alarm(failed=["a fail"]),
                absent=alarm(state=None),
                tie=concordance(dict(a=0, b=0), ranks) == 0.5,
                reverse=concordance(dict(a=1, b=0), ranks) > 0,
                benchmarkSha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
            ),
            indent=2,
        )
    )
