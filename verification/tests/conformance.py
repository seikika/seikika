"""Replay the independent OpenClauseSpec examples through the offline CLI."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(sys.argv[1]).resolve()
binary = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else Path("target/debug/seikika-verify").resolve()
vectors = json.loads((root / "vectors.json").read_text())
contracts = {"tests": "test-counts/v1", "backups": "restore-drill/v1",
             "behavior": "clause-examples/v1", "suite": "test-counts/v2",
             "selection": "test-counts/v2"}
if {p.stem for p in (root / "examples").glob("*.yaml")} != set(contracts):
    raise AssertionError("review added or removed clauses against the consumer inventory")
for shared in ("behavior", "tests"):
    if (root / f"examples/{shared}.yaml").read_bytes() != Path(f"standards/{shared}.yaml").read_bytes():
        raise AssertionError(f"shared {shared} edition diverged")
with tempfile.TemporaryDirectory() as tmp:
    receipt = Path(tmp) / "statement.json"
    subject = Path(tmp) / "artifact"
    subject.write_bytes(b"sample")
    for fixture, facts, expected in vectors:
        clause = root / "examples" / (fixture + ".yaml")
        predicate = contracts[fixture]
        if fixture in {"suite", "selection"} and clause.read_bytes() != Path(f"trial/{fixture}.yaml").read_bytes():
            raise AssertionError("adoption example diverged")
        receipt.write_text(json.dumps({
            "_type": "https://in-toto.io/Statement/v1",
            "subject": [{"name": ".", "digest": {"sha256": hashlib.sha256(b"sample").hexdigest()}}],
            "predicateType": f"https://example.org/evidence/{predicate}",
            "predicate": facts,
        }))
        run = subprocess.run([binary, "verify", clause, subject, receipt, "--json"],
                             text=True, stdout=subprocess.PIPE)
        result = json.loads(run.stdout)
        if result["rows"][0]["basis"] not in {"evaluated", "missing_facts"}:
            raise AssertionError(("observation rejected before comparison", result))
        if result["profile"] != (root / "VERSION").read_text().strip():
            raise AssertionError("Rust verifier does not target the selected format version")
        if result["status"] != expected or run.returncode != {"pass": 0, "fail": 1, "unknown": 2}[expected]:
            raise AssertionError((expected, run))
print(f"Passed {len(vectors)} decisions with the Seikika CLI")

# Retain the raw YAML and JSON text. Passing a parsed dictionary through Python
# would remove duplicate names, coerce booleans and round some numbers.

cases = json.loads((root / "conformance.json").read_text())
if (root / 'VERSION').read_text().strip() != "0.3.0-draft.1" or len(cases) < 109:
    raise ValueError("review the draft and its validation corpus")
generated = json.loads((root / "generated.json").read_text())
for i, (facts, expected) in enumerate(generated["vectors"]):
    cases.append(dict(name=f"lean-{i}", clause=generated["clause"], facts=json.dumps(facts),
                      evidence="https://example.org/v1", expected=expected))
for slug, facts, expected in json.loads(Path("standards/vectors.json").read_text()):
    path = Path("standards") / (slug + ".yaml")
    cases.append(dict(name=slug, clause=path.read_text(), facts=json.dumps(facts), expected=expected))
with tempfile.TemporaryDirectory() as tmp:
    rule = Path(tmp) / "rule.yaml"
    subject = Path(tmp) / "input"
    receipt = Path(tmp) / "receipt"
    subject.write_bytes(b"input")
    failures = []
    for case in cases:
        rule.write_bytes(case["clause"].encode())
        # No third YAML reader may change a fixture's subject or evidence.
        # When the case omits its contract, ask this verifier for its metadata.
        # An invalid clause must still be rejected with the actual test receipt.
        evidence = case.get("evidence")
        if evidence is None:
            probe = subprocess.run(
                [binary, "verify", rule, subject, Path(tmp) / "absent", "--json"],
                text=True, capture_output=True,
            )
            if probe.returncode == 3 and case["expected"] == "invalid-clause":
                evidence = "https://example.org/unused"
            elif probe.returncode == 2:
                evidence = json.loads(probe.stdout)["clause"]["evidence"]
            else:
                raise AssertionError((case["name"], probe))
        statement = json.dumps({
            "_type": "https://in-toto.io/Statement/v1",
            "subject": [{"name": "." if case.get("subject_matches",True) else "other",
                         "digest": {"sha256": hashlib.sha256(b"input").hexdigest()}}],
            "predicateType":evidence
        })
        receipt.write_bytes((statement[:-1]+',"predicate":'+(case["facts"] if case["facts"] is not None else "null")+'}').encode())
        run = subprocess.run([binary,"verify",rule,subject,receipt,"--json"],text=True,capture_output=True)
        observed = "invalid-clause" if run.returncode == 3 else json.loads(run.stdout)["status"]
        if observed != case["expected"]:
            failures.append((case["name"],case["expected"],observed,run.stderr))
    if failures:
        raise AssertionError(failures)
print(f"Rust CLI matched {len(cases)} draft validation and decision cases")
