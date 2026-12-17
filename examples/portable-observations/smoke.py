"""Replay synthetic results with no connector programs installed."""

import json
import os
import subprocess
import tempfile
import time
import unittest
from argparse import Namespace
from pathlib import Path

from prepare import prepare

HERE = Path(__file__).resolve().parent


class Replay(unittest.TestCase):
    def setUp(self):
        sandbox = tempfile.TemporaryDirectory()
        self.addCleanup(sandbox.cleanup)
        self.root = Path(sandbox.name)
        self.bundle = self.root / "bundle"
        for name in ("coverage.lcov.txt", "ruff.sarif"):
            (self.root / name).write_bytes((HERE / name).read_bytes())
        now = int(time.time())
        self.job = Namespace(
            inputs=self.root,
            output=self.bundle,
            revision="demo",
            attempt=self._testMethodName,
            coverage_time=now - 30,
            coverage_exit=0,
            ruff_target="app.py",
            ruff_time=now,
            ruff_exit=0,
        )

    def report(self, pin, state="tree:demo", expected=None):
        result = subprocess.run(
            [
                "seikika",
                "report",
                ".",
                "-o",
                "json",
                "--skip",
                "seikika,seikika-assessments",
                "--collection",
                "require-existing",
                "--observations",
                self.bundle / "plan.json",
                "--observations-sha256",
                pin,
                "--observation-state",
                state,
            ],
            cwd=HERE,
            env={**os.environ, "SEIKIKA_CONNECTORS_DIR": str(self.root)},
            capture_output=True,
            timeout=20,
        )
        if expected is None:
            self.assertEqual(result.returncode, 2, result)
            self.assertFalse(result.stdout)
            return
        self.assertEqual(result.returncode, 0, result.stderr)
        scores = json.loads(result.stdout)["scores"]["quality"]
        self.assertEqual(scores["file:app.py"]["rules"], expected)

    def test_reuse(self):
        pin = prepare(self.job)
        self.report(pin, expected=dict(covered="pass", clean="pass"))
        self.report(pin, state="tree:another")
        self.report("0" * 64)
        plan = json.loads((self.bundle / "plan.json").read_bytes())
        packet = self.bundle / (plan["sources"][0]["sha256"] + ".json")
        packet.write_bytes(packet.read_bytes() + b" ")
        self.report(pin)
        packet.unlink()
        self.report(pin)

    def test_stale(self):
        self.job.coverage_time -= 3600
        self.report(prepare(self.job))

    def test_incomplete(self):
        self.job.ruff_exit = 2
        with self.assertRaises(ValueError):
            prepare(self.job)
        self.job.ruff_exit = 0
        path = self.root / "coverage.lcov.txt"
        path.write_text("SF:app.py\nDA:1,1\nLF:1\nLH:1\nend_of_record\n")
        with self.assertRaises(ValueError):
            prepare(self.job)

    def test_coverage_failure(self):
        path = self.root / "coverage.lcov.txt"
        path.write_text(
            path.read_text().replace("DA:2,1", "DA:2,0").replace("LH:3", "LH:2")
        )
        self.report(prepare(self.job), expected=dict(covered="fail", clean="pass"))

    def test_lint_failure(self):
        path = self.root / "ruff.sarif"
        doc = json.loads(path.read_bytes())
        location = {"artifactLocation": {"uri": "file:///build/app.py"}}
        doc["runs"][0]["results"] = [
            {
                "ruleId": "F401",
                "message": {"text": "unused import"},
                "locations": [{"physicalLocation": location}],
            }
        ]
        path.write_text(json.dumps(doc))
        self.job.ruff_exit = 1
        self.report(prepare(self.job), expected=dict(covered="pass", clean="fail"))


if __name__ == "__main__":
    unittest.main()
