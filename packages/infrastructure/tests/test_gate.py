"""Exercise the adopter's strict CI command, including growing resource-level debt."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from datetime import datetime, timezone

PACKAGE = Path(__file__).resolve().parents[1]


class GateTest(unittest.TestCase):
    def test_ratchet(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            portal = root / ".seikika"
            shutil.copytree(
                PACKAGE,
                portal / "package",
                ignore=shutil.ignore_patterns("tests", "__pycache__"),
            )
            template = PACKAGE / "examples/portal.yaml"
            shutil.copyfile(template, portal / "seikika.yaml")
            entity = dict(
                id="west",
                title="archive",
                environment="prod",
                target="aws/west",
                revision="e" * 40,
                owner="storage",
                framework="OpenTofu",
                policyRevision="f" * 40,
                durable=True,
            )
            (root / "inventory.json").write_text(json.dumps([entity]))
            receipt = dict(
                entity,
                observedAt=datetime.now(timezone.utc).isoformat(),
                detail="trusted probe",
                controls={
                    name: {"passed": True, "detail": "job 412"}
                    for name in ["release", "preview", "policy", "drift", "recovery"]
                },
            )
            path = root / "receipts.json"
            baseline = root / "baseline.json"
            verdict = root / "verdict.json"
            path.write_text(json.dumps([receipt]))

            def report(*flags):
                result = subprocess.run(
                    [
                        os.getenv("SEIKIKA_BIN", "seikika"),
                        "report",
                        ".seikika",
                        "--baseline",
                        str(baseline),
                        "--verdict",
                        str(verdict),
                        *flags,
                    ],
                    cwd=root,
                    capture_output=True,
                    text=True,
                )
                self.assertTrue(verdict.exists(), result.stderr)
                data = json.loads(verdict.read_text())
                self.assertEqual(data["exitCode"], result.returncode)
                return result.returncode, data["result"]

            self.assertEqual(
                report("--ci", "--fail-on-unknown"), (1, "missing-baseline")
            )
            self.assertEqual(report("--update")[0], 0)
            self.assertEqual(report("--ci", "--fail-on-unknown"), (0, "pass"))
            for field, change in (
                ("owner", "other-team"),
                ("policyRevision", "a" * 40),
            ):
                (root / "inventory.json").write_text(
                    json.dumps([dict(entity, **{field: change})])
                )
                self.assertEqual(report("--ci", "--fail-on-unknown")[0], 1)
            (root / "inventory.json").write_text(
                json.dumps([dict(entity, title="Archive renamed")])
            )
            self.assertEqual(report("--ci", "--fail-on-unknown"), (0, "pass"))
            manifest = portal / "seikika.yaml"
            valid_manifest = manifest.read_text()
            manifest.write_text(
                valid_manifest.replace("minimum: gold", "minimum: g0ld")
            )
            baseline_before = baseline.read_bytes()
            validation = subprocess.run(
                [os.getenv("SEIKIKA_BIN", "seikika"), "validate", ".seikika"],
                cwd=root,
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(validation.returncode, 0)
            self.assertIn("g0ld", validation.stdout + validation.stderr)
            for option in ("--ci", "--update"):
                self.assertNotEqual(report(option)[0], 0)
                self.assertEqual(baseline.read_bytes(), baseline_before)
            manifest.write_text(valid_manifest)
            path.write_text("[]")
            self.assertEqual(report("--ci", "--fail-on-unknown")[0], 1)
            receipt["controls"]["policy"] = dict(
                passed=False, detail="bucket policy v3", findings=["bucket-a:owner"]
            )
            path.write_text(json.dumps([receipt]))
            self.assertEqual(report("--ci")[0], 1)
            baseline.unlink()
            self.assertEqual(report("--update")[0], 0)
            receipt["controls"]["policy"]["findings"].append("bucket-b:owner")
            path.write_text(json.dumps([receipt]))
            self.assertEqual(report("--fail-on-unknown"), (1, "regressed"))
            self.assertIn("bucket-b:owner", verdict.read_text())


if __name__ == "__main__":
    unittest.main()
