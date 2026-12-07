#!/usr/bin/env python3
"""Tests for check-yaml.py's version guard: only the pinned yamark checks the files.

python3 scripts/test_check_yaml.py      (part of mise run check:yaml)
"""

import importlib.util
from pathlib import Path
import tempfile
import unittest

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


if __name__ == "__main__":
    unittest.main()
