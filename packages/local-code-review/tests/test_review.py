"""Exercise local review evidence in real Git indexes, including partial staging."""

from pathlib import Path
import unittest
import subprocess
import sys
import tempfile
import json


HELPER = Path(__file__).resolve().parents[1] / "review.py"


class LocalReviewTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.repo = Path(temp.name)
        self.git("init", "-q")
        self.git("config", "user.name", "Fixture")
        self.git("config", "user.email", "test@example.org")

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.repo, text=True).strip()

    def review(self, *args):
        return subprocess.run([sys.executable, HELPER, *args], cwd=self.repo,
                              capture_output=True, text=True, check=True).stdout.strip()

    def test_exact_index_and_parent(self):
        file = self.repo / "file"
        file.write_text("staged")
        self.git("add", "file")
        candidate = self.review("candidate")
        file.write_text("work in progress")
        self.assertEqual(self.git("show", candidate + ":file"), "staged")
        trailer = self.review("trailer", candidate)
        self.git("commit", "-qm", "Initial", "--trailer", trailer)
        self.assertTrue(json.loads(self.review("evidence"))["data"]["reviewed"])

        self.git("add", "file")
        with self.assertRaises(subprocess.CalledProcessError):
            self.review("trailer", candidate)
        candidate = self.review("candidate", "--amend")
        trailer = self.review("trailer", candidate, "--amend")
        self.git("commit", "--amend", "-qm", "Amended", "--trailer", trailer)
        self.assertTrue(json.loads(self.review("evidence"))["data"]["reviewed"])
        self.git("commit", "--allow-empty", "-qm", "Copied", "--trailer", trailer)
        self.assertFalse(json.loads(self.review("evidence"))["data"]["reviewed"])


if __name__ == "__main__":
    unittest.main()
