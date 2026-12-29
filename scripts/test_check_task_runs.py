#!/usr/bin/env python3
"""Test task discovery and benchmark scheduling across the mise projects."""

import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[1]


class ThisRepository(unittest.TestCase):
    def test_root_exposes_each_standalone_task(self):
        listing = subprocess.check_output(
            ["mise", "tasks", "ls", "--all", "--hidden", "--json"], cwd=ROOT,
        )
        tasks = {task["name"]: Path(task["source"]) for task in json.loads(listing)}
        for project in ("openclausespec", "verification"):
            config = ROOT / project / "mise.toml"
            for name in tomllib.loads(config.read_text())["tasks"]:
                with self.subTest(project=project, task=name):
                    self.assertEqual(tasks[f"//{project}:{name}"], config)
                    self.assertNotIn(f"//:{project}:{name}", tasks)

    def test_benchmark_checks_controls_before_timing(self):
        with TemporaryDirectory() as tmp:
            work = Path(tmp) / "verification"
            (work / "trial").mkdir(parents=True)
            (work / "trial/benchmark.py").write_text(
                "import sys\n"
                "assert sys.argv[1] in ('build & test/verifier', 'build & test/verifier.exe')\n"
                "print('observed' if '--controls' in sys.argv else 'timed')\n"
            )
            controls = Path(tmp) / "benchmark/controls.json"
            controls.parent.mkdir()
            for expected, should_run in [("changed", False), ("observed", True)]:
                with self.subTest(expected=expected):
                    controls.write_text(expected + "\n")
                    result = subprocess.run(
                        [sys.executable, "-B", ROOT / "verification/tasks.py", "benchmark"],
                        cwd=work, capture_output=True, text=True,
                        env={**os.environ, "VERIFY_CLI": "build & test/verifier"},
                    )
                    self.assertEqual(result.returncode == 0, should_run, result.stderr)
                    self.assertEqual("timed" in result.stdout, should_run)
                    if not should_run:
                        self.assertIn("+observed", result.stderr)


if __name__ == "__main__":
    unittest.main()
