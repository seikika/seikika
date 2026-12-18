"""Failure controls for the release matrix, without a network or a CLI installation."""

import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from data_compat import check_clis, equal, report


class Identity(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.paths = []
        for name, version in (("packet", "0.13.0"), ("dataset", "0.14.0"), ("candidate", "0.14.0")):
            cli = Path(tmp.name) / name
            features = "--input-workers" if name == "candidate" else ""
            cli.write_text(
                f'#!/bin/sh\n# {name}\nif [ "$1" = report ]; then echo {features}; exit; fi\necho seikika {version}\n'
            )
            cli.chmod(0o700)
            self.paths.append(cli)

    def test_missing_binary_never_falls_back_to_path(self):
        self.paths[0].unlink()
        with self.assertRaises(FileNotFoundError):
            check_clis(*self.paths)

    def test_copied_release_cannot_stand_in_for_candidate(self):
        shutil.copyfile(self.paths[1], self.paths[2])
        with self.assertRaisesRegex(ValueError, "distinct"):
            check_clis(*self.paths)

    def test_wrong_candidate_capabilities(self):
        self.paths[2].write_text("#!/bin/sh\necho seikika 0.14.0\n")
        with self.assertRaisesRegex(ValueError, "input-workers"):
            check_clis(*self.paths)

    def test_swapped_releases(self):
        packet, dataset, candidate = self.paths
        with self.assertRaisesRegex(ValueError, "0.13.0"):
            check_clis(dataset, packet, candidate)

    def test_distinct_builds_can_report_the_same_version(self):
        check_clis(*self.paths)


class Results(unittest.TestCase):
    def test_empty_reports_cannot_pass(self):
        with patch("subprocess.run", return_value=subprocess.CompletedProcess([], 2, "", "failed")):
            with self.assertRaisesRegex(AssertionError, "report failed"):
                report("cli", Path("."))
        with self.assertRaisesRegex(AssertionError, "expected"):
            equal({}, {"service:api": {"critical": "pass"}})

    def test_only_the_expected_refusal_before_scoring_counts(self):
        cases = [(0, "", "unsupported"), (2, "{}", "unsupported"), (2, "", "bad flag")]
        for code, stdout, stderr in cases:
            outcome = subprocess.CompletedProcess([], code, stdout, stderr)
            with self.subTest(outcome=outcome), patch("subprocess.run", return_value=outcome):
                with self.assertRaises(AssertionError):
                    report("cli", Path("."), refusal="unsupported")


if __name__ == "__main__":
    unittest.main()
