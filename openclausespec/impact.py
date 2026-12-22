"""Compare OpenClauseSpec pass sets and replay a fixed roster of signed receipts."""

import argparse
from collections import Counter
from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path
import subprocess


def interval(test):
    """Inclusive endpoints. Keep booleans distinct from Python integers."""
    if isinstance(test, dict):
        return test.get("min", 0), test.get("max", 2**64 - 1)
    return test, test


def disjoint(left, right):
    lo, hi = interval(left)
    start, end = interval(right)
    return type(lo) is not type(start) or hi < start or end < lo


def witness(source, target):
    """Return facts passing source but not target, or None for implication.

    Each key is independent. A missing constraint permits omission, and
    containment of closed intervals is decided by their endpoints.
    """
    facts = {key: interval(test)[0] for key, test in source.items()}
    for key, test in sorted(target.items()):
        if key not in source:
            return facts
        lo, hi = interval(test)
        start, end = interval(source[key])
        if type(start) is not type(lo) or type(start) is bool and start != lo:
            return facts
        # Prefer the nearest separating integer to an extreme uint64 value.
        if start < lo:
            return {**facts, key: min(end, lo - 1)}
        if end > hi:
            return {**facts, key: max(start, hi + 1)}
    return None


def compare(previous, proposed):
    if previous["evidence"] != proposed["evidence"]:
        return {"relation": "different_contract", "recollect": True}
    left, right = previous["require"], proposed["require"]
    conflicts = sorted(k for k in left.keys() & right if disjoint(left[k], right[k]))
    old_only = witness(left, right)
    new_only = witness(right, left)
    relation = {
        (False, False): "equivalent",
        (True, False): "stronger",
        (False, True): "weaker",
        (True, True): "incomparable",
    }[old_only is not None, new_only is not None]
    return dict(
        relation=relation,
        conflicts=conflicts,
        previous_only=old_only,
        proposed_only=new_only,
    )


def analyze(clauses):
    """Assume a common subject and one observation per contract."""
    ordered = sorted(clauses, key=lambda c: c["id"])
    if len({c["id"] for c in ordered}) != len(ordered):
        raise ValueError("choose one edition per clause ID")
    findings = []
    compared = 0
    for a, b in combinations(ordered, 2):
        if a["evidence"] != b["evidence"]:
            continue
        compared += 1
        result = compare(a, b)
        kind = result["relation"]
        if result["conflicts"]:
            finding = dict(kind="contradiction", facts=result["conflicts"])
        elif kind == "equivalent":
            finding = dict(kind="equivalent")
        elif kind in ("stronger", "weaker"):
            implied = a if kind == "stronger" else b
            finding = dict(kind="redundant", implied=implied["id"])
        else:
            continue
        findings.append(
            dict(left=a["id"], right=b["id"], evidence=a["evidence"], **finding)
        )
    return dict(clauses=len(ordered), compared_pairs=compared, findings=findings)


def assess(verifier, path, edition, roster, pin):
    result = subprocess.run(
        [
            verifier,
            "assess",
            path,
            roster,
            "--edition",
            edition,
            "--roster-sha256",
            pin,
            "--json",
        ],
        stdout=subprocess.PIPE,
    )
    if result.returncode not in (0, 1, 2):
        raise ValueError(f"assessment failed for {path}")
    report = json.loads(result.stdout)
    if report["format"] != "seikika/assessment/v1":
        raise ValueError("unsupported assessment format")
    rows = {row["name"]: row for row in report["rows"]}
    if not rows or len(rows) != len(report["rows"]):
        raise ValueError("expected one assessment per subject in a nonempty roster")
    return rows


def replay(verifier, roster, editions):
    pin = sha256(roster.read_bytes()).hexdigest()
    before, after = (
        assess(verifier, path, edition, roster, pin) for path, edition in editions
    )
    if before.keys() != after.keys():
        raise ValueError("subject inventory changed during replay")
    rows = []
    counts = Counter()
    for name, old in sorted(before.items()):
        new = after[name]
        receipt = old.get("receipt_sha256")
        if old.get("expected_sha256") != new.get("expected_sha256"):
            raise ValueError(f"subject changed during replay for {name}")
        if receipt != new.get("receipt_sha256"):
            raise ValueError(f"receipt changed during replay for {name}")
        counts[old["status"] + "->" + new["status"]] += 1
        rows.append(
            dict(
                name=name,
                receipt_sha256=receipt,
                previous=old["status"],
                proposed=new["status"],
                previous_basis=old["basis"],
                proposed_basis=new["basis"],
            )
        )
    return dict(roster_sha256=pin, transitions=dict(counts), rows=rows)


def main():
    from reference import load_clause

    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    scan = commands.add_parser("analyze", help="check co-applicable clauses pairwise")
    scan.add_argument("clauses", type=Path, nargs="+")
    diff = commands.add_parser("diff", help="compare two editions of one clause")
    diff.add_argument("previous", type=Path)
    diff.add_argument("proposed", type=Path)
    diff.add_argument(
        "--roster", type=Path, help="also replay signed historical evidence"
    )
    diff.add_argument("--verifier", default="seikika-verify")
    args = parser.parse_args()
    try:
        if args.command == "analyze":
            report = analyze(load_clause(p.read_bytes()) for p in args.clauses)
            print(json.dumps(report, indent=2))
            return int(any(f["kind"] == "contradiction" for f in report["findings"]))
        paths = (args.previous, args.proposed)
        raw = [p.read_bytes() for p in paths]
        old, new = map(load_clause, raw)
        if old["id"] != new["id"]:
            raise ValueError("expected two editions of the same clause ID")
        pins = [sha256(data).hexdigest() for data in raw]
        report = dict(
            id=old["id"],
            previous_sha256=pins[0],
            proposed_sha256=pins[1],
            **compare(old, new),
        )
        if args.roster and not report.get("recollect"):
            report["replay"] = replay(args.verifier, args.roster, zip(paths, pins))
        print(json.dumps(report, indent=2))
        return 0
    except (ValueError, OSError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    raise SystemExit(main())
