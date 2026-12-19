"""Compare logical access paths in two complete Seikika workload reports."""

import json
import sys
from pathlib import Path


def paths(report):
    if (
        report["portal"] != "security-catalog"
        or report["format"] != "seikika-report/v1"
    ):
        raise ValueError("unexpected report")
    rows = report["scores"]["workload"]
    if not rows:
        raise ValueError("empty workload report")
    result = set()
    for pod, row in rows.items():
        if any(
            row["rules"][rule] not in ("pass", "fail")
            for rule in ("review-access", "accountable")
        ):
            raise ValueError(f"incomplete score for {pod}")
        if row["rules"]["review-access"] == "pass":
            continue
        evidence = row["evidence"]["review-access"]
        if not evidence:
            raise ValueError(f"missing path for {pod}")
        for services, target, account, grant, _owner in evidence:
            if target != pod or not services:
                raise ValueError(f"bad evidence for {pod}")
            for service in services:
                result.add((service, pod, account, grant))
    return result


def changes(before, after):
    old, new = paths(before), paths(after)
    return {"added": sorted(new - old), "noLongerObserved": sorted(old - new)}


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: python3 changes.py before.json after.json")
    try:
        delta = changes(*(json.loads(Path(f).read_text()) for f in sys.argv[1:]))
    except (OSError, ValueError, TypeError, KeyError) as exc:
        print(f"incomplete evidence: {exc}", file=sys.stderr)
        sys.exit(2)
    print(json.dumps(delta, indent=2))
    sys.exit(int(bool(delta["added"] or delta["noLongerObserved"])))
