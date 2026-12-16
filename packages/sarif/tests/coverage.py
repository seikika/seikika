"""Exercise the report gate with vendored and scaffolded SARIF consumers."""

import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

PACKAGE = Path(__file__).resolve().parents[1]


def report(root, baseline, code, result, *flags):
    cmd = [
        "seikika",
        "report",
        ".seikika",
        "--baseline",
        baseline,
        "--verdict",
        "verdict.json",
        *flags,
    ]
    run = subprocess.run(cmd, cwd=root, capture_output=True, text=True)
    assert run.returncode == code, (cmd, run.stdout, run.stderr)
    verdict = json.loads((root / "verdict.json").read_text())
    assert verdict["result"] == result, verdict
    return verdict


def check(root):
    vendor = root / "vendor/sarif"
    shutil.copytree(PACKAGE / "fragments", vendor / "fragments")
    shutil.copyfile(PACKAGE / "seikika-package.yaml", vendor / "seikika-package.yaml")
    portal = root / ".seikika"
    portal.mkdir()
    manifest = portal / "seikika.yaml"
    template = (PACKAGE / "tests/coverage-consumer.yaml").read_text()
    manifest.write_text(template)
    subjects = ["py-lint:app/main.py", "py-lint:jobs/nightly job.py"]
    roster = portal / "roster.json"
    roster.write_text(json.dumps({"subjects": subjects}))
    for subject in subjects:
        path = root / subject.split(":", 1)[1]
        path.parent.mkdir()
        path.write_text("value = 1\n")

    baseline = root / "baseline.json"

    full = report(root, baseline, 0, "pass", "--update")["coverage"]["py-lint"]
    assert full["status"] == "complete" and full["observedExpected"] == 2, full
    original = baseline.read_bytes()

    job = root / "jobs/nightly job.py"
    job.write_text("print(missing_value)\n")
    lint = report(root, baseline, 1, "regressed")
    assert lint["coverage"]["py-lint"]["status"] == "complete", lint
    assert any(row["entity"] == subjects[1] for row in lint["regressions"]), lint
    job.write_text("value = 1\n")

    manifest.write_text(template.replace("jobs/**/*.py", "other/**/*.py"))
    missing = report(root, baseline, 1, "incomplete", "--update")["coverage"]["py-lint"]
    assert missing["missing"] == [subjects[1]] and missing["observedExpected"] == 1, (
        missing
    )
    assert baseline.read_bytes() == original
    manifest.write_text(template)
    report(root, baseline, 0, "pass", "--ci")

    # A consumer that leaves the option unset needs no roster.
    manifest.write_text(template.replace("      expectedInventory: roster.json\n", ""))
    roster.unlink()
    verdict = report(root, baseline, 0, "pass", "--update")
    assert "py-lint" not in verdict.get("coverage", {})
    print(
        "SARIF consumer: clean, lint regression, omitted subject, repaired coverage and opt-out passed."
    )


def check_scaffold(root):
    subprocess.run(["git", "init", "-q"], cwd=root, check=True)
    subprocess.run(
        ["seikika", "init", "--ratchet-sarif", '["cat","lint.sarif"]'],
        cwd=root,
        check=True,
    )
    baseline = root / ".seikika/results.json"
    sarif = root / "lint.sarif"
    clean = '{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"fixture"}},"results":[]}]}'
    sarif.write_text(clean)
    report(root, baseline, 0, "pass", "--update")
    original = baseline.read_bytes()

    sarif.write_text("""{
      "version": "2.1.0",
      "runs": [{"tool": {"driver": {"name": "fixture"}}, "results": [{
        "ruleId": "lint", "message": {"text": "new finding"},
        "locations": [{"physicalLocation": {
          "artifactLocation": {"uri": "demo.txt"}, "region": {"startLine": 1}
        }}]
      }]}]
    }""")
    lint = report(root, baseline, 1, "regressed", "--ci")
    assert [row["entity"] for row in lint["regressions"]] == ["lint:demo.txt"], lint

    sarif.write_text('{"error":"check failed"}')
    error = report(root, baseline, 2, "error", "--update")
    assert "expected a runs array" in error["message"], error
    assert baseline.read_bytes() == original
    sarif.write_text('{"version":"2.1.0","runs":[]}')
    error = report(root, baseline, 2, "error", "--update")
    assert "at least one run" in error["message"], error
    assert baseline.read_bytes() == original
    sarif.write_text(clean)
    report(root, baseline, 0, "pass", "--ci")
    print("SARIF scaffold: clean, regression, invalid output, and recovery passed.")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        check(Path(directory))
    with TemporaryDirectory() as directory:
        check_scaffold(Path(directory))
