"""Replay open comparison faults. Only a witnessed change and a rejection earn credit."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "openclausespec"))
import differential as diff
import proof
import shadow
from test_impact import ImpactTests

ROOT = Path(__file__).resolve().parents[2]
SPEC = ROOT / "openclausespec"
LAYERS = ("unit", "exhaustive", "replay", "reference", "rust", "lean")


def first(changed, detections):
    if not changed or set(detections) != set(LAYERS):
        return None
    if any(type(v) is not bool for v in detections.values()):
        return None
    return next((name for name in LAYERS if detections[name]), None)


def controls():
    none = dict.fromkeys(LAYERS, False)
    case = diff.pair({"x": True, "y": True}, {"x": False, "y": False})
    row, = diff.python_reports([case])
    expected = diff.reference_conflicts(case)
    left, right = projections("shared-first", row, dict(row))
    caught = dict(none, reference=left["conflicts"] != expected,
                  rust=diff.canonical(case, left) != diff.canonical(case, right))
    changed = row["conflicts"] == expected == ["x", "y"] and left["conflicts"] == right["conflicts"] == ["x"]
    return dict(benchmarkSha256=sha256(Path(__file__).read_bytes()).hexdigest(),
                survivor=bool(first(True, none)), unchanged=bool(first(False, caught)),
                caught=first(changed, caught) == "reference", missing=bool(first(True, {"lean": True})),
                priority=first(changed, dict(caught, replay=True)) == "replay")


def mutate(row, fault):
    if "conflicts" not in row or fault == "clean":
        return row
    if fault == "drop-transition":
        return dict(row, counterexamples=[r for r in row["counterexamples"]
                                         if "pass" in (r["previous"], r["proposed"])])
    keep = {"drop-all": 0, "first": 1, "shared-first": 1}[fault]
    return dict(row, conflicts=row["conflicts"][:keep])


def projections(fault, report, trial):
    return mutate(report, fault), mutate(trial, fault) if fault == "shared-first" else trial


def test_rejects(name, fault):
    original = diff.impact.compare

    def engine(previous, proposed):
        return mutate(original(previous, proposed), fault)

    with patch.object(diff.impact, "compare", engine):
        result = ImpactTests(name).run()
    if result.errors or result.skipped or result.testsRun != 1:
        raise RuntimeError(f"unavailable test {name}: {result.errors} {result.skipped}")
    return bool(result.failures)


def observe(fault, cases, python, rust, lean):
    hits = dict(unit=test_rejects("test_types_and_bounds", fault),
                exhaustive=test_rejects("test_two_fact_domain", fault),
                replay=False, reference=False, rust=False, lean=False)
    changed = shared = 0
    for case, report, trial, oracle in zip(cases, python, rust, lean, strict=True):
        actual, projected = projections(fault, report, trial)
        shared += actual != report and projected != trial and actual["conflicts"] == projected["conflicts"]
        changed += actual != report
        try:
            result = diff.canonical(case, actual)
        except ValueError:
            hits["replay"] = True
            continue
        if "conflicts" in actual:
            hits["reference"] |= actual["conflicts"] != diff.reference_conflicts(case)
        hits["rust"] |= result != diff.canonical(case, projected)
        hits["lean"] |= result != diff.canonical(case, oracle, costs=True)
    if fault == "shared-first" and (not shared or shared != changed):
        raise ValueError("expected the same lost conflicts in both readers")
    return dict(changed=changed, shared=shared, detections=hits, first=first(changed, hits))


def challenge_model(folder):
    source = (SPEC / "Decisions.lean").read_text()
    marker = "| fail, _ | _, fail => fail"
    if source.count(marker) != 1:
        raise ValueError("review the precedence mutation")
    path = folder / "Wrong.lean"
    path.write_text(source.replace(marker, "| unknown, fail => unknown\n  " + marker))
    run = subprocess.run(["lean", "--json", path], capture_output=True, text=True, timeout=60)
    errors = [json.loads(line) for line in run.stdout.splitlines()]
    lines = path.read_text().splitlines()
    start = next(n for n, line in enumerate(lines, 1) if line.startswith("theorem precedence "))
    end = next(n for n, line in enumerate(lines, 1) if line.startswith("theorem associative "))
    return run.returncode == 1 and any(
        start < e["pos"]["line"] < end and
        e["severity"] == "error" and "tactic 'decide' proved" in e["data"]
        and "join unknown fail" in e["data"] for e in errors)


def experiment(folder):
    env = dict(os.environ, LEAN_PATH=str(folder))
    for module in ("Decisions", "Oracle"):
        subprocess.run(["lean", "-DwarningAsError=true", "-o", folder / (module + ".olean"),
                        module + ".lean"], cwd=SPEC, env=env, check=True)
    cases = list(diff.generated())
    python = diff.python_reports(cases)
    rust = diff.external(shadow.build_engine(), cases)
    lean = proof.oracle(env, cases)
    faults = ("clean", "drop-all", "first", "shared-first", "drop-transition")
    rows = {name: observe(name, cases, python, rust, lean) for name in faults}
    model = challenge_model(folder)
    print(json.dumps(dict(cases=len(cases), faults=rows, precedence_rejected=model)))
    clean = rows.pop("clean")
    if clean["changed"] or any(clean["detections"].values()):
        raise ValueError("the unmodified comparison must pass every layer")
    if not model or any(not row["first"] for row in rows.values()):
        raise ValueError("unwitnessed or undetected fault")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--controls", action="store_true")
    mode.add_argument("--check-controls", action="store_true")
    args = parser.parse_args()
    receipt = json.dumps(controls(), indent=2) + "\n"
    if args.controls:
        print(receipt, end="")
    else:
        if receipt != (ROOT / "experiments/lean-assurance/controls.json").read_text():
            sys.exit("review ablation controls")
        if args.check_controls:
            sys.exit(0)
        with tempfile.TemporaryDirectory() as tmp:
            experiment(Path(tmp).resolve())
