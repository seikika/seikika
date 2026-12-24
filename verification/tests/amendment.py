"""Challenge a trusted comparison with an internally consistent policy relaxation."""

import json
from pathlib import Path
import runpy
import shutil
import sys
import tempfile
from hashlib import sha256

ref = runpy.run_path(str(Path(sys.argv[1]) / "reference.py"))
compare = runpy.run_path("tools/amendment.py")["compare"]
with tempfile.TemporaryDirectory() as directory:
    other = Path(directory)
    path = other / "standards"
    shutil.copytree("standards", path)
    if compare(Path.cwd(), other, ref)["changes"]:
        raise AssertionError("identical trees differ")
    clause = path / "behavior.yaml"
    clause.write_text(clause.read_text().replace("unknowns: {min: 1}, ", ""))
    (path / "behavior.sha256").write_text(sha256(clause.read_bytes()).hexdigest())
    examples = path / "vectors.json"
    records = json.loads(examples.read_bytes())
    examples.write_text(
        json.dumps(
            [
                r
                for r in records
                if r[0] != "behavior"
                or (r[2] != "unknown" and r[1].get("unknowns") != 0)
            ]
        )
    )
    if compare(other, other, ref)["prior_policy_rejections"]:
        raise AssertionError("the negative control must satisfy itself")
    result = compare(Path.cwd(), other, ref)
    semantics = result["changes"][0]["semantics"]
    if semantics["relation"] != "weaker" or "unknowns" in semantics["proposed_only"]:
        raise AssertionError(semantics)
    changes = {(r["previous"], r["proposed"]) for r in semantics["counterexamples"]}
    if changes != {("fail", "pass"), ("unknown", "pass"), ("fail", "unknown")}:
        raise AssertionError(semantics)
    if result["prior_policy_rejections"] != ["behavior"] or not any(
        row["previous"] == "fail" and row["proposed"] == "pass"
        for row in result["changes"][0]["replay"]
    ):
        raise AssertionError(result)
    # Equal in Python but distinct JSON facts. Each changes from fail to pass.
    facts = next(f for name, f, _ in records if name == "behavior" and f.get("unknowns") == 0)
    typed = [["behavior", dict(facts, extra=value), "pass"] for value in (True, 1, True)]
    examples.write_text(json.dumps(json.loads(examples.read_bytes()) + typed))
    rows = compare(Path.cwd(), other, ref)["changes"][0]["replay"]
    if [type(r["facts"]["extra"]) for r in rows if "extra" in r["facts"]] != [bool, int]:
        raise AssertionError(rows)
    print(
        "Prior policy caught an internally consistent change to the rule, examples and pin"
    )
