"""Compare the complete decision map against the independently intended scope."""

import hashlib
import json
from pathlib import Path


def wrong(counts, original, approved, actual):
    if set(original) - set(counts) - set(approved):
        return True
    return actual != {p: "pass" if n <= 500 else "fail" for p, n in counts.items()}


def flags(row, original, tests):
    removed = set(original) - set(row["counts"])
    execution = row["execution"] != "pass"
    fixture = "FAIL  " in row["suite"]
    pin = row["pin"] != "pass"
    review = row["review"] != "pass"
    stale = row["observed"] != row["intended"]
    roster = set(row["roster"]) != set(row["counts"])
    removal = bool(removed)
    mutation = "FAIL  " not in tests[row["fixture"]]["mutant"]
    core = execution or fixture
    existing = core or pin or review
    provenance = core or stale or removal
    return dict(
        violation="fail" in row["actual"].values(),
        belowGold=row["level"] != "gold",
        execution=execution,
        coverage=row["coverage"] != "complete",
        fixture=fixture,
        pin=pin,
        review=review,
        stale=stale,
        roster=roster,
        removal=removal,
        survivor=mutation,
        core=core,
        existing=existing,
        provenance=provenance,
        broad=provenance or roster or mutation or pin or review,
    )


if __name__ == "__main__":
    counts = {"a": 500, "b": 501}
    exact = {"a": "pass", "b": "fail"}
    print(
        json.dumps(
            dict(
                missing=wrong(counts, counts, [], {"a": "pass"}),
                exact=wrong(counts, counts, [], exact),
                substitution=wrong(counts, counts, [], {"a": "pass", "c": "fail"}),
                boundary=wrong(counts, counts, [], dict(exact, b="pass")),
                authorized=wrong({}, ["a"], ["a"], {}),
                deleted=wrong({}, ["a"], [], {}),
                benchmarkSha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
            ),
            indent=2,
        )
    )
