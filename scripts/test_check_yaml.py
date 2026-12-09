#!/usr/bin/env python3
"""Tests for check-yaml.py: only the pinned yamark checks the files, and --write converges.

python3 scripts/test_check_yaml.py      (part of mise run check:yaml)
"""

import contextlib
import importlib.util
import io
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    "check_yaml", ROOT / "scripts/check-yaml.py"
)
check_yaml = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check_yaml)


class Distribution:
    """A stand-in for importlib.metadata.Distribution, installed under `base`."""

    def __init__(self, name, version, base, files):
        self.metadata = {"Name": name}
        self.version = version
        self.base = base
        self.files = files

    def locate_file(self, file):
        return self.base / file


class Versions(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        (self.root / "bin").mkdir()
        self.executable = self.root / "bin/yamark"
        self.executable.write_text("")

    def tearDown(self):
        self.tmp.cleanup()

    def installed(self, *distributions):
        return check_yaml.installed_version(self.executable, lambda: distributions)

    def test_the_version_comes_from_the_package_that_installed_the_executable(self):
        other = Distribution("ruff", "0.14.0", self.root, ["bin/yamark"])
        yamark = Distribution("yamark", "0.6.1", self.root / "lib", ["../bin/yamark"])
        self.assertEqual(self.installed(other, yamark), "0.6.1")

    def test_a_yamark_package_that_installed_another_copy_does_not_count(self):
        elsewhere = Distribution("yamark", "0.6.1", self.root / "venv", ["bin/yamark"])
        self.assertIsNone(self.installed(elsewhere))

    def test_only_the_pinned_version_may_check(self):
        self.assertIsNone(check_yaml.version_problem("/bin/yamark", "0.6.1", "0.6.1"))
        for executable, installed, needed in (
            (None, None, "not on PATH"),
            ("/bin/yamark", None, "cannot tell which yamark /bin/yamark is"),
            ("/bin/yamark", "0.7.0", "yamark 0.7.0 at /bin/yamark, but CI pins 0.6.1"),
        ):
            problem = check_yaml.version_problem(executable, installed, "0.6.1")
            self.assertIn(needed, problem)
            self.assertIn(check_yaml.INSTALL, problem)

    def test_the_pin_is_read_from_the_requirements_ci_installs(self):
        (self.root / "scripts").mkdir()
        requirements = self.root / check_yaml.REQUIREMENTS
        requirements.write_text("# pin\nyamark==0.6.1 \\\n    --hash=sha256:00\n")
        self.assertEqual(check_yaml.pinned_version(self.root), "0.6.1")
        requirements.write_text("# no pin\n")
        with self.assertRaises(SystemExit):
            check_yaml.pinned_version(self.root)


class Yamark:
    """A yamark whose format needs `passes` writes before --check passes, like 0.6.1 (#451)."""

    def __init__(self, passes):
        self.left = passes
        self.calls = []

    def __call__(self, argv):
        self.calls.append(argv[1:])
        if "--check" in argv:
            return 0 if self.left == 0 else 1
        self.left = max(self.left - 1, 0)
        return 0


class WriteUntilStable(unittest.TestCase):
    def test_a_second_pass_formats_what_the_first_left(self):
        yamark = Yamark(passes=2)
        status = check_yaml.write_until_stable("yamark", ["a.yaml"], yamark)
        self.assertEqual(status, 0)
        self.assertEqual(
            yamark.calls,
            [["format", "a.yaml"], ["format", "--check", "a.yaml"]] * 2,
        )

    def test_formatted_files_take_one_pass(self):
        yamark = Yamark(passes=0)
        self.assertEqual(check_yaml.write_until_stable("yamark", ["a.yaml"], yamark), 0)
        self.assertEqual(len(yamark.calls), 2)

    def test_files_that_never_converge_fail_after_the_last_pass(self):
        yamark = Yamark(passes=10)
        status = check_yaml.write_until_stable("yamark", ["a.yaml"], yamark, passes=3)
        self.assertEqual(status, 1)
        self.assertEqual(len(yamark.calls), 6)


class TrackedPaths(unittest.TestCase):
    def test_an_unstaged_yaml_move_is_reported_before_running_yamark(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            original = root / "old name.yaml"
            original.write_text("key: value\n")
            subprocess.run(["git", "add", original.name], cwd=root, check=True)
            original.rename(root / "new name.yaml")
            for args in ([], ["--write"]):
                with (
                    self.subTest(args=args),
                    mock.patch.object(check_yaml, "ROOT", root),
                    mock.patch("sys.argv", ["check-yaml.py", *args]),
                    mock.patch.object(check_yaml, "run_yamark") as run,
                    contextlib.redirect_stderr(io.StringIO()) as stderr,
                ):
                    self.assertEqual(check_yaml.main(), 3)
                    self.assertIn("old name.yaml", stderr.getvalue())
                    self.assertIn("stage the deletion or rename", stderr.getvalue())
                    run.assert_not_called()


if __name__ == "__main__":
    unittest.main()
