"""Executable semantics for well-formed clauses and predicates. Requires PyYAML."""
from hashlib import sha256
import json
import sys
from pathlib import Path

import yaml


def decide(require, facts):
    status = "pass"
    for name, rule in require.items():
        actual = facts.get(name)
        if isinstance(rule, dict):
            op, threshold = next(iter(rule.items()))
            expected = int
        else:
            op, threshold = "equal", rule
            expected = type(rule)
        if type(actual) is not expected:
            status = "unknown"
        elif not {"equal": actual == threshold,
                  "min": actual >= threshold,
                  "max": actual <= threshold}[op]:
            return "fail"
    return status


def measure(require, cases):
    """Observe existing example decisions. No policy thresholds live here."""
    uncovered = set(require)
    counts = {"passes": 0, "unknowns": 0, "disagreements": 0}
    for facts, expected in cases:
        actual = decide(require, facts)
        if actual != expected:
            counts["disagreements"] += 1
        elif actual == "pass":
            counts["passes"] += 1
        elif actual == "unknown":
            counts["unknowns"] += 1
        else:
            # A failure isolates a requirement only when all other comparisons pass.
            outcomes = {name: decide({name: rule}, facts) for name, rule in require.items()}
            failures = [name for name, status in outcomes.items() if status == "fail"]
            if len(failures) == 1 and "unknown" not in outcomes.values():
                uncovered.discard(failures[0])
    return dict(counts, untested=len(uncovered)), sorted(uncovered)


def examples(path, vectors):
    require = yaml.safe_load(path.read_bytes())["require"]
    return measure(require, ((facts, expected) for name, facts, expected in vectors
                             if name == path.stem))


if __name__ == "__main__":
    root = Path(__file__).resolve().parent
    vectors = json.loads((root / "vectors.json").read_text())
    if len(sys.argv) == 2:
        facts, _ = examples(Path(sys.argv[1]), vectors)
        print(json.dumps({"predicateType": "https://example.org/evidence/clause-examples/v1",
                          "predicate": facts}))
    else:
        examples_dir = root / "examples"
        expected = {"backups", "behavior", "selection", "suite", "tests"}
        files = sorted(p for p in examples_dir.rglob("*") if p.suffix in {".yaml", ".yml"})
        if set(files) != {examples_dir / f"{name}.yaml" for name in expected}:
            raise SystemExit("Review the inventory of governed clauses before adding or retiring one.")
        if {v[0] for v in vectors} != expected:
            raise SystemExit("Examples must cover the entire governed inventory.")
        policy_bytes = (examples_dir / "behavior.yaml").read_bytes()
        if sha256(policy_bytes).hexdigest() != (root / "behavior.sha256").read_text().strip():
            raise SystemExit("Review the proposed policy against the prior edition before changing the pin.")
        policy = yaml.safe_load(policy_bytes)["require"]
        failures = []
        for path in files:
            facts, untested = examples(path, vectors)
            status = decide(policy, facts)
            print(path.name, status, facts)
            if status != "pass":
                failures.append((path.name, untested))
        if failures:
            raise SystemExit(f"Clause behavior failed (file, untested requirements): {failures}")
        print(f"Passed {len(vectors)} decisions across {len(files)} clauses")
