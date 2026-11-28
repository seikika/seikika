"""Regressions for hearing admission, including pre-execution integrity checks."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from hearing import advanced_release, check_phase, package_files


class HearingAuditTests(unittest.TestCase):
    def test_successor_must_advance_precedence(self):
        for version in ("0.9.0","1.0.0","1.0.0+packaging","v2","1.2.0-01","2.00.0"):
            self.assertFalse(advanced_release(version), version)
        for version in ("1.0.1","1.1.0-rc.1","2.0.0+build.1"):
            self.assertTrue(advanced_release(version), version)

    def test_changed_tool_fails_before_any_process(self):
        with tempfile.TemporaryDirectory() as temp, patch("hearing.subprocess.run") as run:
            project = Path(temp)
            (project / "tools").mkdir()
            (project / "tools/cargo").write_text("changed")
            with self.assertRaisesRegex(ValueError, "Changed hearing input"):
                check_phase(project, {"immutableInputs":{"tools/cargo":"expected"}})
            run.assert_not_called()

    def test_extra_installed_file_changes_package_identity(self):
        with tempfile.TemporaryDirectory() as temp:
            first, second = [Path(temp)/name for name in ("source","installed")]
            for folder in (first,second):
                folder.mkdir()
                (folder/"rule").write_text("v2")
            self.assertEqual(package_files(first), package_files(second))
            (second/"leftover").write_text("v1")
            self.assertNotEqual(package_files(first), package_files(second))
