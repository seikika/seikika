"""Evaluate a fleet report against a separately approved roster and revision pins."""

import argparse
from datetime import date, datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import sys


def unique_object(pairs):
    values = {}
    for key, value in pairs:
        if key in values:
            raise ValueError(f"duplicate key: {key}")
        values[key] = value
    return values


def decode(data):
    return json.loads(data, object_pairs_hook=unique_object)


def evaluate(roster, report, *, skipped, today):
    """The roster comes from the operator's trusted Git revision, outside collection."""
    if report.get("portalName") != roster["portal"] or not roster["portal"]:
        raise ValueError("report and roster must identify the same portal")
    expected = roster["projects"]
    exceptions = roster.get("allowInvalidUntil", {})
    if not isinstance(expected, dict) or not expected:
        raise ValueError(
            "a fleet coverage claim requires at least one expected project"
        )
    for pid, revision in expected.items():
        if not re.fullmatch(r"project:[1-9][0-9]*", pid) or (
            revision is not None and not re.fullmatch("[0-9a-f]{40}", revision)
        ):
            raise ValueError(f"invalid project or commit pin: {pid}")
    for pid, exception in exceptions.items():
        if (
            not expected.get(pid)
            or exception["revision"] != expected[pid]
            or not exception["decision"].strip()
        ):
            raise ValueError(f"invalid scoped exception: {pid}")
        if date.fromisoformat(exception["until"]).isoformat() != exception["until"]:
            raise ValueError(f"expected YYYY-MM-DD expiry for {pid}")

    scores = report["scores"].get("ci-config", {})
    fields = report["entities"]
    rows = {}
    for pid in sorted(set(expected) | set(scores)):
        score = scores.get(pid, {}).get("rules", {})
        observed = score.get("valid-config")
        revision = fields.get(pid, {}).get("fields", {}).get("revision")
        if pid not in expected:
            outcome = "unexpected"
        elif skipped:
            outcome = "skipped"
        elif pid not in scores:
            outcome = "missing"
        elif observed == "unknown" or observed is None:
            outcome = "unknown"
        elif observed not in ("pass", "fail"):
            raise ValueError(f"unrecognized rule outcome for {pid}: {observed}")
        elif expected[pid] is None:
            outcome = "unpinned"
        elif revision != expected[pid]:
            outcome = "stale"
        elif (
            observed == "fail"
            and pid in exceptions
            and today <= date.fromisoformat(exceptions[pid]["until"])
        ):
            outcome = "excepted"
        else:
            outcome = observed
        rows[pid] = {"observed": observed, "revision": revision, "outcome": outcome}
        if outcome == "excepted":
            rows[pid]["decision"] = exceptions[pid]["decision"]
    return {
        "passed": all(r["outcome"] in ("pass", "excepted") for r in rows.values()),
        "subjects": rows,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("roster", type=Path)
    parser.add_argument(
        "report", type=Path, help="report.json from seikika report -o web"
    )
    parser.add_argument(
        "--skipped", action="store_true", help="collection was skipped by this CI job"
    )
    args = parser.parse_args()
    try:
        policy = args.roster.read_bytes()
        data = args.report.read_bytes()
        result = evaluate(
            decode(policy),
            decode(data),
            skipped=args.skipped,
            today=datetime.now(timezone.utc).date(),
        )
        result["rosterSha256"] = hashlib.sha256(policy).hexdigest()
        result["reportSha256"] = hashlib.sha256(data).hexdigest()
    except (ValueError, KeyError, TypeError, AttributeError, OSError) as error:
        print(f"cannot evaluate fleet coverage: {error}", file=sys.stderr)
        return 2
    print(json.dumps(result, indent=2))
    return 0 if result["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
