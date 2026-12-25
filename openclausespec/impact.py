"""Compare OpenClauseSpec pass sets and replay a fixed roster of signed receipts."""

import argparse
from collections import Counter, defaultdict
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


# The larger rank wins in a conjunction. A definite failure overrides missing facts.
PASS, UNKNOWN, FAIL = range(3)
STATUSES = {PASS: "pass", UNKNOWN: "unknown", FAIL: "fail"}


def outcome(bounds, value):
    if bounds is None:
        return PASS  # This edition ignores the key.
    lo, hi = bounds
    if type(value) is not type(lo):
        return UNKNOWN
    return PASS if lo <= value <= hi else FAIL


def local_choices(a, b):
    """One value per reachable pair of decisions on this key, omission first."""
    # Unsigned comparisons only change at a lower bound or just above an upper
    # bound. Keep booleans out of the integer set (False == 0 in Python).
    starts = {0}
    for bounds in (a, b):
        if bounds and type(bounds[0]) is int:
            lo, hi = bounds
            starts.add(lo)
            if hi < 2**64 - 1:
                starts.add(hi + 1)
    choices = {}
    for value in (None, False, True, *sorted(starts)):
        choices.setdefault((outcome(a, value), outcome(b, value)), value)
    return choices


def decision_changes(left, right):
    """Find a smallest fact object for each possible change, without a Cartesian product.

    Future keys see only the two accumulated verdicts. Keep at most nine
    prefixes, sharing their histories instead of copying facts at each step.
    """
    states = {(PASS, PASS): (0, None)}
    for key in sorted(left.keys() | right.keys()):
        a = interval(left[key]) if key in left else None
        b = interval(right[key]) if key in right else None
        following = {}
        for (x, y), value in local_choices(a, b).items():
            for (i, j), (size, history) in states.items():
                pair = max(i, x), max(j, y)
                cost = size + (value is not None)
                if pair not in following or cost < following[pair][0]:
                    tail = history if value is None else (key, value, history)
                    following[pair] = cost, tail
        states = following

    rows = []
    for (i, j), (_, tail) in sorted(states.items()):
        if i == j:
            continue
        facts = {}
        while tail is not None:
            key, value, tail = tail
            facts[key] = value
        rows.append(dict(previous=STATUSES[i], proposed=STATUSES[j], facts=facts))
    return rows


def compare(previous, proposed):
    if previous["evidence"] != proposed["evidence"]:
        return {"relation": "different_contract", "recollect": True}
    left, right = previous["require"], proposed["require"]
    return dict(**pass_sets(left, right), counterexamples=decision_changes(left, right))


def pass_sets(left, right):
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


def pair_finding(a, b):
    result = pass_sets(a["require"], b["require"])
    kind = result["relation"]
    if result["conflicts"]:
        return dict(kind="contradiction", facts=result["conflicts"])
    if kind == "equivalent":
        return dict(kind="equivalent")
    if kind in ("stronger", "weaker"):
        implied = a if kind == "stronger" else b
        return dict(kind="redundant", implied=implied["id"])
    return None


def collective_support(target, sources):
    """For a consistent group, each endpoint can come from a different clause."""
    support = set()
    for key, test in target["require"].items():
        lo, hi = interval(test)
        lower = upper = None
        for clause in sources:
            if clause is target or key not in clause["require"]:
                continue
            start, end = interval(clause["require"][key])
            if start >= lo and lower is None:
                lower = clause["id"]
            if end <= hi and upper is None:
                upper = clause["id"]
            if lower and upper:
                break
        if lower is None or upper is None:
            return None
        support.update((lower, upper))
    return sorted(support)


def analyze(clauses):
    """Assume a common subject and one observation per contract."""
    groups = defaultdict(list)
    seen = set()
    for clause in sorted(clauses, key=lambda c: c["id"]):
        if clause["id"] in seen:
            raise ValueError("choose one edition per clause ID")
        seen.add(clause["id"])
        groups[clause["evidence"]].append(clause)

    findings = []
    compared = 0
    skipped = []
    for evidence, group in groups.items():
        implied = set()
        consistent = True
        for a, b in combinations(group, 2):
            compared += 1
            pair = pair_finding(a, b)
            if pair is None:
                continue
            if pair["kind"] != "equivalent":
                pair["counterexamples"] = [
                    dict(left=row["previous"], right=row["proposed"], facts=row["facts"])
                    for row in decision_changes(a["require"], b["require"])
                ]
            findings.append(
                dict(left=a["id"], right=b["id"], evidence=evidence, **pair)
            )
            if pair["kind"] == "contradiction":
                consistent = False
            elif pair["kind"] == "equivalent":
                implied.update((a["id"], b["id"]))
            else:
                implied.add(pair["implied"])
        if not consistent:
            skipped.append(evidence)
            continue
        for target in group:
            if target["id"] in implied or len(group) < 3:
                continue
            support = collective_support(target, group)
            if support:
                findings.append(
                    dict(
                        kind="collective",
                        evidence=evidence,
                        implied=target["id"],
                        sources=support,
                    )
                )

    return dict(
        clauses=len(seen),
        contracts=len(groups),
        compared_pairs=compared,
        assumption="Assume all supplied clauses apply together to one subject with one observation per contract.",
        skipped_collective=skipped,
        findings=findings,
    )


def describe_scan(report):
    yield report["assumption"]
    yield f"{report['clauses']} clauses, {report['contracts']} contracts, {report['compared_pairs']} pairs."
    for item in report["findings"]:
        kind = item["kind"]
        if kind == "collective":
            line = " and ".join(item["sources"]) + " together imply " + item["implied"]
        else:
            a, b = item["left"], item["right"]
            if kind == "contradiction":
                line = f"{a} and {b} conflict on {json.dumps(item['facts'])}"
            elif kind == "equivalent":
                line = f"{a} and {b} have the same pass conditions"
            else:
                source = b if item["implied"] == a else a
                line = f"{source} implies {item['implied']}"
        yield f"{line} ({item['evidence']})"
        for row in item.get("counterexamples", []):
            yield (f"  {item['left']} {row['left']}, {item['right']} {row['right']} "
                   f"for {json.dumps(row['facts'], sort_keys=True)} (synthetic).")
    for evidence in report["skipped_collective"]:
        yield f"Skipped collective implications for inconsistent contract {evidence}."


def describe_diff(report):
    if report.get("recollect"):
        yield f"{report['id']} changed evidence contract. Collect fresh evidence before replay."
        return
    yield f"The proposed edition of {report['id']} is {report['relation']}."
    for side in ("previous", "proposed"):
        facts = report[side + "_only"]
        if facts is not None:
            yield f"Only the {side} edition passes for {json.dumps(facts, sort_keys=True)}."
    for row in report["counterexamples"]:
        yield (f"Synthetic {row['previous']} -> {row['proposed']} "
               f"for {json.dumps(row['facts'], sort_keys=True)}.")
    if report["conflicts"]:
        yield f"No common pass on {json.dumps(report['conflicts'])}."
    if "replay" in report:
        for transition, count in report["replay"]["transitions"].items():
            yield f"{count} subjects {transition}"
        for row in report["replay"]["rows"]:
            yield (
                f"{json.dumps(row['name'])} {row['previous']} ({row['previous_basis']})"
                f" -> {row['proposed']} ({row['proposed_basis']})"
            )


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
    scan = commands.add_parser(
        "analyze", help="check co-applicable clauses by contract"
    )
    scan.add_argument("clauses", type=Path, nargs="+")
    diff = commands.add_parser("diff", help="compare two editions of one clause")
    diff.add_argument("previous", type=Path)
    diff.add_argument("proposed", type=Path)
    diff.add_argument(
        "--roster", type=Path, help="also replay signed historical evidence"
    )
    diff.add_argument("--verifier", default="seikika-verify")
    for command in (scan, diff):
        command.add_argument("--format", choices=("json", "text"), default="json")
    args = parser.parse_args()
    try:
        if args.command == "analyze":
            report = analyze(load_clause(p.read_bytes()) for p in args.clauses)
            print(
                "\n".join(describe_scan(report))
                if args.format == "text"
                else json.dumps(report, indent=2)
            )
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
        print(
            "\n".join(describe_diff(report))
            if args.format == "text"
            else json.dumps(report, indent=2)
        )
        return 0
    except (ValueError, OSError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    raise SystemExit(main())
