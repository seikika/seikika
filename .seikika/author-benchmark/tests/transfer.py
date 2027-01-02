"""Replay an independently shaped grader from a clean consumer; no agent study or network."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

STANDARD = Path(__file__).resolve().parents[1]
RECIPE = ".seikika/author-benchmark/recipe.json"
SKILL = ".agents/skills/author-benchmark/SKILL.md"


def run(root, args, code=0):
    result = subprocess.run(args, cwd=root, capture_output=True, text=True)
    if result.returncode != code:
        raise AssertionError((args, result.returncode, result.stdout, result.stderr))
    return result.stdout


def exercise(root):
    run(root, [sys.executable, str(STANDARD / "stage.py"), str(root)])
    run(root, ["seikika", "skills", "compile", RECIPE, "--check", SKILL])
    discovered = run(
        root, ["seikika", "describe", "portal", ".seikika/author-benchmark"]
    )
    assert "benchmark-authoring" in discovered and "maintainer-benchmark" in discovered
    (root / "benchmark").mkdir()
    suite = {"noncanonical": "B", "lost-data": "?", "ordinary": "A"}
    (root / "cases.json").write_text(json.dumps(suite))
    (root / "grader.py").write_text(
        "import json\nfrom pathlib import Path\n"
        "suite = json.loads(Path('cases.json').read_text())\n"
        "observations = {key: ('accepted' if value == 'A' else 'rejected') for key,value in suite.items()}\n"
        "Path('output.json').write_text(json.dumps({'native': observations}))\n"
    )
    plan = {
        "id": "independent",
        "claim": "Decode exactly the canonical one-byte message.",
        "task": "Submit a one-byte candidate to a strict decoder.",
        "artifact": "decoded byte",
        "measurement": "decoder acceptance",
        "threshold": "exact one-byte equality",
        "unit": "one message",
        "limits": ["single message format"],
        "sharedConditions": ["identical input bytes"],
        "heldOut": "Open control calibration; no private participant tasks.",
        "controlRoles": {
            "targetMiss": "noncanonical",
            "invalidSuccess": "lost-data",
            "positive": "ordinary",
        },
        "expected": {"noncanonical": False, "lost-data": False, "ordinary": True},
        "observations": {
            k: {"pointer": "/native/" + k, "equals": "accepted", "rejects": "rejected"}
            for k in suite
        },
        "replayCommand": "python3 grader.py",
        "graderFile": "grader.py",
        "replayFiles": ["cases.json"],
        "receipt": "output.json",
    }

    # Rehearse scoped review freshness through the real collector.
    pipeline = root / ".github/workflows/ci.yml"
    pipeline.parent.mkdir(parents=True, exist_ok=True)
    file = pipeline.relative_to(root).as_posix()
    scoped = dict(plan, replayFiles=[file], replayJobs={file: ["acceptance"]})

    def fingerprint(command, unrelated, permission="read", selector="list"):
        pipeline.write_text(
            f"permissions: {{contents: {permission}}}\njobs:\n"
            f"  changes: {{steps: [{{run: {selector}}}]}}\n"
            f"  acceptance: {{needs: changes, steps: [{{run: {command}}}]}}\n"
            f"  unrelated: {{steps: [{{run: {unrelated}}}]}}\n"
        )
        (root / "benchmark/proposals.json").write_text(json.dumps([scoped]))
        line = run(root, [sys.executable, ".seikika/author-benchmark/collect.py"])
        return json.loads(line)["data"]["hash"]

    original = fingerprint("verify", "build")
    assert original == fingerprint("verify", "docs")
    assert original != fingerprint("skip", "build")
    assert original != fingerprint("verify", "build", "write")
    assert original != fingerprint("verify", "build", selector="exclude")
    assert fingerprint("on", "build") != fingerprint("yes", "build")

    def check(code, trial=plan):
        (root / "benchmark/proposals.json").write_text(json.dumps([trial]))
        return json.loads(
            run(
                root,
                ["seikika", "skills", "check", RECIPE, "proposal:independent"],
                code,
            )
        )

    assert check(1)["level"] == "registered"  # draft exists before a grader run
    forecast = json.loads(run(root, ["seikika", "skills", "preflight", "--entity",
                                     "proposal:independent", "--portal", ".seikika/author-benchmark"]))
    card = next(sc for sc in forecast["scorecards"] if sc["name"] == "benchmark-authoring")
    assert plan["replayCommand"] in card["observedEvidence"]["grader-survives-challenges"]
    run(root, [sys.executable, "grader.py"])
    first = check(0)
    assert len(first["assessment"]["subjectHash"]) == 12
    assert first["level"] == "challenged" and first["assessment"]["state"] == "missing"
    for key, malformed in (
        ("expected", None),
        ("controlRoles", []),
        ("observations", 42),
    ):
        assert (
            check(1, {**plan, key: malformed})["rules"]["controls-registered"] == "fail"
        )
    assert (
        check(1, {**plan, "observations": {**plan["observations"], "ordinary": None}})[
            "rules"
        ]["controls-registered"]
        == "fail"
    )
    native = json.loads((root / "output.json").read_text())
    for outcome in ("accepted", "infrastructure-error", None, 0):
        broken = {"native": {**native["native"], "lost-data": outcome}}
        (root / "output.json").write_text(json.dumps(broken))
        failure = check(1)
        assert failure["rules"]["grader-survives-challenges"] == "fail"
    run(root, [sys.executable, "grader.py"])
    # Source binding is optional for existing native formats.
    bound = {**plan, "benchmarkSource": "grader.py"}
    assert check(1, bound)["rules"]["grader-survives-challenges"] == "fail"
    receipt = json.loads((root / "output.json").read_text())
    receipt["benchmarkSha256"] = hashlib.sha256((root / "grader.py").read_bytes()).hexdigest()
    (root / "output.json").write_text(json.dumps(receipt))
    assert check(0, bound)["level"] == "challenged"
    previous_hash = check(0)["assessment"]["subjectHash"]
    grader = root / "grader.py"
    grader.write_text(
        grader.read_text()
        + "\n# new revision; previously saved receipt remains readable\n"
    )
    assert check(0)["assessment"]["subjectHash"] != previous_hash

    assert check(1, bound)["rules"]["grader-survives-challenges"] == "fail"

    guide = root / "docs/design/benchmark-authoring.md"
    guide.write_text(guide.read_text().replace("Choose controls", "Select controls"))
    run(root, ["seikika", "skills", "compile", RECIPE, "--check", SKILL], 1)
    run(root, ["seikika", "skills", "compile", RECIPE, "--out-dir", ".agents/skills"])
    run(root, ["seikika", "skills", "compile", RECIPE, "--check", SKILL])


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        exercise(Path(directory))
    print(
        "Isolated transfer passed: pre-edit discovery, native grader, malformed plans, negative and inconclusive outcomes, freshness and skill drift."
    )
