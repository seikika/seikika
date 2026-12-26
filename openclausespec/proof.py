"""Check the standalone Lean models against the pinned standard library."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile


MODULES = ("Intervals", "Decisions", "Rollup", "Ratchet", "Policy", "History")
# Explicit public obligations survive deletion or renaming of a theorem.
CLAIMS = """
Clause.disjoint Clause.containment Clause.collective
Decisions.precedence Decisions.associative Decisions.representative
Decisions.retained Decisions.cheapest Decisions.sound Decisions.complete Decisions.minimal
Rollup.exemption_bound Rollup.stale Rollup.assoc Rollup.comm Rollup.append
Rollup.order Rollup.fails Rollup.passes Rollup.allExempt
Ratchet.detected Ratchet.chain Ratchet.floor_exact Ratchet.no_replacement Ratchet.retained
Policy.applicable Policy.rejected Policy.cannot_rebind Policy.reusable
History.duplicate History.approval History.verified History.recovery History.authorized
History.success_changed History.newer History.tombstone History.compose History.reversePath History.isolated
""".split()


def audit(output, env):
    query = output / "Audit.lean"
    checks = ["import Statements"]
    roots = []
    for name in CLAIMS:
        namespace, theorem = name.split(".")
        obligation = f"{namespace}.reviewed_{theorem}"
        roots.extend([name, obligation])
        checks.extend([
            f"example : {obligation} := @{name}",
            # A vacuous replacement must fail even with a valid proof of True.
            "#guard_msgs (drop info) in",
            f"#check_failure (True.intro : {obligation})",
            f"#print axioms {name}",
        ])
    query.write_text("\n".join(checks) + "\n")
    run = subprocess.run(["lean", "-DwarningAsError=true", query], text=True, env=env,
                         stdout=subprocess.PIPE)
    if run.returncode:
        raise SystemExit(run.stdout or "Lean statement audit failed")
    lines = run.stdout.splitlines()
    for name, line in zip(CLAIMS, lines, strict=True):
        if line == f"'{name}' does not depend on any axioms":
            continue
        match = re.fullmatch(f"'{re.escape(name)}' depends on axioms: " + r"\[([^]]+)\]", line)
        if not match or set(match[1].split(", ")) - {"propext", "Classical.choice", "Quot.sound"}:
            raise ValueError(f"unapproved assumptions for {name}: {line}")

    terms = subprocess.run(
        ["lean", "-DwarningAsError=true", "--run", "Model.lean", *roots],
        env=env, stdout=subprocess.PIPE)
    if terms.returncode:
        raise SystemExit(terms.stdout.decode() or "Lean model inspection failed")
    terms = terms.stdout
    if not terms:
        raise ValueError("empty Lean model")
    return sha256(terms).hexdigest()


def check(output, write):
    env = dict(os.environ, LEAN_PATH=str(output))
    for module in (*MODULES, "Statements"):
        subprocess.run(["lean", "-DwarningAsError=true", "-o", output / (module + ".olean"),
                        module + ".lean"], env=env, check=True)

    model = audit(output, env)
    # Check the checked-in vectors even when only the proof target runs.
    rows = subprocess.check_output(["lean", "-DwarningAsError=true", "--run", "Generate.lean"], env=env)
    corpus = Path("generated.json")
    clause = ("id: https://example.org/lean\nmust: Meet both tests.\nwhy: Check precedence.\n"
              "fix: Supply matching facts.\nevidence: https://example.org/v1\n"
              "require: {x: true, y: {min: 2}}\n")
    vectors = [json.loads(line) for line in rows.splitlines()]
    if len(vectors) != 64:
        raise ValueError("incomplete Lean decision table")
    data = json.dumps(dict(clause=clause, vectors=vectors), indent=2).encode() + b"\n"
    if write:
        corpus.write_bytes(data)
    elif data != corpus.read_bytes():
        raise SystemExit("Stale decisions. Review Generate.lean and run python3 proof.py --write")
    return model


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    with tempfile.TemporaryDirectory() as folder:
        digest = check(Path(folder), parser.parse_args().write)
    print(json.dumps(dict(required=len(CLAIMS), checked=CLAIMS, model_sha256=digest)))
