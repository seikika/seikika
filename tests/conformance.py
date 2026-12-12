"""Replay the independent OpenClauseSpec examples through the offline CLI."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(sys.argv[1]).resolve()
binary = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else Path("target/debug/seikika").resolve()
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
        if result["status"] != expected or run.returncode != {"pass": 0, "fail": 1, "unknown": 2}[expected]:
            raise AssertionError((expected, run))
print(f"Passed {len(vectors)} decisions with the Seikika CLI")
