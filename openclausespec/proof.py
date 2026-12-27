"""Check the standalone Lean models against the pinned standard library."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile


MODULES = ("Intervals", "Decisions", "Oracle", "Rollup", "Ratchet", "Policy", "History")
# Explicit public obligations survive deletion or renaming of a theorem.
CLAIMS = """
Clause.disjoint Clause.containment Clause.collective
Decisions.precedence Decisions.associative Decisions.representative
Decisions.retained Decisions.cheapest Decisions.sound Decisions.complete Decisions.minimal
Oracle.coverage Oracle.correspondence Oracle.exactChanges Oracle.direction Oracle.incompatible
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


def oracle(env, pairs):
    request = "".join(json.dumps(pair, ensure_ascii=False) + "\n" for pair in pairs)
    result = subprocess.run(["lean", "-DwarningAsError=true", "--run", "OracleMain.lean"],
                            env=env, cwd=Path(__file__).resolve().parent, input=request, encoding="utf-8", stdout=subprocess.PIPE,
                            timeout=120)
    if result.returncode:
        raise ValueError(f"Lean comparison failed: {result.stdout[-1000:]}")
    rows = [json.loads(line) for line in result.stdout.removesuffix("\n").split("\n")]
    if len(rows) != len(pairs):
        raise ValueError("incomplete Lean comparison")
    return rows


def check(output, write, standards=None):
    import differential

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
    old = dict(evidence="v1", require=dict(x=True))
    new = dict(evidence="v1", require=dict(x=True, y={"min": 2}))
    stronger, changed, conflict = oracle(env, [
        dict(previous=old, proposed=new),
        dict(previous=old, proposed=dict(new, evidence="v2")),
        dict(previous=dict(old, require={"🚀": 0}), proposed=dict(old, require={"🚀": False})),
    ])
    expected = [dict(previous="pass", proposed="unknown", size=1),
                dict(previous="pass", proposed="fail", size=2),
                dict(previous="unknown", proposed="fail", size=1)]

    def transition(row):
        return row["previous"], row["proposed"]

    if (conflict["conflicts"] != ["🚀"]
            or stronger["relation"] != "stronger" or stronger["conflicts"] != []
            or sorted(stronger["counterexamples"], key=transition) != sorted(expected, key=transition)
            or changed != dict(relation="different_contract", recollect=True)):
        raise ValueError(f"unexpected Lean comparison: {stronger}, {changed}, {conflict}")
    cases = list(differential.generated())
    if standards is not None:
        cases.extend(differential.internal(standards))
    differential.check(cases, lambda batch: oracle(env, batch))
    return model


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--standards", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        digest = check(Path(folder), args.write, args.standards)
        vectors = subprocess.check_output(["lean", "-DwarningAsError=true", "--run", "Correspondence.lean"],
                                          env=dict(os.environ, LEAN_PATH=folder))
    print(json.dumps(dict(required=len(CLAIMS), checked=CLAIMS, model_sha256=digest,
                          correspondence=json.loads(vectors))))
