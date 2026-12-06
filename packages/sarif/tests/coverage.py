"""Exercise the ordinary report gate in a disposable consumer with a vendored SARIF package."""

import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

PACKAGE = Path(__file__).resolve().parents[1]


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

    def report(code, result, *flags):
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

    full = report(0, "pass", "--update")["coverage"]["py-lint"]
    assert full["status"] == "complete" and full["observedExpected"] == 2, full
    original = baseline.read_bytes()

    job = root / "jobs/nightly job.py"
    job.write_text("print(missing_value)\n")
    lint = report(1, "regressed")
    assert lint["coverage"]["py-lint"]["status"] == "complete", lint
    assert any(row["entity"] == subjects[1] for row in lint["regressions"]), lint
    job.write_text("value = 1\n")

    manifest.write_text(template.replace("jobs/**/*.py", "other/**/*.py"))
    missing = report(1, "incomplete", "--update")["coverage"]["py-lint"]
    assert missing["missing"] == [subjects[1]] and missing["observedExpected"] == 1, (
        missing
    )
    assert baseline.read_bytes() == original
    manifest.write_text(template)
    report(0, "pass", "--ci")

    # A consumer that leaves the option unset needs no roster.
    manifest.write_text(template.replace("      expectedInventory: roster.json\n", ""))
    roster.unlink()
    verdict = report(0, "pass", "--update")
    assert "py-lint" not in verdict.get("coverage", {})
    print(
        "SARIF consumer: clean, lint regression, omitted subject, repaired coverage and opt-out passed."
    )


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        check(Path(directory))
