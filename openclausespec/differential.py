"""Compare typed editions and independently replay every concrete witness."""

import argparse
from collections import Counter
from itertools import product
import json
from pathlib import Path
from random import Random
import subprocess
import sys

import impact
from reference import decide, load_clause, read_json, valid_facts

MAX = 2**64 - 1
EDITION = dict(id="https://example.org/comparison", must="Meet all tests.",
               why="Check impact.", fix="Change the facts.", evidence="https://example.org/v1")
SIDES = ("previous", "proposed")
# Keep minimized pairs here so they run even when generation changes.
REGRESSIONS = [
    ({"🚀": 0}, {"🚀": False}),
    ({"x": True}, {"x": 1}),
    ({"x": {"max": MAX - 1}}, {"x": MAX}),
    ({"x": False, "y": 1}, {"z": {"min": 0}}),
]


def edition(require):
    return load_clause(json.dumps(dict(EDITION, require=require), ensure_ascii=False).encode())


def pair(left, right):
    return dict(previous=edition(left), proposed=edition(right))


def generated():
    for a, b in REGRESSIONS:
        yield pair(a, b)
    tests = [False, True, 0, 1, MAX - 1, MAX]
    tests += [{op: n} for op in ("min", "max") for n in (0, 1, MAX - 1, MAX)]
    for a, b in product(tests, repeat=2):
        yield pair({"x": a}, {"x": b})
    rng = Random(854)
    names = ["a", "A", "é", "e\u0301", "Ω", "🚀", "0", "true"]

    def requirements():
        return {k: rng.choice([*tests, rng.getrandbits(64), {"max": rng.getrandbits(64)},
                               {"min": rng.getrandbits(64)}])
                for k in rng.sample(names, rng.randint(1, len(names)))}

    for _ in range(192):
        yield pair(requirements(), requirements())
    yield dict(previous=edition({"a": True}), proposed=dict(edition({"a": 1}),
                                                           evidence="https://example.org/v2"))


def amendments(old):
    """Yield expected relations independently of the comparison algorithms."""
    rules = old["require"]
    yield "equivalent", dict(previous=old, proposed=dict(old, must="Reword the same requirement."))
    other = "https://example.org/recollect"
    if old["evidence"] == other:
        other += "/next"
    yield "different_contract", dict(previous=old, proposed=dict(old, evidence=other))

    extra = "additional"
    while extra in rules:
        extra += "_"
    extended = dict(old, require={**rules, extra: True})
    yield "stronger", dict(previous=old, proposed=extended)
    yield "weaker", dict(previous=extended, proposed=old)

    # Swapping a required key separates the pass sets but keeps their intersection.
    swapped = extended["require"].copy()
    del swapped[next(iter(rules))]
    yield "incomparable", dict(previous=old, proposed=dict(old, require=swapped))

    def incompatible(test):
        return 0 if type(test) is bool else False

    if len(rules) >= 2:
        both = {k: incompatible(rules[k]) for k in sorted(rules)[:2]}
        yield "incomparable", dict(previous=old, proposed=dict(old, require=rules | both))

    for key, test in rules.items():
        changed = dict(old, require={**rules, key: incompatible(test)})
        yield "incomparable", dict(previous=old, proposed=changed)
        if isinstance(test, dict):
            (op, value), = test.items()
            for step in (-1, 1):
                if 0 <= value + step <= MAX:
                    bound = {op: value + step}
                    changed = dict(old, require={**rules, key: bound})
                    tighter = (op == "min") == (step > 0)
                    yield "stronger" if tighter else "weaker", dict(previous=old, proposed=changed)


def internal(directory):
    paths = sorted(directory.glob("*.yaml"))
    if not paths:
        raise ValueError("no internal clauses")
    counts = Counter()
    for path in paths:
        old = load_clause(path.read_bytes())
        seen = set()
        for expected, case in amendments(old):
            actual = impact.compare(**case)["relation"]
            if actual != expected:
                raise ValueError(f"{path}: expected {expected}, got {actual}: {case}")
            seen.add(actual)
            counts[actual] += 1
            yield case
        if seen != {"stronger", "weaker", "equivalent", "incomparable", "different_contract"}:
            raise ValueError(f"{path}: incomplete amendment coverage")
    print(f"Internal synthetic amendments across {len(paths)} clauses: {dict(counts)}", file=sys.stderr)


def replay(case, facts):
    if not valid_facts(facts):
        raise ValueError("invalid witness")
    # JSON round-trip also checks the unsigned domain and key validity.
    checked = read_json(json.dumps(facts).encode())
    return tuple(decide(case[side]["require"], checked) for side in SIDES)


def reference_conflicts(case):
    """Check overlap using only the reference evaluator on individual requirements."""
    left, right = (case[side]["require"] for side in SIDES)

    def overlap(key):
        # If two closed ranges overlap, one endpoint witnesses it. Keep bool
        # and int probes in a list because False and 0 hash and compare alike.
        rules = [{key: left[key]}, {key: right[key]}]
        probes = [False, True, 0, MAX]
        for test in (left[key], right[key]):
            probes.extend(test.values() if isinstance(test, dict) else [test])
        return any(all(decide(rule, {key: value}) == "pass" for rule in rules) for value in probes)

    return sorted(k for k in left.keys() & right.keys() if not overlap(k))


def canonical(case, report, *, costs=False):
    """Project concrete reports and the Lean cost table onto one comparison."""
    if case["previous"]["evidence"] != case["proposed"]["evidence"]:
        if report != {"relation": "different_contract", "recollect": True} or report["recollect"] is not True:
            raise ValueError("wrong contract boundary")
        return report
    fields = {"relation", "counterexamples", "conflicts"}
    if not costs:
        fields.update(("previous_only", "proposed_only"))
    if set(report) != fields:
        raise ValueError("unexpected comparison fields")
    conflicts = report["conflicts"]
    if not isinstance(conflicts, list) or sorted(set(conflicts)) != conflicts:
        raise ValueError("invalid conflicts")
    if not isinstance(report["counterexamples"], list):
        raise ValueError("invalid transitions")
    sizes = {}
    for row in report["counterexamples"]:
        if set(row) != {"previous", "proposed", "size" if costs else "facts"}:
            raise ValueError("invalid transition fields")
        change = row["previous"], row["proposed"]
        if change in sizes or change[0] == change[1] or set(change) - {"pass", "unknown", "fail"}:
            raise ValueError("unexpected transition")
        if costs:
            size = row["size"]
            if type(size) is not int or size < 0:
                raise ValueError("invalid cost")
        else:
            if replay(case, row["facts"]) != change:
                raise ValueError("unreproducible transition")
            size = len(row["facts"])
        sizes[change] = size
    directions = []
    for i, side in enumerate(SIDES):
        separates = any(change[i] == "pass" for change in sizes)
        directions.append(separates)
        if not costs:
            facts = report[side + "_only"]
            if (facts is not None) != separates:
                raise ValueError("missing or spurious pass witness")
            if separates:
                actual = replay(case, facts)
                if (actual[i] != "pass" or actual[1-i] == "pass"
                        or len(facts) != len(case[side]["require"])):
                    raise ValueError("invalid pass witness")
    expected = {(False, False): "equivalent", (True, False): "stronger",
                (False, True): "weaker", (True, True): "incomparable"}
    if report["relation"] != expected[tuple(directions)]:
        raise ValueError("wrong pass-set relation")
    return report["relation"], report["conflicts"], sizes


def reductions(case):
    for side in SIDES:
        rules = case[side]["require"]
        for key, test in rules.items():
            if len(rules) > 1:
                remaining = {k: v for k, v in rules.items() if k != key}
                yield {**case, side: dict(case[side], require=remaining)}
            simple = False if type(test) is bool else 0
            if test != simple:
                yield {**case, side: dict(case[side], require={**rules, key: simple})}


def python_reports(cases):
    return [impact.compare(**case) for case in cases]


def external(binary, cases):
    payload = b"".join(json.dumps(case, ensure_ascii=False).encode() + b"\n" for case in cases)
    raw = subprocess.check_output([binary], input=payload, timeout=60)
    return [read_json(line) for line in raw.splitlines()]


def check(cases, oracle, engine=python_reports, *, costs=True):
    def first(batch):
        expected, actual = oracle(batch), engine(batch)
        if len(expected) != len(batch) or len(actual) != len(batch):
            raise ValueError("incomplete differential batch")
        for case, reference, report in zip(batch, expected, actual, strict=True):
            try:
                if canonical(case, reference, costs=costs) != canonical(case, report):
                    return case, f"{reference} != {report}"
                if "conflicts" in report and report["conflicts"] != reference_conflicts(case):
                    return case, "conflicts disagree with the reference evaluator"
            except (ValueError, TypeError, KeyError) as error:
                return case, str(error)
        return None

    if not cases:
        raise ValueError("empty differential batch")
    problem = first(cases)
    if problem:
        # Each accepted step deletes a key or simplifies a test. Preserve
        # nonempty clauses and batch attempts to amortize process startup.
        while smaller := list(reductions(problem[0])):
            reduced = first(smaller)
            if not reduced:
                break
            problem = reduced
        case, reason = problem
        raise ValueError(f"{reason}\nReplay pair: {json.dumps(case, ensure_ascii=False)}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine", type=Path)
    parser.add_argument("--standards", type=Path)
    args = parser.parse_args()
    batch = list(generated())
    if args.standards:
        batch.extend(internal(args.standards))
    check(batch, python_reports, lambda cases: external(args.engine.resolve(), cases), costs=False)
    print(f"Matched {len(batch)} comparisons with independent witness replay")
