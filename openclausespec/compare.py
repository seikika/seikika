"""Check a trusted external decision engine against the public corpus and reference."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from reference import assess, expectation, read_json, valid_facts

ROOT = Path(__file__).resolve().parent
PROFILE = (ROOT / "VERSION").read_text().strip()
DEFAULT = ["node", str(ROOT / "independent/cli.mjs"), "--structured"]
STATUSES = ("pass", "fail", "unknown", "invalid-clause")


def reference(case):
    return assess(
        case["clause"].encode(),
        None if case["facts"] is None else case["facts"].encode(),
        subject_matches=case.get("subject_matches", True),
        evidence=case.get("evidence"),
    )


def run(engine, cases, structured=False):
    if not cases:
        raise ValueError("empty corpus")
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "cases.json"
        path.write_text(json.dumps([{k: v for k, v in c.items() if k not in ("expected", "expected_basis")} for c in cases]))
        raw = subprocess.check_output([*engine, path, PROFILE], timeout=120)
    actual = json.loads(raw)
    if not isinstance(actual, list) or len(actual) != len(cases):
        raise ValueError("expected one valid decision per case in input order")
    for value in actual:
        if structured:
            if (not isinstance(value, dict) or set(value) != {"status", "basis"}
                    or value["status"] not in STATUSES or not isinstance(value["basis"], str)):
                raise ValueError("expected a structured decision per case")
        elif value not in STATUSES:
            raise ValueError("expected a status per case")
    return actual


def shrink(engine, case, py, observed, structured):
    """Try deleting one fact at a time. Keep raw malformed observations intact."""
    if case["facts"] is None or expectation(case) != py:
        return case
    try:
        facts = read_json(case["facts"].encode())
    except (ValueError, RecursionError):
        return case
    if not valid_facts(facts):
        return case
    for key in sorted(facts):
        smaller = {k: v for k, v in facts.items() if k != key}
        trial = dict(case, facts=json.dumps(smaller))
        if reference(trial) == py and run(engine, [trial], structured) == [observed]:
            facts, case = smaller, trial
    return case


def compare(cases, engine=None, minimize=False, structured=False):
    if engine is None:
        engine, structured = DEFAULT, True
    differences = []
    for index, (case, observed) in enumerate(zip(cases, run(engine, cases, structured), strict=True)):
        py = reference(case)
        comparable = py if structured else py["status"]
        if comparable != observed or py != expectation(case):
            row = dict(index=index, case=case, reference=comparable, observed=observed)
            if minimize:
                row["reduced"] = shrink(engine, case, py, observed, structured)
            differences.append(row)
    digest = sha256(json.dumps(cases, sort_keys=True).encode()).hexdigest()
    return dict(profile=PROFILE, corpus_sha256=digest, count=len(cases),
                structured=structured, differences=differences)


def boundaries():
    for limit in [0, 1, 2**31, 2**53, 2**63, 2**64 - 1]:
        for n in [limit - 1, limit, limit + 1]:
            for op in ("min", "max", "exact"):
                ok = {"min": n >= limit, "max": n <= limit, "exact": n == limit}[op]
                expected = (
                    "unknown" if n < 0 or n >= 2**64 else "pass" if ok else "fail"
                )
                rule = (
                    str(limit) if op == "exact" else "{" + op + ": " + str(limit) + "}"
                )
                clause = (
                    "id: https://a.b/c\nmust: Bound.\nwhy: Risk.\nfix: Retry.\nevidence: https://a.b/v1\nrequire:\n  value: "
                    + rule
                    + "\n"
                )
                yield dict(
                    **({"expected_basis": "invalid_statement"} if expected == "unknown" else {}),
                    name=f"{op}-{limit}-{n}",
                    clause=clause,
                    facts=json.dumps({"value": n}),
                    expected=expected,
                )


def defaults():
    yield from json.loads((ROOT / "conformance.json").read_text())
    for name, facts, expected in json.loads((ROOT / "vectors.json").read_text()):
        yield dict(name=name, clause=(ROOT / f"examples/{name}.yaml").read_text(),
                   facts=json.dumps(facts), expected=expected)
    generated = json.loads((ROOT / "generated.json").read_text())
    for i, (facts, expected) in enumerate(generated["vectors"]):
        yield dict(name=f"lean-{i}", clause=generated["clause"], facts=json.dumps(facts), expected=expected)
    yield from boundaries()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--corpus", type=Path)
    parser.add_argument("--export", action="store_true", help="emit the public cases for another reader")
    parser.add_argument("--minimize", action="store_true")
    parser.add_argument("--structured", action="store_true", help="require status and basis from an external engine")
    parser.add_argument("--engine", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if args.engine == []:
        parser.error("provide an engine executable")
    cases = read_json(args.corpus.read_bytes()) if args.corpus else list(defaults())
    if args.export:
        print(json.dumps(cases))
        sys.exit(0)
    report = compare(cases, args.engine, args.minimize, args.structured)
    directory = os.environ.get("OPENCLAUSE_REPLAY_DIR")
    if directory and args.corpus is None and args.engine is None and not report["differences"]:
        with (Path(directory) / "public.json").open("x") as output:
            json.dump(report, output)
    print(json.dumps(report, indent=2))
    raise SystemExit(int(bool(report["differences"])))
