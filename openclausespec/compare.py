"""Run blind cases on two separate implementations, including exact uint64 neighbors."""

import json
from pathlib import Path
import subprocess
import tempfile

from reference import evaluate


def compare(cases):
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "cases.json"
        path.write_text(
            json.dumps([{k: v for k, v in c.items() if k != "expected"} for c in cases])
        )
        actual = json.loads(
            subprocess.check_output(["node", "independent/cli.mjs", path])
        )
    for case, js in zip(cases, actual, strict=True):
        facts = case["facts"]
        py = evaluate(
            case["clause"].encode(),
            None if facts is None else facts.encode(),
            subject_matches=case.get("subject_matches", True),
            evidence=case.get("evidence"),
        )
        if py != js or py != case["expected"]:
            raise ValueError((case["name"], case["expected"], py, js))
    print(f"Python and JavaScript agree on {len(cases)} decisions")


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
                    name=f"{op}-{limit}-{n}",
                    clause=clause,
                    facts=json.dumps({"value": n}),
                    expected=expected,
                )


if __name__ == "__main__":
    compare(json.loads(Path("conformance.json").read_text()))
    compare(
        [
            dict(
                name=name,
                clause=Path(f"examples/{name}.yaml").read_text(),
                facts=json.dumps(facts),
                expected=expected,
            )
            for name, facts, expected in json.loads(Path("vectors.json").read_text())
        ]
    )
    compare(list(boundaries()))
