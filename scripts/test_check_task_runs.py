#!/usr/bin/env python3
"""Tests for check-task-runs.py: run lines start with executable scripts and quote usage arguments.

python3 scripts/test_check_task_runs.py      (part of mise run check:tasks)
"""

import importlib.util
from pathlib import Path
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
        root = tomllib.loads((ROOT / "mise.toml").read_text())["tasks"]
        for project in ("openclausespec", "verification"):
            local = tomllib.loads((ROOT / project / "mise.toml").read_text())["tasks"]
            for name in local:
                with self.subTest(project=project, task=name):
                    self.assertEqual(
                        root[f"{project}:{name}"]["run"],
                        f"mise -C {project} run {name}",
                    )

    def test_mise_toml_passes(self):
        self.assertEqual(check.main(), 0)


if __name__ == "__main__":
    unittest.main()
