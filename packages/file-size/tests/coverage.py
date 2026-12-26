"""Verify required file-size subjects against a real consumer and Git index."""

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
    shutil.copytree(PACKAGE, root / "vendor/file-size")
    portal = root / ".seikika"
    portal.mkdir()
    manifest = portal / "seikika.yaml"
    template = """apiVersion: seikika.com/v1alpha1
portal: {name: consumer, title: Consumer, owner: group:owners, seikika: "0.1"}
include:
  - package: ../vendor/file-size
    with:
      name: size
      files: ["**/*.ts"]
      expectedInventory: roster.json
      limit: 2
"""
    manifest.write_text(template)
    subprocess.run(["git", "init", "-q"], cwd=root, check=True)
    (root / "a.ts").write_text("a\n")
    subprocess.run(["git", "add", "a.ts"], cwd=root, check=True)
    roster = portal / "roster.json"
    cmd = ["python3", PACKAGE / "inventory.py", "--name", "size", "*.ts"]
    roster.write_bytes(subprocess.check_output(cmd, cwd=root))
    (root / "src").mkdir()
    path = root / "src/new file.ts"
    path.write_text("a\nb\n")
    subprocess.run(["git", "add", "src"], cwd=root, check=True)
    verify = [*cmd, "--check", roster]
    assert subprocess.run(verify, cwd=root).returncode != 0
    roster.write_bytes(subprocess.check_output(cmd, cwd=root))
    subprocess.run(verify, cwd=root, check=True)
    baseline = root / "baseline.json"
    report(root, baseline, 0, "pass", "--update")
    original = baseline.read_bytes()
    for broken in [
        template.replace("**/*.ts", "a.ts"),
        template + '      exempt: {"src/new file.ts": generated}\n',
    ]:
        manifest.write_text(broken)
        coverage = report(root, baseline, 1, "incomplete", "--update")["coverage"][
            "size"
        ]
        assert coverage["observedExpected"] == 1, coverage
        assert baseline.read_bytes() == original
    manifest.write_text(template)
    path.write_text("a\nb\nc\n")
    assert (
        report(root, baseline, 1, "regressed")["coverage"]["size"]["status"]
        == "complete"
    )
    path.write_text("a\n")
    roster.unlink()
    manifest.write_text(template.replace("      expectedInventory: roster.json\n", ""))
    report(root, baseline, 0, "pass", "--ci")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        check(Path(directory))
