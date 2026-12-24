#!/usr/bin/env python3
"""Tests for check-task-runs.py: run lines start with executable scripts and quote usage arguments.

python3 scripts/test_check_task_runs.py      (part of mise run check:tasks)
"""

import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    "check_task_runs", ROOT / "scripts/check-task-runs.py"
)
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)

MODES = {"scripts/run.sh": "100755", "scripts/stage.sh": "100644"}


def problems(**tasks):
    return check.problems(tasks, MODES)


class Executable(unittest.TestCase):
    def test_a_script_tracked_without_the_executable_bit_is_reported(self):
        found = problems(stage={"run": "scripts/stage.sh out"})
        self.assertEqual(len(found), 1)
        self.assertIn("git update-index --chmod=+x scripts/stage.sh", found[0])

    def test_a_dot_slash_path_and_each_line_of_a_list_are_read(self):
        found = problems(
            stage={"run": ["scripts/run.sh", {"task": "other"}, "./scripts/stage.sh"]}
        )
        self.assertEqual(len(found), 1)

    def test_an_interpreter_an_executable_script_or_a_tool_passes(self):
        self.assertEqual(
            problems(
                a={"run": "bash scripts/stage.sh"},
                b={"run": "scripts/run.sh"},
                c={"run": "cargo test\npython3 scripts/stage.sh"},
            ),
            [],
        )


class UsageQuoting(unittest.TestCase):
    def test_an_unquoted_usage_argument_is_reported(self):
        found = problems(out={"run": "tool --out {{usage.out}}"})
        self.assertEqual(len(found), 1)
        self.assertIn("| quote", found[0])

    def test_quote_must_be_the_last_filter(self):
        self.assertEqual(
            len(problems(out={"run": "tool {{usage.out | quote | trim}}"})), 1
        )

    def test_quoted_arguments_pass_with_or_without_spaces(self):
        self.assertEqual(
            problems(
                a={"run": "tool {{usage.out | quote}} {{ usage.base|quote }}"},
                b={"run": "tool {{ usage.dir | default(value='.') | quote }}"},
            ),
            [],
        )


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

    def test_mise_toml_passes(self):
        self.assertEqual(check.main(), 0)


if __name__ == "__main__":
    unittest.main()
