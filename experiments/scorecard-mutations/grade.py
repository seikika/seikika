"""Grade a complete CLI test run against the untouched assertion roster."""

import hashlib
import json
from pathlib import Path


def grade(roster, refs, cards, code, report):
    rows = report.get("results", [])
    if not roster or [(r["file"], r["name"]) for r in rows] != roster:
        return dict(status="invalid")
    if any(type(r.get("passed")) is not bool for r in rows):
        return dict(status="invalid")
    failures = {i: row.get("error") for i, row in enumerate(rows) if not row["passed"]}
    if (
        code != int(bool(failures))
        or type(report.get("failed")) is not int
        or report["failed"] != len(failures)
    ):
        return dict(status="invalid")
    errors = {
        i: msg for i, msg in failures.items() if msg != "evaluated to Bool(false)"
    }
    hits = {
        card: [i for i in failures if i not in errors and card in refs[i]]
        for card in cards
    }
    if not failures:
        status = "survived"
    elif cards and all(hits.values()):
        status = "killed"
    else:
        status = "invalid" if errors else "unrelated"
    return dict(status=status, hits=hits, errors=errors, failures=list(failures))


if __name__ == "__main__":
    roster = [("suite", "target"), ("suite", "other")]
    miss = "No such key: evidence"
    hit = "evaluated to Bool(false)"

    def caught(a, b, code, count=2, cards=("A",)):
        rows = [
            dict(file=f, name=n, passed=e is None, error=e)
            for (f, n), e in zip(roster, [a, b])
        ]
        report = dict(results=rows[:count], failed=sum(not r["passed"] for r in rows))
        return grade(roster, [{"A"}, {"B"}], cards, code, report)["status"] == "killed"

    print(
        json.dumps(
            dict(
                hit=caught(hit, None, 1),
                other=caught(None, hit, 1),
                partial=caught(hit, None, 1, 1),
                green=caught(None, None, 0),
                crash=caught(hit, None, 2),
                mixed=caught(hit, miss, 1),
                missing=caught(miss, None, 1),
                shared=caught(hit, None, 1, cards=("A", "B")),
                benchmarkSha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
            ),
            indent=2,
        )
    )
